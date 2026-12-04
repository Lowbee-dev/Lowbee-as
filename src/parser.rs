use anyhow::{Context, Result, bail};

use crate::lexer::{SourceLine, Token};
use crate::symbols::SymbolTable;

// ---------------------------------------------------------------------------
// Assembled instruction
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct AsmLine {
    /// Address in memory (byte address)
    pub address: u16,
    /// Encoded bytes (2 or 4 for instructions, variable for .byte)
    pub bytes: Vec<u8>,
    /// Original source text
    pub source: String,
    #[allow(dead_code)]
    pub file: String,
    #[allow(dead_code)]
    pub line_number: usize,
}

// ---------------------------------------------------------------------------
// Two-pass assembler
// ---------------------------------------------------------------------------

pub fn assemble(source_lines: &[SourceLine]) -> Result<Vec<AsmLine>> {
    let mut symbols = SymbolTable::new();

    // ===== PASS 1: collect labels, .define/.equ, compute addresses =====
    pass1(source_lines, &mut symbols)?;

    // ===== PASS 2: encode instructions =====
    pass2(source_lines, &symbols)
}

// ---------------------------------------------------------------------------
// Pass 1 – symbol collection
// ---------------------------------------------------------------------------

fn pass1(lines: &[SourceLine], symbols: &mut SymbolTable) -> Result<()> {
    let mut pc: u16 = 0;
    let mut in_data = false;
    let mut data_addr: u16 = 0x0000;

    for sl in lines {
        let tokens = &sl.tokens;
        if tokens.is_empty() {
            continue;
        }

        let mut idx = 0;

        // Handle label at the start of a line
        if let Token::Label(name) = &tokens[0] {
            let addr = if in_data { data_addr } else { pc };
            symbols
                .define_user(name, addr)
                .map_err(|e| anyhow::anyhow!("{}:{}: {}", sl.file, sl.line_number, e))?;
            idx = 1;
        }

        if idx >= tokens.len() {
            continue;
        }

        match &tokens[idx] {
            Token::Directive(d) => match d.as_str() {
                ".org" => {
                    if let Some(Token::Number(addr)) = tokens.get(idx + 1) {
                        if in_data {
                            data_addr = *addr;
                        } else {
                            pc = *addr;
                        }
                    } else if let Some(Token::Identifier(name)) = tokens.get(idx + 1) {
                        if let Some(addr) = symbols.lookup(name) {
                            if in_data {
                                data_addr = addr;
                            } else {
                                pc = addr;
                            }
                        }
                    }
                }
                ".data" => {
                    in_data = true;
                }
                ".cseg" => {
                    in_data = false;
                }
                ".byte" => {
                    if let Some(Token::Number(count)) = tokens.get(idx + 1) {
                        if in_data {
                            data_addr += *count;
                        } else {
                            pc += *count;
                        }
                    }
                }
                ".equ" | ".define" => {
                    if tokens.len() >= idx + 3 {
                        if let Token::Identifier(name) = &tokens[idx + 1] {
                            if let Token::Number(val) = tokens[idx + 2] {
                                let _ = symbols.define_user(name, val);
                            }
                        }
                    }
                }
                ".include" => {}
                _ => {}
            },
            Token::Mnemonic(m) => {
                let size = instruction_size(m, &tokens[idx..]);
                pc += size;
            }
            _ => {}
        }
    }

    Ok(())
}

// ---------------------------------------------------------------------------
// Instruction byte size
// ---------------------------------------------------------------------------

fn instruction_size(mnemonic: &str, _tokens: &[Token]) -> u16 {
    match mnemonic.to_ascii_uppercase().as_str() {
        // 32-bit instructions (Fam 0x8, 0x9, 0xA)
        "LD" | "ST" => {
            // If direct address [0x...], it's 32-bit (Fam 8). If [X], [Y], [Z], it's 16-bit (Fam 0xE).
            if has_direct_memory_operand(_tokens) {
                4
            } else {
                2
            }
        }
        "JMP" | "CALL" | "JEQ" | "JNE" | "JGT" | "JLT" | "JGE" | "JLE" | "JC" | "JNC" => 4,

        // All other instructions are 16 bits (2 bytes)
        _ => 2,
    }
}

fn has_direct_memory_operand(tokens: &[Token]) -> bool {
    // Check if tokens contain brackets wrapping a number or identifier (not a register X, Y, Z)
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == Token::LBracket {
            if let Some(next) = tokens.get(i + 1) {
                match next {
                    Token::Number(_) | Token::Identifier(_) => return true,
                    _ => {}
                }
            }
        }
        i += 1;
    }
    false
}

