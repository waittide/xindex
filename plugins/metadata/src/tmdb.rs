//! TMDB 元数据：`search/multi` 搜索与按 ID 取详情（先试 movie，404 再试 tv）。

use serde_json::Value;
use xindex_plugin_protocol::{Candidate, PluginError, SearchContext};

use crate::{errors, http};

/// 官方接口地址（`endpoint` 留空时使用）。
const DEFAULT_ENDPOINT: &str = "https://api.themoviedb.org/3";

pub async fn search(ctx: &SearchContext) -> Result<Vec<Candidate>, PluginError> {
    let endpoint = resolve_endpoint(ctx);
    let key = resolve_key(ctx)?;
    let client = http::client()?;
    if let Some(id) = resolve_id(ctx) {
        // 按 ID 拉取详情：先试 movie，404 再试 tv
        let base = endpoint.trim_end_matches('/');
        let movie = client
            .get(format!("{base}/movie/{id}"))
            .bearer_auth(key)
            .query(&[("language", "zh-CN")])
            .send()
            .await
            .map_err(|error| errors::request("tmdb", "TMDB 元数据", error))?;
        let (body, media) = if movie.status().as_u16() == 404 {
            let tv = client
                .get(format!("{base}/tv/{id}"))
                .bearer_auth(key)
                .query(&[("language", "zh-CN")])
                .send()
                .await
                .map_err(|error| errors::request("tmdb", "TMDB 元数据", error))?;
            (http::read_body(tv, "tmdb", "TMDB 元数据").await?, "tv")
        } else {
            (http::read_body(movie, "tmdb", "TMDB 元数据").await?, "movie")
        };
        let payload: Value =
            serde_json::from_str(&body).map_err(|error| errors::parse("tmdb", "TMDB 元数据", error, &body))?;
        return Ok(vec![candidate(&payload, Some(media))]);
    }
    let response = client
        .get(format!("{}/search/multi", endpoint.trim_end_matches('/')))
        .bearer_auth(key)
        .query(&[
            ("query", ctx.keyword.trim()),
            ("language", "zh-CN"),
            ("include_adult", "true"),
        ])
        .send()
        .await
        .map_err(|error| errors::request("tmdb", "TMDB 元数据", error))?;
    let body = http::read_body(response, "tmdb", "TMDB 元数据").await?;
    let payload: Value =
        serde_json::from_str(&body).map_err(|error| errors::parse("tmdb", "TMDB 元数据", error, &body))?;
    let mut items = Vec::new();
    if let Some(results) = payload["results"].as_array() {
        for result in results {
            items.push(candidate(result, None));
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

/// API Key 必填（TMDB 走 Bearer 鉴权）。
fn resolve_key(ctx: &SearchContext) -> Result<&str, PluginError> {
    ctx.key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| errors::scoped("tmdb", "auth", "TMDB 需要 API Key"))
}

/// 非空条目 ID（优先按 ID 取详情）。
fn resolve_id(ctx: &SearchContext) -> Option<&str> {
    ctx.id
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
}

/// TMDB 结果 → 候选条目（字段与前端既有契约一致）。
fn candidate(result: &Value, fallback_media: Option<&str>) -> Candidate {
    let title = result["title"]
        .as_str()
        .or_else(|| result["name"].as_str())
        .unwrap_or_default()
        .to_owned();
    Candidate {
        source_id: result["id"]
            .as_u64()
            .map(|value| value.to_string())
            .unwrap_or_default(),
        title,
        title_cn: result["original_title"]
            .as_str()
            .or_else(|| result["original_name"].as_str())
            .map(String::from),
        date: result["release_date"]
            .as_str()
            .or_else(|| result["first_air_date"].as_str())
            .map(String::from),
        summary: result["overview"].as_str().map(String::from),
        image: result["poster_path"]
            .as_str()
            .map(|path| format!("https://image.tmdb.org/t/p/w185{path}")),
        url: match (result["media_type"].as_str().or(fallback_media), result["id"].as_u64()) {
            (Some("movie"), Some(id)) => Some(format!("https://www.themoviedb.org/movie/{id}")),
            (Some("tv"), Some(id)) => Some(format!("https://www.themoviedb.org/tv/{id}")),
            _ => None,
        },
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    fn context(endpoint: Option<&str>, key: Option<&str>) -> SearchContext {
        SearchContext {
            source:   "tmdb".to_owned(),
            keyword:  "dune".to_owned(),
            id:       None,
            endpoint: endpoint.map(str::to_owned),
            key:      key.map(str::to_owned),
        }
    }

    #[test]
    fn endpoint_defaults_to_official_and_honours_override() {
        assert_eq!(resolve_endpoint(&context(None, Some("k"))), DEFAULT_ENDPOINT);
        assert_eq!(
            resolve_endpoint(&context(Some("https://api.themoviedb.org/3/"), Some("k"))),
            "https://api.themoviedb.org/3/"
        );
    }

    #[tokio::test]
    async fn missing_key_reports_tmdb_auth_error() {
        let error = search(&context(None, None)).await.unwrap_err();
        assert_eq!(error.code, "tmdb::auth");
        assert_eq!(error.message, "TMDB 需要 API Key");

        let error = search(&context(None, Some("   "))).await.unwrap_err();
        assert_eq!(error.code, "tmdb::auth");
    }

    #[test]
    fn candidate_maps_movie_result() {
        let result = json!({
            "id": 693134,
            "media_type": "movie",
            "title": "沙丘2",
            "original_title": "Dune: Part Two",
            "release_date": "2024-02-27",
            "overview": "简介",
            "poster_path": "/abc.jpg"
        });
        let item = candidate(&result, None);
        assert_eq!(item.source_id, "693134");
        assert_eq!(item.title, "沙丘2");
        assert_eq!(item.title_cn.as_deref(), Some("Dune: Part Two"));
        assert_eq!(item.date.as_deref(), Some("2024-02-27"));
        assert_eq!(item.summary.as_deref(), Some("简介"));
        assert_eq!(item.image.as_deref(), Some("https://image.tmdb.org/t/p/w185/abc.jpg"));
        assert_eq!(item.url.as_deref(), Some("https://www.themoviedb.org/movie/693134"));
    }

    #[test]
    fn candidate_maps_tv_result_via_fallback_media() {
        let result = json!({
            "id": 1399,
            "name": "权力的游戏",
            "original_name": "Game of Thrones",
            "first_air_date": "2011-04-17"
        });
        let item = candidate(&result, Some("tv"));
        assert_eq!(item.title, "权力的游戏");
        assert_eq!(item.title_cn.as_deref(), Some("Game of Thrones"));
        assert_eq!(item.date.as_deref(), Some("2011-04-17"));
        assert_eq!(item.url.as_deref(), Some("https://www.themoviedb.org/tv/1399"));
    }

    #[test]
    fn candidate_ignores_unknown_media_type() {
        let result = json!({ "id": 1, "media_type": "person", "name": "某人" });
        let item = candidate(&result, Some("movie"));
        // media_type 非 movie/tv 时按现状不回退，url 为空
        assert_eq!(item.url, None);
        assert_eq!(item.title, "某人");
    }

    #[test]
    fn candidate_tolerates_missing_fields() {
        let item = candidate(&json!({}), None);
        assert_eq!(item.source_id, "");
        assert_eq!(item.title, "");
        assert_eq!(item.title_cn, None);
        assert_eq!(item.date, None);
        assert_eq!(item.summary, None);
        assert_eq!(item.image, None);
        assert_eq!(item.url, None);
    }
}
