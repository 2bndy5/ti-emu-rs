//! Minimal disassembler helpers shared by tests and the optional CLI binary.

extern crate std;

use std::{borrow::ToOwned, format, string::String};

use thiserror::Error;

/// Errors returned by the minimal M68k disassembler.
#[derive(Debug, Error)]
pub enum DisassemblerError {
    /// Disassembly requires a non-empty input buffer.
    #[error("disassembly produced no output")]
    EmptyInput,

    /// Address arithmetic overflowed while advancing the program counter.
    #[error("disassembly address overflow")]
    AddressOverflow,
}

/// Disassembles bytes into a focused M68k assembly syntax subset.
///
/// Unknown byte sequences are preserved using `DC.B` lines so the output can be
/// reassembled by the minimal assembler.
pub fn disassemble_bytes(bytes: &[u8], origin: u32) -> Result<String, DisassemblerError> {
    if bytes.is_empty() {
        return Err(DisassemblerError::EmptyInput);
    }

    let mut output = format!("ORG ${origin:08X}\n");
    let mut offset = 0usize;

    while offset < bytes.len() {
        let address = origin
            .checked_add(offset as u32)
            .ok_or(DisassemblerError::AddressOverflow)?;

        if let Some((statement, consumed)) = try_decode_instruction(bytes, offset, address)? {
            output.push_str(&statement);
            output.push('\n');
            offset += consumed;
            continue;
        }

        output.push_str(&format!("DC.B ${:02X}\n", bytes[offset]));
        offset += 1;
    }

    Ok(output)
}

fn try_decode_instruction(
    bytes: &[u8],
    offset: usize,
    address: u32,
) -> Result<Option<(String, usize)>, DisassemblerError> {
    let Some(opcode) = read_be_u16(bytes, offset) else {
        return Ok(None);
    };

    if opcode == 0x4e71 {
        return Ok(Some(("NOP".to_owned(), 2)));
    }

    if opcode & 0xfff0 == 0x4e40 {
        let vector = opcode & 0x000f;
        return Ok(Some((format!("TRAP #{vector}"), 2)));
    }

    if opcode & 0xff00 == 0x6000 {
        let displacement = (opcode as u8) as i8;
        if displacement != 0 {
            let next_pc = address
                .checked_add(2)
                .ok_or(DisassemblerError::AddressOverflow)?;
            let target = if displacement >= 0 {
                next_pc.wrapping_add(displacement as u32)
            } else {
                next_pc.wrapping_sub((-displacement) as u32)
            };
            return Ok(Some((format!("BRA ${target:08X}"), 2)));
        }
    }

    if opcode == 0x13fc {
        let Some(immediate_word) = read_be_u16(bytes, offset + 2) else {
            return Ok(None);
        };
        let Some(address_long) = read_be_u32(bytes, offset + 4) else {
            return Ok(None);
        };
        return Ok(Some((
            format!(
                "MOVE.B #${:02X}, ${address_long:08X}.L",
                immediate_word & 0x00ff
            ),
            8,
        )));
    }

    if opcode == 0x4239 {
        let Some(address_long) = read_be_u32(bytes, offset + 2) else {
            return Ok(None);
        };
        return Ok(Some((format!("CLR.B ${address_long:08X}.L"), 6)));
    }

    Ok(None)
}

fn read_be_u16(bytes: &[u8], offset: usize) -> Option<u16> {
    let hi = *bytes.get(offset)? as u16;
    let lo = *bytes.get(offset + 1)? as u16;
    Some((hi << 8) | lo)
}

fn read_be_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let upper = read_be_u16(bytes, offset)? as u32;
    let lower = read_be_u16(bytes, offset + 2)? as u32;
    Some((upper << 16) | lower)
}

#[cfg(test)]
mod tests {
    use super::disassemble_bytes;

    #[test]
    fn disassembles_supported_instruction_subset() {
        let bytes = [
            0x4e, 0x71, 0x4e, 0x4a, 0x60, 0x02, 0x13, 0xfc, 0x00, 0x7a, 0x00, 0x00, 0x02,
            0x10, 0x42, 0x39, 0x00, 0x00, 0x02, 0x11,
        ];
        let output = disassemble_bytes(&bytes, 0x0100).expect("disassembly succeeds");

        assert_eq!(
            output,
            concat!(
                "ORG $00000100\n",
                "NOP\n",
                "TRAP #10\n",
                "BRA $00000108\n",
                "MOVE.B #$7A, $00000210.L\n",
                "CLR.B $00000211.L\n"
            )
        );
    }

    #[test]
    fn falls_back_to_dc_b_for_unknown_bytes() {
        let bytes = [0x12, 0x34, 0x56];
        let output = disassemble_bytes(&bytes, 0).expect("disassembly succeeds");

        assert_eq!(output, "ORG $00000000\nDC.B $12\nDC.B $34\nDC.B $56\n");
    }
}
