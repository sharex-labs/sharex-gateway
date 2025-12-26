use crate::{errors::ApiResponse, AppState};
use axum::{
    extract::{Query, State},
    http::StatusCode,
    response::Json,
};
use serde::{Deserialize, Serialize};
use std::sync::Arc;

#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeviceData {
    pub device_id: String,
    pub wallet_address: String,
    pub derivation_index: u32,
    pub created_at: String,
}

/// Query parameters for listing devices
#[derive(Debug, Deserialize, utoipa::IntoParams)]
pub struct DeviceListQuery {
    pub page: Option<usize>,
    pub per_page: Option<usize>,
}

/// Response for device list
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeviceListApiResponse {
    pub success: bool,
    pub devices: Vec<DeviceListEntry>,
    pub pagination: PaginationMetaResponse,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct DeviceListEntry {
    pub device_id: String,
    pub wallet_address: String,
    pub derivation_index: u32,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub last_used_at: Option<chrono::DateTime<chrono::Utc>>,
    pub transaction_count: u64,
    pub status: String,
}

#[derive(Debug, Serialize, utoipa::ToSchema)]
pub struct PaginationMetaResponse {
    pub page: usize,
    pub per_page: usize,
    pub total: usize,
    pub total_pages: usize,
}

#[utoipa::path(
    get,
    path = "/api/v1/devices/{device_id}",
    params(("device_id" = String, Path, description = "Unique device identifier")),
    responses(
        (status = 200, description = "Device details", body = ApiResponse<DeviceData>),
        (
            status = 404,
            description = "Device not found",
            body = crate::errors::MessageResponse
        ),
        (
            status = 500,
            description = "Internal server error",
            body = crate::errors::MessageResponse
        )
    ),
    tag = "Devices"
)]
/// Get specific device information
/// GET /api/v1/devices/:device_id
pub async fn get_device(
    State(state): State<Arc<AppState>>,
    axum::extract::Path(device_id): axum::extract::Path<String>,
) -> Result<Json<ApiResponse<DeviceData>>, (StatusCode, Json<ApiResponse<String>>)> {
    tracing::info!("Fetching device information: device_id={}", device_id);

    if !state.wallet_manager.is_registered_device(&device_id) {
        return Err((
            StatusCode::NOT_FOUND,
            Json(ApiResponse::error(format!(
                "Device {} is not provisioned in registry",
                device_id
            ))),
        ));
    }

    let wallet = match state.wallet_manager.wallet_for(&device_id) {
        Ok(w) => w,
        Err(e) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(ApiResponse::error(format!(
                    "Failed to retrieve device information: {}",
                    e
                ))),
            ));
        }
    };

    Ok(Json(ApiResponse::success(DeviceData {
        device_id: wallet.device_id,
        wallet_address: wallet.wallet_address,
        derivation_index: wallet.derivation_index,
        created_at: wallet.created_at.to_rfc3339(),
    })))
}

#[utoipa::path(
    get,
    path = "/api/v1/devices",
    params(DeviceListQuery),
    responses(
        (status = 200, description = "List devices", body = DeviceListApiResponse),
        (status = 500, description = "Internal server error", body = DeviceListApiResponse)
    ),
    tag = "Devices"
)]
/// List all devices with pagination
/// GET /api/v1/devices
pub async fn list_devices(
    State(state): State<Arc<AppState>>,
    Query(query): Query<DeviceListQuery>,
) -> Result<Json<DeviceListApiResponse>, (StatusCode, Json<DeviceListApiResponse>)> {
    let page = query.page.unwrap_or(1).max(1);
    let per_page = query.per_page.unwrap_or(50).clamp(1, 100);

    tracing::info!("Listing devices: page={}, per_page={}", page, per_page);
    let mut wallets = state.wallet_manager.all_wallets();
    wallets.sort_by(|a, b| a.device_id.cmp(&b.device_id));

    let total = wallets.len();
    let start_index = (page - 1) * per_page;
    let start = std::cmp::min(start_index, total);
    let end = std::cmp::min(start + per_page, total);
    let total_pages = if total == 0 {
        0
    } else {
        total.div_ceil(per_page)
    };

    let devices: Vec<DeviceListEntry> = wallets[start..end]
        .iter()
        .map(|wallet| DeviceListEntry {
            device_id: wallet.device_id.clone(),
            wallet_address: wallet.wallet_address.clone(),
            derivation_index: wallet.derivation_index,
            created_at: wallet.created_at,
            last_used_at: wallet.last_used_at,
            transaction_count: wallet.transaction_count,
            status: if wallet.last_used_at.is_some() {
                "active".to_string()
            } else {
                "inactive".to_string()
            },
        })
        .collect();

    tracing::info!(
        "Retrieved {} devices (page {} of {})",
        devices.len(),
        page,
        total_pages
    );

    Ok(Json(DeviceListApiResponse {
        success: true,
        devices,
        pagination: PaginationMetaResponse {
            page,
            per_page,
            total,
            total_pages,
        },
    }))
}
