# SigmaOS-emergency-shell

> Emergency shell environment manager

Provides the minimal recovery environment used when the normal SigmaOS
userspace fails — a model + CLI for spawning and supervising an emergency
shell with a known-good PATH and config.

## Details

- **Kind:** binary + library (`sigmaos_emergency_shell`, module `emshell`)
- **Language:** Rust
- **Maturity:** Implemented — compiles and passes AAA unit tests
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
sigmaos-emergency-shell --command <cmd> [--help]
```

## What's next

Hardware and runtime integration — see `COMPONENT.toml`.

## See Also

- [SigmaOS-rescue](https://github.com/AaryanSinghChauhan09/SigmaOS-rescue)
- [SigmaOS-ISO](https://github.com/AaryanSinghChauhan09/SigmaOS-ISO) —
  recovery images
