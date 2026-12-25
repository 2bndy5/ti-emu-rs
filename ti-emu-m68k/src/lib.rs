#![doc = include_str!("../README.md")]
#![deny(
    missing_docs,
    unsafe_code,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic
)]

mod calculator;
mod display;
mod error;
mod input;
mod machine;
mod model;
mod rom;
mod state;
mod status;

pub use m68k_emu;

pub use calculator::Calculator;
pub use display::{DisplayBuffer, DisplayGeometry};
pub use error::Error;
pub use input::KeyMask;
pub use model::CalculatorModel;
pub use rom::RomImage;
pub use status::Modifier;
