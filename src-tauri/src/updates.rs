//! 查询公开正式版，用户确认后通过 Tauri 校验签名并安装。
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

/// 更新操作单独互斥，避免并发下载或重复替换，不占用聊天锁等待网络。
static INSTALL: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

/// 清单必须指向已确认版本的本仓库发布资产，不接收前端下载地址。
fn valid_asset(version: &str, url: &str) -> bool {
    let prefix = format!("https://github.com/aitangbao/pet/releases/download/v{version}/");
    url.strip_prefix(&prefix).is_some_and(|name| {
        !name.is_empty() && !name.contains(['/', '?', '#']) && name.starts_with("pet")
    })
}

/// 确认后复查版本并下载签名包。插件校验成功才能安装，失败允许手动重试。
#[tauri::command]
pub async fn install_update(
    window: tauri::WebviewWindow,
    app: tauri::AppHandle,
    state: tauri::State<'_, AppState>,
    version: String,
    progress: tauri::ipc::Channel<(u64, Option<u64>)>,
) -> Result<()> {
    use tauri_plugin_updater::UpdaterExt;
    let _install = INSTALL
        .try_lock()
        .map_err(|_| AppError::Validation("更新正在进行中。".into()))?;
    if window.label() != "chat"
        || check(&state.client, RELEASES, &app.package_info().version)
            .await?
            .as_deref()
            != Some(&version)
    {
        return Err(AppError::Validation("版本已变化，请重新检查更新。".into()));
    }
    let updater = app
        .updater_builder()
        .timeout(Duration::from_secs(180))
        .build()
        .map_err(|_| unavailable())?;
    let update = tokio::time::timeout(Duration::from_secs(20), updater.check())
        .await
        .ok()
        .and_then(|result| result.ok())
        .flatten()
        .filter(|item| item.version == version && valid_asset(&version, item.download_url.as_str()))
        .ok_or_else(|| {
            AppError::Validation("暂未获取到此平台的更新包，请稍后重试或手动下载。".into())
        })?;
    let mut received = 0_u64;
    let mut reported = 0_u64;
    let bytes = update
        .download(
            |chunk, total| {
                received += chunk as u64;
                // 合并小块进度，避免高频 IPC 影响输入与绘制。
                if received - reported >= 128 * 1024 || Some(received) == total {
                    reported = received;
                    let _ = progress.send((received, total));
                }
            },
            || {},
        )
        .await
        .map_err(|_| {
            AppError::Validation("下载或签名校验失败，未安装更新。请重试或手动下载。".into())
        })?;
    // 仅替换时排斥会话写入，不中断正在生成的回复。
    let _session = state.operation.try_lock().map_err(|_| AppError::Busy)?;
    tauri::async_runtime::spawn_blocking(move || update.install(bytes))
        .await
        .map_err(|_| AppError::State)?
        .map_err(|_| {
            AppError::Validation("安装失败，请检查应用目录写入权限和磁盘空间，或手动安装。".into())
        })?;
    app.request_restart();
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_confirmed_release_assets_are_allowed() {
        let url = "https://github.com/aitangbao/pet/releases/download/v1.2.3/pet.app.tar.gz";
        assert!(valid_asset("1.2.3", url));
        assert!(!valid_asset("1.2.4", url));
        assert!(!valid_asset("1.2.3", &url.replace("aitangbao", "other")));
        assert!(!valid_asset("1.2.3", &format!("{url}/extra")));
    }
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
