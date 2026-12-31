use crate::{
    characters,
    error::{AppError, Result},
    model::{Character, Preferences, Session},
};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    sync::Mutex,
};

/// 独立应用目录下的配置；每次请求重新读取，支持环境变量覆盖。
#[derive(Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Config {
    pub api_key: String,
    #[serde(rename = "baseURL", alias = "baseUrl")]
    pub base_url: String,
    pub model: String,
    /// 联网及附件请求使用的模型名称，默认 deepseek-flash。
    pub advanced_model: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            api_key: String::new(),
            base_url: "https://api.deepseek.com".into(),
            model: "deepseek-v4-flash".into(),
            advanced_model: "deepseek-flash".into(),
        }
    }
}

/// config.json 使用 deepseek 节点保存 API 连接配置。
#[derive(Default, Serialize, Deserialize)]
pub struct ConfigFile {
    pub deepseek: Config,
}

/// 不把已有 API Key 发回 WebView；空输入表示保留，显式清除才移除密钥。
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsView {
    pub base_url: String,
    pub model: String,
    pub key_configured: bool,
    /// 联网及附件请求使用的模型名称，默认 deepseek-flash。
    pub advanced_model: String,
}

/// 可编辑配置请求，密钥不会出现在日志和应用事件中。
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SettingsInput {
    pub base_url: String,
    pub model: String,
    pub api_key: String,
    /// 联网及附件请求使用的模型名称，默认 deepseek-flash。
    pub advanced_model: String,
    #[serde(default)]
    pub clear_key: bool,
}

/// 数据目录及共享会话；operation 锁将发送、清空和切换角色串行化，锁粒度为本地会话。
pub struct AppState {
    pub root: PathBuf,
    /// 生命周期内保持独占文件锁，阻止多个 pet 进程同时写入本地会话。
    _instance_lock: fs::File,
    pub session: Mutex<Session>,
    pub characters: Mutex<Vec<Character>>,
    /// 独立于发送锁的取消通道，旧请求的停止指令不能影响下一轮。
    pub cancellation: Mutex<Option<(uuid::Uuid, tokio::sync::oneshot::Sender<()>)>>,
    pub operation: tokio::sync::Mutex<()>,
    pub client: reqwest::Client,
    /// 当前轮的附件快照，不写入磁盘，成功发送后清空。
    pub attachments: Mutex<Vec<crate::attachments::Attachment>>,
    /// 本进程实际注册成功的组合键，None 表示关闭或启动注册失败。
    pub registered_shortcut: Mutex<Option<String>>,
    /// 启动时快捷键冲突的中文提示，不包含系统内部错误。
    pub shortcut_warning: Mutex<Option<String>>,
    /// 当前会话的屏幕边缘收纳状态，不随应用重启恢复。
    pub dock: Mutex<crate::docking::DockState>,
}

impl AppState {
    /// 初始化独立 Rust 数据目录；损坏的本地文件会报错，不静默清空或覆盖。
    pub fn open(root: PathBuf) -> Result<Self> {
        fs::create_dir_all(root.join("Characters"))?;
        let mut options = fs::OpenOptions::new();
        options.read(true).write(true).create(true).truncate(false);
        #[cfg(unix)]
        {
            use std::os::unix::fs::OpenOptionsExt;
            options.mode(0o600);
        }
        let instance_lock = options.open(root.join(".instance.lock"))?;
        match instance_lock.try_lock() {
            Ok(()) => {}
            Err(fs::TryLockError::WouldBlock) => {
                return Err(AppError::Validation(
                    "pet 已在运行，请先退出已有进程。".into(),
                ))
            }
            Err(fs::TryLockError::Error(error)) => return Err(error.into()),
        }
        let characters = characters::load_all(&root.join("Characters"))?;
        let mut session: Session = read_optional(&root.join("session.json"))?.unwrap_or_default();
        if !characters
            .iter()
            .any(|c| c.manifest.id == session.selected_id)
        {
            session.selected_id = "blue-whale-mini".into();
        }
        let config = root.join("config.json");
        if !config.exists() {
            atomic_json(&config, &ConfigFile::default())?;
        }
        Ok(Self {
            root,
            _instance_lock: instance_lock,
            session: Mutex::new(session),
            characters: Mutex::new(characters),
            cancellation: Mutex::new(None),
            operation: tokio::sync::Mutex::new(()),
            attachments: Mutex::new(Vec::new()),
            registered_shortcut: Mutex::new(None),
            shortcut_warning: Mutex::new(None),
            dock: Mutex::new(crate::docking::DockState::default()),
            client: reqwest::Client::builder()
                .connect_timeout(std::time::Duration::from_secs(10))
                .timeout(std::time::Duration::from_secs(60))
                // 不跟随重定向，防止错误的代理配置把带密钥请求转发给其他域名。
                .redirect(reqwest::redirect::Policy::none())
                .build()?,
        })
    }

