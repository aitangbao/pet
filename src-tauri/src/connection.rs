//! 设置页的只读连接查询。复用聊天的地址校验与禁用重定向的客户端，不写配置或会话。
use crate::{
    deepseek::endpoint,
    error::{AppError, Result},
    storage::{AppState, Config},
};
use reqwest::{Client, Url};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::{collections::HashSet, time::Duration};

/// 地址可带 /v1 或完整聊天路径。只允许原连接使用已保存的密钥，防止编辑地址时泄露。
fn connection(base: &str, key: String, saved: Config) -> Result<(Url, String)> {
    let url = endpoint(base)?;
    let key = if key.trim().is_empty() {
        if url != endpoint(&saved.base_url)? {
            return Err(AppError::Validation(
                "地址已变更，请为此地址输入密钥后再查询。".into(),
            ));
        }
        saved.api_key
    } else {
        key
    };
    if key.trim().is_empty() || key.len() > 4096 {
        return Err(AppError::Validation("请先填写有效的 API Key。".into()));
    }
    Ok((url, key))
}

/// 只向 DeepSeek 官方 HTTPS 服务查询账户。余额接口使用根路径，不拼接兼容前缀。
fn balance_url(mut url: Url) -> Result<Url> {
    if url.scheme() != "https" || url.host_str() != Some("api.deepseek.com") || url.port().is_some()
    {
        return Err(AppError::Validation(
            "余额查询仅支持 DeepSeek 官方地址。".into(),
        ));
    }
    url.set_path("/user/balance");
    Ok(url)
}

/// 单次查询最多等待 12 秒，限制响应为 2 MiB。错误正文可能带有凭据，不透传给界面。
async fn get<T: DeserializeOwned>(client: &Client, url: Url, key: &str) -> Result<T> {
    let mut response = client
        .get(url)
        .bearer_auth(key.trim())
        .timeout(Duration::from_secs(12))
        .send()
        .await?;
    match response.status().as_u16() {
        200 => {}
        401 | 403 => {
            return Err(AppError::Validation(
                "认证失败，请检查 API Key 和访问权限。".into(),
            ))
        }
        404 => {
            return Err(AppError::Validation(
                "接口不存在，请检查 API 地址或手动填写模型。".into(),
            ))
        }
        429 => return Err(AppError::Validation("查询过于频繁，请稍后再试。".into())),
        code => {
            return Err(AppError::Validation(format!(
                "查询失败（HTTP {code}），请稍后重试。"
            )))
        }
    }
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await? {
        if bytes.len() + chunk.len() > 2 * 1024 * 1024 {
            return Err(AppError::Validation("接口返回的数据过大。".into()));
        }
        bytes.extend_from_slice(&chunk);
    }
    serde_json::from_slice(&bytes)
        .map_err(|_| AppError::Validation("接口返回格式不兼容，请检查 API 地址。".into()))
}

/// 兼容 OpenAI 的模型列表，只提取可保存的模型标识。
#[derive(Deserialize)]
struct Models {
    data: Vec<Model>,
}

#[derive(Deserialize)]
struct Model {
    id: String,
}

/// 自定义服务保留路径前缀，按服务端顺序去重。不自动改变用户选择的模型。
async fn models(client: &Client, mut url: Url, key: &str) -> Result<Vec<String>> {
    let base = url.path().trim_end_matches("/chat/completions");
    url.set_path(&format!("{base}/models"));
    let list: Models = get(client, url, key).await?;
    let mut seen = HashSet::new();
    let ids: Vec<_> = list
        .data
        .into_iter()
        .map(|m| m.id.trim().to_owned())
        .filter(|id| {
            !id.is_empty()
                && id.len() <= 128
                && !id.chars().any(char::is_control)
                && !id.contains(key.trim())
                && seen.insert(id.clone())
        })
        .collect();
    if ids.is_empty() {
        return Err(AppError::Validation(
            "未获取到可用模型，可手动填写模型名称。".into(),
        ));
    }
    Ok(ids)
}

