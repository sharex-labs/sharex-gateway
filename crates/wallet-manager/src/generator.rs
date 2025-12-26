use alloy::{primitives::Address, signers::local::LocalSigner};
use anyhow::{Context, Result};
use coins_bip32::path::DerivationPath;
use coins_bip39::{English, Mnemonic};
use k256::ecdsa;
use std::str::FromStr;

/// Default BIP-44 derivation path prefix for Ethereum/opBNB
/// m/44'/60'/0'/0 where 60 is the Ethereum coin type
pub const DEFAULT_PATH_PREFIX: &str = "m/44'/60'/0'/0";

/// Wallet record with address and private key
#[derive(Debug, Clone)]
pub struct WalletRecord {
    pub index: u32,
    pub address: Address,
    pub private_key_hex: String, // 0x-prefixed hex
}

/// HD Wallet Generator for device wallets
pub struct WalletGenerator {
    mnemonic: Mnemonic<English>,
}

impl WalletGenerator {
    /// Create a new wallet generator from mnemonic phrase
    pub fn new(mnemonic_phrase: &str) -> Result<Self> {
        let mnemonic = Mnemonic::<English>::new_from_phrase(mnemonic_phrase)
            .context("Invalid mnemonic phrase")?;

        let word_count = mnemonic_phrase.split_whitespace().count();

        if !matches!(word_count, 12 | 24) {
            anyhow::bail!("Mnemonic must contain 12 or 24 words (got {})", word_count);
        }

        tracing::info!("Wallet generator initialized");

        Ok(Self { mnemonic })
    }

    /// Create a new wallet generator with a new random mnemonic
    pub fn new_random(word_count: usize) -> Result<Self> {
        if !matches!(word_count, 12 | 24) {
            anyhow::bail!("Word count must be 12 or 24");
        }

        let mnemonic = Mnemonic::<English>::new_with_count(&mut rand::thread_rng(), word_count)
            .context("Failed to generate mnemonic")?;

        tracing::info!("Generated new random mnemonic with {} words", word_count);

        Ok(Self { mnemonic })
    }

    /// Get the mnemonic phrase
    pub fn mnemonic_phrase(&self) -> String {
        self.mnemonic.to_phrase()
    }

    /// Generate a wallet for a specific derivation index
    pub fn generate_wallet(&self, index: u32) -> Result<WalletRecord> {
        self.derive_wallet(index, None)
    }

    /// Generate a wallet with optional passphrase
    pub fn generate_wallet_with_passphrase(
        &self,
        index: u32,
        passphrase: &str,
    ) -> Result<WalletRecord> {
        self.derive_wallet(index, Some(passphrase))
    }

    /// Internal wallet derivation function
    fn derive_wallet(&self, index: u32, passphrase: Option<&str>) -> Result<WalletRecord> {
        // Construct BIP-44 derivation path: m/44'/60'/0'/0/{index}
        let path = DerivationPath::from_str(&format!("{DEFAULT_PATH_PREFIX}/{index}"))
            .context("Invalid derivation path")?;

        tracing::debug!("Deriving wallet at path: {:?}", path);

        // Derive private key from mnemonic
        let private_key = self
            .mnemonic
            .derive_key(path, passphrase)
            .context("Failed to derive key from mnemonic")?;

        // Create signer from private key
        let signer = LocalSigner::from_signing_key(
            AsRef::<ecdsa::SigningKey>::as_ref(&private_key).to_owned(),
        );

        // Get address
        let address = signer.address();

        // Get private key as hex string with 0x prefix
        let pk_hex = format!("0x{}", hex::encode(signer.to_bytes()));

        tracing::info!("Generated wallet for index {}: address={}", index, address);

        Ok(WalletRecord {
            index,
            address,
            private_key_hex: pk_hex,
        })
    }

