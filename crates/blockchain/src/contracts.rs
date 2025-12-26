use alloy::sol;

// DeshareVault contract interface using Alloy's sol! macro
sol! {
    #[allow(missing_docs)]
    #[sol(rpc)]
    contract DeshareVault {
        // Struct for device registration parameters
        struct DeviceParams {
            string deviceId;
            string deviceType;
            string partnerCode;
            string merchantId;
        }

        // Struct for transaction batch upload parameters
        struct UploadBatchParams {
            string deviceId;
            string dateComparable;
            uint32 orderCount;
            string totalAmount;
            bytes transactionData;
        }

        // Register a new device
        function registerDevice(DeviceParams calldata params) external;

        // Check if a device exists
        function deviceExists(string calldata deviceId) external view returns (bool);

        // Upload a transaction batch
        function uploadTransactionBatch(UploadBatchParams calldata params) external;

        // Get transaction batch by ID
        function getTransactionBatch(uint256 batchId) external view returns (
            uint256 id,
            string memory deviceId,
            uint256 batchTimestamp,
            string memory dateComparable,
            uint32 orderCount,
            string memory totalAmount
        );

        // Get transaction data by batch ID (decompressed)
        function getTransactionData(uint256 batchId) external view returns (string memory);

        // Events
        event DeviceRegistered(
            uint256 indexed deviceId,
            string indexed deviceIdStr,
            string deviceType,
            string partnerCode,
            string merchantId
        );

        event TransactionBatchUploaded(
            uint256 indexed batchId,
            string indexed deviceId,
            uint32 orderCount,
            string totalAmount
        );
    }
}

/// Parameters for device registration
#[derive(Debug, Clone)]
pub struct DeviceRegistrationParams {
    pub device_id: String,
    pub device_type: String,
    pub partner_code: String,
    pub merchant_id: String,
}

impl From<DeviceRegistrationParams> for DeshareVault::DeviceParams {
    fn from(params: DeviceRegistrationParams) -> Self {
        Self {
            deviceId: params.device_id,
            deviceType: params.device_type,
            partnerCode: params.partner_code,
            merchantId: params.merchant_id,
        }
    }
}

/// Parameters for uploading a transaction batch
#[derive(Debug, Clone)]
pub struct TransactionBatchParams {
    pub device_id: String,
    pub date_comparable: String,
    pub order_count: u32,
    pub total_amount: String,
    pub transaction_data: Vec<u8>,
}

impl From<TransactionBatchParams> for DeshareVault::UploadBatchParams {
    fn from(params: TransactionBatchParams) -> Self {
        Self {
            deviceId: params.device_id,
            dateComparable: params.date_comparable,
            orderCount: params.order_count,
            totalAmount: params.total_amount,
            transactionData: params.transaction_data.into(),
        }
    }
}
