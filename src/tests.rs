/// Unit tests for diff logic and spec parsing.
/// These test the core diff engine directly without needing compiled WASM.
#[cfg(test)]
mod tests {
    use crate::crosscontract::CrossContractAnalysis;
    use crate::diff::{diff_contracts, RiskLevel};
    use crate::spec::{
        ContractEvent, ContractFunction, ContractSpec, ContractType, FunctionParam, TypeKind,
    };
    use crate::storage::StorageAnalysis;
    use crate::wasm::ParsedContract;

    fn make_contract(spec: ContractSpec) -> ParsedContract {
        ParsedContract {
            spec,
            storage: StorageAnalysis::empty(),
            cross_contract: CrossContractAnalysis::empty(),
            wasm_size: 1024,
            export_count: 3,
            import_count: 5,
        }
    }

    fn func(name: &str, inputs: &[(&str, &str)], outputs: &[&str]) -> ContractFunction {
        ContractFunction {
            name: name.to_string(),
            inputs: inputs
                .iter()
                .map(|(n, t)| FunctionParam {
                    name: n.to_string(),
                    type_name: t.to_string(),
                })
                .collect(),
            outputs: outputs.iter().map(|s| s.to_string()).collect(),
        }
    }

    // ── Function diff tests ───────────────────────────────────────────────────

    #[test]
    fn test_no_changes_is_safe() {
        let spec = ContractSpec {
            functions: vec![func("increment", &[("env", "Env")], &["u32"])],
            types: vec![],
            events: vec![],
        };
        let old = make_contract(spec.clone());
        let new = make_contract(spec);
        let result = diff_contracts(&old, &new);
        assert_eq!(result.risk, RiskLevel::Safe);
        assert!(result.risk_reasons.is_empty());
    }

    #[test]
    fn test_added_function_is_safe() {
        let old = make_contract(ContractSpec {
            functions: vec![func("get", &[], &["u32"])],
            types: vec![],
            events: vec![],
        });
        let new = make_contract(ContractSpec {
            functions: vec![
                func("get", &[], &["u32"]),
                func("set", &[("value", "u32")], &[]),
            ],
            types: vec![],
            events: vec![],
        });
        let result = diff_contracts(&old, &new);
        assert_eq!(result.risk, RiskLevel::Safe);
        assert_eq!(result.functions.added.len(), 1);
        assert_eq!(result.functions.added[0].name, "set");
    }

    #[test]
    fn test_removed_function_is_breaking() {
        let old = make_contract(ContractSpec {
            functions: vec![
                func("get", &[], &["u32"]),
                func("reset", &[("admin", "Address")], &[]),
            ],
            types: vec![],
            events: vec![],
        });
        let new = make_contract(ContractSpec {
            functions: vec![func("get", &[], &["u32"])],
            types: vec![],
            events: vec![],
        });
        let result = diff_contracts(&old, &new);
        assert_eq!(result.risk, RiskLevel::Breaking);
        assert_eq!(result.functions.removed.len(), 1);
        assert!(result
            .risk_reasons
            .iter()
            .any(|r| r.contains("reset") && r.starts_with("BREAKING")));
    }

    #[test]
    fn test_input_signature_change_is_breaking() {
        let old = make_contract(ContractSpec {
            functions: vec![func("increment", &[("user", "Address")], &["u32"])],
            types: vec![],
            events: vec![],
        });
        let new = make_contract(ContractSpec {
            // removed `user` param
            functions: vec![func("increment", &[], &["u32"])],
            types: vec![],
            events: vec![],
        });
        let result = diff_contracts(&old, &new);
        assert_eq!(result.risk, RiskLevel::Breaking);
        assert!(result
            .risk_reasons
            .iter()
            .any(|r| r.contains("increment") && r.contains("input signature")));
    }

    #[test]
    fn test_output_type_change_is_breaking() {
        let old = make_contract(ContractSpec {
            functions: vec![func("get", &[], &["u32"])],
            types: vec![],
            events: vec![],
        });
        let new = make_contract(ContractSpec {
            functions: vec![func("get", &[], &["u64"])],
            types: vec![],
            events: vec![],
        });
        let result = diff_contracts(&old, &new);
        assert_eq!(result.risk, RiskLevel::Breaking);
        assert!(result
            .risk_reasons
            .iter()
            .any(|r| r.contains("return type")));
    }

    // ── Type diff tests ───────────────────────────────────────────────────────

    #[test]
    fn test_type_change_is_review() {
        let old_type = ContractType {
            name: "UserProfile".to_string(),
            kind: TypeKind::Struct {
                fields: vec![FunctionParam {
                    name: "owner".to_string(),
                    type_name: "Address".to_string(),
                }],
            },
        };
        let new_type = ContractType {
            name: "UserProfile".to_string(),
            kind: TypeKind::Struct {
                fields: vec![
                    FunctionParam {
                        name: "owner".to_string(),
                        type_name: "Address".to_string(),
                    },
                    FunctionParam {
                        name: "score".to_string(),
                        type_name: "u32".to_string(),
                    },
                ],
            },
        };
        let old = make_contract(ContractSpec {
            functions: vec![],
            types: vec![old_type],
            events: vec![],
        });
        let new = make_contract(ContractSpec {
            functions: vec![],
            types: vec![new_type],
            events: vec![],
        });
        let result = diff_contracts(&old, &new);
        assert_eq!(result.risk, RiskLevel::Review);
        assert!(result
            .risk_reasons
            .iter()
            .any(|r| r.contains("UserProfile")));
    }

