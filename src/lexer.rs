use anyhow::{Context, Result, bail};
use std::fmt;
use std::fs;
use std::path::Path;

// ---------------------------------------------------------------------------
// Token types
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq)]
pub enum Token {
    // Mnemonics (instructions)
    Mnemonic(String),
    // Registers: stores the register number 0..15
    Register(u8),
    // Numeric literal (already resolved to u16)
    Number(u16),
    // Label definition  (e.g. "LOOP:")
    Label(String),
    // Identifier (variable name, constant name, label reference)
    Identifier(String),
    // Directives
    Directive(String),
    // Brackets
    LBracket,
    RBracket,
    // Comma separator
    Comma,
}

impl fmt::Display for Token {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Token::Mnemonic(m) => write!(f, "MNEMONIC({})", m),
            Token::Register(r) => write!(f, "R{}", r),
            Token::Number(n) => write!(f, "0x{:04X}", n),
            Token::Label(l) => write!(f, "LABEL({})", l),
            Token::Identifier(id) => write!(f, "ID({})", id),
            Token::Directive(d) => write!(f, "DIR({})", d),
            Token::LBracket => write!(f, "["),
            Token::RBracket => write!(f, "]"),
            Token::Comma => write!(f, ","),
        }
    }
}

// ---------------------------------------------------------------------------
// Source line tracking – keeps original text for the listing file
// ---------------------------------------------------------------------------

#[derive(Debug, Clone)]
pub struct SourceLine {
    pub file: String,
    pub line_number: usize,
    pub text: String,
    pub tokens: Vec<Token>,
}

// ---------------------------------------------------------------------------
// Known mnemonics
// ---------------------------------------------------------------------------

const MNEMONICS: &[&str] = &[
    "NOP", "HALT", "EI", "DI", "RET", "RETI",
    "ADD", "ADC", "SUB", "SBC", "INC", "DEC",
    "MUL", "DIV", "MOD",
    "AND", "OR", "XOR", "NOT", "SHL", "SHR", "ROL", "ROR",
    "BSET", "BCLR", "BTGL", "BTST",
    "MOV", "XCH",
    "PUSH", "POP",
    "LDI", "ADDI", "SUBI",
    "LD", "ST",
    "INX", "DEX", "INY", "DEY", "INZ", "DEZ",
    "JMP", "CALL",
    "JEQ", "JNE", "JGT", "JLT", "JGE", "JLE", "JC", "JNC",
];

fn is_mnemonic(word: &str) -> bool {
    MNEMONICS.iter().any(|m| m.eq_ignore_ascii_case(word))
}

// ---------------------------------------------------------------------------
// Register resolution
// ---------------------------------------------------------------------------

fn resolve_register(word: &str) -> Option<u8> {
    let upper = word.to_ascii_uppercase();
    match upper.as_str() {
        // Direct register names R0..R15
        _ if upper.starts_with('R') => {
            upper[1..].parse::<u8>().ok().filter(|&n| n <= 15)
        }
        // 16-bit pointer aliases – high bytes
        "XH" => Some(11),
        "XL" => Some(10),
        "YH" => Some(13),
        "YL" => Some(12),
        "ZH" => Some(15),
        "ZL" => Some(14),
        // Full pointer names (treated as high byte for LDI-style loads)
        "X" => Some(10), // points to pair base (low)
        "Y" => Some(12),
        "Z" => Some(14),
        _ => None,
    }
}

// ---------------------------------------------------------------------------
// Number parsing
// ---------------------------------------------------------------------------

fn parse_number(s: &str) -> Option<u16> {
    if let Some(hex) = s.strip_prefix("0x").or_else(|| s.strip_prefix("0X")) {
        u16::from_str_radix(hex, 16).ok()
    } else if let Some(bin) = s.strip_prefix("0b").or_else(|| s.strip_prefix("0B")) {
        u16::from_str_radix(bin, 2).ok()
    } else {
        s.parse::<u16>().ok()
    }
}

// ---------------------------------------------------------------------------
// Tokenise a single line (without includes)
// ---------------------------------------------------------------------------

