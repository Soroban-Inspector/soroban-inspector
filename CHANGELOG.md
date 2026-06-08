# Changelog

All notable changes to `soroban-inspector` are documented here.

Format follows [Keep a Changelog](https://keepachangelog.com/en/1.0.0/).
Versioning follows [Semantic Versioning](https://semver.org/spec/v2.0.0.html).

---

## [Unreleased]

## [0.1.0] — 2026-06-08

### Added
- `diff` subcommand: compare two Soroban contract WASMs and report upgrade safety
- `inspect` subcommand: print ABI of a single contract WASM
- ABI diff across public functions, custom types (struct/enum/union), and events
- Risk scoring: `SAFE`, `REVIEW`, `BREAKING` with per-issue explanations
- Storage key compatibility analysis: detects removed/renamed persistent keys and tier changes
- Cross-contract call detection: warns when calls present in old are absent in new
- `--exit-code` flag: non-zero exit on breaking changes for CI integration
- `--strict` flag: treat `REVIEW` issues as `BREAKING`
- `--format json` output for tooling and scripting
- GitHub Action (`action.yml`) with `old-wasm`, `new-wasm`, `strict`, `fail-on-breaking` inputs
- CI workflow with build, test, clippy, and fmt checks
- 13 unit tests covering all risk categories
