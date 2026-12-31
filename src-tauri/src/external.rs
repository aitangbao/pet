use crate::error::{AppError, Result};
use tauri_plugin_opener::OpenerExt;

/// 外链仅允许网页与邮件协议，防止模型返回的链接启动本地文件或任意程序。
fn validate_url(value: &str) -> Result<reqwest::Url> {
    if value.chars().any(char::is_control) {
        return Err(AppError::Validation("链接格式不正确。".into()));
    }
    let url =
        reqwest::Url::parse(value).map_err(|_| AppError::Validation("链接格式不正确。".into()))?;
    let allowed = match url.scheme() {
        "http" | "https" => url.host_str().is_some(),
        "mailto" => !url.path().is_empty(),
        _ => false,
    };
    if !allowed || !url.username().is_empty() || url.password().is_some() {
        return Err(AppError::Validation("仅支持打开网页或邮件链接。".into()));
    }
    Ok(url)
}

/// 用户点击后交给系统默认应用；不在聊天 WebView 中导航，不返回底层系统错误。
#[tauri::command]
pub fn open_external_url(app: tauri::AppHandle, url: String) -> Result<()> {
    let url = validate_url(&url)?;
    app.opener()
        .open_url(url.as_str(), None::<&str>)
        .map_err(|_| {
            AppError::Validation("无法打开链接，请检查系统默认浏览器或复制链接后打开。".into())
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn accepts_web_links_with_queries_and_fragments() {
        let value = "https://docs.oracle.com/en/java/javase/26/docs/specs/jls/jls-1.html?lang=zh#1";
        assert_eq!(validate_url(value).unwrap().as_str(), value);
        assert!(validate_url("http://example.com").is_ok());
        assert!(validate_url("mailto:hello@example.com").is_ok());
    }

    #[test]
    fn rejects_local_files_scripts_credentials_and_control_characters() {
        for value in [
            "file:///etc/passwd",
            "javascript:alert(1)",
            "data:text/html,test",
            "custom://launch",
            "https://user:secret@example.com",
            "not a url",
            "https://example.com/\n",
            "mailto:",
        ] {
            assert!(validate_url(value).is_err());
        }
    }
}
