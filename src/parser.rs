use anyhow::{Context, Result, bail};

use crate::lexer::{SourceLine, Token};
use crate::symbols::SymbolTable;

// ---------------------------------------------------------------------------
// Opcode map  (4-bit primary opcode)
// ---------------------------------------------------------------------------
//
// Instruction format (16-bit):
//   [4b opcode] [4b Rd] [4b Rs / imm_hi] [4b sub-opcode / imm_lo]
//
// 32-bit instructions append a 16-bit immediate/address word.
// ---------------------------------------------------------------------------

// Primary opcodes (4 MSBs of first word)
const OP_NOP:  u8 = 0x0;
const OP_MOV:  u8 = 0x1;
const OP_LDI:  u8 = 0x2;
const OP_LD:   u8 = 0x3;
const OP_ST:   u8 = 0x4;
const OP_PUSH: u8 = 0x5;
const OP_POP:  u8 = 0x5;  // same opcode, sub-opcode differentiates
const OP_ALU:  u8 = 0x6;
const OP_JMP:  u8 = 0x7;
const OP_CALL: u8 = 0x8;
const OP_RET:  u8 = 0x9;
const OP_BR:   u8 = 0xA;
const OP_INT:  u8 = 0xB;
const OP_IO:   u8 = 0xC;

// ALU sub-opcodes (4 LSBs when primary = OP_ALU)
const ALU_ADD: u8 = 0x0;
const ALU_ADC: u8 = 0x1;
const ALU_SUB: u8 = 0x2;
const ALU_SBC: u8 = 0x3;
const ALU_AND: u8 = 0x4;
const ALU_OR:  u8 = 0x5;
const ALU_XOR: u8 = 0x6;
const ALU_INC: u8 = 0x7;
const ALU_DEC: u8 = 0x8;
const ALU_LSL: u8 = 0x9;
const ALU_LSR: u8 = 0xA;
const ALU_ROL: u8 = 0xB;
const ALU_ROR: u8 = 0xC;
const ALU_CMP: u8 = 0xD;

// Branch sub-opcodes (4 LSBs when primary = OP_BR)
const BR_EQ: u8 = 0x0;
const BR_NE: u8 = 0x1;
const BR_CS: u8 = 0x2;
const BR_CC: u8 = 0x3;

// INT sub-opcodes
const INT_EI:   u8 = 0x1;
const INT_DI:   u8 = 0x2;
const INT_RETI: u8 = 0x3;
const INT_HALT: u8 = 0x4;

// PUSH/POP sub-opcodes
const SUBOP_PUSH: u8 = 0x0;
const SUBOP_POP:  u8 = 0x1;

// IO sub-opcodes
const IO_IN:  u8 = 0x0;
const IO_OUT: u8 = 0x1;

// LD/ST sub-opcodes for addressing mode
const MEM_DIRECT: u8 = 0x0;     // LD Rd, [addr16]  / ST Rd, [addr16]
const MEM_INDIRECT: u8 = 0x1;   // LD Rd, [X/Y/Z]   / ST [X/Y/Z], Rs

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
// Determine if a pointer register pair is being used
// ---------------------------------------------------------------------------

// Encode pointer register pair to 2-bit code for the Rs field
fn pointer_code(reg: u8) -> u8 {
    match reg {
        10 | 11 => 0x0, // X
        12 | 13 => 0x1, // Y
        14 | 15 => 0x2, // Z
        _ => 0x0,
    }
}

// ---------------------------------------------------------------------------
// Build a 16-bit instruction word
// ---------------------------------------------------------------------------

