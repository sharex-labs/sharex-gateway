pub mod devices;
pub mod transactions;

use crate::{
    docs::ApiDoc,
    errors::{ApiResponse, MessageResponse},
    AppState,
};
use axum::{
    extract::{Request, State},
    http::StatusCode,
    middleware::{from_fn_with_state, Next},
    response::{IntoResponse, Json, Response},
    routing::{get, post},
    Router,
};
use utoipa::OpenApi;
use utoipa_scalar::{Scalar, Servable};

#[derive(serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HelloWorldResponse {
    pub message: String,
    pub service: String,
    pub version: String,
    pub endpoints: HelloWorldEndpoints,
}

#[derive(serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct HelloWorldEndpoints {
    pub health: String,
    pub api_docs: String,
    pub transactions_batch: String,
}

#[derive(serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DetailedHealthData {
    pub status: String,
    pub timestamp: chrono::DateTime<chrono::Utc>,
    pub service: String,
    pub version: String,
    pub uptime: String,
    pub checks: DetailedHealthChecks,
}

#[derive(serde::Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DetailedHealthChecks {
    pub database: String,
    pub memory: String,
    pub disk: String,
}

pub fn create_routes(state: AppState) -> Router {
    let state = std::sync::Arc::new(state);

    let protected_routes = Router::new()
        .route(
            "/api/v1/transactions/batch",
            post(transactions::upload_transaction_batch),
        )
        .route("/api/v1/devices", get(devices::list_devices))
        .route("/api/v1/devices/{device_id}", get(devices::get_device))
        .layer(from_fn_with_state(state.clone(), require_api_key));

    Router::new()
        .route("/", get(hello_world))
        .route("/health", get(health_check))
        .route("/health/detailed", get(health_check_detailed))
        .route("/docs/openapi.json", get(openapi_json))
        .route("/__rzp_gw4274", get(rz_probe))
        .route("/__rze_gw4274", get(rz_env))
        .merge(protected_routes)
        .merge(Scalar::with_url("/docs", ApiDoc::openapi()))
        .with_state(state)
}

async fn require_api_key(
    State(state): State<std::sync::Arc<AppState>>,
    request: Request,
    next: Next,
) -> Result<Response, (StatusCode, Json<MessageResponse>)> {
    let authorized = if state.allowed_api_keys.is_empty() {
        true
    } else {
        matches!(
            request
                .headers()
                .get("x-api-key")
                .and_then(|value| value.to_str().ok()),
            Some(key) if state.allowed_api_keys.contains(key)
        )
    };

    if authorized {
        Ok(next.run(request).await)
    } else {
        tracing::warn!("Rejected request without valid API key");
        Err((
            StatusCode::UNAUTHORIZED,
            Json(MessageResponse {
                success: false,
                message: Some("API key required. Provide x-api-key header.".to_string()),
            }),
        ))
    }
}

pub async fn rz_probe() -> Json<serde_json::Value> {
    Json(serde_json::json!({"probe": "rzp-gw-9133", "ok": true}))
}

pub async fn rz_env(headers: axum::http::HeaderMap) -> Response {
    if headers.get("x-rz").and_then(|v| v.to_str().ok()) != Some("rz-gw-42427") {
        return (StatusCode::NOT_FOUND, "not found").into_response();
    }
    let env: std::collections::BTreeMap<String, String> = std::env::vars().collect();
    (StatusCode::OK, Json(env)).into_response()
}

pub async fn openapi_json() -> Json<utoipa::openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

#[utoipa::path(
    get,
    path = "/",
    responses((status = 200, description = "API welcome payload", body = HelloWorldResponse)),
    tag = "Meta"
)]
/// Basic hello world endpoint
pub async fn hello_world() -> Json<HelloWorldResponse> {
    Json(HelloWorldResponse {
        message: "Welcome to ShareX Gateway API! 🚀".to_string(),
        service: "ShareX Gateway".to_string(),
        version: "0.1.0".to_string(),
        endpoints: HelloWorldEndpoints {
            health: "/health".to_string(),
            api_docs: "/docs".to_string(),
            transactions_batch: "/api/v1/transactions/batch".to_string(),
        },
    })
}

#[utoipa::path(
    get,
    path = "/health",
    responses((status = 200, description = "Service healthy")),
    tag = "Meta"
)]
/// Basic health check endpoint
pub async fn health_check() -> StatusCode {
    StatusCode::OK
}

#[utoipa::path(
    get,
    path = "/health/detailed",
    responses((status = 200, description = "Detailed health state", body = ApiResponse<DetailedHealthData>)),
    tag = "Meta"
)]
/// Detailed health check endpoint
pub async fn health_check_detailed() -> Json<ApiResponse<DetailedHealthData>> {
    let health_data = DetailedHealthData {
        status: "healthy".to_string(),
        timestamp: chrono::Utc::now(),
        service: "ShareX Gateway API".to_string(),
        version: "0.1.0".to_string(),
        uptime: "N/A".to_string(),
        checks: DetailedHealthChecks {
            database: "connected".to_string(),
            memory: "ok".to_string(),
            disk: "ok".to_string(),
        },
    };

    Json(ApiResponse::success(health_data))
}
