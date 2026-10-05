//! 外部服务代理：翻译接口（google2 / openai / deepl）与元数据获取（bangumi / tmdb）。
//! 前端只传配置（endpoint / key），实际请求由后端发起，避免浏览器 CORS 限制。

use axum::{Json, extract::Query, http::StatusCode};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

use crate::api::ApiError;

#[derive(Debug, Deserialize)]
pub struct TranslateRequest {
    pub provider: String,
    pub text: String,
    pub target: String,
    #[serde(default)]
    pub source: Option<String>,
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub model: Option<String>,
}

#[derive(Serialize)]
pub struct TranslateResponse {
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct MetadataSearchQuery {
    pub source: String,
    #[serde(default)]
    pub keyword: String,
    #[serde(default)]
    pub id: Option<String>,
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub key: Option<String>,
}

#[derive(Serialize)]
pub struct MetadataCandidate {
    pub source_id: String,
    pub title: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub title_cn: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub date: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub summary: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub image: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
}

#[derive(Serialize)]
pub struct MetadataSearchResponse {
    pub items: Vec<MetadataCandidate>,
}

fn gateway_error(context: &str, error: impl std::fmt::Display) -> ApiError {
    ApiError::new(
        StatusCode::BAD_GATEWAY,
        format!("{context}请求失败：{error}"),
    )
}

/// 带浏览器 User-Agent 的 HTTP 客户端：部分外部服务（如谷歌翻译）对非浏览器 UA 限流。
fn http_client() -> Result<reqwest::Client, ApiError> {
    reqwest::Client::builder()
        .user_agent(
            "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/126.0.0.0 Safari/537.36",
        )
        .http1_only()
        .connect_timeout(std::time::Duration::from_secs(10))
        .timeout(std::time::Duration::from_secs(25))
        .build()
        .map_err(|error| gateway_error("HTTP 客户端", error))
}
/// 读取响应体；非 2xx 时返回带状态码与响应摘要的错误，便于定位外部服务问题。
async fn read_body(response: reqwest::Response, context: &str) -> Result<String, ApiError> {
    let status = response.status();
    if !status.is_success() {
        let body = response.text().await.unwrap_or_default();
        let snippet = body.trim().chars().take(120).collect::<String>();
        return Err(ApiError::new(
            StatusCode::BAD_GATEWAY,
            format!("{context}请求失败（{status}）：{snippet}"),
        ));
    }
    response
        .text()
        .await
        .map_err(|error| gateway_error(context, format!("响应读取失败：{error}")))
}

/// POST /api/translate —— 按 provider 调用对应翻译服务，返回译文。
pub async fn translate(Json(req): Json<TranslateRequest>) -> Result<Json<TranslateResponse>, ApiError> {
    if req.text.trim().is_empty() {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "翻译文本不能为空"));
    }
    if req.target.trim().is_empty() {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "目标语言不能为空"));
    }
    let text = match req.provider.as_str() {
        "google2" => translate_google2(&req).await?,
        "mymemory" => translate_mymemory(&req).await?,
        "openai" => translate_openai(&req).await?,
        "deepl" => translate_deepl(&req).await?,
        other => {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                format!("不支持的翻译接口：{other}"),
            ))
        }
    };
    Ok(Json(TranslateResponse { text }))
}
/// MyMemory：免费无密钥的机器翻译接口（api.mymemory.translated.net）。
/// 需要显式源语言（不支持 auto）。
async fn translate_mymemory(req: &TranslateRequest) -> Result<String, ApiError> {
    let source = req
        .source
        .as_deref()
        .map(|value| value.trim())
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, "MyMemory 需要源语言"))?;
    let langpair = format!("{}|{}", map_lang(source), map_lang(&req.target));
    let client = http_client()?;
    let response = client
        .get("https://api.mymemory.translated.net/get")
        .query(&[("q", req.text.trim()), ("langpair", &langpair)])
        .send()
        .await
        .map_err(|error| gateway_error("MyMemory 翻译", error))?;
    let body = read_body(response, "MyMemory 翻译").await?;
    let payload: Value = serde_json::from_str(&body).map_err(|error| {
        ApiError::new(
            StatusCode::BAD_GATEWAY,
            format!(
                "MyMemory 翻译响应解析失败：{error}（响应内容：{}）",
                body.chars().take(120).collect::<String>()
            ),
        )
    })?;
    if payload["responseStatus"].as_i64() != Some(200) {
        let detail = payload["responseDetails"].as_str().unwrap_or("未知错误");
        return Err(ApiError::new(
            StatusCode::BAD_GATEWAY,
            format!("MyMemory 翻译失败：{detail}"),
        ));
    }
    payload["responseData"]["translatedText"]
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(String::from)
        .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "MyMemory 翻译返回为空"))
}
/// 语言代码映射到各翻译服务所用格式（zh-Hans → zh-CN 等）。
fn map_lang(code: &str) -> String {
    match code.trim() {
        "zh-Hans" => "zh-CN".to_owned(),
        "zh-Hant" => "zh-TW".to_owned(),
        "zh" => "zh-CN".to_owned(),
        other => other.to_owned(),
    }
}


