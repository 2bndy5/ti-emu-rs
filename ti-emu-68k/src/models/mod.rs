pub mod interrupts;
pub mod machine_state;
pub mod memory_map;
pub mod snapshots;
pub mod timer;
pub use timer::EmulationTiming;
mod backend;
mod debugger;

#[cfg(test)]
mod tests;

pub use backend::{EmulationBackend, FrameExecution, LcdRegisters, ModelBackend};

/// Supported calculator models.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CalculatorModel {
    /// TI-89 family model.
    Ti89,

    /// TI-89 Titanium family model.
    Ti89Ti,

    /// TI-92 family model.
    Ti92,

    /// TI-V200 family model.
    TiV200,
}

/// Static model characteristics used by frontend/backends.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModelSpec {
    /// Display width in pixels.
    pub display_width: usize,

    /// Display height in pixels.
    pub display_height: usize,

    /// Keyboard matrix row count.
    pub keyboard_rows: usize,

    /// Keyboard matrix column count.
    pub keyboard_columns: usize,
}

impl CalculatorModel {
    /// Returns static characteristics for this model.
    #[must_use]
    pub const fn spec(self) -> ModelSpec {
        match self {
            Self::Ti89 => ModelSpec {
                display_width: 160,
                display_height: 100,
                keyboard_rows: 10,
                keyboard_columns: 8,
            },
            Self::Ti89Ti => ModelSpec {
                display_width: 160,
                display_height: 100,
                keyboard_rows: 10,
                keyboard_columns: 8,
            },
            Self::Ti92 | Self::TiV200 => ModelSpec {
                display_width: 240,
                display_height: 128,
                keyboard_rows: 10,
                keyboard_columns: 8,
            },
        }
    }

    /// Returns the TiEmu-style hardware update period in CPU cycles.
    #[must_use]
    pub const fn hw_update_period_cycles(self) -> u64 {
        match self {
            // TI-92 is the only currently supported HW1-family model.
            Self::Ti92 => 427,
            // TI-89, TI-89 Titanium (HW3), and V200 use the HW2 cadence in TiEmu.
            Self::Ti89 | Self::Ti89Ti | Self::TiV200 => 732,
        }
    }
}