fn word16(opcode: u8, rd: u8, rs: u8, sub: u8) -> u16 {
    ((opcode as u16 & 0xF) << 12)
        | ((rd as u16 & 0xF) << 8)
        | ((rs as u16 & 0xF) << 4)
        | (sub as u16 & 0xF)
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
    let mut data_addr: u16 = 0x0000; // data segment base (RAM)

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
                        // Resolve from already-known symbols (system or prior .define)
                        if let Some(addr) = symbols.lookup(name) {
                            if in_data {
                                data_addr = addr;
                            } else {
                                pc = addr;
                            }
                        }
                        // If not resolved yet it will be caught in pass 2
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
                    // .equ NAME value  or  .define NAME value
                    if tokens.len() >= idx + 3 {
                        if let Token::Identifier(name) = &tokens[idx + 1] {
                            if let Token::Number(val) = tokens[idx + 2] {
                                let _ = symbols.define_user(name, val);
                                // Ignore duplicate for .define from included files
                            }
                        }
                    }
                }
                ".include" => { /* already handled at lex time */ }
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

fn instruction_size(mnemonic: &str, tokens: &[Token]) -> u16 {
    match mnemonic {
        // 32-bit instructions (have a 16-bit address/immediate payload)
        "JMP" | "CALL" | "BREQ" | "BRNE" | "BRCS" | "BRCC" => 4,

        // LD / ST with direct [address] → 32 bits
        // LD / ST with [X/Y/Z] → 16 bits
        "LD" | "ST" => {
            // Check if any token is a direct memory reference (contains an Identifier or Number inside brackets)
            if has_direct_address(tokens) {
                4
            } else {
                2 // indirect via pointer register
            }
        }

        "LDI" => 2, // immediate is 8-bit, fits in the instruction word

        // Everything else is 16 bits
        _ => 2,
    }
}

