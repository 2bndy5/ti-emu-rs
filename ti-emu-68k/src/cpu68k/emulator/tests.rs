use super::{
    M68k, INTERRUPT_ENTRY_CYCLES, MOVE_IMMEDIATE_BYTE_CYCLES,
    MOVE_IMMEDIATE_WORD_TO_SR_CYCLES, NOP_CYCLES, RTE_CYCLES, RTS_CYCLES, TRAP_ENTRY_CYCLES,
};
use crate::{BackendError, EmulationBackend, M68kBus, M68kCore, Ti89Backend};

struct TestBus {
    memory: Vec<u8>,
    pending_interrupt_mask: u8,
}

impl TestBus {
    fn with_program(bytes: &[(u32, u8)]) -> Self {
        Self::with_program_and_interrupt(bytes, None)
    }

    fn with_program_and_interrupt(bytes: &[(u32, u8)], pending_interrupt: Option<u8>) -> Self {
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

    fn queue_pending_interrupt(&mut self, level: u8) {
        let level = level & 0x07;
        if level == 0 {
            return;
        }
        self.pending_interrupt_mask |= 1_u8 << level;
    }

    fn highest_pending_interrupt_level(&self) -> Option<u8> {
        let mut level = 7;
        while level > 0 {
            if (self.pending_interrupt_mask & (1_u8 << level)) != 0 {
                return Some(level);
            }
            level -= 1;
        }
        None
    }

    fn read_be_u16(&self, address: u32) -> u16 {
        ((u16::from(self.memory[address as usize])) << 8)
            | u16::from(self.memory[address as usize + 1])
    }

    fn read_be_u32(&self, address: u32) -> u32 {
        ((u32::from(self.memory[address as usize])) << 24)
            | ((u32::from(self.memory[address as usize + 1])) << 16)
            | ((u32::from(self.memory[address as usize + 2])) << 8)
            | u32::from(self.memory[address as usize + 3])
    }
}

impl M68kBus for TestBus {
    fn read8(&mut self, address: u32) -> Result<u8, BackendError> {
        self.memory
            .get(address as usize)
            .copied()
            .ok_or(BackendError::AddressOutOfRange(address))
    }

    fn write8(&mut self, address: u32, value: u8) -> Result<(), BackendError> {
        let byte = self
            .memory
            .get_mut(address as usize)
            .ok_or(BackendError::AddressOutOfRange(address))?;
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

fn set_snapshot_sr(snapshot: &mut [u8], sr: u16) {
    const SR_OFFSET: usize = 82;
    snapshot[SR_OFFSET] = ((sr >> 8) & 0xff) as u8;
    snapshot[SR_OFFSET + 1] = (sr & 0xff) as u8;
}

fn run_trace_in_house(
    program: &[(u32, u8)],
    steps: &[u32],
    pending_interrupts_per_step: &[Option<u8>],
    force_sr: Option<u16>,
) -> (super::super::DifferentialCpuState, Vec<u8>, Vec<u32>) {
    let mut bus = TestBus::with_program(program);
    let mut core = M68k::new();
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

    (core.debug_state(), bus.memory, consumed)
}

#[test]
fn reset_loads_initial_vectors() {
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
    ]);
    let mut core = M68k::new();

    let result = core.reset(&mut bus);
    assert!(result.is_ok());

    let state = core.save_state().expect("save state succeeds");
    assert!(!state.is_empty());
}

#[test]
fn execute_cycles_runs_a_nop() {
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x100, 0x4e),
        (0x101, 0x71),
    ]);
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let consumed = core
        .execute_cycles(&mut bus, NOP_CYCLES)
        .expect("execute succeeds");

    assert_eq!(consumed, NOP_CYCLES);
}

#[test]
fn state_round_trip_restores_snapshot() {
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x100, 0x4e),
        (0x101, 0x71),
    ]);
    let mut core = M68k::new();
    core.reset(&mut bus).expect("reset succeeds");
    core.execute_cycles(&mut bus, NOP_CYCLES)
        .expect("execute succeeds");

    let snapshot = core.save_state().expect("save state succeeds");
    let mut restored = M68k::new();
    restored.load_state(&snapshot).expect("load state succeeds");

    assert_eq!(restored.save_state().expect("save state succeeds"), snapshot);
}

#[test]
fn execute_cycles_runs_clr_and_bra_loop() {
    let target = 0x0200_u32;
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x100, 0x42),
        (0x101, 0x39),
        (0x102, 0x00),
        (0x103, 0x00),
        (0x104, 0x02),
        (0x105, 0x00),
        (0x106, 0x60),
        (0x107, 0xf8),
        (target, 0xaa),
    ]);
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    core.execute_cycles(&mut bus, 40).expect("execute succeeds");

    assert_eq!(bus.read8(target).expect("target read succeeds"), 0x00);
}

