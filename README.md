# SigmaOS-emergency-shell

SigmaOS minimal rescue shell — a stripped emergency environment for recovery when the full desktop cannot start.

- **Category:** System
- **Engine:** recovery
- **Language:** Rust

## Usage

```sh
sigmaos-emergency-shell
```

Provides the minimal toolset and shell environment used from initramfs/rescue contexts.

## Build & Test

```sh
cargo build
cargo test
```

Tests follow AAA pattern (`tests/integration_test.rs`).

Part of the SigmaOS multi-repository component ecosystem.

## See Also

- [SigmaOS](https://github.com/AaryanSinghChauhan09/SigmaOS) — fleet connector and registry
