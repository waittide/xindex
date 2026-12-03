//! Bangumi 元数据：官方 `api.bgm.tv` 的 v0 接口（搜索 / 按 ID 取详情）。

use serde_json::{Value, json};
use xindex_plugin_protocol::{Candidate, PluginError, SearchContext};

use crate::{errors, http};

/// 官方接口地址（`endpoint` 留空时使用）：部分网络环境无法直连 api.bangumi.tv，故用备用域名。
const DEFAULT_ENDPOINT: &str = "https://api.bgm.tv";

pub async fn search(ctx: &SearchContext) -> Result<Vec<Candidate>, PluginError> {
    let endpoint = resolve_endpoint(ctx);
    let client = http::client()?;
    if let Some(id) = resolve_id(ctx) {
        // 按条目 ID 直接拉取详情
        let response = client
            .get(format!("{}/v0/subjects/{id}", endpoint.trim_end_matches('/')))
            .send()
            .await
            .map_err(|error| errors::request("bangumi", "Bangumi 元数据", error))?;
        let body = http::read_body(response, "bangumi", "Bangumi 元数据").await?;
        let subject: Value =
            serde_json::from_str(&body).map_err(|error| errors::parse("bangumi", "Bangumi 元数据", error, &body))?;
        return Ok(vec![candidate(&subject)]);
    }
    let mut request = client
        .post(format!("{}/v0/search/subjects", endpoint.trim_end_matches('/')))
        .json(&json!({ "keyword": ctx.keyword.trim(), "limit": 8 }));
    if let Some(key) = resolve_key(ctx) {
        request = request.bearer_auth(key);
    }
    let response = request
        .send()
        .await
        .map_err(|error| errors::request("bangumi", "Bangumi 元数据", error))?;
    let body = http::read_body(response, "bangumi", "Bangumi 元数据").await?;
    let payload: Value =
        serde_json::from_str(&body).map_err(|error| errors::parse("bangumi", "Bangumi 元数据", error, &body))?;
    let mut items = Vec::new();
    if let Some(subjects) = payload["data"].as_array() {
        for subject in subjects {
            items.push(candidate(subject));
        }
    }
    Ok(items)
}

/// 接口地址：留空即官方地址。
fn resolve_endpoint(ctx: &SearchContext) -> &str {
    ctx.endpoint
        .as_deref()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or(DEFAULT_ENDPOINT)
}

/// 非空条目 ID（优先按 ID 取详情）。
fn resolve_id(ctx: &SearchContext) -> Option<&str> {
    ctx.id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

/// 可选 API Key：Bangumi 搜索接口支持带 token 提高配额。
fn resolve_key(ctx: &SearchContext) -> Option<&str> {
    ctx.key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

/// Bangumi subject → 候选条目（字段与前端既有契约一致）。
fn candidate(subject: &Value) -> Candidate {
    Candidate {
        source_id: subject["id"]
            .as_u64()
            .map(|value| value.to_string())
            .unwrap_or_default(),
        title:     subject["name"].as_str().unwrap_or_default().to_owned(),
        title_cn:  subject["name_cn"]
            .as_str()
            .filter(|text| !text.is_empty())
            .map(String::from),
        date:      subject["date"].as_str().map(String::from),
        summary:   subject["summary"].as_str().map(String::from),
        image:     subject["images"]["common"].as_str().map(String::from),
        url:       subject["id"]
            .as_u64()
            .map(|id| format!("https://bgm.tv/subject/{id}")),
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn context(id: Option<&str>, keyword: &str, endpoint: Option<&str>, key: Option<&str>) -> SearchContext {
        SearchContext {
            source:   "bangumi".to_owned(),
            keyword:  keyword.to_owned(),
            id:       id.map(str::to_owned),
            endpoint: endpoint.map(str::to_owned),
            key:      key.map(str::to_owned),
        }
    }

    #[test]
    fn endpoint_defaults_to_official_and_honours_override() {
        assert_eq!(resolve_endpoint(&context(None, "x", None, None)), DEFAULT_ENDPOINT);
        assert_eq!(
            resolve_endpoint(&context(None, "x", Some("https://bgm.example/"), None)),
            "https://bgm.example/"
        );
    }

    #[test]
    fn optional_fields_are_trimmed_and_blank_rejected() {
        assert_eq!(resolve_id(&context(None, "x", None, None)), None);
        assert_eq!(resolve_id(&context(Some("  12 "), "x", None, None)), Some("12"));
        assert_eq!(resolve_id(&context(Some("   "), "x", None, None)), None);
        assert_eq!(resolve_key(&context(None, "x", None, Some(" tok "))), Some("tok"));
        assert_eq!(resolve_key(&context(None, "x", None, Some(" "))), None);
    }

    #[test]
    fn candidate_maps_full_subject() {
        let subject = json!({
            "id": 12,
            "name": "君の名は。",
            "name_cn": "你的名字。",
            "date": "2016-08-26",
            "summary": "简介",
            "images": { "common": "https://lain.bgm.tv/pic/cover/c/1/2/12.jpg" }
        });
        let item = candidate(&subject);
        assert_eq!(item.source_id, "12");
        assert_eq!(item.title, "君の名は。");
        assert_eq!(item.title_cn.as_deref(), Some("你的名字。"));
        assert_eq!(item.date.as_deref(), Some("2016-08-26"));
        assert_eq!(item.summary.as_deref(), Some("简介"));
        assert_eq!(
            item.image.as_deref(),
            Some("https://lain.bgm.tv/pic/cover/c/1/2/12.jpg")
        );
        assert_eq!(item.url.as_deref(), Some("https://bgm.tv/subject/12"));
    }

    #[test]
    fn candidate_tolerates_missing_fields() {
        let item = candidate(&json!({ "id": 7, "name": "x", "name_cn": "" }));
        assert_eq!(item.source_id, "7");
        assert_eq!(item.title, "x");
        assert_eq!(item.title_cn, None);
        assert_eq!(item.date, None);
        assert_eq!(item.summary, None);
        assert_eq!(item.image, None);
        assert_eq!(item.url.as_deref(), Some("https://bgm.tv/subject/7"));

        let empty = candidate(&json!({}));
        assert_eq!(empty.source_id, "");
        assert_eq!(empty.title, "");
        assert_eq!(empty.url, None);
    }
}