    /// 取消与发送锁独立，重复点击或过期编号均不影响后续请求。
    pub fn stop_request(&self, id: uuid::Uuid) -> Result<()> {
        let mut active = self.cancellation.lock().map_err(|_| AppError::State)?;
        if active.as_ref().is_some_and(|(current, _)| *current == id) {
            if let Some((_, cancel)) = active.take() {
                let _ = cancel.send(());
            }
        }
        Ok(())
    }

    /// 只在磁盘写入成功后替换内存，避免界面显示已保存但重启后记录丢失。
    pub fn commit(&self, session: Session) -> Result<()> {
        let mut current = self.session.lock().map_err(|_| AppError::State)?;
        atomic_json(&self.root.join("session.json"), &session)?;
        *current = session;
        Ok(())
    }

    /// 请求前加载磁盘配置，环境变量中的非空值具有最高优先级。
    pub fn config(&self) -> Result<Config> {
        let mut config = self.file_config()?;
        for (name, target) in [
            ("DEEPSEEK_API_KEY", &mut config.api_key),
            ("DEEPSEEK_BASE_URL", &mut config.base_url),
            ("DEEPSEEK_MODEL", &mut config.model),
            ("DEEPSEEK_ADVANCED_MODEL", &mut config.advanced_model),
        ] {
            if let Ok(value) = std::env::var(name) {
                if !value.trim().is_empty() {
                    *target = value.trim().into();
                }
            }
        }
        Ok(config)
    }

    /// 设置编辑只修改磁盘配置，不把临时环境变量覆盖回文件。
    pub fn file_config(&self) -> Result<Config> {
        let config: ConfigFile = read_optional(&self.root.join("config.json"))?
            .ok_or_else(|| AppError::Validation("找不到配置文件，请重启应用。".into()))?;
        Ok(config.deepseek)
    }

    /// 偏好与密钥配置分开保存；兼容首次启动时尚不存在偏好文件的情况。
    pub fn preferences(&self) -> Result<Preferences> {
        Ok(read_optional(&self.root.join("preferences.json"))?.unwrap_or_default())
    }
}

/// 在目标目录写入仅当前用户可读写的临时文件，然后原子替换；失败时保留原文件。
pub fn atomic_json<T: Serialize>(path: &Path, value: &T) -> Result<()> {
    let parent = path
        .parent()
        .ok_or_else(|| AppError::Validation("数据路径无效。".into()))?;
    let mut file = tempfile::NamedTempFile::new_in(parent)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.as_file()
            .set_permissions(fs::Permissions::from_mode(0o600))?;
    }
    serde_json::to_writer_pretty(&mut file, value)?;
    file.flush()?;
    file.as_file().sync_all()?;
    file.persist(path).map_err(|e| e.error)?;
    Ok(())
}

