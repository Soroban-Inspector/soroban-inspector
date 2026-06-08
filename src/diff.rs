use crate::crosscontract::{diff_cross_contract, CrossContractDiff};
/// Compares two parsed contracts and produces a structured diff result
/// with a risk assessment for upgrading old → new.
use crate::spec::{ContractEvent, ContractFunction, ContractType};
use crate::storage::{diff_storage, StorageDiff};
use crate::wasm::ParsedContract;
use serde::{Deserialize, Serialize};

#[derive(Debug, Serialize, Deserialize)]
pub struct DiffResult {
    pub functions: FunctionDiff,
    pub types: TypeDiff,
    pub events: EventDiff,
    pub storage: StorageDiff,
    pub cross_contract: CrossContractDiff,
    pub size_delta: SizeDelta,
    pub risk: RiskLevel,
    pub risk_reasons: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct FunctionDiff {
    pub added: Vec<ContractFunction>,
    pub removed: Vec<ContractFunction>,
    pub signature_changed: Vec<SignatureChange>,
    pub unchanged: Vec<String>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SignatureChange {
    pub name: String,
    pub old: ContractFunction,
    pub new: ContractFunction,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TypeDiff {
    pub added: Vec<ContractType>,
    pub removed: Vec<ContractType>,
    pub changed: Vec<TypeChange>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct TypeChange {
    pub name: String,
    pub old: ContractType,
    pub new: ContractType,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EventDiff {
    pub added: Vec<ContractEvent>,
    pub removed: Vec<ContractEvent>,
    pub changed: Vec<EventChange>,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct EventChange {
    pub name: String,
    pub old: ContractEvent,
    pub new: ContractEvent,
}

#[derive(Debug, Serialize, Deserialize)]
pub struct SizeDelta {
    pub old_bytes: usize,
    pub new_bytes: usize,
    pub delta: i64,
}

#[derive(Debug, Serialize, Deserialize, PartialEq, Eq)]
pub enum RiskLevel {
    Safe,
    Review,
    Breaking,
}

impl std::fmt::Display for RiskLevel {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            RiskLevel::Safe => write!(f, "SAFE"),
            RiskLevel::Review => write!(f, "REVIEW"),
            RiskLevel::Breaking => write!(f, "BREAKING"),
        }
    }
}

pub fn diff_contracts(old: &ParsedContract, new: &ParsedContract) -> DiffResult {
    let functions = diff_functions(&old.spec.functions, &new.spec.functions);
    let types = diff_types(&old.spec.types, &new.spec.types);
    let events = diff_events(&old.spec.events, &new.spec.events);
    let storage = diff_storage(&old.storage, &new.storage);
    let cross_contract = diff_cross_contract(&old.cross_contract, &new.cross_contract);
    let size_delta = SizeDelta {
        old_bytes: old.wasm_size,
        new_bytes: new.wasm_size,
        delta: new.wasm_size as i64 - old.wasm_size as i64,
    };

    let (risk, risk_reasons) = assess_risk(&functions, &types, &events, &storage, &cross_contract);

    DiffResult {
        functions,
        types,
        events,
        storage,
        cross_contract,
        size_delta,
        risk,
        risk_reasons,
    }
}

fn diff_functions(old: &[ContractFunction], new: &[ContractFunction]) -> FunctionDiff {
    let mut added = vec![];
    let mut removed = vec![];
    let mut signature_changed = vec![];
    let mut unchanged = vec![];

    for new_fn in new {
        match old.iter().find(|f| f.name == new_fn.name) {
            None => added.push(new_fn.clone()),
            Some(old_fn) => {
                if old_fn != new_fn {
                    signature_changed.push(SignatureChange {
                        name: new_fn.name.clone(),
                        old: old_fn.clone(),
                        new: new_fn.clone(),
                    });
                } else {
                    unchanged.push(new_fn.name.clone());
                }
            }
        }
    }

    for old_fn in old {
        if !new.iter().any(|f| f.name == old_fn.name) {
            removed.push(old_fn.clone());
        }
    }

    FunctionDiff {
        added,
        removed,
        signature_changed,
        unchanged,
    }
}

fn diff_types(old: &[ContractType], new: &[ContractType]) -> TypeDiff {
    let mut added = vec![];
    let mut removed = vec![];
    let mut changed = vec![];

    for new_t in new {
        match old.iter().find(|t| t.name == new_t.name) {
            None => added.push(new_t.clone()),
            Some(old_t) => {
                if old_t != new_t {
                    changed.push(TypeChange {
                        name: new_t.name.clone(),
                        old: old_t.clone(),
                        new: new_t.clone(),
                    });
                }
            }
        }
    }

    for old_t in old {
        if !new.iter().any(|t| t.name == old_t.name) {
            removed.push(old_t.clone());
        }
    }

    TypeDiff {
        added,
        removed,
        changed,
    }
}

fn diff_events(old: &[ContractEvent], new: &[ContractEvent]) -> EventDiff {
    let mut added = vec![];
    let mut removed = vec![];
    let mut changed = vec![];

    for new_e in new {
        match old.iter().find(|e| e.name == new_e.name) {
            None => added.push(new_e.clone()),
            Some(old_e) => {
                if old_e != new_e {
                    changed.push(EventChange {
                        name: new_e.name.clone(),
                        old: old_e.clone(),
                        new: new_e.clone(),
                    });
                }
            }
        }
    }

    for old_e in old {
        if !new.iter().any(|e| e.name == old_e.name) {
            removed.push(old_e.clone());
        }
    }

    EventDiff {
        added,
        removed,
        changed,
    }
}

fn assess_risk(
    functions: &FunctionDiff,
    types: &TypeDiff,
    events: &EventDiff,
    storage: &StorageDiff,
    cross_contract: &CrossContractDiff,
) -> (RiskLevel, Vec<String>) {
    let mut reasons = vec![];

    // Breaking: removed public functions
    for f in &functions.removed {
        reasons.push(format!(
            "BREAKING: Function '{}' was removed — callers (including cross-contract) will fail",
            f.name
        ));
    }

    // Breaking: function signature changed (inputs or outputs)
    for sc in &functions.signature_changed {
        let input_changed = sc.old.inputs != sc.new.inputs;
        let output_changed = sc.old.outputs != sc.new.outputs;
        if input_changed {
            reasons.push(format!(
                "BREAKING: Function '{}' input signature changed — existing callers will fail",
                sc.name
            ));
        }
        if output_changed {
            reasons.push(format!(
                "BREAKING: Function '{}' return type changed — existing callers may fail",
                sc.name
            ));
        }
    }

    // Storage key issues (BREAKING or REVIEW from storage module)
    for issue in &storage.issues {
        reasons.push(issue.clone());
    }

    // Cross-contract call issues
    for issue in &cross_contract.issues {
        reasons.push(issue.clone());
    }

    // Review: storage-relevant type changes (structs used as stored values)
    for tc in &types.changed {
        reasons.push(format!(
            "REVIEW: Type '{}' changed — if used in persistent storage, existing data may be incompatible",
            tc.name
        ));
    }

    // Review: removed types
    for t in &types.removed {
        reasons.push(format!(
            "REVIEW: Type '{}' was removed — contracts depending on this ABI entry may break",
            t.name
        ));
    }

    // Review: changed events (off-chain indexers may break)
    for ec in &events.changed {
        reasons.push(format!(
            "REVIEW: Event '{}' schema changed — off-chain indexers/listeners may break",
            ec.name
        ));
    }
    for e in &events.removed {
        reasons.push(format!(
            "REVIEW: Event '{}' removed — off-chain listeners will miss this event",
            e.name
        ));
    }

    let risk = if reasons.iter().any(|r| r.starts_with("BREAKING")) {
        RiskLevel::Breaking
    } else if !reasons.is_empty() {
        RiskLevel::Review
    } else {
        RiskLevel::Safe
    };

    (risk, reasons)
}
