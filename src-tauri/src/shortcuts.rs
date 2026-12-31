use crate::{
    error::{AppError, Result},
    model::Preferences,
    storage::{atomic_json, AppState},
};
use tauri::{Emitter, Manager};
use tauri_plugin_global_shortcut::{GlobalShortcutExt, Shortcut};

/// 快捷键必须带控制、命令或 Option/Alt 修饰键，避免截获普通文本输入；None 为关闭。
pub fn validate(value: Option<&str>) -> Result<()> {
    if let Some(value) = value {
        if value.len() > 100
            || !value.split('+').any(|part| {
                [
                    "alt",
                    "option",
                    "ctrl",
                    "control",
                    "super",
                    "cmd",
                    "command",
                    "commandorcontrol",
                    "cmdorctrl",
                ]
                .contains(&part.to_ascii_lowercase().as_str())
            })
        {
            return Err(AppError::Validation(
                "快捷键至少包含 Ctrl、Command 或 Alt/Option，并搭配一个按键。".into(),
            ));
        }
        value.parse::<Shortcut>().map_err(|_| {
            AppError::Validation("快捷键格式无效，例如 Alt+B 或 CommandOrControl+Shift+J。".into())
        })?;
    }
    Ok(())
}

/// 仅 macOS 注册快捷提问，其他平台仍只注册聊天键。
#[derive(Clone, Copy, Debug, PartialEq)]
enum Action {
    Chat,
    #[cfg(target_os = "macos")]
    Screenshot,
    #[cfg(target_os = "macos")]
    Selection,
}

impl Action {
    fn label(self) -> &'static str {
        match self {
            Self::Chat => "打开聊天",
            #[cfg(target_os = "macos")]
            Self::Screenshot => "截图提问",
            #[cfg(target_os = "macos")]
            Self::Selection => "选中文字提问",
        }
    }
}

/// 物理键用于冲突检测，原始设置值用于录入框回显。
#[derive(Clone)]
pub struct Binding {
    key: Shortcut,
    value: String,
    action: Action,
}

/// 启动时按聊天优先顺序逐个处理，单个组合无效不影响其他功能。
fn bindings(preferences: &Preferences) -> impl Iterator<Item = Result<Binding>> + '_ {
    [
        (Action::Chat, &preferences.shortcut),
        #[cfg(target_os = "macos")]
        (Action::Screenshot, &preferences.screenshot_shortcut),
        #[cfg(target_os = "macos")]
        (Action::Selection, &preferences.selection_shortcut),
    ]
    .into_iter()
    .filter_map(|(action, value)| {
        let value = value.as_deref()?;
        Some(validate(Some(value)).and_then(|()| {
            let key = value.parse().map_err(|_| AppError::State)?;
            Ok(Binding {
                key,
                value: value.into(),
                action,
            })
        }))
    })
}

/// 不同按键别名也可能代表同一物理组合，禁止多个动作共用。
fn check_unique(existing: &[Binding], next: &Binding) -> Result<()> {
    if let Some(old) = existing.iter().find(|item| item.key == next.key) {
        return Err(AppError::Validation(format!(
            "「{}」和「{}」不能使用同一个快捷键。",
            old.action.label(),
            next.action.label()
        )));
    }
    Ok(())
}

fn register(app: &tauri::AppHandle, binding: &Binding) -> Result<()> {
    app.global_shortcut().register(binding.key).map_err(|_| {
        AppError::Validation(format!(
            "「{}」快捷键注册失败，可能已被占用，请更换组合。",
            binding.action.label()
        ))
    })
}

pub fn initialize(app: &tauri::AppHandle) -> Result<()> {
    let state = app.state::<AppState>();
    let preferences = state.preferences()?;
    let mut active = Vec::new();
    let mut warnings = Vec::new();
    for item in bindings(&preferences) {
        if let Err(error) = item.and_then(|binding| {
            check_unique(&active, &binding)?;
            register(app, &binding)?;
            active.push(binding);
            Ok(())
        }) {
            warnings.push(error.to_string());
        }
    }
    *state
        .registered_shortcuts
        .lock()
        .map_err(|_| AppError::State)? = active;
    *state.shortcut_warning.lock().map_err(|_| AppError::State)? =
        (!warnings.is_empty()).then(|| warnings.join(" "));
    Ok(())
}

/// 只有聊天设置录入框获焦时才请求转发已注册组合，避免触发截图或隐藏窗口。
#[tauri::command]
pub fn set_shortcut_recording(state: tauri::State<'_, AppState>, recording: bool) {
    state
        .recording_shortcut
        .store(recording, std::sync::atomic::Ordering::Relaxed);
}

