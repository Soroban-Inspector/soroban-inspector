/// WASM parsing: extracts contract spec XDR from the custom section,
/// decodes it into our ContractSpec, and measures resource footprint.
use anyhow::Result;
use stellar_xdr::curr::{
    Limited, Limits, ReadXdr, ScSpecEntry, ScSpecEventV0, ScSpecFunctionV0, ScSpecTypeDef,
    ScSpecUdtEnumV0, ScSpecUdtStructV0, ScSpecUdtUnionV0,
};
use wasmparser::{Parser, Payload};

use crate::crosscontract::{analyze_cross_contract, CrossContractAnalysis};
use crate::spec::{
    ContractEvent, ContractFunction, ContractSpec, ContractType, FunctionParam, TypeKind,
};
use crate::storage::{analyze_storage, StorageAnalysis};

/// Everything we care about from a compiled WASM binary.
#[derive(Debug)]
pub struct ParsedContract {
    pub spec: ContractSpec,
    pub storage: StorageAnalysis,
    pub cross_contract: CrossContractAnalysis,
    pub wasm_size: usize,
    /// Number of exported functions (including non-contract ones like __wbindgen_*)
    pub export_count: usize,
    /// Number of imported host functions
    pub import_count: usize,
}

pub fn parse_contract(wasm: &[u8]) -> Result<ParsedContract> {
    let mut spec_bytes: Option<Vec<u8>> = None;
    let mut export_count = 0usize;
    let mut import_count = 0usize;

    for payload in Parser::new(0).parse_all(wasm) {
        match payload? {
            Payload::CustomSection(section) => {
                if section.name() == "contractspecv0" {
                    spec_bytes = Some(section.data().to_vec());
                }
            }
            Payload::ExportSection(reader) => {
                for export in reader {
                    export?;
                    export_count += 1;
                }
            }
            Payload::ImportSection(reader) => {
                for import in reader {
                    import?;
                    import_count += 1;
                }
            }
            _ => {}
        }
    }

    let spec = match spec_bytes {
        Some(bytes) => decode_spec(&bytes)?,
        None => {
            // Not necessarily fatal — might be a non-annotated WASM
            ContractSpec::empty()
        }
    };

    let storage = analyze_storage(wasm)?;
    let cross_contract = analyze_cross_contract(wasm)?;

    Ok(ParsedContract {
        spec,
        storage,
        cross_contract,
        wasm_size: wasm.len(),
        export_count,
        import_count,
    })
}

fn decode_spec(bytes: &[u8]) -> Result<ContractSpec> {
    // The contractspecv0 section is a stream of XDR-encoded ScSpecEntry values.
    let mut functions = vec![];
    let mut types = vec![];
    let mut events = vec![];

    let cursor = std::io::Cursor::new(bytes);
    let mut limited = Limited::new(cursor, Limits::none());

    while let Ok(entry) = ScSpecEntry::read_xdr(&mut limited) {
        match entry {
            ScSpecEntry::FunctionV0(f) => {
                functions.push(parse_function(&f));
            }
            ScSpecEntry::UdtStructV0(s) => {
                types.push(parse_struct(&s));
            }
            ScSpecEntry::UdtUnionV0(u) => {
                types.push(parse_union(&u));
            }
            ScSpecEntry::UdtEnumV0(e) => {
                types.push(parse_enum(&e));
            }
            ScSpecEntry::EventV0(ev) => {
                events.push(parse_event(&ev));
            }
            _ => {}
        }
    }

    Ok(ContractSpec {
        functions,
        types,
        events,
    })
}

fn sc_type_to_string(t: &ScSpecTypeDef) -> String {
    match t {
        ScSpecTypeDef::Val => "Val".into(),
        ScSpecTypeDef::Bool => "bool".into(),
        ScSpecTypeDef::Void => "()".into(),
        ScSpecTypeDef::Error => "Error".into(),
        ScSpecTypeDef::U32 => "u32".into(),
        ScSpecTypeDef::I32 => "i32".into(),
        ScSpecTypeDef::U64 => "u64".into(),
        ScSpecTypeDef::I64 => "i64".into(),
        ScSpecTypeDef::U128 => "u128".into(),
        ScSpecTypeDef::I128 => "i128".into(),
        ScSpecTypeDef::U256 => "u256".into(),
        ScSpecTypeDef::I256 => "i256".into(),
        ScSpecTypeDef::Bytes => "Bytes".into(),
        ScSpecTypeDef::String => "String".into(),
        ScSpecTypeDef::Symbol => "Symbol".into(),
        ScSpecTypeDef::Address => "Address".into(),
        ScSpecTypeDef::Option(inner) => format!("Option<{}>", sc_type_to_string(&inner.value_type)),
        ScSpecTypeDef::Vec(inner) => format!("Vec<{}>", sc_type_to_string(&inner.element_type)),
        ScSpecTypeDef::Map(inner) => format!(
            "Map<{}, {}>",
            sc_type_to_string(&inner.key_type),
            sc_type_to_string(&inner.value_type)
        ),
        ScSpecTypeDef::Tuple(inner) => {
            let types: Vec<String> = inner.value_types.iter().map(sc_type_to_string).collect();
            format!("({})", types.join(", "))
        }
        ScSpecTypeDef::Udt(udt) => udt.name.to_string(),
        ScSpecTypeDef::BytesN(b) => format!("BytesN<{}>", b.n),
        ScSpecTypeDef::Timepoint => "Timepoint".into(),
        ScSpecTypeDef::Duration => "Duration".into(),
        _ => "unknown".into(),
    }
}

fn parse_function(f: &ScSpecFunctionV0) -> ContractFunction {
    let name = f.name.to_string();
    let inputs = f
        .inputs
        .iter()
        .map(|p| FunctionParam {
            name: p.name.to_string(),
            type_name: sc_type_to_string(&p.type_),
        })
        .collect();
    let outputs = f.outputs.iter().map(sc_type_to_string).collect();
    ContractFunction {
        name,
        inputs,
        outputs,
    }
}

fn parse_struct(s: &ScSpecUdtStructV0) -> ContractType {
    let fields = s
        .fields
        .iter()
        .map(|f| FunctionParam {
            name: f.name.to_string(),
            type_name: sc_type_to_string(&f.type_),
        })
        .collect();
    ContractType {
        name: s.name.to_string(),
        kind: TypeKind::Struct { fields },
    }
}

fn parse_union(u: &ScSpecUdtUnionV0) -> ContractType {
    let cases = u
        .cases
        .iter()
        .map(|c| match c {
            stellar_xdr::curr::ScSpecUdtUnionCaseV0::VoidV0(v) => v.name.to_string(),
            stellar_xdr::curr::ScSpecUdtUnionCaseV0::TupleV0(t) => t.name.to_string(),
        })
        .collect();
    ContractType {
        name: u.name.to_string(),
        kind: TypeKind::Union { cases },
    }
}

fn parse_enum(e: &ScSpecUdtEnumV0) -> ContractType {
    let cases = e.cases.iter().map(|c| c.name.to_string()).collect();
    ContractType {
        name: e.name.to_string(),
        kind: TypeKind::Enum { cases },
    }
}

fn parse_event(ev: &ScSpecEventV0) -> ContractEvent {
    let topics = ev
        .params
        .iter()
        .map(|t| FunctionParam {
            name: t.name.to_string(),
            type_name: sc_type_to_string(&t.type_),
        })
        .collect();
    // data_format is an enum, not a typed field — represent it as a string
    let data_type = Some(format!("{:?}", ev.data_format));
    ContractEvent {
        name: ev.name.to_string(),
        topics,
        data_type,
    }
}
