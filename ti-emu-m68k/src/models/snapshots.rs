//! Snapshot cache and binary decode helpers.
//!
//! Minimal-reset scope note:
//! - Snapshot save/load is one of the two core features retained in the
//!   stripped-down backend baseline.
//! - Snapshot version remains fixed at v1 in this phase; no migration logic is
//!   introduced yet.
//! - Legacy behavioral snapshot tests from earlier migration stages are
//!   intentionally disabled while the minimal baseline is stabilized.

use std::path::PathBuf;

use crate::BackendError;

pub(super) const MODEL_SNAPSHOT_VERSION: u16 = 1;

#[derive(Debug, Default, Clone)]
pub struct SnapshotCache {
    pub path: Option<PathBuf>,
    pub bytes: Option<Vec<u8>>,
}

#[derive(Debug)]
pub struct SnapshotReader<'a> {
    bytes: &'a [u8],
    cursor: usize,
}

impl<'a> SnapshotReader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, cursor: 0 }
    }

    pub fn read_exact(&mut self, len: usize) -> Result<&'a [u8], BackendError> {
        let end = self
            .cursor
            .checked_add(len)
            .ok_or(BackendError::SnapshotFormat("snapshot cursor overflow"))?;
        let slice = self
            .bytes
            .get(self.cursor..end)
            .ok_or(BackendError::SnapshotFormat("snapshot truncated"))?;
        self.cursor = end;
        Ok(slice)
    }

    pub fn read_u8(&mut self) -> Result<u8, BackendError> {
        Ok(self.read_exact(1)?[0])
    }

    pub fn read_u16(&mut self) -> Result<u16, BackendError> {
        let bytes = self.read_exact(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    pub fn read_u32(&mut self) -> Result<u32, BackendError> {
        let bytes = self.read_exact(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn read_u64(&mut self) -> Result<u64, BackendError> {
        let bytes = self.read_exact(8)?;
        Ok(u64::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    pub fn read_u128(&mut self) -> Result<u128, BackendError> {
        let bytes = self.read_exact(16)?;
        Ok(u128::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]))
    }

    pub fn finish(self) -> Result<(), BackendError> {
        if self.cursor == self.bytes.len() {
            Ok(())
        } else {
            Err(BackendError::SnapshotFormat("snapshot trailing bytes"))
        }
    }
}
