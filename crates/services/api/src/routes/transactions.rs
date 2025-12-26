use crate::AppState;
use axum::{extract::State, http::StatusCode, response::Json};
use blockchain::TransactionBatchParams;
use flate2::{write::ZlibEncoder, Compression};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::sync::Arc;

/// Request body for transaction batch upload
#[derive(Debug, Deserialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TransactionBatchRequest {
    pub device_id: String,
    pub date_comparable: String,
    pub order_count: i32,
    pub total_amount: String,
    pub transaction_data: String, // JSON string
}

/// Response for transaction batch upload
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct TransactionBatchResponse {
    pub success: bool,
    pub transaction_hash: Option<String>,
    pub message: String,
    pub batch_info: Option<BatchInfo>,
}

/// Batch information in response
#[derive(Debug, Serialize, utoipa::ToSchema)]
#[serde(rename_all = "camelCase")]
pub struct BatchInfo {
    pub device_id: String,
    pub wallet_address: String,
    pub order_count: i32,
    pub total_amount: String,
    pub date_comparable: String,
    pub compression_ratio: Option<f64>,
    pub original_size: usize,
    pub compressed_size: usize,
}

/// Compress transaction data using zlib (similar to FastLZ)
fn compress_transaction_data(data: &str) -> Result<Vec<u8>, std::io::Error> {
    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
    encoder.write_all(data.as_bytes())?;
    encoder.finish()
}

/// Calculate compression ratio as percentage
fn calculate_compression_ratio(original_size: usize, compressed_size: usize) -> f64 {
    if original_size == 0 {
        return 0.0;
    }
    ((original_size as f64 - compressed_size as f64) / original_size as f64) * 100.0
}

#[utoipa::path(
    post,
    path = "/api/v1/transactions/batch",
    request_body = TransactionBatchRequest,
    responses(
        (status = 200, description = "Transaction batch submitted", body = TransactionBatchResponse),
        (
            status = 400,
            description = "Invalid request or device not provisioned",
            body = TransactionBatchResponse
        ),
        (status = 500, description = "Internal server error", body = TransactionBatchResponse)
    ),
    tag = "Transactions"
)]
/// Upload transaction batch endpoint
/// POST /api/v1/transactions/batch
pub async fn upload_transaction_batch(
    State(state): State<Arc<AppState>>,
    Json(request): Json<TransactionBatchRequest>,
) -> Result<Json<TransactionBatchResponse>, (StatusCode, Json<TransactionBatchResponse>)> {
    tracing::info!(
        "Received transaction batch upload request: device_id={}",
        request.device_id
    );

    if !state
        .wallet_manager
        .is_registered_device(&request.device_id)
    {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(TransactionBatchResponse {
                success: false,
                transaction_hash: None,
                message: format!(
                    "Device ID {} is not provisioned in registry",
                    request.device_id
                ),
                batch_info: None,
            }),
        ));
    }

    // Validate JSON format
    if let Err(e) = serde_json::from_str::<serde_json::Value>(&request.transaction_data) {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(TransactionBatchResponse {
                success: false,
                transaction_hash: None,
                message: format!("Invalid JSON format in transactionData: {}", e),
                batch_info: None,
            }),
        ));
    }

    // Get wallet info for device
    let wallet = match state.wallet_manager.wallet_for(&request.device_id) {
        Ok(w) => w,
        Err(e) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(TransactionBatchResponse {
                    success: false,
                    transaction_hash: None,
                    message: format!("Failed to get wallet for device: {}", e),
                    batch_info: None,
                }),
            ));
        }
    };

    // Compress transaction data
    let original_size = request.transaction_data.len();
    let compressed_data = match compress_transaction_data(&request.transaction_data) {
        Ok(data) => data,
        Err(e) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(TransactionBatchResponse {
                    success: false,
                    transaction_hash: None,
                    message: format!("Failed to compress transaction data: {}", e),
                    batch_info: None,
                }),
            ));
        }
    };

    let compressed_size = compressed_data.len();
    let compression_ratio = calculate_compression_ratio(original_size, compressed_size);

    tracing::info!(
        "Compression: {} bytes -> {} bytes ({:.2}% reduction)",
        original_size,
        compressed_size,
        compression_ratio
    );

    // Get private key for signing
    let private_key = match state.wallet_manager.private_key_for(&request.device_id) {
        Ok(pk) => pk,
        Err(e) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(TransactionBatchResponse {
                    success: false,
                    transaction_hash: None,
                    message: format!("Failed to retrieve private key: {}", e),
                    batch_info: None,
                }),
            ));
        }
    };

    // Prepare blockchain transaction parameters
    let blockchain_params = TransactionBatchParams {
        device_id: request.device_id.clone(),
        date_comparable: request.date_comparable.clone(),
        order_count: request.order_count as u32,
        total_amount: request.total_amount.clone(),
        transaction_data: compressed_data,
    };

    // Submit to blockchain
    let tx_hash = match state
        .blockchain_client
        .upload_transaction_batch(blockchain_params, &private_key)
        .await
    {
        Ok(hash) => hash,
        Err(e) => {
            return Err((
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(TransactionBatchResponse {
                    success: false,
                    transaction_hash: None,
                    message: format!("Failed to submit transaction to blockchain: {}", e),
                    batch_info: None,
                }),
            ));
        }
    };

    let tx_hash_string = format!("0x{}", hex::encode(tx_hash.0));

    // Update wallet usage in memory
    if let Err(e) = state.wallet_manager.record_usage(&request.device_id) {
        tracing::error!("Failed to update wallet usage: {}", e);
    }

    Ok(Json(TransactionBatchResponse {
        success: true,
        transaction_hash: Some(tx_hash_string),
        message: "Transaction batch submitted successfully".to_string(),
        batch_info: Some(BatchInfo {
            device_id: request.device_id,
            wallet_address: wallet.wallet_address,
            order_count: request.order_count,
            total_amount: request.total_amount,
            date_comparable: request.date_comparable,
            compression_ratio: Some(compression_ratio),
            original_size,
            compressed_size,
        }),
    }))
}
