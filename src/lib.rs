//! SigmaOS DHCP client.

#![forbid(unsafe_code)]

use std::collections::BTreeMap;
use std::fmt;

#[derive(Debug)]
pub enum DhcpError {
    InvalidLease(String),
}

impl fmt::Display for DhcpError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidLease(e) => write!(f, "invalid lease: {e}"),
        }
    }
}

impl std::error::Error for DhcpError {}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DhcpLease {
    pub ip: String,
    pub mac: String,
    pub hostname: String,
    pub expires: u64,
}

#[derive(Debug, Clone, Default, serde::Serialize, serde::Deserialize)]
pub struct DhcpConfig {
    pub enabled: bool,
    pub leases: BTreeMap<String, DhcpLease>,
}

impl DhcpConfig {
    pub fn new() -> Self {
        Self {
            enabled: true,
            leases: BTreeMap::new(),
        }
    }

    pub fn add_lease(&mut self, lease: DhcpLease) -> Result<(), DhcpError> {
        if lease.ip.is_empty() {
            return Err(DhcpError::InvalidLease("ip empty".into()));
        }
        self.leases.insert(lease.ip.clone(), lease);
        Ok(())
    }

    pub fn list_leases(&self) -> Vec<&DhcpLease> {
        self.leases.values().collect()
    }

    pub fn to_json(&self) -> Result<String, serde_json::Error> {
        serde_json::to_string_pretty(self)
    }

    pub fn from_json(s: &str) -> Result<Self, serde_json::Error> {
        serde_json::from_str(s)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_add_lease() {
        let mut cfg = DhcpConfig::new();
        cfg.add_lease(DhcpLease {
            ip: "192.168.1.100".to_string(),
            mac: "AA:BB:CC:DD:EE:FF".to_string(),
            hostname: "sigmaos".to_string(),
            expires: 0,
        })
        .unwrap();
        assert_eq!(cfg.list_leases().len(), 1);
    }
}

// Additional engine modules
pub mod sigmadhcp;
