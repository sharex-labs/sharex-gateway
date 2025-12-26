use crate::contracts::{DeshareVault, DeviceRegistrationParams, TransactionBatchParams};
use alloy::{
    network::{Ethereum, EthereumWallet},
    primitives::{Address, TxHash},
    providers::{Provider, ProviderBuilder, RootProvider},
    signers::local::PrivateKeySigner,
    transports::http::{Client, Http},
};
use anyhow::{Context, Result};
use std::str::FromStr;

/// Blockchain client for opBNB interaction
pub struct BlockchainClient {
    provider: RootProvider<Http<Client>, Ethereum>,
    contract_address: Address,
}

impl BlockchainClient {
    /// Create a new blockchain client
    pub fn new(rpc_url: &str, contract_address: &str) -> Result<Self> {
        let provider = ProviderBuilder::new().on_http(rpc_url.parse().context("Invalid RPC URL")?);

        let contract_address =
            Address::from_str(contract_address).context("Invalid contract address")?;

        tracing::info!(
            "Blockchain client initialized: rpc={}, contract={}",
            rpc_url,
            contract_address
        );

        Ok(Self {
            provider,
            contract_address,
        })
    }

    /// Check if a device exists on-chain
    pub async fn device_exists(&self, device_id: &str) -> Result<bool> {
        let contract = DeshareVault::new(self.contract_address, &self.provider);

        let result = contract
            .deviceExists(device_id.to_string())
            .call()
            .await
            .context("Failed to check device existence")?;

        Ok(result._0)
    }

    /// Register a new device on-chain
    pub async fn register_device(
        &self,
        params: DeviceRegistrationParams,
        private_key: &str,
    ) -> Result<TxHash> {
        // Parse private key
        let signer =
            PrivateKeySigner::from_str(private_key).context("Invalid private key format")?;

        // Create wallet
        let wallet = EthereumWallet::from(signer);

        // Create provider with signer
        let url_str = self.provider.client().transport().url();
        let url = reqwest::Url::parse(url_str).context("Failed to parse RPC URL")?;

        let provider_with_signer = ProviderBuilder::new().wallet(wallet).on_http(url);

        // Create contract instance with signer
        let contract = DeshareVault::new(self.contract_address, &provider_with_signer);

        // Convert params
        let contract_params: DeshareVault::DeviceParams = params.clone().into();

        tracing::info!(
            "Registering device: device_id={}, device_type={}, partner_code={}, merchant_id={}",
            contract_params.deviceId,
            contract_params.deviceType,
            contract_params.partnerCode,
            contract_params.merchantId
        );

        // Call registerDevice
        let receipt = contract
            .registerDevice(contract_params)
            .send()
            .await
            .context("Failed to send device registration transaction")?
            .get_receipt()
            .await
            .context("Failed to get transaction receipt")?;

        let tx_hash = receipt.transaction_hash;

        tracing::info!(
            "Device registered successfully: device_id={}, tx_hash=0x{}",
            params.device_id,
            hex::encode(tx_hash)
        );

        Ok(tx_hash)
    }

