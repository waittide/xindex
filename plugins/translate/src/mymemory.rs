//! MyMemory：免费无密钥的机器翻译接口（api.mymemory.translated.net）。
//! 需要显式源语言（不支持 auto）。

use serde_json::Value;
use xindex_plugin_protocol::{PluginError, TranslateContext};

use crate::{errors, http, lang};

/// 官方接口地址（`endpoint` 留空时使用）。
const DEFAULT_ENDPOINT: &str = "https://api.mymemory.translated.net";

pub async fn translate(ctx: &TranslateContext) -> Result<String, PluginError> {
    let source = resolve_source(ctx)?;
    let endpoint = resolve_endpoint(ctx);
    let langpair = langpair(source, &ctx.target);
    let client = http::client()?;
    let response = client
        .get(format!("{}/get", endpoint.trim_end_matches('/')))
        .query(&[("q", ctx.text.trim()), ("langpair", &langpair)])
        .send()
        .await
        .map_err(|error| errors::request("mymemory", "MyMemory 翻译", error))?;
    let body = http::read_body(response, "mymemory", "MyMemory 翻译").await?;
    let payload: Value =
        serde_json::from_str(&body).map_err(|error| errors::parse("mymemory", "MyMemory 翻译", error, &body))?;
    if payload["responseStatus"].as_i64() != Some(200) {
        let detail = payload["responseDetails"].as_str().unwrap_or("未知错误");
        return Err(errors::scoped(
            "mymemory",
            "failed",
            format!("MyMemory 翻译失败：{detail}"),
        ));
    }
    extract_translation(&payload).ok_or_else(|| errors::scoped("mymemory", "empty", "MyMemory 翻译返回为空"))
}

/// 源语言必填（MyMemory 不支持 auto）。
fn resolve_source(ctx: &TranslateContext) -> Result<&str, PluginError> {
    ctx.source
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| errors::scoped("mymemory", "source", "MyMemory 需要源语言"))
}

/// 接口地址：留空即官方地址（与宿主其它 provider 一样只按 trim 判空）。
fn resolve_endpoint(ctx: &TranslateContext) -> &str {
    ctx.endpoint
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(DEFAULT_ENDPOINT)
}

/// `langpair` 参数：`源|目标`，两者都经 [`lang::map_lang`] 归一。
fn langpair(source: &str, target: &str) -> String {
    format!("{}|{}", lang::map_lang(source), lang::map_lang(target))
}

/// 从响应里取出非空译文。
fn extract_translation(payload: &Value) -> Option<String> {
    payload["responseData"]["translatedText"]
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(String::from)
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn context(source: Option<&str>, endpoint: Option<&str>) -> TranslateContext {
        TranslateContext {
            provider: "mymemory".to_owned(),
            text:     "hello".to_owned(),
            target:   "zh-Hans".to_owned(),
            source:   source.map(str::to_owned),
            endpoint: endpoint.map(str::to_owned),
            key:      None,
            model:    None,
        }
    }

    #[test]
    fn endpoint_defaults_to_official_and_honours_override() {
        assert_eq!(resolve_endpoint(&context(Some("en"), None)), DEFAULT_ENDPOINT);
        assert_eq!(resolve_endpoint(&context(Some("en"), Some("   "))), DEFAULT_ENDPOINT);
        assert_eq!(
            resolve_endpoint(&context(Some("en"), Some("https://mirror.example/api/"))),
            "https://mirror.example/api/"
        );
    }

    #[test]
    fn langpair_uses_mapped_languages() {
        assert_eq!(langpair(" en ", "zh-Hans"), "en|zh-CN");
        assert_eq!(langpair("zh-Hant", "zh"), "zh-TW|zh-CN");
    }

    #[test]
    fn extract_translation_trims_and_rejects_blank() {
        let payload = json!({ "responseData": { "translatedText": " 你好 " } });
        assert_eq!(extract_translation(&payload).as_deref(), Some("你好"));
        let blank = json!({ "responseData": { "translatedText": "   " } });
        assert_eq!(extract_translation(&blank), None);
        assert_eq!(extract_translation(&json!({})), None);
    }

    #[tokio::test]
    async fn missing_source_reports_mymemory_source_error() {
        let error = translate(&context(None, None)).await.unwrap_err();
        assert_eq!(error.code, "mymemory::source");
        assert_eq!(error.message, "MyMemory 需要源语言");

        let error = translate(&context(Some("   "), None)).await.unwrap_err();
        assert_eq!(error.code, "mymemory::source");
    }
}
