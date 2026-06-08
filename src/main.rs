mod crosscontract;
mod diff;
mod report;
mod spec;
mod storage;
#[cfg(test)]
mod tests;
mod wasm;

use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

#[derive(Parser)]
#[command(
    name = "soroban-inspector",
    about = "Contract diff and upgrade safety tool for Stellar Soroban smart contracts",
    version
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,

    /// Exit with non-zero code if risk is BREAKING (useful in CI)
    #[arg(long, global = true)]
    exit_code: bool,

    /// Treat REVIEW-level issues as BREAKING (stricter CI gate)
    #[arg(long, global = true)]
    strict: bool,
}

#[derive(Subcommand)]
enum Commands {
    /// Diff two contract WASM files and report upgrade safety
    Diff {
        /// Old (current deployed) contract WASM
        #[arg(short, long)]
        old: PathBuf,

        /// New (proposed upgrade) contract WASM
        #[arg(short, long)]
        new: PathBuf,

        /// Output format: text (default) or json
        #[arg(short, long, default_value = "text")]
        format: String,
    },
    /// Inspect a single contract WASM and print its ABI
    Inspect {
        /// Contract WASM file to inspect
        #[arg(short, long)]
        wasm: PathBuf,

        /// Output format: text (default) or json
        #[arg(short, long, default_value = "text")]
        format: String,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Diff { old, new, format } => {
            let old_wasm = std::fs::read(&old).map_err(|e| {
                anyhow::anyhow!("Failed to read old WASM '{}': {}", old.display(), e)
            })?;
            let new_wasm = std::fs::read(&new).map_err(|e| {
                anyhow::anyhow!("Failed to read new WASM '{}': {}", new.display(), e)
            })?;

            let old_contract = wasm::parse_contract(&old_wasm)?;
            let new_contract = wasm::parse_contract(&new_wasm)?;

            let diff_result = diff::diff_contracts(&old_contract, &new_contract);
            report::print_diff(&diff_result, &format, cli.strict)?;

            let is_failing = match diff_result.risk {
                diff::RiskLevel::Breaking => true,
                diff::RiskLevel::Review => cli.strict,
                diff::RiskLevel::Safe => false,
            };

            if cli.exit_code && is_failing {
                std::process::exit(1);
            }
        }
        Commands::Inspect { wasm, format } => {
            let wasm_bytes = std::fs::read(&wasm)
                .map_err(|e| anyhow::anyhow!("Failed to read WASM '{}': {}", wasm.display(), e))?;

            let contract = wasm::parse_contract(&wasm_bytes)?;
            report::print_inspect(&contract, &format)?;
        }
    }

    Ok(())
}
