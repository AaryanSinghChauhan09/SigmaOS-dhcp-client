# SigmaOS-dhcp-client

DHCP client — lease management with JSON state persistence

**Status:** Implemented · stability `beta` · rust · GPL-3.0-or-later

## Component Contract

- **Provides:** `dhcp_lease_management`
- **Depends on:** none declared
- **Test evidence:** `cargo test: 1 passed; cargo build/clippy/fmt clean`
- **Next milestone:** Hardware and runtime integration

## Modules

- `sigmadhcp`

## Overview

> DHCP client — lease management with JSON state persistence

Obtains and manages DHCP leases for SigmaOS interfaces: DISCOVER/OFFER/
REQUEST/ACK handling, lease renewal, and persistent lease state.

## Details

- **Kind:** binary + library (`sigmaos-dhcp-client`, module `sigmadhcp`)
- **Language:** Rust
- **Maturity:** Implemented — `cargo test` green; build/clippy/fmt clean
- **License:** GPL-3.0-or-later

## Build & Test

```sh
cargo build --release
cargo test
cargo clippy -- -D warnings
cargo fmt --check
```

## Usage

```sh
sigmaos-dhcp-client <command> [interface]
# commands: list / add / enable / disable / path
```

Lease state persists as JSON; `src/sigmadhcp.rs` holds the protocol
implementation.

## What's next

Hardware and runtime integration — see `COMPONENT.toml`.

## See Also

- [SigmaOS-network-config](https://github.com/AaryanSinghChauhan09/SigmaOS-network-config)
- [SigmaOS-network](https://github.com/AaryanSinghChauhan09/SigmaOS-network)

## Links

- [Repository](https://github.com/AaryanSinghChauhan09/SigmaOS-dhcp-client)
- [README](../README.md) · [AGENTS](../AGENTS.md) · [COMPONENT.toml](../COMPONENT.toml)
- [SigmaOS Fleet Registry](https://github.com/AaryanSinghChauhan09/SigmaOS)
- [SigmaOS Documentation](https://github.com/AaryanSinghChauhan09/SigmaOS/wiki)
