/// Formats and prints the diff result and inspect output.
use anyhow::{bail, Result};
use colored::Colorize;

use crate::diff::{DiffResult, RiskLevel};
use crate::wasm::ParsedContract;

pub fn print_diff(result: &DiffResult, format: &str, strict: bool) -> Result<()> {
    match format {
        "json" => {
            println!("{}", serde_json::to_string_pretty(result)?);
        }
        "text" => {
            print_diff_text(result, strict);
        }
        other => bail!("Unknown format '{}'. Use 'text' or 'json'.", other),
    }
    Ok(())
}

pub fn print_inspect(contract: &ParsedContract, format: &str) -> Result<()> {
    match format {
        "json" => {
            println!("{}", serde_json::to_string_pretty(&contract.spec)?);
        }
        "text" => {
            print_inspect_text(contract);
        }
        other => bail!("Unknown format '{}'. Use 'text' or 'json'.", other),
    }
    Ok(())
}

fn print_diff_text(result: &DiffResult, strict: bool) {
    println!("\n{}", "═══ soroban-inspector diff ═══".bold());

    // Effective risk when --strict is active
    let effective_risk = if strict && result.risk == RiskLevel::Review {
        &RiskLevel::Breaking
    } else {
        &result.risk
    };

    let risk_str = match effective_risk {
        RiskLevel::Safe => "✔  SAFE".green().bold(),
        RiskLevel::Review => "⚠  REVIEW".yellow().bold(),
        RiskLevel::Breaking => "✘  BREAKING".red().bold(),
    };
    println!("\nUpgrade Risk: {}", risk_str);
    if strict && result.risk == RiskLevel::Review {
        println!("  {}", "(--strict: REVIEW treated as BREAKING)".dimmed());
    }

    // Issues
    if !result.risk_reasons.is_empty() {
        println!("\n{}", "Issues:".bold());
        for reason in &result.risk_reasons {
            if reason.starts_with("BREAKING") {
                println!("  {}", reason.red());
            } else {
                println!("  {}", reason.yellow());
            }
        }
    }

    // Size delta
    println!("\n{}", "Size:".bold());
    let delta = result.size_delta.delta;
    let delta_str = if delta > 0 {
        format!("+{} bytes", delta).yellow().to_string()
    } else if delta < 0 {
        format!("{} bytes", delta).green().to_string()
    } else {
        "unchanged".dimmed().to_string()
    };
    println!(
        "  {} → {} ({})",
        format_bytes(result.size_delta.old_bytes),
        format_bytes(result.size_delta.new_bytes),
        delta_str
    );

    // Functions
    println!("\n{}", "Functions:".bold());
    if result.functions.added.is_empty()
        && result.functions.removed.is_empty()
        && result.functions.signature_changed.is_empty()
    {
        println!("  {} all functions unchanged", "✔".green());
    }

    for f in &result.functions.added {
        println!(
            "  {} {}({})",
            "+".green().bold(),
            f.name.green(),
            format_params(&f.inputs)
        );
    }
    for f in &result.functions.removed {
        println!(
            "  {} {}({})",
            "-".red().bold(),
            f.name.red(),
            format_params(&f.inputs)
        );
    }
    for sc in &result.functions.signature_changed {
        println!("  {} {}:", "~".yellow().bold(), sc.name.yellow().bold());
        println!(
            "    old: {}({}) → {}",
            sc.name,
            format_params(&sc.old.inputs),
            format_outputs(&sc.old.outputs)
        );
        println!(
            "    new: {}({}) → {}",
            sc.name,
            format_params(&sc.new.inputs),
            format_outputs(&sc.new.outputs)
        );
    }

    // Types
    if !result.types.added.is_empty()
        || !result.types.removed.is_empty()
        || !result.types.changed.is_empty()
    {
        println!("\n{}", "Types:".bold());
        for t in &result.types.added {
            println!("  {} {}", "+".green().bold(), t.name.green());
        }
        for t in &result.types.removed {
            println!("  {} {}", "-".red().bold(), t.name.red());
        }
        for tc in &result.types.changed {
            println!(
                "  {} {} (schema changed)",
                "~".yellow().bold(),
                tc.name.yellow()
            );
        }
    }

    // Events
    if !result.events.added.is_empty()
        || !result.events.removed.is_empty()
        || !result.events.changed.is_empty()
    {
        println!("\n{}", "Events:".bold());
        for e in &result.events.added {
            println!("  {} {}", "+".green().bold(), e.name.green());
        }
        for e in &result.events.removed {
            println!("  {} {}", "-".red().bold(), e.name.red());
        }
        for ec in &result.events.changed {
            println!(
                "  {} {} (schema changed)",
                "~".yellow().bold(),
                ec.name.yellow()
            );
        }
    }

    // Storage
    let has_storage_changes = !result.storage.removed_keys.is_empty()
        || !result.storage.added_keys.is_empty()
        || !result.storage.tier_changed.is_empty();

    if has_storage_changes {
        println!("\n{}", "Storage Keys:".bold());
        for k in &result.storage.removed_keys {
            println!(
                "  {} {} ({})",
                "-".red().bold(),
                k.key.red(),
                k.tier.to_string().dimmed()
            );
        }
        for k in &result.storage.added_keys {
            println!(
                "  {} {} ({})",
                "+".green().bold(),
                k.key.green(),
                k.tier.to_string().dimmed()
            );
        }
        for (old_k, new_k) in &result.storage.tier_changed {
            println!(
                "  {} {}: {} → {}",
                "~".yellow().bold(),
                old_k.key.yellow(),
                old_k.tier.to_string().dimmed(),
                new_k.tier.to_string().yellow()
            );
        }
    }

    // Cross-contract
    let has_cc_changes = !result.cross_contract.removed_calls.is_empty()
        || !result.cross_contract.added_calls.is_empty();

    if has_cc_changes {
        println!("\n{}", "Cross-Contract Calls:".bold());
        for name in &result.cross_contract.removed_calls {
            println!("  {} {}", "-".red().bold(), name.red());
        }
        for name in &result.cross_contract.added_calls {
            println!("  {} {}", "+".green().bold(), name.green());
        }
    }

    println!();
}

