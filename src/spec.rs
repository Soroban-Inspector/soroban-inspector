/// Parsed representation of a contract's ABI derived from contractspecv0 XDR.
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContractFunction {
    pub name: String,
    pub inputs: Vec<FunctionParam>,
    pub outputs: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct FunctionParam {
    pub name: String,
    pub type_name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContractType {
    pub name: String,
    pub kind: TypeKind,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub enum TypeKind {
    Struct { fields: Vec<FunctionParam> },
    Enum { cases: Vec<String> },
    Union { cases: Vec<String> },
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct ContractEvent {
    pub name: String,
    pub topics: Vec<FunctionParam>,
    pub data_type: Option<String>,
}

/// The full parsed ABI of a contract.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ContractSpec {
    pub functions: Vec<ContractFunction>,
    pub types: Vec<ContractType>,
    pub events: Vec<ContractEvent>,
}

impl ContractSpec {
    pub fn empty() -> Self {
        ContractSpec {
            functions: vec![],
            types: vec![],
            events: vec![],
        }
    }
}
