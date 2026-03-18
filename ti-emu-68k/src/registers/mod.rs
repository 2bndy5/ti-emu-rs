//! Shared register-block definitions used across TI-family backends.

mod interrupt;
mod keyboard;
mod lcd;

pub use interrupt::InterruptRegisters;
pub use keyboard::KeyboardRegisters;
pub use lcd::LcdRegisters;
