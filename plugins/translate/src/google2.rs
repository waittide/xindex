//! Google2：无密钥的谷歌翻译非官方接口。
//! 使用 POST 表单（GET 形式易被风控返回 HTML 错误页）。

use serde_json::Value;
use xindex_plugin_protocol::{PluginError, TranslateContext};

use crate::{errors, http, lang};

/// 官方接口地址（`endpoint` 留空时使用）。
const DEFAULT_ENDPOINT: &str = "https://translate.googleapis.com";

pub async fn translate(ctx: &TranslateContext) -> Result<String, PluginError> {
    let endpoint = resolve_endpoint(ctx);
    let target = lang::google_target(&ctx.target);
    let client = http::client()?;
    let response = client
        .post(format!("{}/translate_a/single", endpoint.trim_end_matches('/')))
        .form(&[
            ("client", "gtx"),
            ("sl", "auto"),
            ("tl", target),
            ("dt", "t"),
            ("q", ctx.text.trim()),
        ])
        .send()
        .await
        .map_err(|error| errors::request("google2", "Google2 翻译", error))?;
    let body = http::read_body(response, "google2", "Google2 翻译").await?;
    let payload: Value =
        serde_json::from_str(&body).map_err(|error| errors::parse("google2", "Google2 翻译", error, &body))?;
    let out = extract_translation(&payload);
    if out.trim().is_empty() {
        return Err(errors::scoped("google2", "empty", "Google2 翻译返回为空"));
    }
    Ok(out.trim().to_owned())
}

/// 接口地址：留空即官方地址。
fn resolve_endpoint(ctx: &TranslateContext) -> &str {
    ctx.endpoint
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(DEFAULT_ENDPOINT)
}

/// 拼接谷歌返回的分段译文（`[[["译文","原文",...],...],...]`）。
fn extract_translation(payload: &Value) -> String {
    let mut out = String::new();
    if let Some(segments) = payload
        .as_array()
        .and_then(|array| array.first())
        .and_then(|first| first.as_array())
    {
        for segment in segments {
            if let Some(text) = segment
                .as_array()
                .and_then(|item| item.first())
                .and_then(|piece| piece.as_str())
            {
                out.push_str(text);
            }
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn context(endpoint: Option<&str>) -> TranslateContext {
        TranslateContext {
            provider: "google2".to_owned(),
            text:     "hello".to_owned(),
            target:   "zh-Hans".to_owned(),
            source:   None,
            endpoint: endpoint.map(str::to_owned),
            key:      None,
            model:    None,
        }
    }

    #[test]
    fn endpoint_defaults_to_official_and_honours_override() {
        assert_eq!(resolve_endpoint(&context(None)), DEFAULT_ENDPOINT);
        assert_eq!(resolve_endpoint(&context(Some(" "))), DEFAULT_ENDPOINT);
        assert_eq!(
            resolve_endpoint(&context(Some("https://g.example"))),
            "https://g.example"
        );
    }

    #[test]
    fn extract_translation_joins_segments() {
        let payload = json!([
            [["你好", "hello", null, null], ["世界", "world", null, null]],
            null,
            "en"
        ]);
        assert_eq!(extract_translation(&payload), "你好世界");
    }

    #[test]
    fn extract_translation_skips_non_string_segments() {
        let payload = json!([[["译文"], [null], [42]]]);
        assert_eq!(extract_translation(&payload), "译文");
    }

    #[test]
    fn extract_translation_is_empty_for_unexpected_shapes() {
        assert_eq!(extract_translation(&json!([])), "");
        assert_eq!(extract_translation(&json!({"error": "x"})), "");
        assert_eq!(extract_translation(&json!(null)), "");
    }

    #[test]
    fn empty_translation_reports_google2_empty_error() {
        assert!(extract_translation(&json!([[["   "]]])).trim().is_empty());
        let error = errors::scoped("google2", "empty", "Google2 翻译返回为空");
        assert_eq!(error.code, "google2::empty");
        assert_eq!(error.message, "Google2 翻译返回为空");
    }
}
