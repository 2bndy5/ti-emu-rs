pub mod interrupts;
pub mod machine_state;
pub mod memory_map;
pub mod snapshots;
pub mod timer;
pub use timer::EmulationTiming;
mod backend;
mod debugger;

#[cfg(test)]
pub mod test_fixtures;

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

    /// TI-92 Plus family model.
    Ti92Plus,

    /// TI-V200 family model.
    TiV200,
}

impl CalculatorModel {
    const fn snapshot_magic(&self) -> &'static [u8; 6] {
        match self {
            Self::Ti89 => b"TI89og",
            Self::Ti89Ti => b"TI89Ti",
            Self::Ti92 => b"TI92og",
            Self::Ti92Plus => b"TI92Pl",
            Self::TiV200 => b"TIV200",
        }
    }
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
    /// TiEmu HW1 hardware update period in CPU cycles.
    pub const TIEMU_HW1_UPDATE_PERIOD_CYCLES: u64 = 427;

    /// TiEmu HW2/HW3 hardware update period in CPU cycles.
    pub const TIEMU_HW2_UPDATE_PERIOD_CYCLES: u64 = 732;

    /// TiEmu HW4 hardware update period in CPU cycles.
    pub const TIEMU_HW4_UPDATE_PERIOD_CYCLES: u64 = 977;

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
            Self::Ti92 | Self::Ti92Plus | Self::TiV200 => ModelSpec {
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
            Self::Ti92 => Self::TIEMU_HW1_UPDATE_PERIOD_CYCLES,
            // TI-89, TI-89 Titanium (HW3), TI-92+, and V200 use HW2 cadence.
            Self::Ti89 | Self::Ti89Ti | Self::Ti92Plus | Self::TiV200 => {
                Self::TIEMU_HW2_UPDATE_PERIOD_CYCLES
            }
        }
    }
}