/// Google2：无密钥的谷歌翻译非官方接口。
/// 使用 POST 表单（GET 形式易被风控返回 HTML 错误页）。
async fn translate_google2(req: &TranslateRequest) -> Result<String, ApiError> {
    let target = match req.target.as_str() {
        "zh-Hans" => "zh-CN",
        "zh-Hant" => "zh-TW",
        other => other,
    };
    let client = http_client()?;
    let response = client
        .post("https://translate.googleapis.com/translate_a/single")
        .form(&[
            ("client", "gtx"),
            ("sl", "auto"),
            ("tl", target),
            ("dt", "t"),
            ("q", req.text.trim()),
        ])
        .send()
        .await
        .map_err(|error| gateway_error("Google2 翻译", error))?;
    let body = read_body(response, "Google2 翻译").await?;
    let payload: Value = serde_json::from_str(&body).map_err(|error| {
        ApiError::new(
            StatusCode::BAD_GATEWAY,
            format!(
                "Google2 翻译响应解析失败：{error}（响应内容：{}）",
                body.chars().take(120).collect::<String>()
            ),
        )
    })?;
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
    if out.trim().is_empty() {
        return Err(ApiError::new(StatusCode::BAD_GATEWAY, "Google2 翻译返回为空"));
    }
    Ok(out.trim().to_owned())
}

/// OpenAI 兼容 chat completions 接口。
async fn translate_openai(req: &TranslateRequest) -> Result<String, ApiError> {
    let endpoint = req
        .endpoint
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "https://api.openai.com/v1".to_owned());
    let key = req
        .key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, "OpenAI 需要 API Key"))?;
    let model = req
        .model
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "gpt-4o-mini".to_owned());
    let client = http_client()?;
    let response = client
        .post(format!("{}/chat/completions", endpoint.trim_end_matches('/')))
        .bearer_auth(key)
        .json(&json!({
            "model": model,
            "temperature": 0.2,
            "messages": [
                {
                    "role": "system",
                    "content": format!(
                        "你是专业翻译。把用户给出的文本翻译成{}。只输出译文本身，不要解释、不要引号、不要任何额外内容；保持原文的换行与格式。",
                        req.target
                    ),
                },
                { "role": "user", "content": req.text.trim() },
            ],
        }))
        .send()
        .await
        .map_err(|error| gateway_error("OpenAI 翻译", error))?;
    let body = read_body(response, "OpenAI 翻译").await?;
    let payload: Value = serde_json::from_str(&body).map_err(|error| {
        ApiError::new(
            StatusCode::BAD_GATEWAY,
            format!(
                "OpenAI 翻译响应解析失败：{error}（响应内容：{}）",
                body.chars().take(120).collect::<String>()
            ),
        )
    })?;
    payload["choices"][0]["message"]["content"]
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(String::from)
        .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "OpenAI 翻译返回为空"))
}

