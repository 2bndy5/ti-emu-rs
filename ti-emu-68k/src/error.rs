/// Backend-level error cases shared by all calculator models.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BackendError {
    /// The requested model is not supported by the selected backend.
    #[error("invalid model for selected backend")]
    InvalidModel,

    /// The input payload is malformed or unsupported.
    #[error("invalid input payload")]
    InvalidInput,

    /// Address did not resolve to a mapped region.
    #[error("address out of range: 0x{0:08x}")]
    AddressOutOfRange(u32),

    /// Write attempted against a read-only region.
    #[error("write to read-only region at 0x{0:08x}")]
    ReadOnlyRegion(u32),

    /// ROM image exceeds backend capacity.
    #[error("rom too large: provided {provided} bytes, capacity {capacity} bytes")]
    RomTooLarge {
        /// Size of the caller-provided ROM image in bytes.
        provided: usize,
        /// Maximum ROM size supported by the backend in bytes.
        capacity: usize,
    },

    /// CPU reported no forward progress for a non-zero budget.
    #[error("cpu execution stalled")]
    CpuExecutionStalled,

    /// CPU core encountered a fatal execution fault.
    #[error("cpu fault: {0}")]
    CpuFault(String),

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

    /// Feature is intentionally not implemented.
    #[error("unsupported feature: {0}")]
    Unsupported(&'static str),

    /// Snapshot data was requested but no cached or on-disk snapshot exists.
    #[error("snapshot unavailable")]
    SnapshotUnavailable,

    /// Snapshot bytes were malformed or incompatible.
    #[error("snapshot format error: {0}")]
    SnapshotFormat(&'static str),

    /// I/O failure while reading or writing a persisted snapshot.
    #[error("i/o failure: {0}")]
    IoFailure(String),
}