    /// Submit a transaction batch to the blockchain
    pub async fn upload_transaction_batch(
        &self,
        params: TransactionBatchParams,
        private_key: &str,
    ) -> Result<TxHash> {
        tracing::debug!("Starting upload_transaction_batch");

        // Parse private key
        tracing::debug!("Parsing private key (length: {})", private_key.len());
        let signer = PrivateKeySigner::from_str(private_key)
            .context("Invalid private key format")?;
        tracing::debug!("Private key parsed successfully, signer address: {}", signer.address());

        // Create wallet
        tracing::debug!("Creating Ethereum wallet");
        let wallet = EthereumWallet::from(signer);
        tracing::debug!("Wallet created");

        // Create provider with signer
        // Parse URL from the existing provider
        let url_str = self.provider.client().transport().url();
        tracing::debug!("RPC URL from provider: {}", url_str);

        let url = reqwest::Url::parse(url_str).context("Failed to parse RPC URL")?;
        tracing::debug!("URL parsed successfully");

        tracing::debug!("Creating provider with signer and fillers");
        let provider_with_signer = ProviderBuilder::new()
            .with_recommended_fillers()
            .wallet(wallet)
            .on_http(url);
        tracing::debug!("Provider with signer and fillers created");

        // Create contract instance with signer
        tracing::debug!("Creating contract instance at {}", self.contract_address);
        let contract = DeshareVault::new(self.contract_address, &provider_with_signer);
        tracing::debug!("Contract instance created");

        // Convert params
        let contract_params: DeshareVault::UploadBatchParams = params.into();

        tracing::info!(
            "Submitting transaction batch: device_id={}, order_count={}",
            contract_params.deviceId,
            contract_params.orderCount
        );

        // Call uploadTransactionBatch with gas estimation
        tracing::debug!("Calling contract.uploadTransactionBatch().send()");
        let tx_request = contract.uploadTransactionBatch(contract_params);

        // Send the transaction (Alloy will auto-fill gas parameters)
        let pending_tx = match tx_request.send().await {
            Ok(tx) => {
                tracing::debug!("Transaction sent successfully");
                tx
            }
            Err(e) => {
                tracing::error!("Failed to send transaction: {:?}", e);
                tracing::error!("Error details: {}", e);
                return Err(anyhow::anyhow!("Failed to send transaction: {}", e));
            }
        };

        tracing::info!("Transaction sent, waiting for receipt...");

        let receipt = pending_tx
            .get_receipt()
            .await
            .context("Failed to get transaction receipt")?;

        let tx_hash = receipt.transaction_hash;

        tracing::info!(
            "Transaction submitted successfully: tx_hash=0x{}",
            hex::encode(tx_hash)
        );

        Ok(tx_hash)
    }

    /// Wait for transaction confirmation
    pub async fn wait_for_confirmation(&self, tx_hash: TxHash) -> Result<bool> {
        let receipt = self
            .provider
            .get_transaction_receipt(tx_hash)
            .await
            .context("Failed to get transaction receipt")?;

        match receipt {
            Some(r) => Ok(r.status()),
            None => Ok(false),
        }
    }

    /// Get block number
    pub async fn get_block_number(&self) -> Result<u64> {
        let block_number = self
            .provider
            .get_block_number()
            .await
            .context("Failed to get block number")?;

        Ok(block_number)
    }

    /// Get balance of an address
    pub async fn get_balance(&self, address: Address) -> Result<u128> {
        let balance = self
            .provider
            .get_balance(address)
            .await
            .context("Failed to get balance")?;

        Ok(balance.to::<u128>())
    }

    /// Estimate gas for transaction batch upload
    pub async fn estimate_gas(
        &self,
        params: TransactionBatchParams,
        _from: Address,
    ) -> Result<u128> {
        let contract = DeshareVault::new(self.contract_address, &self.provider);
        let contract_params: DeshareVault::UploadBatchParams = params.into();

        let call_builder = contract.uploadTransactionBatch(contract_params);

        // Get the estimated gas
        let gas = call_builder
            .estimate_gas()
            .await
            .context("Failed to estimate gas")?;

        Ok(gas as u128)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_client_creation() {
        let rpc_url = "https://opbnb-mainnet.core.chainstack.com/test";
        let contract_address = "0x1234567890123456789012345678901234567890";

        let client = BlockchainClient::new(rpc_url, contract_address);
        assert!(client.is_ok());
    }

    #[test]
    fn test_invalid_contract_address() {
        let rpc_url = "https://opbnb-mainnet.core.chainstack.com/test";
        let contract_address = "invalid";

        let client = BlockchainClient::new(rpc_url, contract_address);
        assert!(client.is_err());
    }
}
