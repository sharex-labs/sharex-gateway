use utoipa::OpenApi;

#[derive(OpenApi)]
#[openapi(
    info(
        title = "ShareX Gateway API",
        version = "0.1.0",
        description = "Device wallet provisioning and transaction batching services for ShareX."
    ),
    paths(
        crate::routes::hello_world,
        crate::routes::health_check,
        crate::routes::health_check_detailed,
        crate::routes::devices::get_device,
        crate::routes::devices::list_devices,
        crate::routes::transactions::upload_transaction_batch
    ),
    tags(
        (name = "Meta", description = "Service metadata and health checks"),
        (name = "Devices", description = "Provisioning and querying device wallets"),
        (name = "Transactions", description = "Submitting transaction batches to the blockchain")
    )
)]
pub struct ApiDoc;
