//! Minimal assembler helpers shared by tests and the optional CLI binary.

extern crate std;

use std::{borrow::ToOwned, vec};
use std::{collections::BTreeMap, string::String, vec::Vec};

use thiserror::Error;

/// Errors returned by the minimal M68k assembler.
#[derive(Debug, Error)]
pub enum AssemblerError {
    /// Assembly emitted no bytes.
    #[error("assembly produced no bytes")]
    EmptyOutput,

    /// Assembly emitted no address records.
    #[error("assembly produced no addresses")]
    EmptyAddresses,

    /// The assembled sparse image cannot be flattened due to range overflow.
    #[error("assembled image range overflow")]
    ImageRangeOverflow,

    /// A label was defined more than once.
    #[error("duplicate label: {0}")]
    DuplicateLabel(String),

    /// `ORG` resolved to a negative address.
    #[error("org address must be non-negative")]
    NegativeOrgAddress,

    /// Program counter arithmetic overflowed during assembly.
    #[error("assembler pc overflow")]
    PcOverflow,

    /// `DC.B` received a value outside the byte range.
    #[error("dc.b value out of range: {0}")]
    DcByteOutOfRange(i64),

    /// `TRAP` vector was outside the supported range.
    #[error("trap vector out of range: {0}")]
    TrapVectorOutOfRange(i64),

    /// `BRA` with a size suffix did not include an operand.
    #[error("bra size suffix requires an operand")]
    MissingBraOperand,

    /// `BRA` target resolved to a negative absolute address.
    #[error("bra absolute target cannot be negative")]
    NegativeBraTarget,

    /// `BRA` displacement cannot be encoded in the supported short form.
    #[error("bra displacement must be signed 8-bit and non-zero, got {0}")]
    InvalidBraDisplacement(i64),

    /// `MOVE.B #imm,...` immediate was outside the byte range.
    #[error("move.b immediate out of range: {0}")]
    MoveImmediateOutOfRange(i64),

    /// Statement is not yet supported by this assembler.
    #[error("unsupported assembly statement: {0}")]
    UnsupportedStatement(String),

    /// A label declaration contained no name.
    #[error("empty label")]
    EmptyLabel,

    /// An absolute long address resolved to a negative value.
    #[error("absolute long address must be non-negative, got {0}")]
    NegativeAbsoluteLongAddress(i64),

    /// Two-operand instruction was missing the comma separator.
    #[error("expected two operands separated by comma")]
    MissingOperandSeparator,

    /// Numeric expression was empty.
    #[error("expected number")]
    MissingNumber,

    /// Hexadecimal number syntax was invalid.
    #[error("invalid hex number: {0}")]
    InvalidHexNumber(String),

    /// Decimal number syntax was invalid.
    #[error("invalid decimal number: {0}")]
    InvalidDecimalNumber(String),
}

/// Assembles a focused M68k syntax subset into sparse `(address, byte)` records.
pub fn assemble_program(
    source: &str,
    default_origin: u32,
) -> Result<Vec<(u32, u8)>, AssemblerError> {
    let lines: Vec<&str> = source.lines().collect();
    let labels = first_pass_labels(&lines, default_origin)?;
    second_pass_emit(&lines, &labels, default_origin)
}

/// Parses a non-negative address argument using the assembler's numeric syntax.
pub fn parse_origin_arg(value: &str) -> Result<u32, AssemblerError> {
    let parsed = parse_number(value)?;
    if parsed < 0 {
        return Err(AssemblerError::NegativeOrgAddress);
    }
    Ok(parsed as u32)
}

/// Converts sparse assembled bytes into a dense binary image.
pub fn flatten_sparse_image(assembled: &[(u32, u8)]) -> Result<Vec<u8>, AssemblerError> {
    let min = assembled
        .iter()
        .map(|(address, _)| *address)
        .min()
        .ok_or(AssemblerError::EmptyAddresses)?;
    let max = assembled
        .iter()
        .map(|(address, _)| *address)
        .max()
        .ok_or(AssemblerError::EmptyAddresses)?;

    let len = max
        .checked_sub(min)
        .and_then(|delta| delta.checked_add(1))
        .ok_or(AssemblerError::ImageRangeOverflow)?;

    let mut image = vec![0_u8; len as usize];
    for (address, value) in assembled.iter().copied() {
        image[(address - min) as usize] = value;
    }

    Ok(image)
}