// ---------------------------------------------------------------------------
// Pass 2 – code generation
// ---------------------------------------------------------------------------

fn pass2(lines: &[SourceLine], symbols: &SymbolTable) -> Result<Vec<AsmLine>> {
    let mut output: Vec<AsmLine> = Vec::new();
    let mut pc: u16 = 0;
    let mut in_data = false;

    for sl in lines {
        let tokens = &sl.tokens;
        if tokens.is_empty() {
            continue;
        }

        let mut idx = 0;

        if let Token::Label(_) = tokens[0] {
            idx = 1;
        }

        if idx >= tokens.len() {
            continue;
        }

        match &tokens[idx] {
            Token::Directive(d) => {
                match d.as_str() {
                    ".org" => {
                        let addr = resolve_operand(&tokens[idx + 1], symbols, sl)?;
                        if !in_data {
                            pc = addr;
                        }
                    }
                    ".data" => {
                        in_data = true;
                    }
                    ".cseg" => {
                        in_data = false;
                    }
                    ".byte" | ".equ" | ".define" | ".include" => {}
                    _ => {
                        bail!("{}:{}: unknown directive '{}'", sl.file, sl.line_number, d);
                    }
                }
                continue;
            }
            Token::Mnemonic(mnemonic) => {
                let rest = &tokens[idx + 1..];
                let bytes = encode_instruction(mnemonic, rest, symbols, sl)
                    .with_context(|| format!("{}:{}: encoding '{}'", sl.file, sl.line_number, mnemonic))?;
                let size = bytes.len() as u16;
                output.push(AsmLine {
                    address: pc,
                    bytes,
                    source: sl.text.clone(),
                    file: sl.file.clone(),
                    line_number: sl.line_number,
                });
                pc += size;
            }
            _ => {}
        }
    }

    Ok(output)
}

// ---------------------------------------------------------------------------
// Operand helpers
// ---------------------------------------------------------------------------

fn resolve_operand(token: &Token, symbols: &SymbolTable, sl: &SourceLine) -> Result<u16> {
    match token {
        Token::Number(n) => Ok(*n),
        Token::Identifier(name) => symbols.lookup(name).ok_or_else(|| {
            anyhow::anyhow!("{}:{}: undefined symbol '{}'", sl.file, sl.line_number, name)
        }),
        _ => bail!("{}:{}: expected number or identifier, found {:?}", sl.file, sl.line_number, token),
    }
}

fn strip_commas(tokens: &[Token]) -> Vec<&Token> {
    tokens.iter().filter(|t| !matches!(t, Token::Comma)).collect()
}

fn expect_reg(ops: &[&Token], pos: usize, sl: &SourceLine) -> Result<u8> {
    match ops.get(pos) {
        Some(Token::Register(r)) => Ok(*r),
        other => bail!("{}:{}: expected register at operand {}, found {:?}", sl.file, sl.line_number, pos + 1, other),
    }
}

fn expect_imm_or_sym(ops: &[&Token], pos: usize, symbols: &SymbolTable, sl: &SourceLine) -> Result<u16> {
    match ops.get(pos) {
        Some(Token::Number(n)) => Ok(*n),
        Some(Token::Identifier(name)) => symbols.lookup(name).ok_or_else(|| {
            anyhow::anyhow!("{}:{}: undefined symbol '{}'", sl.file, sl.line_number, name)
        }),
        other => bail!("{}:{}: expected immediate or symbol at operand {}, found {:?}", sl.file, sl.line_number, pos + 1, other),
    }
}

// ---------------------------------------------------------------------------
// Instruction Encoder according to new ISA spec
// ---------------------------------------------------------------------------

