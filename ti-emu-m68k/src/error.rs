use crate::CalculatorModel;

/// Why a ROM or a saved state cannot be used.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[non_exhaustive]
pub enum Error {
    /// The file cannot be read.
    #[error("the file cannot be read: {0}")]
    Io(String),

    /// The file is something else than a calculator's system.
    #[error("this is not a calculator ROM")]
    NotARom,

    /// The file is for a calculator that cannot be emulated, such as the TI-83
    /// Plus or the original TI-92.
    #[error("this is for a calculator that cannot be emulated")]
    UnsupportedCalculator,

    /// The file is for the right calculator, but is an application or another
    /// addition to its system.
    #[error("this is not an operating system, but something to add to one")]
    NotASystem,

    /// The file is a calculator's system, but a part of it is missing or wrong.
    #[error("this ROM is damaged or incomplete")]
    DamagedRom,

    /// The system does not fit into the calculator's memory.
    #[error("the ROM has {size} bytes, but there is room for {capacity}")]
    RomTooLarge {
        /// The size of the system.
        size: usize,
        /// The space there is.
        capacity: usize,
    },

    /// The ROM does not say which calculator it is for. Choose one with
    /// `Calculator::with_model`.
    #[error("the ROM does not say which calculator it is for")]
    UnknownModel,

    /// The ROM is for another calculator.
    #[error("this ROM is for the {rom}, not for the {chosen}")]
    WrongModel {
        /// The calculator that the ROM is for.
        rom: CalculatorModel,
        /// The calculator that was asked for.
        chosen: CalculatorModel,
    },

    /// The saved state is damaged, or from another calculator or version.
    #[error("this saved state cannot be used: {0}")]
    InvalidState(&'static str),
}