/// Returns true if the token list contains a bracketed direct address
/// (i.e., `[identifier]` or `[number]` rather than `[register]`).
fn has_direct_address(tokens: &[Token]) -> bool {
    let mut i = 0;
    while i < tokens.len() {
        if tokens[i] == Token::LBracket {
            if let Some(next) = tokens.get(i + 1) {
                match next {
                    Token::Identifier(_) | Token::Number(_) => return true,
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

        // Skip label at start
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
                        if in_data {
                            // data segment – no PC change in code
                        } else {
                            pc = addr;
                        }
                    }
                    ".data" => {
                        in_data = true;
                    }
                    ".cseg" => {
                        in_data = false;
                    }
                    ".byte" | ".equ" | ".define" | ".include" => {
                        // Handled in pass 1 or lex time; emit nothing
                    }
                    _ => {
                        bail!(
                            "{}:{}: unknown directive '{}'",
                            sl.file,
                            sl.line_number,
                            d
                        );
                    }
                }
                continue;
            }
            Token::Mnemonic(mnemonic) => {
                let rest = &tokens[idx + 1..];
                let bytes = encode_instruction(mnemonic, rest, pc, symbols, sl)
                    .with_context(|| {
                        format!("{}:{}: encoding '{}'", sl.file, sl.line_number, mnemonic)
                    })?;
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
// Resolve a token to a u16 value
// ---------------------------------------------------------------------------

fn resolve_operand(token: &Token, symbols: &SymbolTable, sl: &SourceLine) -> Result<u16> {
    match token {
        Token::Number(n) => Ok(*n),
        Token::Identifier(name) => symbols.lookup(name).ok_or_else(|| {
            anyhow::anyhow!(
                "{}:{}: undefined symbol '{}'",
                sl.file,
                sl.line_number,
                name
            )
        }),
        _ => bail!(
            "{}:{}: expected number or identifier, found {:?}",
            sl.file,
            sl.line_number,
            token
        ),
    }
}

// ---------------------------------------------------------------------------
// Strip commas from token slice (convenience)
// ---------------------------------------------------------------------------

fn strip_commas(tokens: &[Token]) -> Vec<&Token> {
    tokens.iter().filter(|t| !matches!(t, Token::Comma)).collect()
}

// ---------------------------------------------------------------------------
// Instruction encoder
// ---------------------------------------------------------------------------

fn encode_instruction(
    mnemonic: &str,
    operands: &[Token],
    _pc: u16,
    symbols: &SymbolTable,
    sl: &SourceLine,
) -> Result<Vec<u8>> {
    let ops = strip_commas(operands);

    match mnemonic {
        // ---- NOP ----
        "NOP" => {
            let w = word16(OP_NOP, 0, 0, 0);
            Ok(w.to_be_bytes().to_vec())
        }

        // ---- MOV Rd, Rs ----
        "MOV" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let rs = expect_reg(&ops, 1, sl)?;
            let w = word16(OP_MOV, rd, rs, 0);
            Ok(w.to_be_bytes().to_vec())
        }

        // ---- LDI Rd, imm8 ----
        "LDI" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let imm = expect_imm_or_sym(&ops, 1, symbols, sl)?;
            let imm8 = imm as u8;
            let w = word16(OP_LDI, rd, (imm8 >> 4) & 0xF, imm8 & 0xF);
            Ok(w.to_be_bytes().to_vec())
        }

        // ---- LD Rd, [addr16]  |  LD Rd, [X/Y/Z] ----
        "LD" => {
            let rd = expect_reg(&ops, 0, sl)?;
            // Expect '[' ...  ']'
            let inner = resolve_bracket(&ops, 1, symbols, sl)?;
            match inner {
                BracketContent::Register(r) => {
                    let pc = pointer_code(r);
                    let w = word16(OP_LD, rd, pc, MEM_INDIRECT);
                    Ok(w.to_be_bytes().to_vec())
                }
                BracketContent::Address(addr) => {
                    let w1 = word16(OP_LD, rd, 0, MEM_DIRECT);
                    let mut bytes = w1.to_be_bytes().to_vec();
                    bytes.extend_from_slice(&addr.to_be_bytes());
                    Ok(bytes)
                }
            }
        }

        // ---- ST Rd, [addr16]  |  ST [X/Y/Z], Rs ----
        "ST" => {
            // Two forms:
            //   ST Rd, [addr]     – store Rd to direct address
            //   ST [X/Y/Z], Rs   – store Rs via pointer
            if ops.first() == Some(&&Token::LBracket) {
                // ST [X/Y/Z], Rs
                let inner = resolve_bracket(&ops, 0, symbols, sl)?;
                // Rs is after the bracket close
                let rs_idx = find_after_bracket(&ops, 0);
                let rs = expect_reg(&ops, rs_idx, sl)?;
                match inner {
                    BracketContent::Register(r) => {
                        let pc = pointer_code(r);
                        let w = word16(OP_ST, rs, pc, MEM_INDIRECT);
                        Ok(w.to_be_bytes().to_vec())
                    }
                    BracketContent::Address(_) => {
                        bail!("{}:{}: ST [addr], Rs is not valid – use ST Rs, [addr]", sl.file, sl.line_number);
                    }
                }
            } else {
                // ST Rd, [addr]
                let rd = expect_reg(&ops, 0, sl)?;
                let inner = resolve_bracket(&ops, 1, symbols, sl)?;
                match inner {
                    BracketContent::Address(addr) => {
                        let w1 = word16(OP_ST, rd, 0, MEM_DIRECT);
                        let mut bytes = w1.to_be_bytes().to_vec();
                        bytes.extend_from_slice(&addr.to_be_bytes());
                        Ok(bytes)
                    }
                    BracketContent::Register(r) => {
                        // ST Rd, [X] – treat as ST [X], Rd (indirect)
                        let pc = pointer_code(r);
                        let w = word16(OP_ST, rd, pc, MEM_INDIRECT);
                        Ok(w.to_be_bytes().to_vec())
                    }
                }
            }
        }

        // ---- PUSH Rd ----
        "PUSH" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let w = word16(OP_PUSH, rd, 0, SUBOP_PUSH);
            Ok(w.to_be_bytes().to_vec())
        }

        // ---- POP Rd ----
        "POP" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let w = word16(OP_POP, rd, 0, SUBOP_POP);
            Ok(w.to_be_bytes().to_vec())
        }

        // ---- ALU two-operand: ADD, ADC, SUB, SBC, AND, OR, XOR, CMP ----
        "ADD" | "ADC" | "SUB" | "SBC" | "AND" | "OR" | "XOR" | "CMP" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let rs = expect_reg(&ops, 1, sl)?;
            let sub = match mnemonic {
                "ADD" => ALU_ADD,
                "ADC" => ALU_ADC,
                "SUB" => ALU_SUB,
                "SBC" => ALU_SBC,
                "AND" => ALU_AND,
                "OR"  => ALU_OR,
                "XOR" => ALU_XOR,
                "CMP" => ALU_CMP,
                _ => unreachable!(),
            };
            let w = word16(OP_ALU, rd, rs, sub);
            Ok(w.to_be_bytes().to_vec())
        }

        // ---- ALU single-operand: INC, DEC, LSL, LSR, ROL, ROR ----
        "INC" | "DEC" | "LSL" | "LSR" | "ROL" | "ROR" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let sub = match mnemonic {
                "INC" => ALU_INC,
                "DEC" => ALU_DEC,
                "LSL" => ALU_LSL,
                "LSR" => ALU_LSR,
                "ROL" => ALU_ROL,
                "ROR" => ALU_ROR,
                _ => unreachable!(),
            };
            let w = word16(OP_ALU, rd, 0, sub);
            Ok(w.to_be_bytes().to_vec())
        }

        // ---- JMP addr16 ----
        "JMP" => {
            let addr = expect_imm_or_sym(&ops, 0, symbols, sl)?;
            let w1 = word16(OP_JMP, 0, 0, 0);
            let mut bytes = w1.to_be_bytes().to_vec();
            bytes.extend_from_slice(&addr.to_be_bytes());
            Ok(bytes)
        }

        // ---- CALL addr16 ----
        "CALL" => {
            let addr = expect_imm_or_sym(&ops, 0, symbols, sl)?;
            let w1 = word16(OP_CALL, 0, 0, 0);
            let mut bytes = w1.to_be_bytes().to_vec();
            bytes.extend_from_slice(&addr.to_be_bytes());
            Ok(bytes)
        }

        // ---- RET ----
        "RET" => {
            let w = word16(OP_RET, 0, 0, 0);
            Ok(w.to_be_bytes().to_vec())
        }

        // ---- RETI ----
        "RETI" => {
            let w = word16(OP_INT, 0, 0, INT_RETI);
            Ok(w.to_be_bytes().to_vec())
        }

        // ---- Branch instructions: BREQ, BRNE, BRCS, BRCC ----
        "BREQ" | "BRNE" | "BRCS" | "BRCC" => {
            let addr = expect_imm_or_sym(&ops, 0, symbols, sl)?;
            let sub = match mnemonic {
                "BREQ" => BR_EQ,
                "BRNE" => BR_NE,
                "BRCS" => BR_CS,
                "BRCC" => BR_CC,
                _ => unreachable!(),
            };
            let w1 = word16(OP_BR, 0, 0, sub);
            let mut bytes = w1.to_be_bytes().to_vec();
            bytes.extend_from_slice(&addr.to_be_bytes());
            Ok(bytes)
        }

        // ---- EI ----
        "EI" => {
            let w = word16(OP_INT, 0, 0, INT_EI);
            Ok(w.to_be_bytes().to_vec())
        }

        // ---- DI ----
        "DI" => {
            let w = word16(OP_INT, 0, 0, INT_DI);
            Ok(w.to_be_bytes().to_vec())
        }

        // ---- HALT ----
        "HALT" => {
            let w = word16(OP_INT, 0, 0, INT_HALT);
            Ok(w.to_be_bytes().to_vec())
        }

        // ---- IN Rd, [port] ----
        "IN" => {
            let rd = expect_reg(&ops, 0, sl)?;
            let addr = expect_imm_or_sym(&ops, 1, symbols, sl)?;
            let w1 = word16(OP_IO, rd, 0, IO_IN);
            let mut bytes = w1.to_be_bytes().to_vec();
            bytes.extend_from_slice(&addr.to_be_bytes());
            Ok(bytes)
        }

        // ---- OUT [port], Rs ----
        "OUT" => {
            // OUT can be: OUT [port], Rs  or OUT port, Rs
            let addr = expect_imm_or_sym(&ops, 0, symbols, sl)?;
            let rs = expect_reg(&ops, 1, sl)?;
            let w1 = word16(OP_IO, rs, 0, IO_OUT);
            let mut bytes = w1.to_be_bytes().to_vec();
            bytes.extend_from_slice(&addr.to_be_bytes());
            Ok(bytes)
        }

        _ => bail!(
            "{}:{}: unknown mnemonic '{}'",
            sl.file,
            sl.line_number,
            mnemonic
        ),
    }
}

