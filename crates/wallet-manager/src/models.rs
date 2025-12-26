use chrono::{DateTime, Utc};

/// In-memory wallet information derived from the master mnemonic.
#[derive(Debug, Clone)]
pub struct WalletInfo {
    pub device_id: String,
    pub wallet_address: String,
    pub derivation_index: u32,
    pub created_at: DateTime<Utc>,
    pub last_used_at: Option<DateTime<Utc>>,
    pub transaction_count: u64,
    pub private_key: String,
}
