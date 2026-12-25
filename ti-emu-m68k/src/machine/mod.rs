//! The calculator around the CPU.

pub(crate) mod flash;
pub(crate) mod keyboard;
pub(crate) mod ports;
pub(crate) mod timers;

/// The clocks between two ticks of the hardware.
pub(crate) const TICK: u64 = 732;
/// The speed of the CPU.
pub(crate) const CLOCKS_PER_SECOND: u64 = 12_000_000;