fn print_inspect_text(contract: &ParsedContract) {
    println!("\n{}", "═══ soroban-inspector inspect ═══".bold());
    println!(
        "WASM size: {}  |  exports: {}  |  imports: {}",
        format_bytes(contract.wasm_size),
        contract.export_count,
        contract.import_count
    );

    if contract.spec.functions.is_empty()
        && contract.spec.types.is_empty()
        && contract.spec.events.is_empty()
    {
        println!(
            "\n{}",
            "No contractspecv0 section found. This may not be a Soroban contract.".yellow()
        );
        return;
    }

    if !contract.spec.functions.is_empty() {
        println!("\n{}", "Functions:".bold());
        for f in &contract.spec.functions {
            println!(
                "  fn {}({}) → {}",
                f.name.cyan(),
                format_params(&f.inputs),
                format_outputs(&f.outputs)
            );
        }
    }

    if !contract.spec.types.is_empty() {
        println!("\n{}", "Types:".bold());
        for t in &contract.spec.types {
            println!("  {}", t.name.cyan());
        }
    }

    if !contract.spec.events.is_empty() {
        println!("\n{}", "Events:".bold());
        for e in &contract.spec.events {
            println!("  event {}", e.name.cyan());
        }
    }

    // Storage info
    if contract.storage.uses_persistent
        || contract.storage.uses_temporary
        || contract.storage.uses_instance
    {
        println!("\n{}", "Storage:".bold());
        let tiers: Vec<&str> = [
            contract.storage.uses_persistent.then_some("persistent"),
            contract.storage.uses_temporary.then_some("temporary"),
            contract.storage.uses_instance.then_some("instance"),
        ]
        .into_iter()
        .flatten()
        .collect();
        println!("  tiers in use: {}", tiers.join(", ").cyan());
        if !contract.storage.keys.is_empty() {
            println!("  detected keys:");
            for k in &contract.storage.keys {
                println!("    {}", k.key.dimmed());
            }
        }
    }

    // Cross-contract info
    if contract.cross_contract.makes_cross_contract_calls {
        println!("\n{}", "Cross-Contract Calls:".bold());
        if !contract.cross_contract.called_function_names.is_empty() {
            for name in &contract.cross_contract.called_function_names {
                println!("  {}", name.cyan());
            }
        } else {
            println!("  {} (function names not extractable)", "detected".yellow());
        }
    }

    println!();
}

fn format_params(params: &[crate::spec::FunctionParam]) -> String {
    params
        .iter()
        .map(|p| format!("{}: {}", p.name, p.type_name))
        .collect::<Vec<_>>()
        .join(", ")
}

fn format_outputs(outputs: &[String]) -> String {
    if outputs.is_empty() {
        "()".into()
    } else if outputs.len() == 1 {
        outputs[0].clone()
    } else {
        format!("({})", outputs.join(", "))
    }
}

fn format_bytes(n: usize) -> String {
    if n >= 1024 * 1024 {
        format!("{:.1} MB", n as f64 / (1024.0 * 1024.0))
    } else if n >= 1024 {
        format!("{:.1} KB", n as f64 / 1024.0)
    } else {
        format!("{} B", n)
    }
}
