//! M68k emulation layer error type.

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
    #[error("cpu address error during {operation}: {access_size}-bit access at 0x{address:08x}")]
    CpuAddressError {
        /// Faulting bus address.
        address: u32,
        /// Access width in bits (16 or 32).
        access_size: u8,
        /// Execution stage where the fault occurred.
        operation: &'static str,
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
