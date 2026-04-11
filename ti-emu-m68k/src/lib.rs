#![doc = include_str!("../README.md")]
#![deny(
    missing_docs,
    unsafe_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

mod display;
mod error;
mod input;
mod models;
mod registers;
mod rom;

pub use m68k_emu;

pub use display::{DisplayBuffer, DisplayGeometry, DisplayUpdate};
pub use error::BackendError;
pub use input::{InputMessage, KeyMask, KeyboardScan};
pub use models::{
    CalculatorModel, EmulationBackend, EmulationTiming, FrameExecution, LcdRegisters, ModelBackend,
    ModelSpec,
    memory_map::{MemoryRegion, TiMemoryMap},
};

pub use rom::RomImage;
