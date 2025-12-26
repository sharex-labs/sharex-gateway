pub mod device_registry;
pub mod generator;
pub mod models;

use anyhow::{Context, Result};
use chrono::Utc;
use device_registry::DeviceRegistry;
use generator::{WalletGenerator, WalletRecord};
use models::WalletInfo;
use std::{collections::HashMap, sync::RwLock};

/// In-memory wallet manager deriving device wallets from the master mnemonic.
pub struct WalletManager {
    generator: WalletGenerator,
    device_registry: DeviceRegistry,
    wallets: RwLock<HashMap<String, WalletInfo>>,
}

impl WalletManager {
    /// Initialize the manager by deriving wallets for every device present in the registry.
    pub fn new(master_mnemonic: &str, device_registry_path: &str) -> Result<Self> {
        let generator = WalletGenerator::new(master_mnemonic)
            .context("Failed to initialize wallet generator")?;
        let registry = DeviceRegistry::from_csv(device_registry_path).with_context(|| {
            format!(
                "Failed to load device registry from {}",
                device_registry_path
            )
        })?;

        tracing::info!(
            "Loaded {} devices from registry at {}",
            registry.len(),
            device_registry_path
        );

        let mut wallets = HashMap::new();

        for (device_id, index) in registry.iter() {
            let info = Self::derive_wallet(&generator, device_id, *index)?;
            wallets.insert(device_id.clone(), info);
        }

        tracing::info!(
            "Wallet manager initialized with {} wallet(s)",
            wallets.len()
        );

        Ok(Self {
            generator,
            device_registry: registry,
            wallets: RwLock::new(wallets),
        })
    }

    /// Ensure the requested device exists in the registry.
    fn ensure_index(&self, device_id: &str) -> Result<u32> {
        self.device_registry
            .index_for(device_id)
            .with_context(|| format!("Device {} not found in registry", device_id))
    }

    /// Derive wallet info from the generator.
    fn derive_wallet(
        generator: &WalletGenerator,
        device_id: &str,
        index: u32,
    ) -> Result<WalletInfo> {
        let WalletRecord {
            address,
            private_key_hex,
            ..
        } = generator
            .generate_wallet(index)
            .context("Failed to derive wallet from mnemonic")?;

        Ok(WalletInfo {
            device_id: device_id.to_string(),
            wallet_address: address.to_string(),
            derivation_index: index,
            created_at: Utc::now(),
            last_used_at: None,
            transaction_count: 0,
            private_key: private_key_hex,
        })
    }

    /// Get wallet info for a registered device, deriving it lazily if necessary.
    pub fn wallet_for(&self, device_id: &str) -> Result<WalletInfo> {
        {
            let guard = self.wallets.read().expect("wallet lock poisoned");
            if let Some(info) = guard.get(device_id) {
                return Ok(info.clone());
            }
        }

        let index = self.ensure_index(device_id)?;
        let derived = Self::derive_wallet(&self.generator, device_id, index)?;

        let mut guard = self.wallets.write().expect("wallet lock poisoned");
        let info = guard.entry(device_id.to_string()).or_insert(derived);
        Ok(info.clone())
    }

    /// Retrieve the private key for a device wallet.
    pub fn private_key_for(&self, device_id: &str) -> Result<String> {
        Ok(self.wallet_for(device_id)?.private_key.clone())
    }

    /// Update usage statistics after a successful transaction submission.
    pub fn record_usage(&self, device_id: &str) -> Result<()> {
        let mut guard = self.wallets.write().expect("wallet lock poisoned");
        let wallet = guard
            .get_mut(device_id)
            .with_context(|| format!("Wallet not found for device: {}", device_id))?;

        wallet.transaction_count += 1;
        wallet.last_used_at = Some(Utc::now());

        Ok(())
    }

    /// List all derived wallets.
    pub fn all_wallets(&self) -> Vec<WalletInfo> {
        self.wallets
            .read()
            .expect("wallet lock poisoned")
            .values()
            .cloned()
            .collect()
    }

    /// Check whether a device exists in the registry.
    pub fn is_registered_device(&self, device_id: &str) -> bool {
        self.device_registry.index_for(device_id).is_some()
    }
}
