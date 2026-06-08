# soroban-inspector

A contract diff and upgrade safety tool for [Stellar Soroban](https://stellar.org/soroban) smart contracts.

When you upgrade a deployed Soroban contract, `soroban-inspector` tells you exactly what changed — functions, types, events, storage keys, and cross-contract calls — and whether it's safe to upgrade before you break your users.

```
$ soroban-inspector diff --old v1.wasm --new v2.wasm

═══ soroban-inspector diff ═══

Upgrade Risk: ✘  BREAKING

Issues:
  BREAKING: Function 'reset' was removed — callers (including cross-contract) will fail
  BREAKING: Function 'increment' input signature changed — existing callers will fail
  BREAKING: Storage key 'count' (persistent) was removed — existing ledger data becomes orphaned
  REVIEW: Type 'UserProfile' changed — if used in persistent storage, existing data may be incompatible

Size:
  48.2 KB → 51.7 KB (+3584 bytes)

Functions:
  - reset(admin: Address)
  ~ increment:
    old: increment(user: Address) → u32
    new: increment() → u32
  + transfer(to: Address, amount: u32)

Types:
  ~ UserProfile (schema changed)

Storage Keys:
  - count (persistent)
  + balance (persistent)
```

---

## Install

```bash
cargo install soroban-inspector
```

Or build from source:

```bash
git clone https://github.com/Soroban-Inspector/soroban-inspector
cd soroban-inspector
cargo build --release
# binary at: ./target/release/soroban-inspector
```

---

## Usage

### Diff two contracts

```bash
soroban-inspector diff --old deployed.wasm --new upgrade.wasm
```

JSON output (for tooling/scripting):

```bash
soroban-inspector diff --old deployed.wasm --new upgrade.wasm --format json
```

Fail CI on breaking changes:

```bash
soroban-inspector diff --old deployed.wasm --new upgrade.wasm --exit-code
```

Strict mode — treat REVIEW as BREAKING (zero-tolerance for any change):

```bash
soroban-inspector diff --old deployed.wasm --new upgrade.wasm --strict --exit-code
```

### Inspect a single contract

```bash
soroban-inspector inspect --wasm contract.wasm
```

Outputs the full ABI: functions, types, events, storage tiers in use, and detected cross-contract calls.

---

## What it checks

| Check | Risk level |
|---|---|
| Public function removed | BREAKING |
| Function input signature changed | BREAKING |
| Function return type changed | BREAKING |
| Storage key removed or renamed | BREAKING |
| Storage tier changed (persistent → temporary) | BREAKING |
| Type (struct/enum/union) schema changed | REVIEW |
| Type removed | REVIEW |
| Event schema changed | REVIEW |
| Event removed | REVIEW |
| Cross-contract call removed | REVIEW |
| WASM size delta | info |

---

## CI Integration

### GitHub Actions (direct)

```yaml
- name: Check contract upgrade safety
  run: |
    soroban-inspector diff \
      --old ./deployed/contract.wasm \
      --new ./target/wasm32-unknown-unknown/release/contract.wasm \
      --exit-code
```

### GitHub Actions (using the Action)

```yaml
- name: soroban-inspector
  uses: Soroban-Inspector/soroban-inspector@v1
  with:
    old-wasm: ./deployed/contract.wasm
    new-wasm: ./target/wasm32-unknown-unknown/release/contract.wasm
    fail-on-breaking: true
    strict: false  # set true to block REVIEW-level changes too
```

The action also exposes a `risk` output (`SAFE`, `REVIEW`, or `BREAKING`) for use in downstream steps.

---

## How it works

Soroban contracts embed a `contractspecv0` custom section in their WASM binary containing XDR-encoded metadata for every public function, custom type, and event. `soroban-inspector` decodes this from both WASMs using [`stellar-xdr`](https://crates.io/crates/stellar-xdr) and diffs them.

For storage key analysis, it scans WASM import sections for Soroban host storage functions and data segments for string literals — identifying keys written to persistent, temporary, and instance storage.

For cross-contract call detection, it checks for `call_contract` / `try_call` host imports and extracts Symbol-sized string literals that represent function names passed to `env.invoke_contract`.

---

## Flags reference

| Flag | Description |
|---|---|
| `--exit-code` | Return exit code 1 if risk is BREAKING (or REVIEW in strict mode) |
| `--strict` | Treat REVIEW-level issues as BREAKING |
| `--format json` | Output structured JSON instead of human-readable text |

---

## Roadmap

- [x] ABI diff (functions, types, events)
- [x] Risk scoring (SAFE / REVIEW / BREAKING)
- [x] Storage key compatibility analysis
- [x] Cross-contract call detection
- [x] `--strict` mode
- [x] `--exit-code` CI flag
- [x] JSON output
- [x] GitHub Action
- [ ] `--annotate` flag to output inline comments for use in PR reviews
- [ ] Publish to crates.io

---

## Contributing

Issues and PRs are welcome. This project is part of the Stellar/Soroban open source ecosystem.

## License

MIT