#[test]
fn execute_cycles_runs_jsr_and_rts() {
    let target = 0x0300_u32;
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x100, 0x4e),
        (0x101, 0xb9),
        (0x102, 0x00),
        (0x103, 0x00),
        (0x104, 0x01),
        (0x105, 0x20),
        (0x120, 0x42),
        (0x121, 0x39),
        (0x122, 0x00),
        (0x123, 0x00),
        (0x124, 0x03),
        (0x125, 0x00),
        (0x126, 0x4e),
        (0x127, 0x75),
        (target, 0x7f),
    ]);
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    core.execute_cycles(&mut bus, 64).expect("execute succeeds");

    assert_eq!(bus.read8(target).expect("target read succeeds"), 0x00);
}

#[test]
fn execute_cycles_runs_trap_handler_and_rte() {
    let target = 0x0330_u32;
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x80, 0x00),
        (0x81, 0x00),
        (0x82, 0x01),
        (0x83, 0x20),
        (0x100, 0x4e),
        (0x101, 0x40),
        (0x120, 0x42),
        (0x121, 0x39),
        (0x122, 0x00),
        (0x123, 0x00),
        (0x124, 0x03),
        (0x125, 0x30),
        (0x126, 0x4e),
        (0x127, 0x73),
        (target, 0x44),
    ]);
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    core.execute_cycles(&mut bus, 96).expect("execute succeeds");

    assert_eq!(bus.read8(target).expect("target read succeeds"), 0x00);
}

#[test]
fn trap_entry_builds_sr_then_pc_stack_frame() {
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x80, 0x00),
        (0x81, 0x00),
        (0x82, 0x01),
        (0x83, 0x20),
        (0x100, 0x4e),
        (0x101, 0x40),
        (0x120, 0x4e),
        (0x121, 0x71),
    ]);
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let consumed = core
        .execute_cycles(&mut bus, TRAP_ENTRY_CYCLES)
        .expect("execute succeeds");

    assert_eq!(consumed, TRAP_ENTRY_CYCLES);
    assert_eq!(bus.read_be_u16(0x1ffa), 0x2700);
    assert_eq!(bus.read_be_u32(0x1ffc), 0x0000_0102);
}

#[test]
fn interrupt_entry_builds_frame_and_updates_mask() {
    let mut bus = TestBus::with_program_and_interrupt(
        &[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x6c, 0x00),
            (0x6d, 0x00),
            (0x6e, 0x01),
            (0x6f, 0x20),
            (0x100, 0x4e),
            (0x101, 0x71),
            (0x120, 0x4e),
            (0x121, 0x71),
        ],
        Some(3),
    );
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let mut snapshot = core.save_state().expect("save state succeeds");
    set_snapshot_sr(&mut snapshot, 0x2000);
    core.load_state(&snapshot).expect("load state succeeds");

    let consumed = core
        .execute_cycles(&mut bus, INTERRUPT_ENTRY_CYCLES)
        .expect("execute succeeds");
    assert_eq!(consumed, INTERRUPT_ENTRY_CYCLES);
    assert_eq!(bus.read_be_u16(0x1ffa), 0x2000);
    assert_eq!(bus.read_be_u32(0x1ffc), 0x0000_0100);

    let snapshot_after = core.save_state().expect("save state succeeds");
    assert_eq!(
        u16::from_be_bytes([snapshot_after[82], snapshot_after[83]]),
        0x2300
    );
}

#[test]
fn execute_cycles_runs_illegal_handler() {
    let target = 0x0340_u32;
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x10, 0x00),
        (0x11, 0x00),
        (0x12, 0x01),
        (0x13, 0x20),
        (0x100, 0x4a),
        (0x101, 0xfc),
        (0x120, 0x42),
        (0x121, 0x39),
        (0x122, 0x00),
        (0x123, 0x00),
        (0x124, 0x03),
        (0x125, 0x40),
        (0x126, 0x4e),
        (0x127, 0x73),
        (target, 0x11),
    ]);
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    core.execute_cycles(&mut bus, 96).expect("execute succeeds");

    assert_eq!(bus.read8(target).expect("target read succeeds"), 0x00);
}

fn write_be_u32(buffer: &mut [u8], offset: usize, value: u32) {
    buffer[offset] = ((value >> 24) & 0xff) as u8;
    buffer[offset + 1] = ((value >> 16) & 0xff) as u8;
    buffer[offset + 2] = ((value >> 8) & 0xff) as u8;
    buffer[offset + 3] = (value & 0xff) as u8;
}

