use thiserror::Error;

/// 业务错误只返回面向用户的中文信息，禁止把密钥、请求头或服务器响应正文暴露给 WebView。
#[derive(Debug, Error)]
pub enum AppError {
    #[error("{0}")]
    Validation(String),
    #[error("应用数据读写失败，请检查数据目录权限或磁盘空间。")]
    Io(#[from] std::io::Error),
    #[error("本地数据格式不正确，请备份后检查 JSON 文件。")]
    Json(#[from] serde_json::Error),
    #[error("网络请求失败，请检查网络连接和 API 地址。")]
    Network(#[from] reqwest::Error),
    #[error("DeepSeek 请求失败（HTTP {0}），请检查密钥、余额或稍后重试。")]
    Http(u16),
    #[error("上一条消息仍在处理，请稍后再试。")]
    Busy,
    #[error("应用状态暂不可用，请重新启动。")]
    State,
    #[error("自动启动设置失败，请检查系统登录项权限后重试。")]
    Autostart(#[source] tauri_plugin_autostart::Error),
    #[error("自动启动设置未保存，且恢复原状态失败。请重新打开设置确认系统状态。")]
    StartupRollback {
        #[source]
        original: Box<AppError>,
        rollback: Box<AppError>,
    },
}

pub type Result<T> = std::result::Result<T, AppError>;

impl serde::Serialize for AppError {
    fn serialize<S: serde::Serializer>(
        &self,
        serializer: S,
    ) -> std::result::Result<S::Ok, S::Error> {
        serializer.serialize_str(&self.to_string())
    }
}
