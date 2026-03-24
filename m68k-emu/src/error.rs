//! M68k emulation layer error type.

use bitfield_struct::bitfield;

/// Operation type flags for address error handling.
/// Encodes operation characteristics as bit flags for efficient matching.
#[bitfield(u32)]
#[derive(PartialEq, Eq, Hash)]
pub struct OperationKind {
    /// Operation performs a data read cycle.
    #[bits(1)]
    pub is_read: bool,
    /// Operation performs a data write cycle.
    #[bits(1)]
    pub is_write: bool,
    /// Operation performs an instruction fetch cycle.
    #[bits(1)]
    pub is_fetch: bool,
    /// Effective address uses pre-decrement update semantics.
    #[bits(1)]
    pub is_predec: bool,
    /// Effective address uses post-increment update semantics.
    #[bits(1)]
    pub is_postinc: bool,
    /// Effective address calculation uses indexed addressing.
    #[bits(1)]
    pub is_index: bool,
    /// Effective address calculation uses base+displacement addressing.
    #[bits(1)]
    pub is_displace: bool,
    /// Effective address is absolute short.
    #[bits(1)]
    pub is_abs_short: bool,
    /// Effective address is absolute long.
    #[bits(1)]
    pub is_abs_long: bool,
    /// Effective address depends on a dynamic register-derived component.
    #[bits(1)]
    pub has_dn_ea: bool,
    /// Preserve the pre-fault CCR when entering a write-fault exception.
    #[bits(1)]
    pub preserve_ccr_on_write_fault: bool,
    /// Clear N as part of write-fault exception entry.
    #[bits(1)]
    pub clear_negative_on_write_fault: bool,
    /// Operation is part of a read-modify-write sequence.
    #[bits(1)]
    pub is_modify: bool,
    /// Read is relative to the program counter context.
    #[bits(1)]
    pub is_read_pc: bool,
    /// Read follows X-memory pre-decrement fault semantics.
    #[bits(1)]
    pub is_read_x: bool,
    /// Reserved for future use.
    #[bits(17)]
    _reserved: u32,
}

impl OperationKind {
    /// Check if this operation requires frame PC override during address error.
    pub fn requires_frame_pc_override(&self) -> bool {
        self.is_read()
            || self.is_modify()
            || (self.is_write()
                && (self.is_displace()
                    || self.is_index()
                    || self.is_abs_short()
                    || self.is_abs_long()))
    }

    /// Determine frame PC override value based on operation and access width.
    pub fn frame_pc_override(&self, pc: u32, access_size: u8) -> Option<u32> {
        if !self.requires_frame_pc_override() {
            return None;
        }

        if self.is_write() {
            if self.is_abs_short() || self.is_abs_long() {
                return Some(pc);
            }
            if self.is_displace() || self.is_index() {
                return Some(pc);
            }
        }

        // Index/displace addressing with dynamic register: PC - 2
        if (self.is_index() || self.is_displace()) && self.has_dn_ea() {
            return Some(pc.wrapping_sub(2));
        }

        // Other index/displace patterns: PC - 2
        if self.is_index() || self.is_displace() {
            return Some(pc.wrapping_sub(2));
        }

        // Pre-decrement: different handling based on operation type
        if self.is_predec() {
            // read-x-predec (special read with x-semantics): always PC+2
            if self.is_read_x() {
                return Some(pc.wrapping_add(2));
            }
            // Standard read-predec or modify-read-predec: depends on width
            if access_size == 16 {
                return Some(pc.wrapping_add(2));
            } else {
                return Some(pc);
            }
        }

        // Post-increment: long access faults report PC+2, word faults/current patterns use PC.
        if self.is_postinc() {
            return Some(if self.has_dn_ea() {
                pc.wrapping_add(2)
            } else {
                pc
            });
        }

        // Absolute addressing or generic modify-read: current PC
        if self.is_abs_short() || self.is_abs_long() || self.is_modify() {
            return Some(pc);
        }

        // Generic read patterns: current PC
        if self.is_read() && !self.is_predec() {
            return Some(pc);
        }

        None
    }
}

/// Error types for M68k emulation layer.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum M68kError {
    /// Address did not resolve to a mapped region.
    #[error("address out of range: 0x{0:08x}")]
    AddressOutOfRange(u32),

    /// Write attempted against a read-only address.
    #[error("attempted write to read-only address: 0x{0:08x}")]
    AddressNotWriteable(u32),

    /// CPU core encountered a fatal execution fault.
    #[error("cpu fault: {0}")]
    CpuFault(&'static str),

    /// CPU attempted a misaligned word/long access.
    #[error("cpu address error during {operation:?}: {access_size}-bit access at 0x{address:08x}")]
    CpuAddressError {
        /// Faulting bus address.
        address: u32,
        /// Access width in bits (16 or 32).
        access_size: u8,
        /// Execution stage type encoded as operation flags.
        operation: OperationKind,
    },

    /// Exception/interrupt entry failed while constructing a stack frame.
    #[error("exception entry fault for vector {vector}: stage={stage}, reason={reason}")]
    ExceptionEntryFault {
        /// Vector being entered when the frame construction failed.
        vector: u16,
        /// Entry stage that failed (e.g. push-pc, push-sr, fetch-vector).
        stage: &'static str,
        /// Normalized reason category for deterministic error handling.
        reason: &'static str,
    },

    /// Nested exception fault occurred while handling a prior exception.
    #[error(
        "nested exception fault: active vector {active_vector}, nested vector {nested_vector}, reason={reason}"
    )]
    NestedExceptionFault {
        /// Original vector whose entry failed.
        active_vector: u16,
        /// Secondary vector attempted while handling the first fault.
        nested_vector: u16,
        /// Normalized reason category for deterministic error handling.
        reason: &'static str,
    },

    /// Write attempted against a read-only region.
    #[error("write to read-only region at 0x{0:08x}")]
    ReadOnlyRegion(u32),

    /// Snapshot bytes were malformed or incompatible.
    #[error("snapshot format error: {0}")]
    SnapshotFormat(&'static str),

    /// Feature is intentionally not implemented.
    #[error("unsupported feature: {0}")]
    Unsupported(&'static str),

    /// Unsupported addressing mode encountered during instruction decoding.
    #[error("unsupported addressing mode: {0:02x}")]
    UnsupportedMode(u8),

    /// Unsupported addressing mode register encountered during instruction decoding.
    #[error("unsupported addressing mode register: mode={mode:02b}, reg={reg:03b}")]
    UnsupportedModeRegister {
        /// Addressing mode bits from the opcode.
        mode: u8,
        /// Register bits from the opcode.
        reg: u8,
    },
}
