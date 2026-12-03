use std::{path::PathBuf, sync::Arc};

use axum::{
    Json, Router,
    body::Body,
    extract::{Path, Query, State},
    http::{StatusCode, Uri, header},
    response::{IntoResponse, Response},
    routing::get,
};
use rust_embed::RustEmbed;
use serde::{Deserialize, Serialize};
use serde_json::json;
use tokio::sync::RwLock;
use tracing::error;

use crate::{
    calendar::{CalendarManifest, CalendarYearData},
    models::{Episode, Item, ItemKind, Movie, MovieCollection, Novel, NovelCollection, Show, ShowCollection},
    plugins::{PluginRegistry, ProviderEntry},
    proxy,
    repository::{ItemPage, LibraryRepository, RepositoryError, Stats},
};

#[derive(RustEmbed)]
#[folder = "web/dist/"]
struct FrontendAssets;

#[derive(Debug, Clone)]
pub struct AppState {
    repository:  Arc<LibraryRepository>,
    write_gate:  Arc<RwLock<()>>,
    pub plugins: Arc<PluginRegistry>,
}

impl AppState {
    pub fn new(database_path: PathBuf, plugin_paths: Vec<PathBuf>) -> Self {
        let plugins = Arc::new(PluginRegistry::new(plugin_paths));
        plugins.spawn_reaper();
        Self {
            repository: Arc::new(LibraryRepository::new(database_path)),
            write_gate: Arc::new(RwLock::new(())),
            plugins,
        }
    }
}

pub fn router(database_path: PathBuf, plugin_paths: Vec<PathBuf>) -> Router {
    Router::new()
        .route("/api/novel", get(list_typed::<Novel>).post(create_typed::<Novel>))
        .route(
            "/api/novel/{id}",
            get(get_typed::<Novel>)
                .put(update_typed::<Novel>)
                .delete(delete_typed::<Novel>),
        )
        .route(
            "/api/novel-collection",
            get(list_typed::<NovelCollection>).post(create_typed::<NovelCollection>),
        )
        .route(
            "/api/novel-collection/{id}",
            get(get_typed::<NovelCollection>)
                .put(update_typed::<NovelCollection>)
                .delete(delete_typed::<NovelCollection>),
        )
        .route("/api/movie", get(list_typed::<Movie>).post(create_typed::<Movie>))
        .route(
            "/api/movie/{id}",
            get(get_typed::<Movie>)
                .put(update_typed::<Movie>)
                .delete(delete_typed::<Movie>),
        )
        .route(
            "/api/movie-collection",
            get(list_typed::<MovieCollection>).post(create_typed::<MovieCollection>),
        )
        .route(
            "/api/movie-collection/{id}",
            get(get_typed::<MovieCollection>)
                .put(update_typed::<MovieCollection>)
                .delete(delete_typed::<MovieCollection>),
        )
        .route("/api/show", get(list_typed::<Show>).post(create_typed::<Show>))
        .route(
            "/api/show/{id}",
            get(get_typed::<Show>)
                .put(update_typed::<Show>)
                .delete(delete_typed::<Show>),
        )
        .route(
            "/api/show-collection",
            get(list_typed::<ShowCollection>).post(create_typed::<ShowCollection>),
        )
        .route(
            "/api/show-collection/{id}",
            get(get_typed::<ShowCollection>)
                .put(update_typed::<ShowCollection>)
                .delete(delete_typed::<ShowCollection>),
        )
        .route("/api/episode", get(list_typed::<Episode>).post(create_typed::<Episode>))
        .route(
            "/api/episode/{id}",
            get(get_typed::<Episode>)
                .put(update_typed::<Episode>)
                .delete(delete_typed::<Episode>),
        )
        .route("/api/novels", get(list_typed::<Novel>).post(create_typed::<Novel>))
        .route(
            "/api/novels/{id}",
            get(get_typed::<Novel>)
                .put(update_typed::<Novel>)
                .delete(delete_typed::<Novel>),
        )
        .route(
            "/api/novel-collections",
            get(list_typed::<NovelCollection>).post(create_typed::<NovelCollection>),
        )
        .route(
            "/api/novel-collections/{id}",
            get(get_typed::<NovelCollection>)
                .put(update_typed::<NovelCollection>)
                .delete(delete_typed::<NovelCollection>),
        )
        .route("/api/movies", get(list_typed::<Movie>).post(create_typed::<Movie>))
        .route(
            "/api/movies/{id}",
            get(get_typed::<Movie>)
                .put(update_typed::<Movie>)
                .delete(delete_typed::<Movie>),
        )
        .route(
            "/api/movie-collections",
            get(list_typed::<MovieCollection>).post(create_typed::<MovieCollection>),
        )
        .route(
            "/api/movie-collections/{id}",
            get(get_typed::<MovieCollection>)
                .put(update_typed::<MovieCollection>)
                .delete(delete_typed::<MovieCollection>),
        )
        .route("/api/shows", get(list_typed::<Show>).post(create_typed::<Show>))
        .route(
            "/api/shows/{id}",
            get(get_typed::<Show>)
                .put(update_typed::<Show>)
                .delete(delete_typed::<Show>),
        )
        .route(
            "/api/show-collections",
            get(list_typed::<ShowCollection>).post(create_typed::<ShowCollection>),
        )
        .route(
            "/api/show-collections/{id}",
            get(get_typed::<ShowCollection>)
                .put(update_typed::<ShowCollection>)
                .delete(delete_typed::<ShowCollection>),
        )
        .route(
            "/api/episodes",
            get(list_typed::<Episode>).post(create_typed::<Episode>),
        )
        .route(
            "/api/episodes/{id}",
            get(get_typed::<Episode>)
                .put(update_typed::<Episode>)
                .delete(delete_typed::<Episode>),
        )
        .route("/api/stats", get(get_stats))
        .route("/api/calendar/meta", get(get_calendar_meta))
        .route("/api/calendar/{year}", get(get_calendar_year))
        .route("/api/health", get(health))
        .route("/api/providers", get(list_providers))
        .route("/api/translate", axum::routing::post(proxy::translate))
        .route("/api/metadata/search", axum::routing::get(proxy::metadata_search))
        .fallback(serve_frontend)
        .with_state(AppState::new(database_path, plugin_paths))
}