/// 只读取有效配置的快照，不持有会话锁等待外部服务。
#[tauri::command]
pub async fn list_models(
    base_url: String,
    api_key: String,
    state: tauri::State<'_, AppState>,
) -> Result<Vec<String>> {
    let (url, key) = connection(&base_url, api_key, state.config()?)?;
    models(&state.client, url, &key).await
}

/// 账户是否可用由服务端给出，金额保持原始十进制字符串，按币种分别展示。
#[derive(Deserialize, Serialize)]
pub struct Balance {
    is_available: bool,
    balance_infos: Vec<BalanceInfo>,
}

/// 总余额包括赠金及充值余额，跨币种不进行汇率换算。
#[derive(Deserialize, Serialize)]
struct BalanceInfo {
    currency: String,
    total_balance: String,
    granted_balance: String,
    topped_up_balance: String,
}

/// 仅在用户点击时请求官方余额，结果不写入磁盘。
#[tauri::command]
pub async fn query_balance(
    base_url: String,
    api_key: String,
    state: tauri::State<'_, AppState>,
) -> Result<Balance> {
    let (url, key) = connection(&base_url, api_key, state.config()?)?;
    get(&state.client, balance_url(url)?, &key).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_key_stays_on_its_original_connection() {
        let config = Config {
            api_key: "fixture".into(),
            ..Config::default()
        };
        assert!(connection(
            "https://api.deepseek.com/chat/completions",
            String::new(),
            config.clone()
        )
        .is_ok());
        assert!(connection("https://example.org/v1", String::new(), config.clone()).is_err());
        assert!(connection("https://example.org/v1", "new".into(), config).is_ok());
        assert!(connection("https://api.deepseek.com", String::new(), Config::default()).is_err());
    }

    #[test]
    fn balance_requires_official_origin_and_preserves_amounts() {
        let url = balance_url(endpoint("https://api.deepseek.com/v1").unwrap()).unwrap();
        assert_eq!(url.as_str(), "https://api.deepseek.com/user/balance");
        for base in [
            "https://api.deepseek.com.evil.test",
            "https://api.deepseek.com:8443",
            "http://localhost",
        ] {
            assert!(balance_url(endpoint(base).unwrap()).is_err());
        }
        let info = |currency| serde_json::json!({"currency":currency,"total_balance":"0.0100","granted_balance":"0.0001","topped_up_balance":"0.0099"});
        let data: Balance = serde_json::from_value(
            serde_json::json!({"is_available":false,"balance_infos":[info("CNY"),info("USD")]}),
        )
        .unwrap();
        assert!(!data.is_available);
        assert_eq!(data.balance_infos.len(), 2);
        assert_eq!(data.balance_infos[1].total_balance, "0.0100");
    }

    #[tokio::test]
    async fn models_use_provider_prefix_and_hide_error_body() {
        let server = httpmock::MockServer::start_async().await;
        let mock = server.mock_async(|when, then| {
            when.method("GET").path("/v1/models").header("authorization", "Bearer fixture");
            then.status(200).body(r#"{"data":[{"id":"beta"},{"id":" "},{"id":"alpha"},{"id":"beta"},{"id":"fixture"}]}"#);
        }).await;
        let client = Client::builder().no_proxy().build().unwrap();
        let url = endpoint(&server.url("/v1/chat/completions")).unwrap();
        assert_eq!(
            models(&client, url, "fixture").await.unwrap(),
            ["beta", "alpha"]
        );
        mock.assert_async().await;
        server
            .mock_async(|when, then| {
                when.path("/models");
                then.status(401).body("sensitive response");
            })
            .await;
        let err = models(&client, endpoint(&server.base_url()).unwrap(), "fixture")
            .await
            .unwrap_err();
        assert!(err.to_string().contains("认证失败"));
        assert!(!err.to_string().contains("sensitive"));
    }
}