/// 仅文件不存在时返回 None，权限错误和格式损坏均保留为可见错误。
fn read_optional<T: DeserializeOwned>(path: &Path) -> Result<Option<T>> {
    match fs::read(path) {
        Ok(bytes) => Ok(Some(serde_json::from_slice(&bytes)?)),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(error.into()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 旧版偏好中已移除的快捷键应被忽略，保存时只保留仍在使用的设置。
    #[test]
    fn retired_shortcuts_do_not_override_chat_preferences() {
        let preferences: Preferences = serde_json::from_value(serde_json::json!({
            "shortcut": "Alt+J", "screenshotShortcut": "Alt+Shift+S",
            "selectionShortcut": "Alt+Shift+T", "deepThinking": true, "autoCheckUpdates": false
        }))
        .unwrap();
        let saved = serde_json::to_value(preferences).unwrap();
        assert_eq!(saved["shortcut"], "Alt+J");
        assert_eq!(saved["deepThinking"], true);
        assert_eq!(saved["autoCheckUpdates"], false);
        assert!(saved.get("screenshotShortcut").is_none());
        assert!(saved.get("selectionShortcut").is_none());
    }

    #[test]
    fn existing_configuration_and_preferences_remain_compatible() {
        let file: ConfigFile = serde_json::from_value(serde_json::json!({"deepseek":{"apiKey":"fixture-key","baseURL":"https://api.deepseek.com","model":"custom-model"}})).unwrap();
        assert_eq!(file.deepseek.advanced_model, "deepseek-flash");
        assert_eq!(file.deepseek.api_key, "fixture-key");
        let preferences: Preferences = serde_json::from_value(
            serde_json::json!({"systemPrompt":"自定义提示词","webSearch":true}),
        )
        .unwrap();
        assert_eq!(preferences.shortcut.as_deref(), Some("Alt+B"));
        assert!(preferences.auto_check_updates);
        assert!(preferences.options.web_search);
        assert!(!preferences.options.deep_thinking);
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("preferences.json");
        atomic_json(&path, &preferences).unwrap();
        assert_eq!(
            read_optional::<Preferences>(&path).unwrap().unwrap(),
            preferences
        );
    }

    #[test]
    fn cancellation_only_stops_the_matching_request_while_busy() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(dir.path().to_path_buf()).unwrap();
        let _guard = state.operation.try_lock().unwrap();
        let id = uuid::Uuid::new_v4();
        let (cancel, mut stopped) = tokio::sync::oneshot::channel();
        *state.cancellation.lock().unwrap() = Some((id, cancel));
        state.stop_request(uuid::Uuid::new_v4()).unwrap();
        assert_eq!(
            stopped.try_recv(),
            Err(tokio::sync::oneshot::error::TryRecvError::Empty)
        );
        state.stop_request(id).unwrap();
        state.stop_request(id).unwrap();
        assert!(stopped.try_recv().is_ok());
    }

    #[test]
    fn session_commit_is_atomic_and_operations_are_exclusive() {
        let dir = tempfile::tempdir().unwrap();
        let state = AppState::open(dir.path().to_path_buf()).unwrap();
        assert!(AppState::open(dir.path().to_path_buf()).is_err());
        let held = state.operation.try_lock().unwrap();
        assert!(state.operation.try_lock().is_err());
        drop(held);
        assert!(state.operation.try_lock().is_ok());
        let session = Session {
            selected_id: "blue-bubble".into(),
            ..Session::default()
        };
        state.commit(session).unwrap();
        assert_eq!(state.session.lock().unwrap().selected_id, "blue-bubble");
        // 模拟磁盘目标不可替换，提交失败必须保持原有内存状态。
        fs::remove_file(dir.path().join("session.json")).unwrap();
        fs::create_dir(dir.path().join("session.json")).unwrap();
        assert!(state
            .commit(Session {
                selected_id: "blue-whale-mini".into(),
                ..Session::default()
            })
            .is_err());
        assert_eq!(state.session.lock().unwrap().selected_id, "blue-bubble");
    }

    #[test]
    fn atomic_replace_and_corruption_detection() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("config.json");
        atomic_json(&path, &ConfigFile::default()).unwrap();
        let updated = ConfigFile {
            deepseek: Config {
                api_key: "test-key".into(),
                ..Config::default()
            },
        };
        atomic_json(&path, &updated).unwrap();
        assert_eq!(
            read_optional::<ConfigFile>(&path)
                .unwrap()
                .unwrap()
                .deepseek
                .api_key,
            "test-key"
        );
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(
                fs::metadata(&path).unwrap().permissions().mode() & 0o777,
                0o600
            );
        }
        fs::write(&path, "broken").unwrap();
        assert!(read_optional::<ConfigFile>(&path).is_err());
        assert_eq!(fs::read_to_string(path).unwrap(), "broken");
    }
}