/// GET /api/providers —— 全部可用 provider（内嵌 + 插件），供设置界面渲染。
async fn list_providers(State(state): State<AppState>) -> Json<ProvidersResponse> {
    Json(ProvidersResponse {
        items: state.plugins.providers().await,
    })
}

#[derive(Serialize)]
struct ProvidersResponse {
    items: Vec<ProviderEntry>,
}

async fn serve_frontend(uri: Uri) -> Response {
    if uri.path().starts_with("/api/") {
        return ApiError::not_found("未找到该 API 路径".to_owned()).into_response();
    }

    let requested_path = uri.path().trim_start_matches('/');
    let asset_path = if requested_path.is_empty() {
        "index.html"
    } else {
        requested_path
    };
    let (served_path, asset) = FrontendAssets::get(asset_path)
        .map(|asset| (asset_path, asset))
        .or_else(|| FrontendAssets::get("index.html").map(|asset| ("index.html", asset)))
        .expect("前端构建产物必须包含 index.html");
    Response::builder()
        .header(
            header::CONTENT_TYPE,
            mime_guess::from_path(served_path)
                .first_or_octet_stream()
                .as_ref(),
        )
        .body(Body::from(asset.data))
        .expect("静态资源响应头必须有效")
}
trait ApiModel: Clone + Serialize + Send + Sync + 'static {
    const ITEM_TYPE: ItemKind;

    fn extract(item: &Item) -> Option<Self>;
}

macro_rules! impl_api_models {
    ($($model:ident),+ $(,)?) => {
        $(
            impl ApiModel for $model {
                const ITEM_TYPE: ItemKind = ItemKind::$model;

                fn extract(item: &Item) -> Option<Self> {
                    match item {
                        Item::$model(value) => Some(value.clone()),
                        _ => None,
                    }
                }
            }
        )+
    };
}

impl_api_models!(
    Novel,
    NovelCollection,
    Movie,
    MovieCollection,
    Show,
    ShowCollection,
    Episode
);

#[derive(Debug, Deserialize)]
struct ItemQuery {
    year:      Option<String>,
    q:         Option<String>,
    show_id:   Option<u64>,
    page:      Option<usize>,
    page_size: Option<usize>,
}

async fn list_typed<T: ApiModel>(
    State(state): State<AppState>,
    Query(query): Query<ItemQuery>,
) -> Result<Json<ItemPage>, ApiError> {
    let page = query.page.unwrap_or(1);
    let page_size = query.page_size.unwrap_or(20);
    if page == 0 || !(1..=100).contains(&page_size) {
        return Err(ApiError::new(StatusCode::BAD_REQUEST, "分页参数无效"));
    }
    let search = query
        .q
        .as_deref()
        .map(str::trim)
        .filter(|value| !value.is_empty())
        .map(str::to_lowercase);
    let result = state.repository.list(
        T::ITEM_TYPE,
        query.show_id,
        query.year.as_deref(),
        search.as_deref(),
        page,
        page_size,
    )?;
    Ok(Json(result))
}

