//! 外部服务代理入口：校验请求、按 provider 路由到「内嵌实现」或「插件二进制」。
//!
//! - 内嵌：LLM（OpenAI 兼容 chat completions，见 [`translate_openai`]）。
//! - 插件：mymemory / google2 / deepl / bangumi / tmdb 等由独立可执行文件实现，
//!   通过 [`crate::plugins::PluginRegistry`] 调用（形态与协议见 `plugins/protocol`）。

use axum::{
    Json,
    extract::{Query, State},
    http::StatusCode,
};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use xindex_plugin_protocol::{Candidate, PluginError, SearchContext, TranslateContext};

use crate::{
    api::{ApiError, AppState},
    plugins::is_builtin,
};

#[derive(Debug, Deserialize)]
pub struct TranslateRequest {
    pub provider: String,
    pub text:     String,
    pub target:   String,
    #[serde(default)]
    pub source:   Option<String>,
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub key:      Option<String>,
    #[serde(default)]
    pub model:    Option<String>,
}

#[derive(Serialize)]
pub struct TranslateResponse {
    pub text: String,
}

#[derive(Debug, Deserialize)]
pub struct MetadataSearchQuery {
    pub source:   String,
    #[serde(default)]
    pub keyword:  String,
    #[serde(default)]
    pub id:       Option<String>,
    #[serde(default)]
    pub endpoint: Option<String>,
    #[serde(default)]
    pub key:      Option<String>,
}

#[derive(Serialize)]
pub struct MetadataSearchResponse {
    pub items: Vec<Candidate>,
}

fn gateway_error(context: &str, error: impl std::fmt::Display) -> ApiError {
    ApiError::new(StatusCode::BAD_GATEWAY, format!("{context}请求失败：{error}"))
}

/// 把插件错误整理成 API 错误：消息直接可用，错误码放进 details 便于排查。
fn plugin_error(error: PluginError) -> ApiError {
    ApiError::new(StatusCode::BAD_GATEWAY, format!("插件错误：{}", error.message))
        .with_details(json!({ "plugin": { "code": error.code } }))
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

/// POST /api/translate —— 内嵌 LLM 直接处理，其余 provider 由插件二进制处理。
pub async fn translate(
    State(state): State<AppState>,
    Json(req): Json<TranslateRequest>,
) -> Result<Json<TranslateResponse>, ApiError> {
    if req.text.trim().is_empty() {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "翻译文本不能为空"));
    }
    if req.target.trim().is_empty() {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "目标语言不能为空"));
    }

    let text = if is_builtin(&req.provider) {
        translate_openai(&req).await?
    } else {
        let context = TranslateContext {
            provider: req.provider.clone(),
            text:     req.text.trim().to_owned(),
            target:   req.target.clone(),
            source:   req.source.clone(),
            endpoint: req.endpoint.clone(),
            key:      req.key.clone(),
            model:    req.model.clone(),
        };
        let value = state
            .plugins
            .run(&req.provider, "translate", to_context(&context)?)
            .await
            .map_err(plugin_error)?
            .ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, format!("不支持的翻译接口：{}", req.provider)))?;
        value
            .get("text")
            .and_then(Value::as_str)
            .map(str::trim)
            .filter(|text| !text.is_empty())
            .map(str::to_owned)
            .ok_or_else(|| ApiError::new(StatusCode::BAD_GATEWAY, "翻译插件没有返回译文"))?
    };

    Ok(Json(TranslateResponse { text }))
}

/// GET /api/metadata/search —— 元数据源全部由插件二进制实现。
pub async fn metadata_search(
    State(state): State<AppState>,
    Query(query): Query<MetadataSearchQuery>,
) -> Result<Json<MetadataSearchResponse>, ApiError> {
    if query.keyword.trim().is_empty() && query.id.as_deref().map(str::trim).unwrap_or("").is_empty() {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "搜索关键词或 ID 不能为空"));
    }

    let context = SearchContext {
        source:   query.source.clone(),
        keyword:  query.keyword.trim().to_owned(),
        id:       query.id.clone(),
        endpoint: query.endpoint.clone(),
        key:      query.key.clone(),
    };
    let value = state
        .plugins
        .run(&query.source, "search", to_context(&context)?)
        .await
        .map_err(plugin_error)?
        .ok_or_else(|| ApiError::new(StatusCode::BAD_REQUEST, format!("不支持的元数据源：{}", query.source)))?;

    let items = match value.get("items") {
        Some(items) => serde_json::from_value::<Vec<Candidate>>(items.clone())
            .map_err(|error| gateway_error("元数据插件响应", error))?,
        None => Vec::new(),
    };
    Ok(Json(MetadataSearchResponse { items }))
}

fn to_context(context: &impl Serialize) -> Result<Value, ApiError> {
    serde_json::to_value(context).map_err(|error| gateway_error("插件上下文", error))
}

/// 内嵌 LLM provider：OpenAI 兼容 chat completions 接口。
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