fn first_pass_labels(
    lines: &[&str],
    default_origin: u32,
) -> Result<BTreeMap<String, u32>, AssemblerError> {
    let mut labels = BTreeMap::new();
    let mut pc = default_origin;
    for line in lines {
        let cleaned = strip_comments(line).trim();
        if cleaned.is_empty() {
            continue;
        }

        let (label, rest) = split_label(cleaned)?;
        if let Some(name) = label
            && labels.insert(name.clone(), pc).is_some()
        {
            return Err(AssemblerError::DuplicateLabel(name));
        }

        let statement = rest.trim();
        if statement.is_empty() {
            continue;
        }

        if starts_with_kw(statement, "ORG") {
            let expr = statement[3..].trim();
            let value = parse_number(expr)?;
            if value < 0 {
                return Err(AssemblerError::NegativeOrgAddress);
            }
            pc = value as u32;
            continue;
        }

        pc = pc
            .checked_add(statement_size(statement)? as u32)
            .ok_or(AssemblerError::PcOverflow)?;
    }
    Ok(labels)
}

fn second_pass_emit(
    lines: &[&str],
    labels: &BTreeMap<String, u32>,
    default_origin: u32,
) -> Result<Vec<(u32, u8)>, AssemblerError> {
    let mut out = Vec::new();
    let mut pc = default_origin;

    for line in lines {
        let cleaned = strip_comments(line).trim();
        if cleaned.is_empty() {
            continue;
        }

        let (_, rest) = split_label(cleaned)?;
        let statement = rest.trim();
        if statement.is_empty() {
            continue;
        }

        if starts_with_kw(statement, "ORG") {
            let expr = statement[3..].trim();
            let value = parse_number(expr)?;
            if value < 0 {
                return Err(AssemblerError::NegativeOrgAddress);
            }
            pc = value as u32;
            continue;
        }

        if starts_with_kw(statement, "DC.B") {
            let exprs = statement[4..].trim();
            for expr in exprs.split(',').map(str::trim).filter(|it| !it.is_empty()) {
                let value = parse_number(expr)?;
                if !(0..=0xff).contains(&value) {
                    return Err(AssemblerError::DcByteOutOfRange(value));
                }
                emit_byte(&mut out, pc, value as u8);
                pc = pc.wrapping_add(1);
            }
            continue;
        }

        if eq_kw(statement, "NOP") {
            emit_word(&mut out, pc, 0x4e71);
            pc = pc.wrapping_add(2);
            continue;
        }

        if starts_with_kw(statement, "TRAP") {
            let vector_expr = statement[4..].trim().trim_start_matches('#').trim();
            let vector = parse_number(vector_expr)?;
            if !(0..=15).contains(&vector) {
                return Err(AssemblerError::TrapVectorOutOfRange(vector));
            }
            emit_word(&mut out, pc, 0x4e40 | (vector as u16));
            pc = pc.wrapping_add(2);
            continue;
        }

        if starts_with_kw(statement, "BRA") {
            let tail = statement[3..].trim();
            let target_expr = if tail.starts_with('.') {
                let Some(space_idx) = tail.find(char::is_whitespace) else {
                    return Err(AssemblerError::MissingBraOperand);
                };
                tail[space_idx..].trim()
            } else {
                tail
            };
            let label_name = target_expr.to_ascii_uppercase();
            let target = if let Some(target) = labels.get(&label_name).copied() {
                target
            } else {
                let parsed = parse_number(target_expr)?;
                if parsed < 0 {
                    return Err(AssemblerError::NegativeBraTarget);
                }
                parsed as u32
            };
            let next_pc = pc.wrapping_add(2);
            let displacement = target as i64 - next_pc as i64;
            if !(-128..=127).contains(&displacement) || displacement == 0 {
                return Err(AssemblerError::InvalidBraDisplacement(displacement));
            }
            let opcode = 0x6000_u16 | ((displacement as i8) as u8 as u16);
            emit_word(&mut out, pc, opcode);
            pc = pc.wrapping_add(2);
            continue;
        }

        if starts_with_kw(statement, "MOVE.B") {
            let operands = statement[6..].trim();
            let (src, dst) = split_operands(operands)?;
            let imm_expr = src.trim().trim_start_matches('#').trim();
            let immediate = parse_number(imm_expr)?;
            if !(0..=0xff).contains(&immediate) {
                return Err(AssemblerError::MoveImmediateOutOfRange(immediate));
            }
            let address = parse_address_long(dst.trim())?;
            emit_word(&mut out, pc, 0x13fc);
            emit_word(&mut out, pc.wrapping_add(2), immediate as u16);
            emit_long(&mut out, pc.wrapping_add(4), address);
            pc = pc.wrapping_add(8);
            continue;
        }

        if starts_with_kw(statement, "CLR.B") {
            let operand = statement[5..].trim();
            let address = parse_address_long(operand)?;
            emit_word(&mut out, pc, 0x4239);
            emit_long(&mut out, pc.wrapping_add(2), address);
            pc = pc.wrapping_add(6);
            continue;
        }

        return Err(AssemblerError::UnsupportedStatement(statement.to_owned()));
    }

    Ok(out)
}

