use m68k_emu::{M68kBusError, M68kError};

/// Backend-level error cases shared by all calculator models.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum BackendError {
    /// The requested model is not supported by the selected backend.
    #[error("invalid model for selected backend")]
    InvalidModel,

    /// The input payload is malformed or unsupported.
    #[error("invalid input payload")]
    InvalidInput,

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

    /// CPU core error propagated from lower level emulation layer.
    #[error(transparent)]
    M68kCore(#[from] M68kError),

    /// CPU bus error propagated from memory bus layer.
    #[error(transparent)]
    M68kBus(#[from] M68kBusError),
}
