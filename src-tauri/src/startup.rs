use crate::{
    error::{AppError, Result},
    storage::{atomic_json, AppState},
};
use serde::{Deserialize, Serialize};
use std::{fs, path::Path, sync::Mutex};
use tauri::{Manager, State};
use tauri_plugin_autostart::{AutoLaunchManager, ManagerExt};

/// 自动启动操作使用独立锁，不阻塞聊天请求；警告仅留在内存，不写入配置。
#[derive(Default)]
pub struct StartupState(Mutex<Option<String>>);

/// 启动设置每次读取系统真实状态，支持识别用户从系统设置中做出的更改。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct StartupStatus {
    enabled: bool,
    warning: Option<String>,
}

/// 仅记录首次默认设置已完成，不在后续启动时覆盖用户主动关闭或系统调整。
#[derive(Serialize, Deserialize)]
struct StartupRecord {
    initialized: bool,
}

/// 系统注册边界可替换，回归测试不修改本机登录项。
trait StartupBackend {
    fn enabled(&self) -> Result<bool>;
    fn set_enabled(&self, enabled: bool) -> Result<()>;
}

impl StartupBackend for AutoLaunchManager {
    fn enabled(&self) -> Result<bool> {
        self.is_enabled().map_err(AppError::Autostart)
    }

    fn set_enabled(&self, enabled: bool) -> Result<()> {
        if enabled {
            self.enable()
        } else {
            self.disable()
        }
        .map_err(AppError::Autostart)
    }
}

/// 设置成功且读回一致后才持久化；持久化或校验失败时恢复此前系统状态。
fn apply(
    manager: &impl StartupBackend,
    enabled: bool,
    persist: impl FnOnce() -> Result<()>,
) -> Result<bool> {
    let previous = manager.enabled()?;
    if previous != enabled {
        manager.set_enabled(enabled)?;
    }
    let result = (|| {
        let actual = manager.enabled()?;
        if actual != enabled {
            return Err(AppError::Validation(
                "系统未应用自动启动设置，请检查系统权限后重试。".into(),
            ));
        }
        persist()?;
        Ok(actual)
    })();
    match result {
        Err(original) if previous != enabled => {
            if let Err(rollback) = manager.set_enabled(previous) {
                return Err(AppError::StartupRollback {
                    original: Box::new(original),
                    rollback: Box::new(rollback),
                });
            }
            Err(original)
        }
        other => other,
    }
}

/// 首次正式运行默认启用；已有标记时不改系统设置，文件损坏时不擅自覆盖。
fn initialize_first_launch(manager: &impl StartupBackend, path: &Path) -> Result<()> {
    match fs::read(path) {
        Ok(bytes) => {
            let record: StartupRecord = serde_json::from_slice(&bytes)?;
            if record.initialized {
                return Ok(());
            }
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => {}
        Err(error) => return Err(error.into()),
    }
    apply(manager, true, || {
        atomic_json(path, &StartupRecord { initialized: true })
    })?;
    Ok(())
}

/// 初始化失败只在设置中提示，不阻止桌宠启动；开发模式不自动注册临时可执行文件。
pub fn initialize(app: &tauri::AppHandle) -> Result<()> {
    if cfg!(debug_assertions) {
        return Ok(());
    }
    let state = app.state::<StartupState>();
    let mut warning = state.0.lock().map_err(|_| AppError::State)?;
    let root = &app.state::<AppState>().root;
    *warning = initialize_first_launch(&*app.autolaunch(), &root.join("startup.json"))
        .err()
        .map(|error| format!("首次自动启动设置未完成：{error}"));
    Ok(())
}

/// 加载和修改均受同一把锁保护，避免迟到的读取覆盖设置结果。
#[tauri::command]
pub fn get_startup_status(
    app: tauri::AppHandle,
    state: State<'_, StartupState>,
) -> Result<StartupStatus> {
    let warning = state.0.lock().map_err(|_| AppError::State)?;
    Ok(StartupStatus {
        enabled: app.autolaunch().enabled()?,
        warning: warning.clone(),
    })
}

/// 用户主动选择后立即生效；即使选择关闭，也保存已初始化标记，后续不再默认开启。
#[tauri::command]
pub fn set_startup_enabled(
    app: tauri::AppHandle,
    state: State<'_, StartupState>,
    enabled: bool,
) -> Result<StartupStatus> {
    let mut warning = state.0.lock().map_err(|_| AppError::State)?;
    let root = &app.state::<AppState>().root;
    let actual = apply(&*app.autolaunch(), enabled, || {
        atomic_json(
            &root.join("startup.json"),
            &StartupRecord { initialized: true },
        )
    })?;
    *warning = None;
    Ok(StartupStatus {
        enabled: actual,
        warning: None,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::cell::Cell;

    struct Fake {
        enabled: Cell<bool>,
        changes: Cell<usize>,
        fail: bool,
        ignore: bool,
    }
    impl Fake {
        fn new() -> Self {
            Self {
                enabled: Cell::new(false),
                changes: Cell::new(0),
                fail: false,
                ignore: false,
            }
        }
    }
    impl StartupBackend for Fake {
        fn enabled(&self) -> Result<bool> {
            Ok(self.enabled.get())
        }
        fn set_enabled(&self, value: bool) -> Result<()> {
            self.changes.set(self.changes.get() + 1);
            if self.fail {
                return Err(AppError::Validation("系统拒绝修改。".into()));
            }
            if !self.ignore {
                self.enabled.set(value);
            }
            Ok(())
        }
    }

    #[test]
    fn first_launch_enables_once_and_respects_later_disable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("startup.json");
        let manager = Fake::new();
        initialize_first_launch(&manager, &path).unwrap();
        assert!(manager.enabled.get());
        assert_eq!(manager.changes.get(), 1);
        apply(&manager, false, || {
            atomic_json(&path, &StartupRecord { initialized: true })
        })
        .unwrap();
        initialize_first_launch(&manager, &path).unwrap();
        assert!(!manager.enabled.get());
        assert_eq!(manager.changes.get(), 2);
    }

    #[test]
    fn repeated_setting_is_idempotent_and_failure_rolls_back() {
        let manager = Fake::new();
        apply(&manager, false, || Ok(())).unwrap();
        assert_eq!(manager.changes.get(), 0);
        assert!(apply(&manager, true, || Err(AppError::State)).is_err());
        assert!(!manager.enabled.get());
        assert_eq!(manager.changes.get(), 2);
    }

    #[test]
    fn failed_or_ignored_registration_does_not_claim_success() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("startup.json");
        for manager in [
            Fake {
                fail: true,
                ..Fake::new()
            },
            Fake {
                ignore: true,
                ..Fake::new()
            },
        ] {
            assert!(initialize_first_launch(&manager, &path).is_err());
            assert!(!path.exists());
        }
    }

    #[test]
    fn malformed_marker_is_not_overwritten_or_used_to_enable() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("startup.json");
        fs::write(&path, "broken").unwrap();
        let manager = Fake::new();
        assert!(initialize_first_launch(&manager, &path).is_err());
        assert_eq!(manager.changes.get(), 0);
        assert_eq!(fs::read_to_string(path).unwrap(), "broken");
    }
}