/// DeepL 官方 API。
async fn translate_deepl(req: &TranslateRequest) -> Result<String, ApiError> {
    let endpoint = req
        .endpoint
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "https://api-free.deepl.com".to_owned());
    let key = req
        .key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, "DeepL 需要 API Key"))?;
    let target = match req.target.as_str() {
        "zh-Hans" => "ZH-HANS".to_owned(),
        "zh-Hant" => "ZH-HANT".to_owned(),
        other => other.to_uppercase(),
    };
    let client = http_client()?;
    let response = client
        .post(format!("{}/v2/translate", endpoint.trim_end_matches('/')))
        .form(&[
            ("auth_key", key),
            ("text", req.text.trim()),
            ("target_lang", &target),
        ])
        .send()
        .await
        .map_err(|error| gateway_error("DeepL 翻译", error))?;
    let body = read_body(response, "DeepL 翻译").await?;
    let payload: Value = serde_json::from_str(&body).map_err(|error| {
        ApiError::new(
            StatusCode::BAD_GATEWAY,
            format!(
                "DeepL 翻译响应解析失败：{error}（响应内容：{}）",
                body.chars().take(120).collect::<String>()
            ),
        )
    })?;
    payload["translations"][0]["text"]
        .as_str()
        .map(str::trim)
        .filter(|text| !text.is_empty())
        .map(String::from)
        .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "DeepL 翻译返回为空"))
}

/// GET /api/metadata/search —— 从外部元数据源搜索候选条目。
pub async fn metadata_search(
    Query(query): Query<MetadataSearchQuery>,
) -> Result<Json<MetadataSearchResponse>, ApiError> {
    if query.keyword.trim().is_empty() && query.id.as_deref().map(str::trim).unwrap_or("").is_empty() {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "搜索关键词或 ID 不能为空"));
    }
    let items = match query.source.as_str() {
        "bangumi" => search_bangumi(&query).await?,
        "tmdb" => search_tmdb(&query).await?,
        other => {
            return Err(ApiError::new(
                StatusCode::BAD_REQUEST,
                format!("不支持的元数据源：{other}"),
            ))
        }
    };
    Ok(Json(MetadataSearchResponse { items }))
}

async fn search_bangumi(query: &MetadataSearchQuery) -> Result<Vec<MetadataCandidate>, ApiError> {
    // 默认使用官方备用域名 api.bgm.tv：部分网络环境无法直连 api.bangumi.tv。
    let endpoint = query
        .endpoint
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "https://api.bgm.tv".to_owned());
    let client = http_client()?;
    if let Some(id) = query.id.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        // 按条目 ID 直接拉取详情
        let response = client
            .get(format!("{}/v0/subjects/{id}", endpoint.trim_end_matches('/')))
            .send()
            .await
            .map_err(|error| gateway_error("Bangumi 元数据", error))?;
        let body = read_body(response, "Bangumi 元数据").await?;
        let subject: Value = serde_json::from_str(&body).map_err(|error| {
            ApiError::new(
                StatusCode::BAD_GATEWAY,
                format!(
                    "Bangumi 元数据响应解析失败：{error}（响应内容：{}）",
                    body.chars().take(120).collect::<String>()
                ),
            )
        })?;
        return Ok(vec![bangumi_candidate(&subject)]);
    }
    let mut request = client
        .post(format!("{}/v0/search/subjects", endpoint.trim_end_matches('/')))
        .json(&json!({ "keyword": query.keyword.trim(), "limit": 8 }));
    if let Some(key) = query.key.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        request = request.bearer_auth(key);
    }
    let response = request
        .send()
        .await
        .map_err(|error| gateway_error("Bangumi 元数据", error))?;
    let body = read_body(response, "Bangumi 元数据").await?;
    let payload: Value = serde_json::from_str(&body).map_err(|error| {
        ApiError::new(
            StatusCode::BAD_GATEWAY,
            format!(
                "Bangumi 元数据响应解析失败：{error}（响应内容：{}）",
                body.chars().take(120).collect::<String>()
            ),
        )
    })?;
    let mut items = Vec::new();
    if let Some(subjects) = payload["data"].as_array() {
        for subject in subjects {
            items.push(bangumi_candidate(subject));
        }
    }
    Ok(items)
}