fn tokenize_line(line: &str) -> Result<Vec<Token>> {
    let mut tokens = Vec::new();

    // Strip comments
    let code = match line.find(';') {
        Some(pos) => &line[..pos],
        None => line,
    };

    let code = code.trim();
    if code.is_empty() {
        return Ok(tokens);
    }

    // We walk character by character to handle brackets, commas, and words.
    let chars: Vec<char> = code.chars().collect();
    let len = chars.len();
    let mut i = 0;

    while i < len {
        let ch = chars[i];

        // Skip whitespace
        if ch.is_ascii_whitespace() {
            i += 1;
            continue;
        }

        // Comma
        if ch == ',' {
            tokens.push(Token::Comma);
            i += 1;
            continue;
        }

        // Brackets
        if ch == '[' {
            tokens.push(Token::LBracket);
            i += 1;
            continue;
        }
        if ch == ']' {
            tokens.push(Token::RBracket);
            i += 1;
            continue;
        }

        // Directive (starts with '.')
        if ch == '.' {
            let start = i;
            i += 1;
            while i < len && (chars[i].is_ascii_alphanumeric() || chars[i] == '_') {
                i += 1;
            }
            let word = chars[start..i].iter().collect::<String>().to_ascii_lowercase();
            tokens.push(Token::Directive(word));
            continue;
        }

        // Word: identifier, register, mnemonic, label, or number
        if ch.is_ascii_alphanumeric() || ch == '_' {
            let start = i;
            while i < len
                && (chars[i].is_ascii_alphanumeric() || chars[i] == '_')
            {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();

            // Check for label (word followed by ':')
            if i < len && chars[i] == ':' {
                tokens.push(Token::Label(word.to_ascii_uppercase()));
                i += 1; // skip ':'
                continue;
            }

            // Try number
            if let Some(num) = parse_number(&word) {
                tokens.push(Token::Number(num));
                continue;
            }

            // Try register
            if let Some(reg) = resolve_register(&word) {
                tokens.push(Token::Register(reg));
                continue;
            }

            // Try mnemonic
            let upper = word.to_ascii_uppercase();
            if is_mnemonic(&upper) {
                tokens.push(Token::Mnemonic(upper));
                continue;
            }

            // Otherwise it's an identifier
            tokens.push(Token::Identifier(upper));
            continue;
        }

        // Handle negative numbers or unknown chars
        if ch == '-' {
            // Negative number: read digits after '-'
            let start = i;
            i += 1;
            while i < len && chars[i].is_ascii_digit() {
                i += 1;
            }
            let word: String = chars[start..i].iter().collect();
            if let Ok(val) = word.parse::<i16>() {
                tokens.push(Token::Number(val as u16));
                continue;
            }
        }

        // String literal in quotes (for .include)
        if ch == '"' {
            i += 1; // skip opening quote
            let start = i;
            while i < len && chars[i] != '"' {
                i += 1;
            }
            let s: String = chars[start..i].iter().collect();
            tokens.push(Token::Identifier(s)); // store filename as identifier
            if i < len {
                i += 1; // skip closing quote
            }
            continue;
        }

        bail!("Unexpected character '{}' in line: {}", ch, line);
    }

    Ok(tokens)
}

// ---------------------------------------------------------------------------
// Public API: tokenize a full file (handles .include recursively)
// ---------------------------------------------------------------------------

pub fn tokenize_file(path: &str) -> Result<Vec<SourceLine>> {
    let base_dir = Path::new(path)
        .parent()
        .unwrap_or_else(|| Path::new("."));
    let content = fs::read_to_string(path)
        .with_context(|| format!("Cannot read source file '{}'", path))?;
    tokenize_source(&content, path, base_dir)
}

fn tokenize_source(content: &str, filename: &str, base_dir: &Path) -> Result<Vec<SourceLine>> {
    let mut lines = Vec::new();

    for (line_idx, raw_line) in content.lines().enumerate() {
        let line_number = line_idx + 1;
        let tokens = tokenize_line(raw_line)
            .with_context(|| format!("{}:{}: tokenization error", filename, line_number))?;

        // Handle .include directive inline
        if tokens.len() >= 2 {
            if let Token::Directive(ref d) = tokens[0] {
                if d == ".include" {
                    if let Token::Identifier(ref inc_file) = tokens[1] {
                        let inc_path = base_dir.join(inc_file);
                        let inc_content = fs::read_to_string(&inc_path).with_context(|| {
                            format!(
                                "{}:{}: cannot open include file '{}'",
                                filename, line_number, inc_file
                            )
                        })?;
                        let mut inc_lines = tokenize_source(
                            &inc_content,
                            inc_path.to_str().unwrap_or(inc_file),
                            inc_path.parent().unwrap_or(base_dir),
                        )?;
                        // Add a comment-only source line so the listing shows the include
                        lines.push(SourceLine {
                            file: filename.to_string(),
                            line_number,
                            text: raw_line.to_string(),
                            tokens: vec![], // no codegen for the .include line itself
                        });
                        lines.append(&mut inc_lines);
                        continue;
                    }
                }
            }
        }

        lines.push(SourceLine {
            file: filename.to_string(),
            line_number,
            text: raw_line.to_string(),
            tokens,
        });
    }

    Ok(lines)
}
