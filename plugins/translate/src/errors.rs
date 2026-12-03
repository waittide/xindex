//! 插件错误构造：code 采用 `<provider>::<场景>`（如 `deepl::auth`），message 直接给用户看。

use std::fmt::Display;

use xindex_plugin_protocol::PluginError;

/// 构造 `<provider>::<scenario>` 错误。
pub fn scoped(provider: &str, scenario: &str, message: impl Into<String>) -> PluginError {
    PluginError::new(format!("{provider}::{scenario}"), message)
}

/// 外部服务请求失败（网络/传输层）：`{context}请求失败：{error}`。
pub fn request(provider: &str, context: &str, error: impl Display) -> PluginError {
    scoped(provider, "request", format!("{context}请求失败：{error}"))
}

/// 外部服务响应解析失败：`{context}响应解析失败：{error}（响应内容：{snippet}）`。
pub fn parse(provider: &str, context: &str, error: impl Display, body: &str) -> PluginError {
    scoped(
        provider,
        "parse",
        format!("{context}响应解析失败：{error}（响应内容：{}）", snippet(body)),
    )
}

/// 取响应前 120 字作为错误摘要。
pub fn snippet(body: &str) -> String {
    body.chars().take(120).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scoped_uses_provider_and_scenario_as_code() {
        let error = scoped("deepl", "auth", "DeepL 需要 API Key");
        assert_eq!(error.code, "deepl::auth");
        assert_eq!(error.message, "DeepL 需要 API Key");
    }

    #[test]
    fn request_wraps_transport_error_in_existing_wording() {
        let error = request("mymemory", "MyMemory 翻译", "connection reset");
        assert_eq!(error.code, "mymemory::request");
        assert_eq!(error.message, "MyMemory 翻译请求失败：connection reset");
    }

    #[test]
    fn parse_includes_truncated_response_body() {
        let body = "x".repeat(200);
        let error = parse("bangumi", "Bangumi 元数据", "expected value", &body);
        assert_eq!(error.code, "bangumi::parse");
        assert_eq!(
            error.message,
            format!(
                "Bangumi 元数据响应解析失败：expected value（响应内容：{}）",
                "x".repeat(120)
            )
        );
    }

    #[test]
    fn snippet_counts_chars_not_bytes() {
        assert_eq!(snippet("中文摘要"), "中文摘要");
        assert_eq!(snippet(&"中".repeat(121)).chars().count(), 120);
    }
}