fn bangumi_candidate(subject: &Value) -> MetadataCandidate {
    MetadataCandidate {
        source_id: subject["id"].as_u64().map(|value| value.to_string()).unwrap_or_default(),
        title: subject["name"].as_str().unwrap_or_default().to_owned(),
        title_cn: subject["name_cn"]
            .as_str()
            .filter(|text| !text.is_empty())
            .map(String::from),
        date: subject["date"].as_str().map(String::from),
        summary: subject["summary"].as_str().map(String::from),
        image: subject["images"]["common"].as_str().map(String::from),
        url: subject["id"].as_u64().map(|id| format!("https://bgm.tv/subject/{id}")),
    }
}

async fn search_tmdb(query: &MetadataSearchQuery) -> Result<Vec<MetadataCandidate>, ApiError> {
    let endpoint = query
        .endpoint
        .clone()
        .filter(|value| !value.trim().is_empty())
        .unwrap_or_else(|| "https://api.themoviedb.org/3".to_owned());
    let key = query
        .key
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, "TMDB 需要 API Key"))?;
    let client = http_client()?;
    if let Some(id) = query.id.as_deref().map(str::trim).filter(|value| !value.is_empty()) {
        // 按 ID 拉取详情：先试 movie，404 再试 tv
        let base = endpoint.trim_end_matches('/');
        let movie = client
            .get(format!("{base}/movie/{id}"))
            .bearer_auth(key)
            .query(&[("language", "zh-CN")])
            .send()
            .await
            .map_err(|error| gateway_error("TMDB 元数据", error))?;
        let (body, media) = if movie.status().as_u16() == 404 {
            let tv = client
                .get(format!("{base}/tv/{id}"))
                .bearer_auth(key)
                .query(&[("language", "zh-CN")])
                .send()
                .await
                .map_err(|error| gateway_error("TMDB 元数据", error))?;
            (read_body(tv, "TMDB 元数据").await?, "tv")
        } else {
            (read_body(movie, "TMDB 元数据").await?, "movie")
        };
        let payload: Value = serde_json::from_str(&body).map_err(|error| {
            ApiError::new(
                StatusCode::BAD_GATEWAY,
                format!(
                    "TMDB 元数据响应解析失败：{error}（响应内容：{}）",
                    body.chars().take(120).collect::<String>()
                ),
            )
        })?;
        return Ok(vec![tmdb_candidate(&payload, Some(media))]);
    }
    let response = client
        .get(format!("{}/search/multi", endpoint.trim_end_matches('/')))
        .bearer_auth(key)
        .query(&[
            ("query", query.keyword.trim()),
            ("language", "zh-CN"),
            ("include_adult", "true"),
        ])
        .send()
        .await
        .map_err(|error| gateway_error("TMDB 元数据", error))?;
    let body = read_body(response, "TMDB 元数据").await?;
    let payload: Value = serde_json::from_str(&body).map_err(|error| {
        ApiError::new(
            StatusCode::BAD_GATEWAY,
            format!(
                "TMDB 元数据响应解析失败：{error}（响应内容：{}）",
                body.chars().take(120).collect::<String>()
            ),
        )
    })?;
    let mut items = Vec::new();
    if let Some(results) = payload["results"].as_array() {
        for result in results {
            items.push(tmdb_candidate(result, None));
        }
    }
    Ok(items)
}

fn tmdb_candidate(result: &Value, fallback_media: Option<&str>) -> MetadataCandidate {
    let title = result["title"]
        .as_str()
        .or_else(|| result["name"].as_str())
        .unwrap_or_default()
        .to_owned();
    MetadataCandidate {
        source_id: result["id"].as_u64().map(|value| value.to_string()).unwrap_or_default(),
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
        image: result["poster_path"].as_str().map(|path| format!("https://image.tmdb.org/t/p/w185{path}")),
        url: match (result["media_type"].as_str().or(fallback_media), result["id"].as_u64()) {
            (Some("movie"), Some(id)) => Some(format!("https://www.themoviedb.org/movie/{id}")),
            (Some("tv"), Some(id)) => Some(format!("https://www.themoviedb.org/tv/{id}")),
            _ => None,
        },
    }
}