async fn get_typed<T: ApiModel>(State(state): State<AppState>, Path(id): Path<u64>) -> Result<Json<T>, ApiError> {
    let item = state.repository.get(T::ITEM_TYPE, id)?;
    let data = T::extract(&item).ok_or_else(|| ApiError::internal("后端模型与资源接口不匹配".to_owned()))?;
    Ok(Json(data))
}

async fn create_typed<T: ApiModel>(
    State(state): State<AppState>,
    payload: Json<serde_json::Value>,
) -> Result<(StatusCode, Json<T>), ApiError> {
    let _guard = state.write_gate.write().await;
    let item = state.repository.create(T::ITEM_TYPE, payload.0)?;
    let data = T::extract(&item).ok_or_else(|| ApiError::internal("后端模型与资源接口不匹配".to_owned()))?;
    Ok((StatusCode::CREATED, Json(data)))
}

async fn update_typed<T: ApiModel>(
    State(state): State<AppState>,
    Path(id): Path<u64>,
    payload: Json<serde_json::Value>,
) -> Result<Json<T>, ApiError> {
    let _guard = state.write_gate.write().await;
    let item = state.repository.update(T::ITEM_TYPE, id, payload.0)?;
    let data = T::extract(&item).ok_or_else(|| ApiError::internal("后端模型与资源接口不匹配".to_owned()))?;
    Ok(Json(data))
}

#[derive(Debug, Serialize)]
struct DeleteResult {
    id: u64,
}

async fn delete_typed<T: ApiModel>(
    State(state): State<AppState>,
    Path(id): Path<u64>,
) -> Result<Json<DeleteResult>, ApiError> {
    let _guard = state.write_gate.write().await;
    let id = state.repository.delete(T::ITEM_TYPE, id)?;
    Ok(Json(DeleteResult { id }))
}

async fn get_stats(State(state): State<AppState>) -> Result<Json<Stats>, ApiError> {
    Ok(Json(state.repository.stats()?))
}

async fn get_calendar_meta(State(state): State<AppState>) -> Result<Json<CalendarManifest>, ApiError> {
    Ok(Json(state.repository.calendar_manifest()?))
}

async fn get_calendar_year(
    State(state): State<AppState>,
    Path(year): Path<u16>,
) -> Result<Json<CalendarYearData>, ApiError> {
    if !(1..=9999).contains(&year) {
        return Err(ApiError::new(
            StatusCode::BAD_REQUEST,
            format!("年份必须在 1 至 9999 之间，实际为 {year}"),
        ));
    }
    Ok(Json(state.repository.calendar_year(year)?))
}

async fn health() -> Json<serde_json::Value> {
    Json(json!({ "status": "ok" }))
}

#[derive(Debug)]
pub struct ApiError {
    status:  StatusCode,
    message: String,
    details: Option<serde_json::Value>,
}

impl ApiError {
    pub fn new(status: StatusCode, message: impl Into<String>) -> Self {
        Self {
            status,
            message: message.into(),
            details: None,
        }
    }

    pub(crate) fn with_details(mut self, details: serde_json::Value) -> Self {
        self.details = Some(details);
        self
    }

    fn not_found(message: String) -> Self {
        Self::new(StatusCode::NOT_FOUND, message)
    }

    fn internal(message: String) -> Self {
        Self::new(StatusCode::INTERNAL_SERVER_ERROR, message)
    }
}

impl From<RepositoryError> for ApiError {
    fn from(error: RepositoryError) -> Self {
        match error {
            RepositoryError::InvalidPayload(_) => Self::new(StatusCode::BAD_REQUEST, "请求数据不符合条目格式"),
            RepositoryError::InvalidMutation(errors) => {
                Self::new(StatusCode::UNPROCESSABLE_ENTITY, "本次操作会破坏资料库约束")
                    .with_details(json!({ "errors": errors }))
            }
            RepositoryError::NotFound(id) => Self::not_found(format!("未找到 ID 为 {id} 的条目")),
            RepositoryError::Conflict(message) => Self::new(StatusCode::CONFLICT, message),
            RepositoryError::Sql(error) => {
                error!("数据库操作失败：{error}");
                Self::internal("数据库操作失败".to_owned())
            }
        }
    }
}

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            self.status,
            Json(json!({
                "error": {
                    "status": self.status.as_u16(),
                    "message": self.message,
                    "details": self.details,
                }
            })),
        )
            .into_response()
    }
}