/// 不在主线程等待快捷键变更锁，防止调用系统注册接口时发生反向等待。
pub fn dispatch(app: &tauri::AppHandle, key: &Shortcut) {
    let state = app.state::<AppState>();
    let Ok(active) = state.registered_shortcuts.try_lock() else {
        return;
    };
    let Some(binding) = active.iter().find(|item| item.key == *key).cloned() else {
        return;
    };
    drop(active);
    if state
        .recording_shortcut
        .load(std::sync::atomic::Ordering::Relaxed)
        && app
            .get_webview_window("chat")
            .is_some_and(|window| window.is_focused().unwrap_or(false))
    {
        let _ = app.emit_to("chat", "shortcut-recorded", binding.value);
        return;
    }
    match binding.action {
        Action::Chat => {
            let _ = crate::commands::toggle_chat(app.clone());
        }
        #[cfg(target_os = "macos")]
        Action::Screenshot => crate::quick_ask::run(app.clone(), true),
        #[cfg(target_os = "macos")]
        Action::Selection => crate::quick_ask::run(app.clone(), false),
    }
}

/// 只操作两组绑定的差集，交换按键无需重新注册。写盘失败时反向恢复系统注册。
pub fn save(app: &tauri::AppHandle, state: &AppState, preferences: &Preferences) -> Result<()> {
    if preferences.system_prompt.chars().count() > 16000 {
        return Err(AppError::Validation("提示词不能超过 16000 个字符。".into()));
    }
    let mut next = Vec::new();
    for binding in bindings(preferences) {
        let binding = binding?;
        check_unique(&next, &binding)?;
        next.push(binding);
    }
    let mut active = state
        .registered_shortcuts
        .lock()
        .map_err(|_| AppError::State)?;
    let mut added = Vec::new();
    let mut removed = Vec::new();
    let result = (|| {
        for item in &next {
            if !active.iter().any(|old| old.key == item.key) {
                register(app, item)?;
                added.push(item.key);
            }
        }
        for old in active.iter() {
            if !next.iter().any(|item| item.key == old.key) {
                app.global_shortcut()
                    .unregister(old.key)
                    .map_err(|_| AppError::Validation("无法注销旧快捷键，请稍后重试。".into()))?;
                removed.push(old.key);
            }
        }
        atomic_json(&state.root.join("preferences.json"), preferences)
    })();
    if let Err(error) = result {
        let mut restored = true;
        for key in added {
            restored &= app.global_shortcut().unregister(key).is_ok();
        }
        for key in removed {
            restored &= app.global_shortcut().register(key).is_ok();
        }
        if !restored {
            return Err(AppError::Validation(
                "快捷键未保存，部分旧按键未能恢复，请重启 pet。".into(),
            ));
        }
        return Err(error);
    }
    *active = next;
    drop(active);
    *state.shortcut_warning.lock().map_err(|_| AppError::State)? = None;
    let _ = app.emit("preferences-changed", ());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn shortcut_requires_modifier_and_valid_key() {
        for value in [
            None,
            Some("Alt+B"),
            Some("CommandOrControl+Shift+J"),
            Some("Ctrl+Shift+Space"),
        ] {
            assert!(validate(value).is_ok());
        }
        for value in ["B", "Shift+B", "Alt+", "Ctrl+NotAKey"] {
            assert!(validate(Some(value)).is_err());
        }
    }

    #[test]
    fn old_preferences_use_defaults_but_explicit_null_stays_disabled() {
        let mut prefs: Preferences = serde_json::from_str(r#"{"shortcut":"Alt+J"}"#).unwrap();
        assert_eq!(prefs.screenshot_shortcut.as_deref(), Some("Alt+Shift+S"));
        assert_eq!(prefs.selection_shortcut.as_deref(), Some("Alt+Shift+T"));
        prefs.screenshot_shortcut = None;
        prefs.selection_shortcut = None;
        let saved: Preferences =
            serde_json::from_slice(&serde_json::to_vec(&prefs).unwrap()).unwrap();
        assert_eq!(saved, prefs);
        assert_eq!(bindings(&saved).count(), 1);
    }

    #[cfg(target_os = "macos")]
    #[test]
    fn detect_duplicate_keys_and_allow_swapping_actions() {
        let mut prefs = Preferences::default();
        let first = bindings(&prefs).collect::<Result<Vec<_>>>().unwrap();
        assert_eq!(first.len(), 3);
        std::mem::swap(
            &mut prefs.selection_shortcut,
            &mut prefs.screenshot_shortcut,
        );
        let swapped = bindings(&prefs).collect::<Result<Vec<_>>>().unwrap();
        assert_eq!(first[1].key, swapped[2].key);
        assert_eq!(swapped[2].action, Action::Selection);
        prefs.shortcut = Some("Shift+Alt+T".into());
        let conflict = bindings(&prefs).collect::<Result<Vec<_>>>().unwrap();
        assert!(check_unique(&conflict[..1], &conflict[1]).is_err());
    }
}
