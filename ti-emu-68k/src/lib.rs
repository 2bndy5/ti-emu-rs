#![doc = include_str!("../README.md")]
#![deny(missing_docs)]
#![deny(unsafe_code)]
#![deny(clippy::unwrap_used)]

pub(crate) mod cpu68k;
mod display;
mod error;
mod input;
mod models;
#[cfg(feature = "debugger")]
mod probe;
mod registers;
mod rom;

pub use cpu68k::{M68k, M68kBus, M68kCore, M68kDebugEvent, M68kDebugProbe, M68kDebugRegisters};
pub use display::{DisplayBuffer, DisplayGeometry, DisplayUpdate};
pub use error::BackendError;
pub use input::{InputMessage, KeyMask, KeyboardScan};
pub use models::{
    CalculatorModel, CpuCoreKind, EmulationBackend, EmulationTiming, FrameExecution, LcdRegisters,
    ModelBackend, ModelSpec,
    memory_map::{MemoryRegion, TiMemoryMap},
};
#[cfg(feature = "debugger")]
pub use probe::{
    EmulationProbe, PROBE_EVENT_SCHEMA_VERSION, ProbeEvent, ProbeEventEnvelope,
    WatchpointAccessKind,
};
pub use rom::RomImage;
