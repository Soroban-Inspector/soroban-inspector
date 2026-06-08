/// Cross-contract call analysis: detects when a contract invokes other contracts
/// via `env.invoke_contract` and extracts the function names being called.
///
/// In compiled Soroban WASM, cross-contract calls go through the host function
/// `call_contract` (or similar). The function name argument is passed as a
/// Symbol, which gets embedded as a short string literal in the data section.
///
/// We combine two signals:
///   1. Whether the contract imports any cross-contract host functions
///   2. Short symbol-like strings in the data section (likely function names
///      passed to invoke_contract)
///
/// This gives us a best-effort list of "this contract calls function X on
/// another contract". When upgrading, if X is removed or renamed in the new
/// version, downstream callers of the old contract may break.
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use wasmparser::{Parser, Payload, TypeRef};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossContractAnalysis {
    /// Whether the contract imports cross-contract call host functions
    pub makes_cross_contract_calls: bool,
    /// Host function names imported that enable cross-contract calls
    pub call_imports: Vec<String>,
    /// Candidate function names this contract calls on other contracts
    /// (extracted from Symbol literals in the data section)
    pub called_function_names: Vec<String>,
}

impl CrossContractAnalysis {
    #[cfg(test)]
    pub fn empty() -> Self {
        CrossContractAnalysis {
            makes_cross_contract_calls: false,
            call_imports: vec![],
            called_function_names: vec![],
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CrossContractDiff {
    /// Function names that were called in old but are no longer in new
    /// (the new version stopped calling them — may be intentional or a regression)
    pub removed_calls: Vec<String>,
    /// Function names only called in new
    pub added_calls: Vec<String>,
    pub issues: Vec<String>,
}

pub fn analyze_cross_contract(wasm: &[u8]) -> Result<CrossContractAnalysis> {
    let mut call_imports: Vec<String> = vec![];
    let mut candidate_symbols: HashSet<String> = HashSet::new();
    let mut makes_cross_contract_calls = false;

    for payload in Parser::new(0).parse_all(wasm) {
        match payload? {
            Payload::ImportSection(reader) => {
                for import in reader {
                    let import = import?;
                    if let TypeRef::Func(_) = import.ty {
                        if is_cross_contract_import(import.name) {
                            call_imports.push(import.name.to_string());
                            makes_cross_contract_calls = true;
                        }
                    }
                }
            }
            Payload::DataSection(reader) => {
                for segment in reader {
                    let segment = segment?;
                    extract_symbol_candidates(segment.data, &mut candidate_symbols);
                }
            }
            _ => {}
        }
    }

    // Only report called function names if we actually detected cross-contract imports
    let called_function_names = if makes_cross_contract_calls {
        candidate_symbols
            .into_iter()
            .filter(|s| is_likely_function_symbol(s))
            .collect()
    } else {
        vec![]
    };

    Ok(CrossContractAnalysis {
        makes_cross_contract_calls,
        call_imports,
        called_function_names,
    })
}

pub fn diff_cross_contract(
    old: &CrossContractAnalysis,
    new: &CrossContractAnalysis,
) -> CrossContractDiff {
    let old_calls: HashSet<&str> = old
        .called_function_names
        .iter()
        .map(|s| s.as_str())
        .collect();
    let new_calls: HashSet<&str> = new
        .called_function_names
        .iter()
        .map(|s| s.as_str())
        .collect();

    let removed_calls: Vec<String> = old
        .called_function_names
        .iter()
        .filter(|s| !new_calls.contains(s.as_str()))
        .cloned()
        .collect();

    let added_calls: Vec<String> = new
        .called_function_names
        .iter()
        .filter(|s| !old_calls.contains(s.as_str()))
        .cloned()
        .collect();

    let mut issues = vec![];

    // If old made cross-contract calls but new doesn't at all
    if old.makes_cross_contract_calls && !new.makes_cross_contract_calls {
        issues.push(
            "REVIEW: Contract no longer makes cross-contract calls — verify this is intentional"
                .into(),
        );
    }

    for name in &removed_calls {
        issues.push(format!(
            "REVIEW: Cross-contract call to '{}' was removed in new version — verify downstream contracts are unaffected",
            name
        ));
    }

    CrossContractDiff {
        removed_calls,
        added_calls,
        issues,
    }
}

fn is_cross_contract_import(name: &str) -> bool {
    // Soroban host function for invoking other contracts
    matches!(
        name,
        "call_contract" | "try_call_contract" | "call" | "try_call" | "invoke_contract"
    ) || name.contains("call_contract")
        || name.contains("invoke_contract")
        || name.contains("try_call")
}

/// Extract short ASCII symbol-like strings from a data segment.
/// Soroban Symbol values are <= 32 chars, alphanumeric + underscore.
fn extract_symbol_candidates(data: &[u8], out: &mut HashSet<String>) {
    let mut current = Vec::new();
    for &byte in data {
        if byte.is_ascii_alphanumeric() || byte == b'_' {
            current.push(byte);
        } else {
            flush_candidate(&current, out);
            current.clear();
        }
    }
    flush_candidate(&current, out);
}

fn flush_candidate(current: &[u8], out: &mut HashSet<String>) {
    if current.len() >= 2 && current.len() <= 32 {
        if let Ok(s) = std::str::from_utf8(current) {
            out.insert(s.to_string());
        }
    }
}

/// A string is a likely function symbol if it's short, has a lowercase letter,
/// and doesn't look like a Rust/WASM internal.
fn is_likely_function_symbol(s: &str) -> bool {
    if s.len() < 2 || s.len() > 32 {
        return false;
    }
    let blocklist = [
        "rust", "wasm", "alloc", "core", "std", "src", "lib", "main", "soroban", "stellar", "env",
        "sdk", "memory", "table", "global", "data", "type", "func", "true", "false", "null",
        "none", "some",
    ];
    let lower = s.to_lowercase();
    if blocklist.iter().any(|b| lower == *b) {
        return false;
    }
    // Must start with a letter and contain at least one lowercase char
    s.starts_with(|c: char| c.is_ascii_alphabetic())
        && s.chars().any(|c| c.is_ascii_lowercase())
        // No digits-only strings
        && !s.chars().all(|c| c.is_ascii_digit())
}
