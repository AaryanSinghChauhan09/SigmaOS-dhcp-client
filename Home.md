# SigmaOS-dhcp-client

> Part of [SigmaOS](https://github.com/AaryanSinghChauhan09) — a modular, rolling-release operating system.

## Overview

SigmaOS DHCP client — a lightweight DHCP lease management tool with JSON state persistence. Provides add/list/enable/disable/path commands for managing DHCP leases on SigmaOS systems.

## Commands

| Command | Description |
|---------|-------------|
| `sigmaos-dhcp-client add <ip> <mac> <hostname> <expires>` | Add a new DHCP lease |
| `sigmaos-dhcp-client list` | List all stored DHCP leases |
| `sigmaos-dhcp-client enable` | Enable DHCP client |
| `sigmaos-dhcp-client disable` | Disable DHCP client |
| `sigmaos-dhcp-client path` | Show state file path |

## State Persistence

Lease state is persisted as JSON under `$XDG_STATE_HOME/sigmaos/dhcp.json` (or `/var/lib/sigmaos/dhcp.json` as fallback).

## Library API

```rust
use sigmaos_dhcp_client::*;

let mut cfg = DhcpConfig::new();
cfg.add_lease(DhcpLease {
    ip: "192.168.1.100".to_string(),
    mac: "AA:BB:CC:DD:EE:FF".to_string(),
    hostname: "sigmaos".to_string(),
    expires: 0,
}).unwrap();

for lease in cfg.list_leases() {
    println!("{} -> {}", lease.ip, lease.hostname);
}

let json = cfg.to_json()?;
let restored = DhcpConfig::from_json(&json)?;
```

## Build & Test

```sh
cargo build
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## License

GPL-3.0-or-later

## See Also

- [SigmaOS Home](https://github.com/AaryanSinghChauhan09/Sigma)
- [SigmaOS-network-manager](https://github.com/AaryanSinghChauhan09/SigmaOS-network-manager)