    /// Generate multiple wallets in parallel
    pub fn generate_wallets_batch(
        &self,
        start_index: u32,
        count: usize,
    ) -> Result<Vec<WalletRecord>> {
        use rayon::prelude::*;

        let wallets: Result<Vec<_>> = (0..count)
            .into_par_iter()
            .map(|i| self.generate_wallet(start_index + i as u32))
            .collect();

        wallets
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_known_24_word_mnemonic_derives_correct_addresses() -> Result<()> {
        let mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";
        let generator = WalletGenerator::new(mnemonic)?;

        let expected = [
            "0xF278cF59F82eDcf871d630F28EcC8056f25C1cdb",
            "0xf785bD075874b8423D3583728a981399f31e95aA",
            "0x60Af1c6A5D03F9f1B1b74931499bC99E72fF8DA9",
            "0xDF7F9c4b9B9b9580B265DCD892173e9bD90e067F",
            "0xC1080BB846F3B862d04e72EAd4B92A4D47233D98",
        ];

        for (index, expected_addr) in expected.iter().enumerate() {
            let wallet = generator.generate_wallet(index as u32)?;
            assert_eq!(
                wallet.address.to_string(),
                *expected_addr,
                "Address mismatch at index {}",
                index
            );
        }

        Ok(())
    }

    #[test]
    fn test_known_12_word_mnemonic_derives_correct_addresses() -> Result<()> {
        let mnemonic = "test test test test test test test test test test test junk";
        let generator = WalletGenerator::new(mnemonic)?;

        let expected = [
            "0xf39Fd6e51aad88F6F4ce6aB8827279cffFb92266",
            "0x70997970C51812dc3A010C7d01b50e0d17dc79C8",
            "0x3C44CdDdB6a900fa2b585dd299e03d12FA4293BC",
            "0x90F79bf6EB2c4f870365E785982E1f101E93b906",
            "0x15d34AAf54267DB7D7c367839AAf71A00a2C6A65",
        ];

        for (index, expected_addr) in expected.iter().enumerate() {
            let wallet = generator.generate_wallet(index as u32)?;
            assert_eq!(
                wallet.address.to_string(),
                *expected_addr,
                "Address mismatch at index {}",
                index
            );
        }

        Ok(())
    }

    #[test]
    fn test_private_key_format() -> Result<()> {
        let generator = WalletGenerator::new_random(12)?;
        let wallet = generator.generate_wallet(0)?;

        // Check private key format
        assert!(wallet.private_key_hex.starts_with("0x"));
        assert_eq!(wallet.private_key_hex.len(), 66); // 0x + 64 hex chars

        // Verify all characters after 0x are hex
        let hex_part = &wallet.private_key_hex[2..];
        assert!(hex_part.chars().all(|c| c.is_ascii_hexdigit()));

        Ok(())
    }

    #[test]
    fn test_batch_generation() -> Result<()> {
        let generator = WalletGenerator::new_random(24)?;
        let wallets = generator.generate_wallets_batch(0, 10)?;

        assert_eq!(wallets.len(), 10);

        // Verify all wallets are unique
        let mut addresses: Vec<_> = wallets.iter().map(|w| w.address).collect();
        addresses.sort();
        addresses.dedup();
        assert_eq!(addresses.len(), 10, "Duplicate addresses found");

        // Verify indices are correct
        for (i, wallet) in wallets.iter().enumerate() {
            assert_eq!(wallet.index, i as u32);
        }

        Ok(())
    }

    #[test]
    fn test_mnemonic_retrieval() -> Result<()> {
        let original_mnemonic = "abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon art";
        let generator = WalletGenerator::new(original_mnemonic)?;

        assert_eq!(generator.mnemonic_phrase(), original_mnemonic);

        Ok(())
    }

    #[test]
    fn test_12_word_mnemonic_retrieval() -> Result<()> {
        let original_mnemonic = "test test test test test test test test test test test junk";
        let generator = WalletGenerator::new(original_mnemonic)?;

        assert_eq!(generator.mnemonic_phrase(), original_mnemonic);

        Ok(())
    }

    #[test]
    fn test_invalid_mnemonic() {
        let result = WalletGenerator::new("invalid mnemonic phrase");
        assert!(result.is_err());
    }

    #[test]
    fn test_invalid_word_count() {
        let result = WalletGenerator::new_random(15);
        assert!(result.is_err());

        let result = WalletGenerator::new_random(18);
        assert!(result.is_err());

        let result = WalletGenerator::new_random(12);
        assert!(result.is_ok());

        let result = WalletGenerator::new_random(24);
        assert!(result.is_ok());
    }
}
