//! DeepL 官方 API。

use serde_json::Value;
use xindex_plugin_protocol::{PluginError, TranslateContext};

use crate::{errors, http, lang};

/// 官方接口地址（`endpoint` 留空时使用；也是签名里的默认值）。
const DEFAULT_ENDPOINT: &str = "https://api-free.deepl.com";

pub async fn translate(ctx: &TranslateContext) -> Result<String, PluginError> {
    let endpoint = resolve_endpoint(ctx);
    let key = resolve_key(ctx)?;
    let target = lang::deepl_target(&ctx.target);
    let client = http::client()?;
    let response = client
        .post(format!("{}/v2/translate", endpoint.trim_end_matches('/')))
        .form(&[("auth_key", key), ("text", ctx.text.trim()), ("target_lang", &target)])
        .send()
        .await
        .map_err(|error| errors::request("deepl", "DeepL 翻译", error))?;
    let body = http::read_body(response, "deepl", "DeepL 翻译").await?;
    let payload: Value =
        serde_json::from_str(&body).map_err(|error| errors::parse("deepl", "DeepL 翻译", error, &body))?;
    extract_translation(&payload).ok_or_else(|| errors::scoped("deepl", "empty", "DeepL 翻译返回为空"))
}

/// 接口地址：留空即官方地址。
fn resolve_endpoint(ctx: &TranslateContext) -> &str {
    ctx.endpoint
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(DEFAULT_ENDPOINT)
}

/// API Key 必填。
fn resolve_key(ctx: &TranslateContext) -> Result<&str, PluginError> {
    ctx.key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| errors::scoped("deepl", "auth", "DeepL 需要 API Key"))
}

/// 从响应里取出非空译文。
fn extract_translation(payload: &Value) -> Option<String> {
    payload["translations"][0]["text"]
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(String::from)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn context(endpoint: Option<&str>, key: Option<&str>) -> TranslateContext {
        TranslateContext {
            provider: "deepl".to_owned(),
            text:     "hello".to_owned(),
            target:   "zh-Hans".to_owned(),
            source:   None,
            endpoint: endpoint.map(str::to_owned),
            key:      key.map(str::to_owned),
            model:    None,
        }
    }

    #[test]
    fn endpoint_defaults_to_free_tier_and_honours_override() {
        assert_eq!(resolve_endpoint(&context(None, Some("k"))), DEFAULT_ENDPOINT);
        assert_eq!(
            resolve_endpoint(&context(Some("https://api.deepl.com"), Some("k"))),
            "https://api.deepl.com"
        );
    }

    #[test]
    fn extract_translation_reads_first_entry() {
        let payload = json!({ "translations": [{ "detected_source_language": "EN", "text": " 你好 " }] });
        assert_eq!(extract_translation(&payload).as_deref(), Some("你好"));
    }

    #[test]
    fn extract_translation_rejects_blank_or_missing() {
        assert_eq!(extract_translation(&json!({ "translations": [{ "text": " " }] })), None);
        assert_eq!(extract_translation(&json!({ "translations": [] })), None);
        assert_eq!(extract_translation(&json!({})), None);
    }

    #[tokio::test]
    async fn missing_key_reports_deepl_auth_error() {
        let error = translate(&context(None, None)).await.unwrap_err();
        assert_eq!(error.code, "deepl::auth");
        assert_eq!(error.message, "DeepL 需要 API Key");

        let error = translate(&context(None, Some("   "))).await.unwrap_err();
        assert_eq!(error.code, "deepl::auth");
    }
}