#[test]
fn ti89_backend_smoke_runs_boot_subset_with_in_house_core() {
    let mut backend = Ti89Backend::with_cpu(Box::new(M68k::new()));
    let mut rom = vec![0_u8; 0x200];
    let target = backend.memory_map().ram_base + 0x10;

    write_be_u32(&mut rom, 0x00, backend.memory_map().ram_base + 0x1000);
    write_be_u32(&mut rom, 0x04, 0x0000_0100);

    // CLR.B $0040_0010 ; BRA.S -2
    rom[0x100] = 0x42;
    rom[0x101] = 0x39;
    write_be_u32(&mut rom, 0x102, target);
    rom[0x106] = 0x60;
    rom[0x107] = 0xfe;

    backend.load_rom_bytes(&rom).expect("rom load succeeds");
    backend.reset().expect("reset succeeds");
    backend
        .write_byte(target, 0xaa)
        .expect("target seed write succeeds");

    let frame = backend.step_cycles(64).expect("step succeeds");

    assert!(frame.cycles_executed > 0);
    assert_eq!(backend.read_byte(target).expect("target read succeeds"), 0x00);
}

#[test]
fn execute_cycles_reports_address_error_for_odd_pc() {
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x01),
        (0x101, 0x4e),
        (0x102, 0x71),
    ]);
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let error = core.execute_cycles(&mut bus, NOP_CYCLES).unwrap_err();

    assert!(matches!(error, BackendError::CpuAddressError { .. }));
}

#[test]
fn execute_cycles_reports_address_error_for_unaligned_jsr_stack() {
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x01),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x100, 0x4e),
        (0x101, 0xb9),
        (0x102, 0x00),
        (0x103, 0x00),
        (0x104, 0x01),
        (0x105, 0x20),
    ]);
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let error = core.execute_cycles(&mut bus, 32).unwrap_err();

    assert!(matches!(error, BackendError::CpuAddressError { .. }));
}

#[test]
fn nested_fault_during_exception_entry_returns_structured_error() {
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x01),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x08, 0x00),
        (0x09, 0x00),
        (0x0a, 0x01),
        (0x0b, 0x20),
        (0x100, 0x4e),
        (0x101, 0x40),
    ]);
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let error = core
        .execute_cycles(&mut bus, TRAP_ENTRY_CYCLES)
        .unwrap_err();

    assert!(matches!(
        error,
        BackendError::NestedExceptionFault {
            active_vector: 32,
            nested_vector: 2,
            ..
        }
    ));
}

#[test]
fn cycle_accounting_move_immediate_byte_matches_constant() {
    let target = 0x0210_u32;
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x100, 0x13),
        (0x101, 0xfc),
        (0x102, 0x00),
        (0x103, 0x7a),
        (0x104, 0x00),
        (0x105, 0x00),
        (0x106, 0x02),
        (0x107, 0x10),
        (target, 0x00),
    ]);
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let consumed = core
        .execute_cycles(&mut bus, MOVE_IMMEDIATE_BYTE_CYCLES)
        .expect("execute succeeds");

    assert_eq!(consumed, MOVE_IMMEDIATE_BYTE_CYCLES);
    assert_eq!(bus.read8(target).expect("target read succeeds"), 0x7a);
}

#[test]
fn execute_cycles_runs_move_word_immediate_to_sr() {
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x100, 0x46),
        (0x101, 0xfc),
        (0x102, 0x20),
        (0x103, 0x00),
    ]);
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let consumed = core
        .execute_cycles(&mut bus, MOVE_IMMEDIATE_WORD_TO_SR_CYCLES)
        .expect("execute succeeds");

    assert_eq!(consumed, MOVE_IMMEDIATE_WORD_TO_SR_CYCLES);

    let snapshot = core.save_state().expect("save state succeeds");
    assert_eq!(u16::from_be_bytes([snapshot[82], snapshot[83]]), 0x2000);
}

#[test]
fn cycle_accounting_rts_matches_constant() {
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x100, 0x4e),
        (0x101, 0x75),
        (0x1ffc, 0x00),
        (0x1ffd, 0x00),
        (0x1ffe, 0x01),
        (0x1fff, 0x20),
        (0x120, 0x4e),
        (0x121, 0x71),
    ]);
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let consumed = core.execute_cycles(&mut bus, RTS_CYCLES).expect("execute succeeds");

    assert_eq!(consumed, RTS_CYCLES);
}

