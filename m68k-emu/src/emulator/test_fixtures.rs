use super::{M68k, M68kDebugEvent, M68kDebugProbe};
use crate::assembler;
use crate::{M68kBus, M68kCore, M68kDebugRegisters, M68kError};

extern crate std;
use std::{
    string::{String, ToString},
    vec,
    vec::Vec,
};

pub(crate) struct TestDebugProbe;
impl M68kDebugProbe for TestDebugProbe {
    fn on_event(&mut self, _event: &M68kDebugEvent) -> Result<(), M68kError> {
        Ok(())
    }
}

pub(crate) type TestM68k = M68k<TestDebugProbe>;

pub(crate) struct TestBus {
    memory: Vec<u8>,
    pending_interrupt_mask: u8,
}

impl TestBus {
    pub(crate) fn with_program(bytes: &[(u32, u8)]) -> Self {
        Self::with_program_and_interrupt(bytes, None)
    }

    pub(crate) fn with_program_and_interrupt(
        bytes: &[(u32, u8)],
        pending_interrupt: Option<u8>,
    ) -> Self {
        let mut memory = vec![0; 0x4000];
        for (address, value) in bytes {
            memory[*address as usize] = *value;
        }
        Self {
            memory,
            pending_interrupt_mask: pending_interrupt
                .map(|level| 1_u8 << (level & 0x07))
                .unwrap_or(0),
        }
    }

    pub(crate) fn with_binary_at(base_address: u32, bytes: &[u8]) -> Self {
        let mut memory = vec![0; 0x4000];
        for (offset, value) in bytes.iter().copied().enumerate() {
            memory[base_address as usize + offset] = value;
        }
        Self {
            memory,
            pending_interrupt_mask: 0,
        }
    }

    pub(crate) fn queue_pending_interrupt(&mut self, level: u8) {
        let level = level & 0x07;
        if level == 0 {
            return;
        }
        self.pending_interrupt_mask |= 1_u8 << level;
    }

    pub(crate) fn highest_pending_interrupt_level(&self) -> Option<u8> {
        let mut level = 7;
        while level > 0 {
            if (self.pending_interrupt_mask & (1_u8 << level)) != 0 {
                return Some(level);
            }
            level -= 1;
        }
        None
    }

    pub(crate) fn read_be_u16(&self, address: u32) -> u16 {
        ((u16::from(self.memory[address as usize])) << 8)
            | u16::from(self.memory[address as usize + 1])
    }

    pub(crate) fn read_be_u32(&self, address: u32) -> u32 {
        ((u32::from(self.memory[address as usize])) << 24)
            | ((u32::from(self.memory[address as usize + 1])) << 16)
            | ((u32::from(self.memory[address as usize + 2])) << 8)
            | u32::from(self.memory[address as usize + 3])
    }
}

impl M68kBus for TestBus {
    fn read8(&mut self, address: u32) -> Result<u8, M68kError> {
        self.memory
            .get(address as usize)
            .copied()
            .ok_or(M68kError::AddressOutOfRange(address))
    }

    fn write8(&mut self, address: u32, value: u8) -> Result<(), M68kError> {
        let byte = self
            .memory
            .get_mut(address as usize)
            .ok_or(M68kError::AddressOutOfRange(address))?;
        *byte = value;
        Ok(())
    }

    fn take_autovector_interrupt(&mut self) -> Option<u8> {
        let level = self.highest_pending_interrupt_level()?;
        self.pending_interrupt_mask &= !(1_u8 << level);
        Some(level)
    }

    fn requeue_autovector_interrupt(&mut self, level: u8) {
        self.queue_pending_interrupt(level);
    }
}

pub(crate) fn set_snapshot_sr(snapshot: &mut [u8], sr: u16) {
    const SR_OFFSET: usize = 82;
    snapshot[SR_OFFSET] = ((sr >> 8) & 0xff) as u8;
    snapshot[SR_OFFSET + 1] = (sr & 0xff) as u8;
}

pub(crate) fn run_trace_in_house(
    program: &[(u32, u8)],
    steps: &[u32],
    pending_interrupts_per_step: &[Option<u8>],
    force_sr: Option<u16>,
) -> (M68kDebugRegisters, Vec<u8>, Vec<u32>) {
    let mut bus = TestBus::with_program(program);
    let mut core = TestM68k::new();
    core.reset(&mut bus).expect("reset succeeds");

    if let Some(sr) = force_sr {
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, sr);
        core.load_state(&snapshot).expect("load state succeeds");
    }

    let mut consumed = Vec::with_capacity(steps.len());
    for (index, budget) in steps.iter().enumerate() {
        if let Some(level) = pending_interrupts_per_step.get(index).copied().flatten() {
            bus.queue_pending_interrupt(level);
        }
        let step_cycles = core
            .execute_cycles(&mut bus, *budget)
            .expect("execute succeeds");
        consumed.push(step_cycles);
    }

    (
        core.debug_registers()
            .expect("debug register inspection succeeds"),
        bus.memory,
        consumed,
    )
}

pub(crate) fn assemble_program(
    source: &str,
    default_origin: u32,
) -> Result<Vec<(u32, u8)>, String> {
    match assembler::assemble_program(source, default_origin) {
        Ok(bytes) => Ok(bytes),
        Err(error) => Err(error.to_string()),
    }
}
