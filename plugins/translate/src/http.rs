//! HTTP 工具：与宿主 `src/proxy.rs` 的策略保持一致
//! （浏览器 UA、`http1_only`、10s 连接超时、25s 总超时）。

use std::time::Duration;

use xindex_plugin_protocol::PluginError;

use crate::errors;

/// 带浏览器 User-Agent 的 HTTP 客户端：部分外部服务（如谷歌翻译）对非浏览器 UA 限流。
pub fn client() -> Result<reqwest::Client, PluginError> {
    reqwest::Client::builder()
        .user_agent(
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36",
        )
        .http1_only()
        .connect_timeout(Duration::from_secs(10))
        .timeout(Duration::from_secs(25))
        .build()
        .map_err(|error| errors::scoped("http", "client", format!("HTTP 客户端请求失败：{error}")))
}

/// 读取响应体；非 2xx 时返回带状态码与响应摘要的错误，便于定位外部服务问题。
pub async fn read_body(response: reqwest::Response, provider: &str, context: &str) -> Result<String, PluginError> {
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        let snippet = body.trim().chars().take(120).collect::<String>();
        return Err(errors::scoped(
            provider,
            "status",
            format!("{context}请求失败（{status}）：{snippet}"),
        ));
    }
    response
        .text()
        .await
        .map_err(|cause| errors::request(provider, context, format!("响应读取失败：{cause}")))
}
