use anyhow::{Result, Context};
use std::fs;
use std::io::Write;
use std::path::Path;

use crate::parser::AsmLine;

// ---------------------------------------------------------------------------
// Output generation
// ---------------------------------------------------------------------------

/// Write the raw binary output (.bin).
/// The binary is a sparse image: we fill gaps between assembled blocks
/// with 0x00 bytes.
pub fn write_bin(path: &str, lines: &[AsmLine]) -> Result<()> {
    if lines.is_empty() {
        fs::write(path, &[])?;
        return Ok(());
    }

    // Determine the address range
    let min_addr = lines.iter().map(|l| l.address).min().unwrap() as usize;
    let max_end = lines
        .iter()
        .map(|l| l.address as usize + l.bytes.len())
        .max()
        .unwrap();
    let size = max_end - min_addr;

    let mut image = vec![0u8; size];

    for line in lines {
        let offset = line.address as usize - min_addr;
        for (i, &b) in line.bytes.iter().enumerate() {
            image[offset + i] = b;
        }
    }

    fs::write(path, &image)
        .with_context(|| format!("Failed to write binary file '{}'", path))?;

    Ok(())
}

/// Write the MEM file (.mem) – one 16-bit hex word per line for Verilog
/// `$readmemh`.
pub fn write_mem(path: &str, lines: &[AsmLine]) -> Result<()> {
    let mut file = fs::File::create(path)
        .with_context(|| format!("Failed to create mem file '{}'", path))?;

    for line in lines {
        // Write bytes as 16-bit words (big endian, 4 hex digits per line)
        let bytes = &line.bytes;
        let mut i = 0;
        while i + 1 < bytes.len() {
            let word = ((bytes[i] as u16) << 8) | bytes[i + 1] as u16;
            writeln!(file, "{:04X}", word)?;
            i += 2;
        }
        // If odd byte left, pad with 0
        if i < bytes.len() {
            let word = (bytes[i] as u16) << 8;
            writeln!(file, "{:04X}", word)?;
        }
    }

    Ok(())
}

/// Write the listing file (.lst) – address, hex, original source.
pub fn write_lst(path: &str, lines: &[AsmLine]) -> Result<()> {
    let mut file = fs::File::create(path)
        .with_context(|| format!("Failed to create listing file '{}'", path))?;

    writeln!(
        file,
        "; ============================================================"
    )?;
    writeln!(file, "; lowbee-as  Listing File")?;
    writeln!(
        file,
        "; ============================================================"
    )?;
    writeln!(file)?;

    for line in lines {
        let hex_str: String = line
            .bytes
            .iter()
            .map(|b| format!("{:02X}", b))
            .collect::<Vec<_>>()
            .join(" ");
        writeln!(
            file,
            "{:04X}:  {:<16} {}",
            line.address, hex_str, line.source.trim()
        )?;
    }

    Ok(())
}

/// Convenience: derive output paths from the input .asm path and
/// generate all three output files.
pub fn generate_all(input_path: &str, lines: &[AsmLine]) -> Result<()> {
    let stem = Path::new(input_path)
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("output");
    let parent = Path::new(input_path)
        .parent()
        .unwrap_or_else(|| Path::new("."));

    let bin_path = parent.join(format!("{}.bin", stem));
    let mem_path = parent.join(format!("{}.mem", stem));
    let lst_path = parent.join(format!("{}.lst", stem));

    write_bin(bin_path.to_str().unwrap(), lines)?;
    write_mem(mem_path.to_str().unwrap(), lines)?;
    write_lst(lst_path.to_str().unwrap(), lines)?;

    Ok(())
}
