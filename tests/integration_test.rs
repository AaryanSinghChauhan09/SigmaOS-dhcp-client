// SPDX-License-Identifier: GPL-3.0-or-later
#![forbid(unsafe_code)]

use sigmaos_dhcp_client::{DhcpConfig, DhcpLease};

#[test]
fn dhcp_config_adds_lease_and_roundtrips_json() {
    // Arrange
    let mut cfg = DhcpConfig::new();
    let lease = DhcpLease {
        ip: "192.0.2.10".to_string(),
        mac: "aa:bb:cc:dd:ee:ff".to_string(),
        hostname: "sigmaos".to_string(),
        expires: 3600,
    };

    // Act
    cfg.add_lease(lease).expect("add lease");
    let json = cfg.to_json().expect("serialize");
    let decoded = DhcpConfig::from_json(&json).expect("deserialize");

    // Assert
    assert_eq!(decoded.list_leases().len(), 1);
    assert_eq!(decoded.list_leases()[0].ip, "192.0.2.10");
}