#[test]
fn cycle_accounting_rte_matches_constant() {
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x100, 0x4e),
        (0x101, 0x73),
        (0x1ffa, 0x20),
        (0x1ffb, 0x00),
        (0x1ffc, 0x00),
        (0x1ffd, 0x00),
        (0x1ffe, 0x01),
        (0x1fff, 0x20),
        (0x120, 0x4e),
        (0x121, 0x71),
    ]);
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let consumed = core.execute_cycles(&mut bus, RTE_CYCLES).expect("execute succeeds");

    assert_eq!(consumed, RTE_CYCLES);
}

#[test]
fn cycle_accounting_interrupt_entry_matches_constant() {
    let mut bus = TestBus::with_program_and_interrupt(
        &[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x6c, 0x00),
            (0x6d, 0x00),
            (0x6e, 0x01),
            (0x6f, 0x20),
            (0x100, 0x4e),
            (0x101, 0x71),
            (0x120, 0x4e),
            (0x121, 0x71),
        ],
        Some(3),
    );
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let mut snapshot = core.save_state().expect("save state succeeds");
    set_snapshot_sr(&mut snapshot, 0x2000);
    core.load_state(&snapshot).expect("load state succeeds");

    let consumed = core
        .execute_cycles(&mut bus, INTERRUPT_ENTRY_CYCLES)
        .expect("execute succeeds");

    assert_eq!(consumed, INTERRUPT_ENTRY_CYCLES);
}

#[test]
fn masked_interrupt_is_requeued_until_sr_mask_allows_service() {
    let mut bus = TestBus::with_program_and_interrupt(
        &[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x6c, 0x00),
            (0x6d, 0x00),
            (0x6e, 0x01),
            (0x6f, 0x20),
            (0x100, 0x4e),
            (0x101, 0x71),
            (0x120, 0x4e),
            (0x121, 0x71),
        ],
        Some(3),
    );
    let mut core = M68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let mut snapshot = core.save_state().expect("save state succeeds");
    // Supervisor on, interrupt mask=3 so level 3 remains masked.
    set_snapshot_sr(&mut snapshot, 0x2300);
    core.load_state(&snapshot).expect("load state succeeds");

    let first = core.execute_cycles(&mut bus, NOP_CYCLES).expect("execute succeeds");
    assert_eq!(first, NOP_CYCLES);
    assert_eq!(bus.highest_pending_interrupt_level(), Some(3));

    let mut unmasked_snapshot = core.save_state().expect("save state succeeds");
    set_snapshot_sr(&mut unmasked_snapshot, 0x2000);
    core.load_state(&unmasked_snapshot)
        .expect("load state succeeds");

    let second = core
        .execute_cycles(&mut bus, INTERRUPT_ENTRY_CYCLES)
        .expect("execute succeeds");
    assert_eq!(second, INTERRUPT_ENTRY_CYCLES);
    assert_eq!(bus.highest_pending_interrupt_level(), None);
}

#[test]
fn interrupt_mask_services_unmasked_levels_in_priority_order() {
    let mut bus = TestBus::with_program(
        &[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // Level 6 autovector target
            (0x78, 0x00),
            (0x79, 0x00),
            (0x7a, 0x01),
            (0x7b, 0x20),
            // Level 4 autovector target
            (0x70, 0x00),
            (0x71, 0x00),
            (0x72, 0x01),
            (0x73, 0x20),
            // Level 2 autovector target
            (0x68, 0x00),
            (0x69, 0x00),
            (0x6a, 0x01),
            (0x6b, 0x20),
            (0x100, 0x4e),
            (0x101, 0x71),
            (0x120, 0x4e),
            (0x121, 0x71),
        ],
    );
    bus.queue_pending_interrupt(2);
    bus.queue_pending_interrupt(4);
    bus.queue_pending_interrupt(6);

    let mut core = M68k::new();
    core.reset(&mut bus).expect("reset succeeds");
    let mut snapshot = core.save_state().expect("save state succeeds");
    // Interrupt mask=4 should allow only levels 5-7.
    set_snapshot_sr(&mut snapshot, 0x2400);
    core.load_state(&snapshot).expect("load state succeeds");

    let first = core
        .execute_cycles(&mut bus, INTERRUPT_ENTRY_CYCLES)
        .expect("execute succeeds");
    assert_eq!(first, INTERRUPT_ENTRY_CYCLES);
    assert_eq!(bus.highest_pending_interrupt_level(), Some(4));

    // Level 4 is masked at IPL=4, so the CPU should execute a normal instruction and keep it pending.
    let second = core.execute_cycles(&mut bus, NOP_CYCLES).expect("execute succeeds");
    assert_eq!(second, NOP_CYCLES);
    assert_eq!(bus.highest_pending_interrupt_level(), Some(4));

    let mut lowered_mask = core.save_state().expect("save state succeeds");
    set_snapshot_sr(&mut lowered_mask, 0x2100);
    core.load_state(&lowered_mask).expect("load state succeeds");

    let third = core
        .execute_cycles(&mut bus, INTERRUPT_ENTRY_CYCLES)
        .expect("execute succeeds");
    assert_eq!(third, INTERRUPT_ENTRY_CYCLES);
    assert_eq!(bus.highest_pending_interrupt_level(), Some(2));

    let fourth = core
        .execute_cycles(&mut bus, INTERRUPT_ENTRY_CYCLES)
        .expect("execute succeeds");
    assert_eq!(fourth, INTERRUPT_ENTRY_CYCLES);
    assert_eq!(bus.highest_pending_interrupt_level(), None);
}

