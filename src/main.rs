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

    /// Output directory (defaults to the same directory as the input file)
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
    let out_base = match &cli.output {
        Some(dir) => {
            // Ensure output directory exists
            std::fs::create_dir_all(dir)?;
            let stem = Path::new(input)
                .file_stem()
                .and_then(|s| s.to_str())
                .unwrap_or("output");
            format!("{}/{}.asm", dir, stem) // codegen derives .bin/.mem/.lst from this
        }
        None => input.to_string(),
    };

    codegen::generate_all(&out_base, &asm_lines)?;

    let stem = Path::new(&out_base)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let parent = Path::new(&out_base)
        .parent()
        .unwrap_or_else(|| Path::new("."));

    println!("{}", "[codegen]  Output files:".green());
    println!(
        "           {} {}",
        "BIN:".bold(),
        parent.join(format!("{}.bin", stem)).display()
    );
    println!(
        "           {} {}",
        "MEM:".bold(),
        parent.join(format!("{}.mem", stem)).display()
    );
    println!(
        "           {} {}",
        "LST:".bold(),
        parent.join(format!("{}.lst", stem)).display()
    );

    println!(
        "{}",
        "[lowbee-as] Assembly complete.".cyan().bold()
    );

    Ok(())
}
