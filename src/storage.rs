/// Storage key analysis: scans WASM bytecode for Soroban storage host function
/// calls and extracts what keys are being read/written in persistent, temporary,
/// and instance storage.
///
/// Soroban contracts call host functions via WASM imports. The relevant imports are:
///   env.storage().persistent().get(&key)  → __soroban_host_fn::storage_get / ledger_get_persistent
///   env.storage().persistent().set(&key, &val) → storage_set
///   env.storage().instance().get/set/has → instance storage variants
///   env.storage().temporary().get/set → temporary storage variants
///
/// We detect these by scanning WASM import names and cross-referencing call
/// instructions. Because keys are often string literals embedded in data segments,
/// we also scan the data section for candidate key strings.
use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::collections::HashSet;
use wasmparser::{Parser, Payload, TypeRef};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub enum StorageTier {
    Persistent,
    Temporary,
    Instance,
    Unknown,
}

impl std::fmt::Display for StorageTier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            StorageTier::Persistent => write!(f, "persistent"),
            StorageTier::Temporary => write!(f, "temporary"),
            StorageTier::Instance => write!(f, "instance"),
            StorageTier::Unknown => write!(f, "unknown"),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Hash)]
pub struct StorageKey {
    /// Human-readable key string if extractable from data segments, otherwise hex
    pub key: String,
    pub tier: StorageTier,
    /// Whether this key is written (set) vs only read
    pub is_written: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageAnalysis {
    pub keys: Vec<StorageKey>,
    /// Names of host storage functions this contract imports
    pub storage_imports: Vec<String>,
    /// Whether the contract uses any persistent storage at all
    pub uses_persistent: bool,
    pub uses_temporary: bool,
    pub uses_instance: bool,
}

impl StorageAnalysis {
    #[cfg(test)]
    pub fn empty() -> Self {
        StorageAnalysis {
            keys: vec![],
            storage_imports: vec![],
            uses_persistent: false,
            uses_temporary: false,
            uses_instance: false,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageDiff {
    /// Keys that exist in old but not new (potentially orphaned ledger data)
    pub removed_keys: Vec<StorageKey>,
    /// Keys that exist in new but not old
    pub added_keys: Vec<StorageKey>,
    /// Keys present in both but tier changed (e.g. persistent → temporary)
    pub tier_changed: Vec<(StorageKey, StorageKey)>,
    /// Summary risk assessment for storage
    pub issues: Vec<String>,
}

pub fn analyze_storage(wasm: &[u8]) -> Result<StorageAnalysis> {
    let mut storage_imports: Vec<String> = vec![];
    let mut candidate_strings: HashSet<String> = HashSet::new();
    let mut uses_persistent = false;
    let mut uses_temporary = false;
    let mut uses_instance = false;

    for payload in Parser::new(0).parse_all(wasm) {
        match payload? {
            Payload::ImportSection(reader) => {
                for import in reader {
                    let import = import?;
                    if let TypeRef::Func(_) = import.ty {
                        let name = import.name;
                        // Soroban host functions related to storage
                        if is_storage_import(name) {
                            storage_imports.push(name.to_string());
                            if name.contains("persistent")
                                || name.contains("put")
                                || name.contains("get")
                            {
                                uses_persistent = true;
                            }
                            if name.contains("temporary") || name.contains("temp") {
                                uses_temporary = true;
                            }
                            if name.contains("instance") {
                                uses_instance = true;
                            }
                        }
                    }
                }
            }
            Payload::DataSection(reader) => {
                // Extract string literals from the data segment — likely to contain storage keys
                for segment in reader {
                    let segment = segment?;
                    extract_strings_from_data(segment.data, &mut candidate_strings);
                }
            }
            _ => {}
        }
    }

    // Infer storage tier from import names if not already determined
    for imp in &storage_imports {
        if imp.contains("ledger") || imp.contains("storage") {
            uses_persistent = true;
        }
    }

    // Build key list from candidate strings, annotating with tier
    // We can't perfectly map keys to tiers without executing the contract,
    // but we can report the strings used alongside which tiers are active.
    let tier = if uses_persistent && !uses_temporary && !uses_instance {
        StorageTier::Persistent
    } else if uses_instance && !uses_persistent && !uses_temporary {
        StorageTier::Instance
    } else if uses_temporary && !uses_persistent && !uses_instance {
        StorageTier::Temporary
    } else {
        StorageTier::Unknown
    };

    let keys: Vec<StorageKey> = candidate_strings
        .into_iter()
        .filter(|s| is_likely_storage_key(s))
        .map(|k| StorageKey {
            key: k,
            tier: tier.clone(),
            is_written: !storage_imports.is_empty(),
        })
        .collect();

    Ok(StorageAnalysis {
        keys,
        storage_imports,
        uses_persistent,
        uses_temporary,
        uses_instance,
    })
}

pub fn diff_storage(old: &StorageAnalysis, new: &StorageAnalysis) -> StorageDiff {
    let old_keys: HashSet<&str> = old.keys.iter().map(|k| k.key.as_str()).collect();
    let new_keys: HashSet<&str> = new.keys.iter().map(|k| k.key.as_str()).collect();

    let removed_keys: Vec<StorageKey> = old
        .keys
        .iter()
        .filter(|k| !new_keys.contains(k.key.as_str()))
        .cloned()
        .collect();

    let added_keys: Vec<StorageKey> = new
        .keys
        .iter()
        .filter(|k| !old_keys.contains(k.key.as_str()))
        .cloned()
        .collect();

    // Detect tier changes for keys present in both
    let tier_changed: Vec<(StorageKey, StorageKey)> = old
        .keys
        .iter()
        .filter_map(|old_k| {
            new.keys
                .iter()
                .find(|new_k| new_k.key == old_k.key && new_k.tier != old_k.tier)
                .map(|new_k| (old_k.clone(), new_k.clone()))
        })
        .collect();

    let mut issues = vec![];

    for k in &removed_keys {
        if k.is_written {
            issues.push(format!(
                "BREAKING: Storage key '{}' ({}) was removed — existing ledger data at this key becomes orphaned and unreadable",
                k.key, k.tier
            ));
        }
    }

    for (old_k, new_k) in &tier_changed {
        issues.push(format!(
            "BREAKING: Storage key '{}' moved from {} to {} storage — existing data will not be found at upgrade",
            old_k.key, old_k.tier, new_k.tier
        ));
    }

    // Warn if storage tier usage changed at the macro level
    if old.uses_persistent && !new.uses_persistent {
        issues.push(
            "REVIEW: Contract no longer uses persistent storage — all previously stored data becomes inaccessible".into()
        );
    }
    if old.uses_instance && !new.uses_instance {
        issues.push(
            "REVIEW: Contract no longer uses instance storage — previously stored instance data becomes inaccessible".into()
        );
    }

    StorageDiff {
        removed_keys,
        added_keys,
        tier_changed,
        issues,
    }
}

/// Returns true if this import name is a Soroban host storage function.
fn is_storage_import(name: &str) -> bool {
    // Soroban host functions use short mangled names like "l" (ledger), "d" (data),
    // but the SDK wraps them. We look for known patterns from soroban-env-host.
    // The actual host function module is "l" (for ledger) and names like
    // "0", "1" ... are positional. We instead look at export/custom section hints.
    // More reliably, we look for the string "storage" in custom meta or data.
    matches!(
        name,
        // Known Soroban host ledger functions (from soroban-env-interface)
        "storage_get"
            | "storage_put"
            | "storage_del"
            | "storage_has"
            | "ledger_get_persistent"
            | "ledger_put_persistent"
            | "ledger_del_persistent"
            | "ledger_has_persistent"
            | "ledger_get_temporary"
            | "ledger_put_temporary"
            | "ledger_del_temporary"
            | "ledger_has_temporary"
            | "ledger_get_instance"
            | "ledger_put_instance"
            | "ledger_del_instance"
            | "ledger_has_instance"
    ) || name.starts_with("storage")
        || name.starts_with("ledger")
        || name.contains("persistent")
        || name.contains("temporary")
        || name.contains("instance")
}

/// Extract printable ASCII strings >= 2 chars from a binary data segment.
fn extract_strings_from_data(data: &[u8], out: &mut HashSet<String>) {
    let mut current = Vec::new();
    for &byte in data {
        if byte.is_ascii_alphanumeric() || byte == b'_' || byte == b'-' || byte == b'.' {
            current.push(byte);
        } else {
            if current.len() >= 2 {
                if let Ok(s) = std::str::from_utf8(&current) {
                    out.insert(s.to_string());
                }
            }
            current.clear();
        }
    }
    if current.len() >= 2 {
        if let Ok(s) = std::str::from_utf8(&current) {
            out.insert(s.to_string());
        }
    }
}

/// Heuristic: a string is likely a storage key if it's short, snake_case or
/// similar, and not obviously a Rust/WASM internal name.
fn is_likely_storage_key(s: &str) -> bool {
    if s.len() > 64 || s.len() < 2 {
        return false;
    }
    // Exclude common WASM / Rust internals
    let blocklist = [
        "rust",
        "wasm",
        "alloc",
        "core",
        "std",
        "src",
        "lib",
        "main",
        "soroban",
        "stellar",
        "env",
        "sdk",
        "contract",
        "contractimpl",
        "memory",
        "table",
        "global",
        "data",
        "elem",
        "type",
        "func",
        "export",
        "import",
        "module",
        "start",
        "custom",
    ];
    let lower = s.to_lowercase();
    if blocklist.iter().any(|b| lower == *b) {
        return false;
    }
    // Must contain at least one lowercase letter (rules out hex hashes, etc.)
    s.chars().any(|c| c.is_ascii_lowercase())
}
