# Test Contracts

Two Soroban contracts for testing `soroban-inspector` diff output.

- `src/lib.rs` — v1: `increment(user, env)`, `get`, `reset`
- `contract-v2/src/lib.rs` — v2: breaking changes for demo purposes

## Build

```bash
# v1
cargo build --target wasm32-unknown-unknown --release
# output: target/wasm32-unknown-unknown/release/test_contract.wasm

# v2
cd contract-v2
cargo build --target wasm32-unknown-unknown --release
# output: contract-v2/target/wasm32-unknown-unknown/release/test_contract_v2.wasm
```

## Demo diff

```bash
soroban-inspector diff \
  --old target/wasm32-unknown-unknown/release/test_contract.wasm \
  --new contract-v2/target/wasm32-unknown-unknown/release/test_contract_v2.wasm
```

Expected result: `BREAKING` — removed `reset`, changed `increment` signature.
