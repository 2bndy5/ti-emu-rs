#![doc = include_str!("../README.md")]
#![deny(missing_docs)]
#![deny(unsafe_code)]
#![deny(clippy::unwrap_used)]
#![no_std]

pub mod error;
pub use error::M68kError;

#[cfg(any(test, feature = "cli"))]
pub mod assembler;

#[cfg(any(test, feature = "cli"))]
pub mod disassembler;

mod emulator;
pub use emulator::{
    M68k,
    snapshot::{SNAPSHOT_MAGIC, SNAPSHOT_VERSION},
};

/// Motorola 68k CPU family variant implemented by a core instance.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum M68kModel {
    /// Motorola MC68000 baseline core.
    Mc68000,
    /// Motorola MC68010 core.
    Mc68010,
    /// Motorola MC68020 core.
    Mc68020,
    /// Motorola MC68030 core.
    Mc68030,
    /// Motorola MC68040 core.
    Mc68040,
}

/// Debug events emitted by an instrumented Motorola 68000 core.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum M68kDebugEvent {
    /// A new instruction fetch/decode cycle started.
    InstructionStart {
        /// Program counter before fetching the opcode.
        pc: u32,
        /// Raw 16-bit opcode fetched from memory.
        opcode: u16,
    },

    /// An instruction completed execution.
    InstructionEnd {
        /// Program counter before fetching the opcode.
        start_pc: u32,
        /// Program counter after instruction execution.
        end_pc: u32,
        /// Raw 16-bit opcode fetched from memory.
        opcode: u16,
        /// Cycles consumed by this instruction.
        cycles: u32,
    },

    /// CPU accepted an autovectored interrupt.
    InterruptAccepted {
        /// Interrupt level that was acknowledged (1-7).
        level: u8,
        /// Vector number entered by the CPU.
        vector: u16,
    },

    /// CPU entered an exception vector from instruction execution.
    ExceptionEntered {
        /// Vector number entered by the CPU.
        vector: u16,
        /// Program counter of the faulting/trapping instruction.
        pc: u32,
    },
}

/// Optional debugger-style probe for low-level 68000 events.
pub trait M68kDebugProbe: Send {
    /// Receives one debug event emitted by the CPU core.
    fn on_event(&mut self, event: &M68kDebugEvent) -> Result<(), M68kError> {
        let _ = event;
        Ok(())
    }
}

/// Snapshot of 68000 registers for debugger-style inspection.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct M68kDebugRegisters {
    /// Data registers D0-D7.
    pub d: [u32; 8],
    /// Address registers A0-A7.
    pub a: [u32; 8],
    /// Program counter.
    pub pc: u32,
    /// Full status register.
    pub sr: u16,
}

/// 68k bus abstraction used by the emulator core adapter.
pub trait M68kBus {
    /// Reads one byte from the emulated address space.
    fn read8(&mut self, address: u32) -> Result<u8, M68kError>;

    /// Writes one byte to the emulated address space.
    fn write8(&mut self, address: u32, value: u8) -> Result<(), M68kError>;

    /// Returns and clears one pending autovectored interrupt level, if any.
    ///
    /// Valid levels are 1 through 7. The default implementation exposes no
    /// pending interrupts.
    fn take_autovector_interrupt(&mut self) -> Option<u8> {
        None
    }

    /// Re-queues a pending autovectored interrupt level after a speculative
    /// fetch that could not yet be serviced.
    fn requeue_autovector_interrupt(&mut self, _level: u8) {}

    /// Reads a 16-bit big-endian value from memory.
    fn read16(&mut self, address: u32) -> Result<u16, M68kError> {
        let hi = self.read8(address)? as u16;
        let lo = self.read8(address.wrapping_add(1))? as u16;
        Ok((hi << 8) | lo)
    }

    /// Writes a 16-bit big-endian value to memory.
    fn write16(&mut self, address: u32, value: u16) -> Result<(), M68kError> {
        self.write8(address, (value >> 8) as u8)?;
        self.write8(address.wrapping_add(1), value as u8)
    }

    /// Reads a 32-bit big-endian value from memory.
    fn read32(&mut self, address: u32) -> Result<u32, M68kError> {
        let upper = self.read16(address)? as u32;
        let lower = self.read16(address.wrapping_add(2))? as u32;
        Ok((upper << 16) | lower)
    }

    /// Writes a 32-bit big-endian value to memory.
    fn write32(&mut self, address: u32, value: u32) -> Result<(), M68kError> {
        self.write16(address, (value >> 16) as u16)?;
        self.write16(address.wrapping_add(2), value as u16)
    }
}

/// CPU execution abstraction so different 68000 implementations can be plugged in.
pub trait M68kCore<T>
where
    T: M68kDebugProbe,
{
    /// Resets the CPU and initializes state from reset vectors.
    fn reset(&mut self, bus: &mut dyn M68kBus) -> Result<(), M68kError>;

    /// Executes up to the provided cycle budget and returns consumed cycles.
    fn execute_cycles(
        &mut self,
        bus: &mut dyn M68kBus,
        cycle_budget: u32,
    ) -> Result<u32, M68kError>;

    /// Serializes CPU-internal state into a binary snapshot payload.
    ///
    /// The default implementation returns an empty payload for cores that do
    /// not expose serializable internal state.
    fn save_state(&self) -> Result<[u8; 92], M68kError> {
        Ok([0; 92])
    }

    /// Restores CPU-internal state from a binary snapshot payload.
    ///
    /// The default implementation accepts only an empty payload.
    fn load_state(&mut self, bytes: &[u8]) -> Result<(), M68kError> {
        if bytes.is_empty() {
            Ok(())
        } else {
            Err(M68kError::Unsupported("cpu snapshot restore"))
        }
    }

    /// Configures an optional CPU-level debug probe.
    ///
    /// Cores that do not implement debugger hooks may keep using the default
    /// implementation, which reports this feature as unsupported.
    fn set_debug_probe(&mut self, _probe: Option<T>) -> Result<(), M68kError> {
        Err(M68kError::Unsupported("cpu debug probe"))
    }

    /// Returns a debugger snapshot of CPU registers.
    fn debug_registers(&self) -> Result<M68kDebugRegisters, M68kError> {
        Err(M68kError::Unsupported("cpu register inspection"))
    }
}
