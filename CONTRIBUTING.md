# Contributing to soroban-inspector

Thanks for your interest in contributing. This is an open source tool built for the Stellar/Soroban ecosystem — contributions of all kinds are welcome.

## Getting started

```bash
git clone https://github.com/Soroban-Inspector/soroban-inspector
cd soroban-inspector
cargo build
cargo test
```

## Before submitting a PR

Run the full check suite locally:

```bash
cargo fmt --check     # formatting
cargo clippy -- -D warnings  # lints
cargo test            # tests
```

Fix any issues before opening a PR — the CI will catch them otherwise.

## What to work on

Check the [open issues](https://github.com/your-username/soroban-inspector/issues) or the roadmap in the README. Good first contributions:

- Adding test cases for edge cases in `src/tests.rs`
- Improving storage key extraction heuristics in `src/storage.rs`
- Improving cross-contract symbol detection in `src/crosscontract.rs`
- Adding new output formats or improving the text reporter in `src/report.rs`

## Code structure

| File | Purpose |
|---|---|
| `src/main.rs` | CLI entrypoint, argument parsing |
| `src/wasm.rs` | WASM binary parsing, ties all analysis together |
| `src/spec.rs` | Types representing a contract's ABI |
| `src/diff.rs` | Diff engine and risk assessment |
| `src/storage.rs` | Storage key compatibility analysis |
| `src/crosscontract.rs` | Cross-contract call detection |
| `src/report.rs` | Text and JSON output formatting |
| `src/tests.rs` | Unit tests |

## Commit style

Use clear, imperative commit messages: `Add storage tier change detection`, `Fix clippy warning in wasm.rs`.

## License

By contributing, you agree your work will be licensed under the MIT License.