fn split_label(line: &str) -> Result<(Option<String>, &str), AssemblerError> {
    let Some(colon_idx) = line.find(':') else {
        return Ok((None, line));
    };
    let (label, rest_with_colon) = line.split_at(colon_idx);
    if label.trim().is_empty() {
        return Err(AssemblerError::EmptyLabel);
    }
    Ok((
        Some(label.trim().to_ascii_uppercase()),
        &rest_with_colon[1..],
    ))
}

fn parse_address_long(value: &str) -> Result<u32, AssemblerError> {
    let trimmed = value.trim().trim_end_matches(".L").trim();
    let parsed = parse_number(trimmed)?;
    if parsed < 0 {
        return Err(AssemblerError::NegativeAbsoluteLongAddress(parsed));
    }
    Ok(parsed as u32)
}

fn split_operands(value: &str) -> Result<(&str, &str), AssemblerError> {
    let Some(comma_idx) = value.find(',') else {
        return Err(AssemblerError::MissingOperandSeparator);
    };
    let (left, right_with_comma) = value.split_at(comma_idx);
    Ok((left.trim(), right_with_comma[1..].trim()))
}

fn statement_size(statement: &str) -> Result<usize, AssemblerError> {
    if starts_with_kw(statement, "ORG") {
        return Ok(0);
    }
    if eq_kw(statement, "NOP") {
        return Ok(2);
    }
    if starts_with_kw(statement, "TRAP") {
        return Ok(2);
    }
    if starts_with_kw(statement, "BRA") {
        return Ok(2);
    }
    if starts_with_kw(statement, "MOVE.B") {
        return Ok(8);
    }
    if starts_with_kw(statement, "CLR.B") {
        return Ok(6);
    }
    if starts_with_kw(statement, "DC.B") {
        let count = statement[4..]
            .split(',')
            .map(str::trim)
            .filter(|it| !it.is_empty())
            .count();
        return Ok(count);
    }
    Err(AssemblerError::UnsupportedStatement(statement.to_owned()))
}

fn parse_number(value: &str) -> Result<i64, AssemblerError> {
    let trimmed = value.trim();
    if trimmed.is_empty() {
        return Err(AssemblerError::MissingNumber);
    }

    let (sign, body) = if let Some(rest) = trimmed.strip_prefix('-') {
        (-1_i64, rest)
    } else if let Some(rest) = trimmed.strip_prefix('+') {
        (1_i64, rest)
    } else {
        (1_i64, trimmed)
    };

    let parsed = if let Some(hex) = body.strip_prefix('$') {
        i64::from_str_radix(hex, 16)
            .map_err(|_| AssemblerError::InvalidHexNumber(trimmed.to_owned()))?
    } else if let Some(hex) = body.strip_prefix("0x") {
        i64::from_str_radix(hex, 16)
            .map_err(|_| AssemblerError::InvalidHexNumber(trimmed.to_owned()))?
    } else {
        body.parse::<i64>()
            .map_err(|_| AssemblerError::InvalidDecimalNumber(trimmed.to_owned()))?
    };

    Ok(sign * parsed)
}

fn strip_comments(line: &str) -> &str {
    let semi = line.find(';');
    let slash = line.find("//");
    let cutoff = match (semi, slash) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (Some(a), None) => Some(a),
        (None, Some(b)) => Some(b),
        (None, None) => None,
    };
    match cutoff {
        Some(idx) => &line[..idx],
        None => line,
    }
}

fn starts_with_kw(statement: &str, keyword: &str) -> bool {
    statement
        .to_ascii_uppercase()
        .starts_with(&keyword.to_ascii_uppercase())
}

fn eq_kw(statement: &str, keyword: &str) -> bool {
    statement.trim().eq_ignore_ascii_case(keyword)
}

fn emit_byte(out: &mut Vec<(u32, u8)>, address: u32, value: u8) {
    out.push((address, value));
}

fn emit_word(out: &mut Vec<(u32, u8)>, address: u32, value: u16) {
    emit_byte(out, address, (value >> 8) as u8);
    emit_byte(out, address.wrapping_add(1), value as u8);
}

fn emit_long(out: &mut Vec<(u32, u8)>, address: u32, value: u32) {
    emit_word(out, address, (value >> 16) as u16);
    emit_word(out, address.wrapping_add(2), value as u16);
}
