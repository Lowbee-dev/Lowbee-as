mod codegen;
mod lexer;
mod parser;
mod symbols;

use anyhow::Result;
use clap::Parser;
use colored::*;
use std::path::Path;

// ---------------------------------------------------------------------------
// CLI definition
// ---------------------------------------------------------------------------

/// lowbee-as – Assembler for the LowBee 8/16-bit microcontroller architecture.
#[derive(Parser, Debug)]
#[command(name = "lowbee-as", version, about)]
struct Cli {
    /// Input assembly file (.asm)
    input: String,

    /// Output file name in the out directory (the .bin, .mem, and .lst extensions are added)
    #[arg(short, long)]
    output: Option<String>,
}

// ---------------------------------------------------------------------------
// Entry point
// ---------------------------------------------------------------------------

fn main() -> Result<()> {
    let cli = Cli::parse();
    let input = &cli.input;

    println!(
        "{}",
        format!("[lowbee-as] Assembling '{}'...", input).cyan()
    );

    // 1. Tokenize (handles .include inline)
    let source_lines = lexer::tokenize_file(input)?;

    println!(
        "{}",
        format!(
            "[lexer]    {} source lines tokenized.",
            source_lines.len()
        )
        .green()
    );

    // 2. Assemble (two-pass)
    let asm_lines = parser::assemble(&source_lines)?;

    println!(
        "{}",
        format!(
            "[parser]   {} instructions encoded.",
            asm_lines.len()
        )
        .green()
    );

    // 3. Generate output files
    let out_path = Path::new("out");
    let stem = cli
        .output
        .as_deref()
        .map(Path::new)
        .unwrap_or_else(|| Path::new(input))
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let out_base = out_path.join(stem).with_extension("asm");
    let out_base_str = out_base.to_str().unwrap_or("output.asm");

    std::fs::create_dir_all(out_path)?;
    codegen::generate_all(out_base_str, &asm_lines)?;

    println!("{}", "[codegen]  Output files:".green());
    println!(
        "           {} {}",
        "BIN:".bold(),
        out_path.join(format!("{}.bin", stem)).display()
    );
    println!(
        "           {} {}",
        "MEM:".bold(),
        out_path.join(format!("{}.mem", stem)).display()
    );
    println!(
        "           {} {}",
        "LST:".bold(),
        out_path.join(format!("{}.lst", stem)).display()
    );

    println!(
        "{}",
        "[lowbee-as] Assembly complete.".cyan().bold()
    );

    Ok(())
}