// ---------------------------------------------------------------------------
// Helper: expect a register at position `pos` in the operand list
// ---------------------------------------------------------------------------

fn expect_reg(ops: &[&Token], pos: usize, sl: &SourceLine) -> Result<u8> {
    match ops.get(pos) {
        Some(Token::Register(r)) => Ok(*r),
        other => bail!(
            "{}:{}: expected register at operand {}, found {:?}",
            sl.file,
            sl.line_number,
            pos + 1,
            other
        ),
    }
}

// ---------------------------------------------------------------------------
// Helper: expect a number or symbol at position `pos`
// ---------------------------------------------------------------------------

fn expect_imm_or_sym(
    ops: &[&Token],
    pos: usize,
    symbols: &SymbolTable,
    sl: &SourceLine,
) -> Result<u16> {
    match ops.get(pos) {
        Some(Token::Number(n)) => Ok(*n),
        Some(Token::Identifier(name)) => symbols.lookup(name).ok_or_else(|| {
            anyhow::anyhow!(
                "{}:{}: undefined symbol '{}'",
                sl.file,
                sl.line_number,
                name
            )
        }),
        other => bail!(
            "{}:{}: expected immediate value or symbol at operand {}, found {:?}",
            sl.file,
            sl.line_number,
            pos + 1,
            other
        ),
    }
}