fn encode_instruction(
    mnemonic: &str,
    operands: &[Token],
    symbols: &SymbolTable,
    sl: &SourceLine,
) -> Result<Vec<u8>> {
    let ops = strip_commas(operands);
    let m = mnemonic.to_ascii_uppercase();

    match m.as_str() {
        // ==========================================
        // Fam 0x0: Sistema
        // ==========================================
        "NOP" => Ok(0x0000u16.to_be_bytes().to_vec()),
        "HALT" => Ok(0x0001u16.to_be_bytes().to_vec()),
        "EI" => Ok(0x0002u16.to_be_bytes().to_vec()),
        "DI" => Ok(0x0003u16.to_be_bytes().to_vec()),
        "RET" => Ok(0x0004u16.to_be_bytes().to_vec()),
        "RETI" => Ok(0x0005u16.to_be_bytes().to_vec()),

        // ==========================================
        // Fam 0x1: Aritmética 1
        // ADD, ADC, SUB, SBC: Rd, Rs (2 op)
        // INC, DEC: Rd (1 op, Rs=0)
        // ==========================================
        "ADD" | "ADC" | "SUB" | "SBC" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let rs = expect_reg(&ops, 1, sl)?;
            let sub = match m.as_str() {
                "ADD" => 0x0,
                "ADC" => 0x1,
                "SUB" => 0x2,
                "SBC" => 0x3,
                _ => unreachable!(),
            };
            let word = (0x1 << 12) | ((rd as u16 & 0xF) << 8) | ((rs as u16 & 0xF) << 4) | (sub & 0xF);
            Ok(word.to_be_bytes().to_vec())
        }
        "INC" | "DEC" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let sub = match m.as_str() {
                "INC" => 0x4,
                "DEC" => 0x5,
                _ => unreachable!(),
            };
            let word = (0x1 << 12) | ((rd as u16 & 0xF) << 8) | (sub & 0xF);
            Ok(word.to_be_bytes().to_vec())
        }

        // ==========================================
        // Fam 0x2: Aritmética 2 (MUL, DIV, MOD Rd, Rs)
        // ==========================================
        "MUL" | "DIV" | "MOD" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let rs = expect_reg(&ops, 1, sl)?;
            let sub = match m.as_str() {
                "MUL" => 0x0,
                "DIV" => 0x1,
                "MOD" => 0x2,
                _ => unreachable!(),
            };
            let word = (0x2 << 12) | ((rd as u16 & 0xF) << 8) | ((rs as u16 & 0xF) << 4) | (sub & 0xF);
            Ok(word.to_be_bytes().to_vec())
        }

        // ==========================================
        // Fam 0x3: Lógica y Bits
        // AND, OR, XOR: Rd, Rs
        // NOT, SHL, SHR, ROL, ROR: Rd
        // ==========================================
        "AND" | "OR" | "XOR" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let rs = expect_reg(&ops, 1, sl)?;
            let sub = match m.as_str() {
                "AND" => 0x0,
                "OR"  => 0x1,
                "XOR" => 0x2,
                _ => unreachable!(),
            };
            let word = (0x3 << 12) | ((rd as u16 & 0xF) << 8) | ((rs as u16 & 0xF) << 4) | (sub & 0xF);
            Ok(word.to_be_bytes().to_vec())
        }
        "NOT" | "SHL" | "SHR" | "ROL" | "ROR" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let sub = match m.as_str() {
                "NOT" => 0x3,
                "SHL" => 0x4,
                "SHR" => 0x5,
                "ROL" => 0x6,
                "ROR" => 0x7,
                _ => unreachable!(),
            };
            let word = (0x3 << 12) | ((rd as u16 & 0xF) << 8) | (sub & 0xF);
            Ok(word.to_be_bytes().to_vec())
        }

        // ==========================================
        // Fam 0x4: Manipulación Bits (BSET, BCLR, BTGL, BTST Rd, #bit)
        // ==========================================
        "BSET" | "BCLR" | "BTGL" | "BTST" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let bit = expect_imm_or_sym(&ops, 1, symbols, sl)? as u8 & 0x7;
            let sub = match m.as_str() {
                "BSET" => 0x0,
                "BCLR" => 0x1,
                "BTGL" => 0x2,
                "BTST" => 0x3,
                _ => unreachable!(),
            };
            let word = (0x4 << 12) | ((rd as u16 & 0xF) << 8) | ((bit as u16 & 0xF) << 4) | (sub & 0xF);
            Ok(word.to_be_bytes().to_vec())
        }

        // ==========================================
        // Fam 0x5: Transferencia (MOV, XCH Rd, Rs)
        // ==========================================
        "MOV" | "XCH" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let rs = expect_reg(&ops, 1, sl)?;
            let sub = match m.as_str() {
                "MOV" => 0x0,
                "XCH" => 0x1,
                _ => unreachable!(),
            };
            let word = (0x5 << 12) | ((rd as u16 & 0xF) << 8) | ((rs as u16 & 0xF) << 4) | (sub & 0xF);
            Ok(word.to_be_bytes().to_vec())
        }

        // ==========================================
        // Fam 0x6: Pila (PUSH Rs, POP Rd)
        // ==========================================
        "PUSH" => {
            let rs = expect_reg(&ops, 0, sl)?;
            let word = (0x6 << 12) | ((rs as u16 & 0xF) << 4) | 0x0; // subop 0
            Ok(word.to_be_bytes().to_vec())
        }
        "POP" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let word = (0x6 << 12) | ((rd as u16 & 0xF) << 8) | 0x1; // subop 1
            Ok(word.to_be_bytes().to_vec())
        }

        // ==========================================
        // Fam 0x7: Inmediatos (LDI, ADDI, SUBI Rd, #8bit)
        // Formato: [0111] [Rd] [subop:2 | imm6:6] or subop in nibble
        // ==========================================
        "LDI" | "ADDI" | "SUBI" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let imm = expect_imm_or_sym(&ops, 1, symbols, sl)?;
            let sub = match m.as_str() {
                "LDI"  => 0x0,
                "ADDI" => 0x1,
                "SUBI" => 0x2,
                _ => unreachable!(),
            };
            // Pack subop (2 bits) into bits 7-6 and imm6 into bits 5-0 of the lower byte,
            // or put subop in bits 7-4 and lower imm in 3-0. Let's use:
            // Upper nibble of imm8 = sub (0, 1, 2)
            // Lower nibble of imm8 = imm & 0x0F (or support full 8-bit with subop in top bits).
            // Let's encode as: imm8 = ((sub & 0x3) << 6) | (imm as u8 & 0x3F);
            let imm8 = ((sub & 0x3) << 6) | (imm as u8 & 0x3F);
            let word = (0x7 << 12) | ((rd as u16 & 0xF) << 8) | (imm8 as u16);
            Ok(word.to_be_bytes().to_vec())
        }

        // ==========================================
        // Fam 0xE: Memoria Indirecta
        // LD Rd, [X], ST [X], Rs, INX, DEX, etc.
        // ==========================================
        "LD" => {
            // Check if pointer [X], [Y], [Z] or direct [addr]
            if has_direct_memory_operand(operands) {
                // Fam 0x8 (32 bits): LD Rd, [0xDirección]
                let rd = expect_reg(&ops, 0, sl)?;
                let addr = parse_bracket_address(&ops, 1, symbols, sl)?;
                let w1: u16 = (0x8 << 12) | ((rd as u16 & 0xF) << 8) | 0x0; // subop 0
                let mut bytes = w1.to_be_bytes().to_vec();
                bytes.extend_from_slice(&addr.to_be_bytes());
                Ok(bytes)
            } else {
                // Fam 0xE (16 bits): LD Rd, [X] / [Y] / [Z]
                let rd = expect_reg(&ops, 0, sl)?;
                let reg = parse_bracket_register(&ops, 1, sl)?;
                let sub = match reg {
                    10 | 11 => 0x0, // X
                    12 | 13 => 0x2, // Y
                    14 | 15 => 0x4, // Z
                    _ => bail!("{}:{}: invalid pointer register for indirect load", sl.file, sl.line_number),
                };
                let word = (0xE << 12) | ((rd as u16 & 0xF) << 8) | (sub & 0xF);
                Ok(word.to_be_bytes().to_vec())
            }
        }
        "ST" => {
            // Two forms: ST [X], Rs  or  ST Rs, [0xDirección]
            if ops.first() == Some(&&Token::LBracket) {
                // ST [X], Rs
                let reg = parse_bracket_register(&ops, 0, sl)?;
                let rs_idx = find_after_bracket(&ops, 0);
                let rs = expect_reg(&ops, rs_idx, sl)?;
                let sub = match reg {
                    10 | 11 => 0x1, // X
                    12 | 13 => 0x3, // Y
                    14 | 15 => 0x5, // Z
                    _ => bail!("{}:{}: invalid pointer register for indirect store", sl.file, sl.line_number),
                };
                let word = (0xE << 12) | ((rs as u16 & 0xF) << 8) | (sub & 0xF);
                Ok(word.to_be_bytes().to_vec())
            } else {
                // ST Rs, [addr] (direct 32-bit)
                let rs = expect_reg(&ops, 0, sl)?;
                let addr = parse_bracket_address(&ops, 1, symbols, sl)?;
                let w1: u16 = (0x8 << 12) | ((rs as u16 & 0xF) << 8) | 0x1; // subop 1 for ST
                let mut bytes = w1.to_be_bytes().to_vec();
                bytes.extend_from_slice(&addr.to_be_bytes());
                Ok(bytes)
            }
        }
        "INX" => Ok(((0xE << 12) | 0x006u16).to_be_bytes().to_vec()),
        "DEX" => Ok(((0xE << 12) | 0x007u16).to_be_bytes().to_vec()),
        "INY" => Ok(((0xE << 12) | 0x008u16).to_be_bytes().to_vec()),
        "DEY" => Ok(((0xE << 12) | 0x009u16).to_be_bytes().to_vec()),
        "INZ" => Ok(((0xE << 12) | 0x00Au16).to_be_bytes().to_vec()),
        "DEZ" => Ok(((0xE << 12) | 0x00Bu16).to_be_bytes().to_vec()),

        // ==========================================
        // Fam 0x9: Control de Flujo (32 bits)
        // JMP, CALL 0xDirección
        // ==========================================
        "JMP" | "CALL" => {
            let addr = expect_imm_or_sym(&ops, 0, symbols, sl)?;
            let sub = match m.as_str() {
                "JMP"  => 0x0,
                "CALL" => 0x1,
                _ => unreachable!(),
            };
            let w1: u16 = (0x9 << 12) | (sub & 0xF);
            let mut bytes = w1.to_be_bytes().to_vec();
            bytes.extend_from_slice(&addr.to_be_bytes());
            Ok(bytes)
        }

        // ==========================================
        // Fam 0xA: Saltos Condicionales (32 bits)
        // JEQ, JNE, JGT, JLT, JGE, JLE, JC, JNC 0xDirección
        // ==========================================
        "JEQ" | "JNE" | "JGT" | "JLT" | "JGE" | "JLE" | "JC" | "JNC" => {
            let addr = expect_imm_or_sym(&ops, 0, symbols, sl)?;
            let sub = match m.as_str() {
                "JEQ" => 0x0,
                "JNE" => 0x1,
                "JGT" => 0x2,
                "JLT" => 0x3,
                "JGE" => 0x4,
                "JLE" => 0x5,
                "JC"  => 0x6,
                "JNC" => 0x7,
                _ => unreachable!(),
            };
            let w1: u16 = (0xA << 12) | (sub & 0xF);
            let mut bytes = w1.to_be_bytes().to_vec();
            bytes.extend_from_slice(&addr.to_be_bytes());
            Ok(bytes)
        }

        _ => bail!("{}:{}: unknown mnemonic '{}'", sl.file, sl.line_number, mnemonic),
    }
}