    #[test]
    fn test_removed_type_is_review() {
        let old = make_contract(ContractSpec {
            functions: vec![],
            types: vec![ContractType {
                name: "OldType".to_string(),
                kind: TypeKind::Other,
            }],
            events: vec![],
        });
        let new = make_contract(ContractSpec {
            functions: vec![],
            types: vec![],
            events: vec![],
        });
        let result = diff_contracts(&old, &new);
        assert_eq!(result.risk, RiskLevel::Review);
    }

    // ── Event diff tests ──────────────────────────────────────────────────────

    #[test]
    fn test_removed_event_is_review() {
        let event = ContractEvent {
            name: "Transfer".to_string(),
            topics: vec![],
            data_type: None,
        };
        let old = make_contract(ContractSpec {
            functions: vec![],
            types: vec![],
            events: vec![event],
        });
        let new = make_contract(ContractSpec {
            functions: vec![],
            types: vec![],
            events: vec![],
        });
        let result = diff_contracts(&old, &new);
        assert_eq!(result.risk, RiskLevel::Review);
        assert!(result
            .risk_reasons
            .iter()
            .any(|r| r.contains("Transfer") && r.contains("removed")));
    }

    // ── Storage diff tests ────────────────────────────────────────────────────

    #[test]
    fn test_removed_storage_key_is_breaking() {
        use crate::storage::{diff_storage, StorageAnalysis, StorageKey, StorageTier};

        let old_storage = StorageAnalysis {
            keys: vec![StorageKey {
                key: "count".to_string(),
                tier: StorageTier::Persistent,
                is_written: true,
            }],
            storage_imports: vec!["ledger_put_persistent".to_string()],
            uses_persistent: true,
            uses_temporary: false,
            uses_instance: false,
        };
        let new_storage = StorageAnalysis {
            keys: vec![],
            storage_imports: vec![],
            uses_persistent: false,
            uses_temporary: false,
            uses_instance: false,
        };
        let diff = diff_storage(&old_storage, &new_storage);
        assert!(!diff.issues.is_empty());
        assert!(diff
            .issues
            .iter()
            .any(|i| i.starts_with("BREAKING") && i.contains("count")));
    }

    #[test]
    fn test_storage_tier_change_is_breaking() {
        use crate::storage::{diff_storage, StorageAnalysis, StorageKey, StorageTier};

        let key_persistent = StorageKey {
            key: "balance".to_string(),
            tier: StorageTier::Persistent,
            is_written: true,
        };
        let key_temporary = StorageKey {
            key: "balance".to_string(),
            tier: StorageTier::Temporary,
            is_written: true,
        };
        let old_storage = StorageAnalysis {
            keys: vec![key_persistent],
            storage_imports: vec![],
            uses_persistent: true,
            uses_temporary: false,
            uses_instance: false,
        };
        let new_storage = StorageAnalysis {
            keys: vec![key_temporary],
            storage_imports: vec![],
            uses_persistent: false,
            uses_temporary: true,
            uses_instance: false,
        };
        let diff = diff_storage(&old_storage, &new_storage);
        assert!(diff
            .issues
            .iter()
            .any(|i| i.contains("balance") && i.contains("BREAKING")));
    }

    // ── Cross-contract diff tests ─────────────────────────────────────────────

    #[test]
    fn test_removed_cross_contract_call_is_review() {
        use crate::crosscontract::{diff_cross_contract, CrossContractAnalysis};

        let old_cc = CrossContractAnalysis {
            makes_cross_contract_calls: true,
            call_imports: vec!["call_contract".to_string()],
            called_function_names: vec!["transfer".to_string()],
        };
        let new_cc = CrossContractAnalysis {
            makes_cross_contract_calls: true,
            call_imports: vec!["call_contract".to_string()],
            called_function_names: vec![],
        };
        let diff = diff_cross_contract(&old_cc, &new_cc);
        assert_eq!(diff.removed_calls, vec!["transfer"]);
        assert!(!diff.issues.is_empty());
    }

    // ── RiskLevel display ─────────────────────────────────────────────────────

    #[test]
    fn test_risk_level_display() {
        assert_eq!(RiskLevel::Safe.to_string(), "SAFE");
        assert_eq!(RiskLevel::Review.to_string(), "REVIEW");
        assert_eq!(RiskLevel::Breaking.to_string(), "BREAKING");
    }

    // ── Multiple issues combine correctly ─────────────────────────────────────

    #[test]
    fn test_multiple_breaking_issues_reported() {
        let old = make_contract(ContractSpec {
            functions: vec![
                func("a", &[("x", "u32")], &["u32"]),
                func("b", &[], &[]),
                func("c", &[], &["bool"]),
            ],
            types: vec![],
            events: vec![],
        });
        let new = make_contract(ContractSpec {
            functions: vec![
                func("a", &[], &["u32"]), // input changed
                // b removed
                func("c", &[], &["u64"]), // output changed
            ],
            types: vec![],
            events: vec![],
        });
        let result = diff_contracts(&old, &new);
        assert_eq!(result.risk, RiskLevel::Breaking);
        let breaking: Vec<_> = result
            .risk_reasons
            .iter()
            .filter(|r| r.starts_with("BREAKING"))
            .collect();
        assert!(
            breaking.len() >= 3,
            "expected at least 3 breaking issues, got {}",
            breaking.len()
        );
    }
}
