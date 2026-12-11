# Ruko

**Stops your payment before it reaches a scammer.**

Ruko is a Stellar (Soroban) project with two parts:

- **Scam-address Registry**: an on-chain list of known scam addresses.
- **Guard**: a smart-wallet check that looks up the Registry and blocks, holds, or stops a payment headed to a listed address.

Status: early setup, Stellar **testnet** only.

## Layout

```
contracts/        Soroban smart contracts: hello-world, registry, guard, wallet
docs/             Plans and notes (registry-plan.md, guard-notes.md)
Cargo.toml        Rust workspace
```

## Build and test

```bash
stellar contract build
cargo test
```

Requires Rust with the `wasm32v1-none` target and `stellar-cli`.
