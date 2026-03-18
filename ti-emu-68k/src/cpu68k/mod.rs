use crate::BackendError;

mod emulator;
pub use emulator::M68k;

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
    fn on_event(&mut self, event: &M68kDebugEvent);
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
    fn read8(&mut self, address: u32) -> Result<u8, BackendError>;

    /// Writes one byte to the emulated address space.
    fn write8(&mut self, address: u32, value: u8) -> Result<(), BackendError>;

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
    fn read16(&mut self, address: u32) -> Result<u16, BackendError> {
        let hi = self.read8(address)? as u16;
        let lo = self.read8(address.wrapping_add(1))? as u16;
        Ok((hi << 8) | lo)
    }

    /// Writes a 16-bit big-endian value to memory.
    fn write16(&mut self, address: u32, value: u16) -> Result<(), BackendError> {
        self.write8(address, (value >> 8) as u8)?;
        self.write8(address.wrapping_add(1), value as u8)
    }

    /// Reads a 32-bit big-endian value from memory.
    fn read32(&mut self, address: u32) -> Result<u32, BackendError> {
        let upper = self.read16(address)? as u32;
        let lower = self.read16(address.wrapping_add(2))? as u32;
        Ok((upper << 16) | lower)
    }

    /// Writes a 32-bit big-endian value to memory.
    fn write32(&mut self, address: u32, value: u32) -> Result<(), BackendError> {
        self.write16(address, (value >> 16) as u16)?;
        self.write16(address.wrapping_add(2), value as u16)
    }
}

/// CPU execution abstraction so different 68000 implementations can be plugged in.
pub trait M68kCore {
    /// Resets the CPU and initializes state from reset vectors.
    fn reset(&mut self, bus: &mut dyn M68kBus) -> Result<(), BackendError>;

    /// Executes up to the provided cycle budget and returns consumed cycles.
    fn execute_cycles(
        &mut self,
        bus: &mut dyn M68kBus,
        cycle_budget: u32,
    ) -> Result<u32, BackendError>;

    /// Serializes CPU-internal state into a binary snapshot payload.
    ///
    /// The default implementation returns an empty payload for cores that do
    /// not expose serializable internal state.
    fn save_state(&self) -> Result<Vec<u8>, BackendError> {
        Ok(Vec::new())
    }

    /// Restores CPU-internal state from a binary snapshot payload.
    ///
    /// The default implementation accepts only an empty payload.
    fn load_state(&mut self, bytes: &[u8]) -> Result<(), BackendError> {
        if bytes.is_empty() {
            Ok(())
        } else {
            Err(BackendError::Unsupported(
                "cpu snapshot restore not supported by this core",
            ))
        }
    }

    /// Configures an optional CPU-level debug probe.
    ///
    /// Cores that do not implement debugger hooks may keep using the default
    /// implementation, which reports this feature as unsupported.
    fn set_debug_probe(
        &mut self,
        _probe: Option<Box<dyn M68kDebugProbe>>,
    ) -> Result<(), BackendError> {
        Err(BackendError::Unsupported(
            "cpu debug probe not supported by this core",
        ))
    }

    /// Returns a debugger snapshot of CPU registers.
    fn debug_registers(&self) -> Result<M68kDebugRegisters, BackendError> {
        Err(BackendError::Unsupported(
            "cpu register inspection not supported by this core",
        ))
    }
}

/// No-op CPU implementation used for tests and scaffolding.
#[derive(Debug, Default)]
#[cfg(test)]
pub struct NullM68kCore;

#[cfg(test)]
impl M68kCore for NullM68kCore {
    fn reset(&mut self, _bus: &mut dyn M68kBus) -> Result<(), BackendError> {
        Ok(())
    }

    fn execute_cycles(
        &mut self,
        _bus: &mut dyn M68kBus,
        cycle_budget: u32,
    ) -> Result<u32, BackendError> {
        Ok(cycle_budget)
    }
}