// ---------------------------------------------------------------------------
// Bracket content: resolved via resolve_bracket (below)
// ---------------------------------------------------------------------------

enum BracketContent {
    Register(u8),
    Address(u16),
}

/// Find the index of the first token after a bracket pair starting at `start`.
fn find_after_bracket(_ops: &[&Token], start: usize) -> usize {
    // Skip '[', content, ']'
    start + 3
}

fn resolve_bracket(
    ops: &[&Token],
    start: usize,
    symbols: &SymbolTable,
    sl: &SourceLine,
) -> Result<BracketContent> {
    if ops.get(start) != Some(&&Token::LBracket) {
        bail!(
            "{}:{}: expected '[' at operand position {}",
            sl.file,
            sl.line_number,
            start + 1
        );
    }
    let content = ops.get(start + 1).ok_or_else(|| {
        anyhow::anyhow!(
            "{}:{}: expected content inside brackets",
            sl.file,
            sl.line_number
        )
    })?;
    if ops.get(start + 2) != Some(&&Token::RBracket) {
        bail!(
            "{}:{}: expected ']' after bracket content",
            sl.file,
            sl.line_number
        );
    }

    match content {
        Token::Register(r) => Ok(BracketContent::Register(*r)),
        Token::Number(n) => Ok(BracketContent::Address(*n)),
        Token::Identifier(name) => {
            let addr = symbols.lookup(name).ok_or_else(|| {
                anyhow::anyhow!(
                    "{}:{}: undefined symbol '{}' in memory reference",
                    sl.file,
                    sl.line_number,
                    name
                )
            })?;
            Ok(BracketContent::Address(addr))
        }
        _ => bail!(
            "{}:{}: unexpected token inside brackets: {:?}",
            sl.file,
            sl.line_number,
            content
        ),
    }
}
