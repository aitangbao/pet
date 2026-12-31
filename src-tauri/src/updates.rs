//! 只查询 pet 的公开正式发布页，不访问模型配置，不下载或执行安装包。
use crate::{
    error::{AppError, Result},
    storage::AppState,
};
use semver::Version;
use std::time::Duration;

const RELEASES: &str = "https://github.com/aitangbao/pet/releases/latest";
const TAG_PREFIX: &str = "https://github.com/aitangbao/pet/releases/tag/v";

fn unavailable() -> AppError {
    AppError::Validation("暂时无法检查更新，请检查网络或稍后重试。".into())
}

/// 仅接受本仓库的正式版本。版本按语义优先级比较，忽略构建元数据，不提示降级。
fn newer_version(location: &str, installed: &Version) -> Result<Option<String>> {
    let tag = location.strip_prefix(TAG_PREFIX).ok_or_else(unavailable)?;
    let version = Version::parse(tag).map_err(|_| unavailable())?;
    Ok((version.pre.is_empty()
        && version.build.is_empty()
        && version.cmp_precedence(installed).is_gt())
    .then(|| version.to_string()))
}

/// 共享客户端已经禁用重定向。只取响应头，拒绝未知跳转和无效响应，不依赖匿名 API 配额。
async fn check(client: &reqwest::Client, url: &str, installed: &Version) -> Result<Option<String>> {
    let response = client
        .head(url)
        .header(reqwest::header::USER_AGENT, "pet-update-check")
        .timeout(Duration::from_secs(10))
        .send()
        .await
        .map_err(|_| unavailable())?;
    if !response.status().is_redirection() {
        return Err(unavailable());
    }
    let location = response
        .headers()
        .get(reqwest::header::LOCATION)
        .and_then(|v| v.to_str().ok())
        .ok_or_else(unavailable)?;
    newer_version(location, installed)
}

/// 使用实际安装包版本，不接受前端指定仓库或下载地址；不占用聊天的操作锁。
#[tauri::command]
pub async fn check_for_updates(
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
) -> Result<Option<String>> {
    check(&state.client, RELEASES, &app.package_info().version).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn compare_stable_tags_only() {
        let installed = Version::new(0, 4, 0);
        for tag in ["0.3.9", "0.4.0", "1.0.0-beta.1", "0.4.0+build"] {
            assert_eq!(
                newer_version(&format!("{TAG_PREFIX}{tag}"), &installed).unwrap(),
                None
            );
        }
        assert_eq!(
            newer_version(&format!("{TAG_PREFIX}0.10.0"), &installed)
                .unwrap()
                .as_deref(),
            Some("0.10.0")
        );
        for url in [
            "https://example.org/tag/v9.0.0",
            "https://github.com/aitangbao/pet/releases/tag/v1.0.0?x",
            "",
        ] {
            assert!(newer_version(url, &installed).is_err());
        }
    }

    #[tokio::test]
    async fn check_only_reads_release_headers() {
        let server = httpmock::MockServer::start_async().await;
        let mock = server
            .mock_async(|when, then| {
                when.method("HEAD")
                    .path("/latest")
                    .header_missing("authorization");
                then.status(302)
                    .header("Location", format!("{TAG_PREFIX}1.2.3"));
            })
            .await;
        let client = reqwest::Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .build()
            .unwrap();
        let installed = Version::new(0, 4, 0);
        assert_eq!(
            check(&client, &server.url("/latest"), &installed)
                .await
                .unwrap()
                .as_deref(),
            Some("1.2.3")
        );
        mock.assert_async().await;
        assert!(check(&client, &server.url("/missing"), &installed)
            .await
            .is_err());
    }
}
