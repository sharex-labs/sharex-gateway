use anyhow::{Context, Result};
use std::{collections::HashMap, fs, path::Path};

/// Registry mapping device IDs to deterministic derivation indices
pub struct DeviceRegistry {
    mapping: HashMap<String, u32>,
}

impl DeviceRegistry {
    /// Load registry from CSV file (one device ID per line, no headers)
    pub fn from_csv<P: AsRef<Path>>(path: P) -> Result<Self> {
        let content = fs::read_to_string(&path)
            .with_context(|| format!("Failed to read device registry at {:?}", path.as_ref()))?;

        let mut mapping = HashMap::new();

        for (index, raw_line) in content.lines().enumerate() {
            let device_id = raw_line.trim();

            if device_id.is_empty() {
                continue;
            }

            if mapping.contains_key(device_id) {
                anyhow::bail!("Duplicate device id '{}' in registry", device_id);
            }

            mapping.insert(device_id.to_string(), index as u32);
        }

        if mapping.is_empty() {
            anyhow::bail!("Device registry at {:?} is empty", path.as_ref());
        }

        Ok(Self { mapping })
    }

    /// Resolve the deterministic derivation index for a device id
    pub fn index_for(&self, device_id: &str) -> Option<u32> {
        self.mapping.get(device_id).copied()
    }

    /// Total number of devices defined in registry
    pub fn len(&self) -> usize {
        self.mapping.len()
    }

    /// Check if the registry is empty
    pub fn is_empty(&self) -> bool {
        self.mapping.is_empty()
    }

    /// Iterate over all registered devices and their indices
    pub fn iter(&self) -> impl Iterator<Item = (&String, &u32)> {
        self.mapping.iter()
    }
}