// ---------------------------------------------------------------------------
// Bracket Helpers
// ---------------------------------------------------------------------------

fn parse_bracket_register(tokens: &[&Token], start: usize, sl: &SourceLine) -> Result<u8> {
    // Expect '[' reg ']'
    if tokens.get(start) != Some(&&Token::LBracket) {
        bail!("{}:{}: expected '['", sl.file, sl.line_number);
    }
    let reg = match tokens.get(start + 1) {
        Some(Token::Register(r)) => *r,
        other => bail!("{}:{}: expected register inside brackets, found {:?}", sl.file, sl.line_number, other),
    };
    if tokens.get(start + 2) != Some(&&Token::RBracket) {
        bail!("{}:{}: expected ']'", sl.file, sl.line_number);
    }
    Ok(reg)
}

fn parse_bracket_address(tokens: &[&Token], start: usize, symbols: &SymbolTable, sl: &SourceLine) -> Result<u16> {
    if tokens.get(start) != Some(&&Token::LBracket) {
        bail!("{}:{}: expected '['", sl.file, sl.line_number);
    }
    let token = tokens.get(start + 1).ok_or_else(|| anyhow::anyhow!("{}:{}: expected address inside brackets", sl.file, sl.line_number))?;
    let addr = resolve_operand(token, symbols, sl)?;
    if tokens.get(start + 2) != Some(&&Token::RBracket) {
        bail!("{}:{}: expected ']'", sl.file, sl.line_number);
    }
    Ok(addr)
}

fn find_after_bracket(tokens: &[&Token], start: usize) -> usize {
    let mut i = start;
    while i < tokens.len() {
        if tokens[i] == &Token::RBracket {
            return i + 1;
        }
        i += 1;
    }
    start + 3
}

// ---------------------------------------------------------------------------
// Unit Tests
// ---------------------------------------------------------------------------

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_encode_system_instructions() {
        let symbols = SymbolTable::new();
        let sl = SourceLine {
            file: "test".into(),
            line_number: 1,
            text: "NOP".into(),
            tokens: vec![],
        };
        let bytes = encode_instruction("NOP", &[], &symbols, &sl).unwrap();
        assert_eq!(bytes, vec![0x00, 0x00]);

        let bytes = encode_instruction("HALT", &[], &symbols, &sl).unwrap();
        assert_eq!(bytes, vec![0x00, 0x01]);
    }
}

