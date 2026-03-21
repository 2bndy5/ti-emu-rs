//! module specific to snapshot encoding/decoding

/// In-house M68K snapshot format markers
pub const SNAPSHOT_MAGIC: [u8; 4] = *b"M68K";
/// Snapshot format version number
pub const SNAPSHOT_VERSION: u16 = 1;

use super::StatusRegisterModel;
use crate::{M68k, M68kDebugProbe, M68kError};

impl<T> M68k<T>
where
    T: M68kDebugProbe,
{
    pub(super) fn encode_state(&self) -> [u8; 92] {
        let mut bytes = [0u8; 92];
        let mut index = 0;
        bytes[index..SNAPSHOT_MAGIC.len()].copy_from_slice(&SNAPSHOT_MAGIC);
        index += SNAPSHOT_MAGIC.len();
        let version_len = index + 2;
        bytes[index..version_len].copy_from_slice(&SNAPSHOT_VERSION.to_be_bytes());
        index = version_len;
        let mut reg_edn = index + 4;
        for value in self.state.registers.d {
            bytes[index..reg_edn].copy_from_slice(&value.to_be_bytes());
            index = reg_edn;
            reg_edn = index + 4;
        }
        for value in self.state.registers.a {
            bytes[index..reg_edn].copy_from_slice(&value.to_be_bytes());
            index = reg_edn;
            reg_edn = index + 4;
        }
        for value in [
            self.state.registers.pc,
            self.state.registers.usp,
            self.state.registers.ssp,
        ] {
            bytes[index..reg_edn].copy_from_slice(&value.to_be_bytes());
            index = reg_edn;
            reg_edn = index + 4;
        }
        let sr_len = index + 2;
        bytes[index..sr_len].copy_from_slice(&self.state.sr.to_u16().to_be_bytes());
        index = sr_len;
        let cycles_len = index + 8;
        bytes[index..cycles_len].copy_from_slice(&self.state.total_cycles.to_be_bytes());
        bytes
    }

    pub(super) fn decode_state(&mut self, bytes: &[u8]) -> Result<(), M68kError> {
        let mut cursor = 0_usize;

        let magic = read_exact(bytes, &mut cursor, SNAPSHOT_MAGIC.len())?;
        if magic != SNAPSHOT_MAGIC {
            return Err(M68kError::SnapshotFormat("snapshot magic mismatch"));
        }

        let version = read_u16(bytes, &mut cursor)?;
        if version != SNAPSHOT_VERSION {
            return Err(M68kError::SnapshotFormat("snapshot version mismatch"));
        }

        for register in &mut self.state.registers.d {
            *register = read_u32(bytes, &mut cursor)?;
        }
        for register in &mut self.state.registers.a {
            *register = read_u32(bytes, &mut cursor)?;
        }

        self.state.registers.pc = read_u32(bytes, &mut cursor)?;
        self.state.registers.usp = read_u32(bytes, &mut cursor)?;
        self.state.registers.ssp = read_u32(bytes, &mut cursor)?;
        self.state.sr = StatusRegisterModel::from_u16(read_u16(bytes, &mut cursor)?);
        self.state.total_cycles = read_u64(bytes, &mut cursor)?;

        if cursor != bytes.len() {
            {
                extern crate std;
                use std::eprintln;
                eprintln!(
                    "snapshot has trailing bytes: cursor at {cursor}, total length {length}",
                    length = bytes.len()
                );
            }
            return Err(M68kError::SnapshotFormat("snapshot has trailing bytes"));
        }

        Ok(())
    }
}

fn read_exact<'a>(bytes: &'a [u8], cursor: &mut usize, len: usize) -> Result<&'a [u8], M68kError> {
    let end = cursor
        .checked_add(len)
        .ok_or(M68kError::SnapshotFormat("cursor overflow"))?;
    let slice = bytes
        .get(*cursor..end)
        .ok_or(M68kError::SnapshotFormat("snapshot truncated"))?;
    *cursor = end;
    Ok(slice)
}

fn read_u16(bytes: &[u8], cursor: &mut usize) -> Result<u16, M68kError> {
    let raw = read_exact(bytes, cursor, 2)?;
    Ok(u16::from_be_bytes([raw[0], raw[1]]))
}

fn read_u32(bytes: &[u8], cursor: &mut usize) -> Result<u32, M68kError> {
    let raw = read_exact(bytes, cursor, 4)?;
    Ok(u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn read_u64(bytes: &[u8], cursor: &mut usize) -> Result<u64, M68kError> {
    let raw = read_exact(bytes, cursor, 8)?;
    Ok(u64::from_be_bytes([
        raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
    ]))
}