#[test]
fn trace_move_clr_loop_matches_expected_state() {
    let target_a = 0x0210_u32;
    let target_b = 0x0211_u32;
    let program = [
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x100, 0x13),
        (0x101, 0xfc),
        (0x102, 0x00),
        (0x103, 0x7a),
        (0x104, 0x00),
        (0x105, 0x00),
        (0x106, 0x02),
        (0x107, 0x10),
        (0x108, 0x42),
        (0x109, 0x39),
        (0x10a, 0x00),
        (0x10b, 0x00),
        (0x10c, 0x02),
        (0x10d, 0x11),
        (0x10e, 0x60),
        (0x10f, 0xfe),
        (target_a, 0x00),
        (target_b, 0xaa),
    ];

    let (state, memory, consumed) = run_trace_in_house(&program, &[34], &[], None);

    assert_eq!(consumed, vec![34]);
    assert_eq!(state.pc, 0x0000_010e);
    assert_eq!(state.sr, 0x2704);
    assert_eq!(state.d, [0; 8]);
    assert_eq!(state.a, [0, 0, 0, 0, 0, 0, 0, 0x0000_2000]);
    assert_eq!(memory[target_a as usize], 0x7a);
    assert_eq!(memory[target_b as usize], 0x00);
}

#[test]
fn trace_trap_entry_matches_expected_state() {
    let program = [
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x80, 0x00),
        (0x81, 0x00),
        (0x82, 0x01),
        (0x83, 0x20),
        (0x100, 0x4e),
        (0x101, 0x40),
        (0x120, 0x42),
        (0x121, 0x39),
        (0x122, 0x00),
        (0x123, 0x00),
        (0x124, 0x03),
        (0x125, 0x30),
        (0x126, 0x4e),
        (0x127, 0x73),
    ];

    let (state, memory, consumed) =
        run_trace_in_house(&program, &[TRAP_ENTRY_CYCLES], &[], None);

    assert_eq!(consumed, vec![TRAP_ENTRY_CYCLES]);
    assert_eq!(state.pc, 0x0000_0120);
    assert_eq!(state.sr, 0x2700);
    assert_eq!(state.d, [0; 8]);
    assert_eq!(state.a, [0, 0, 0, 0, 0, 0, 0, 0x0000_1ffa]);
    assert_eq!(
        &memory[0x1ffa..=0x1fff],
        &[0x27, 0x00, 0x00, 0x00, 0x01, 0x02]
    );
}

#[test]
fn trace_interrupt_entry_matches_expected_state() {
    let program = [
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x6c, 0x00),
        (0x6d, 0x00),
        (0x6e, 0x01),
        (0x6f, 0x20),
        (0x100, 0x4e),
        (0x101, 0x71),
        (0x120, 0x4e),
        (0x121, 0x71),
    ];

    let (state, memory, consumed) = run_trace_in_house(
        &program,
        &[NOP_CYCLES, INTERRUPT_ENTRY_CYCLES],
        &[None, Some(3)],
        Some(0x2000),
    );

    assert_eq!(consumed, vec![NOP_CYCLES, INTERRUPT_ENTRY_CYCLES]);
    assert_eq!(state.pc, 0x0000_0120);
    assert_eq!(state.sr, 0x2300);
    assert_eq!(state.d, [0; 8]);
    assert_eq!(state.a, [0, 0, 0, 0, 0, 0, 0, 0x0000_1ffa]);
    assert_eq!(
        &memory[0x1ffa..=0x1fff],
        &[0x20, 0x00, 0x00, 0x00, 0x01, 0x02]
    );
}