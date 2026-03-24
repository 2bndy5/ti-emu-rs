use super::{
    ADDRESS_ERROR_ENTRY_CYCLES, INTERRUPT_ENTRY_CYCLES, NOP_CYCLES, TRACE_ENTRY_CYCLES,
    TRAP_ENTRY_CYCLES,
};
use crate::{M68kCore, M68kError, M68kModel};

extern crate std;
use std::vec;

use super::test_fixtures::{
    TestBus, TestM68k, assemble_program, run_trace_in_house, set_snapshot_sr,
};

#[test]
fn core_model_defaults_to_mc68000_and_allows_explicit_variant() {
    let default_core = TestM68k::new();
    assert_eq!(default_core.model(), M68kModel::Mc68000);

    let explicit_core = TestM68k::new_with_model(M68kModel::Mc68020);
    assert_eq!(explicit_core.model(), M68kModel::Mc68020);
}

#[test]
fn assembler_encodes_move_clr_and_bra_with_labels() {
    let assembled = assemble_program(
        r#"
        ORG $0100
        start: MOVE.B #$7A, $0210.L
               CLR.B $0211.L
               BRA start
        "#,
        0,
    )
    .expect("assembly succeeds");

    let mut memory = vec![0_u8; 0x0300];
    for (address, value) in assembled {
        memory[address as usize] = value;
    }

    assert_eq!(
        &memory[0x0100..0x0108],
        &[0x13, 0xfc, 0x00, 0x7a, 0x00, 0x00, 0x02, 0x10]
    );
    assert_eq!(
        &memory[0x0108..0x010e],
        &[0x42, 0x39, 0x00, 0x00, 0x02, 0x11]
    );
    assert_eq!(&memory[0x010e..0x0110], &[0x60, 0xf0]);
}

#[test]
fn assembled_program_runs_through_test_bus() {
    let assembled = assemble_program(
        r#"
        ORG $0000
        DC.B $00, $00, $20, $00, $00, $00, $01, $00
        ORG $0100
        start: NOP
               BRA start
        "#,
        0,
    )
    .expect("assembly succeeds");

    let mut image = vec![0_u8; 0x0110];
    for (address, value) in assembled {
        image[address as usize] = value;
    }

    let mut bus = TestBus::with_binary_at(0, &image);
    let mut core = TestM68k::new_with_model(M68kModel::Mc68000);
    core.reset(&mut bus).expect("reset succeeds");

    let consumed = core
        .execute_cycles(&mut bus, NOP_CYCLES)
        .expect("execute succeeds");
    assert_eq!(consumed, NOP_CYCLES);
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
    let mut core = TestM68k::new();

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
    let mut core = TestM68k::new();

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
    let mut core = TestM68k::new();
    core.reset(&mut bus).expect("reset succeeds");
    core.execute_cycles(&mut bus, NOP_CYCLES)
        .expect("execute succeeds");

    let snapshot = core.save_state().expect("save state succeeds");
    let mut restored = TestM68k::new();
    restored.load_state(&snapshot).expect("load state succeeds");

    assert_eq!(
        restored.save_state().expect("save state succeeds"),
        snapshot
    );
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
    let mut core = TestM68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let consumed = core
        .execute_cycles(&mut bus, TRAP_ENTRY_CYCLES)
        .expect("execute succeeds");

    assert_eq!(consumed, TRAP_ENTRY_CYCLES);
    assert_eq!(bus.read_be_u16(0x1ffa), 0x2700);
    assert_eq!(bus.read_be_u32(0x1ffc), 0x0000_0102);
}

#[test]
fn trace_entry_builds_sr_then_pc_stack_frame() {
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x24, 0x00),
        (0x25, 0x00),
        (0x26, 0x01),
        (0x27, 0x20),
        (0x100, 0x4e),
        (0x101, 0x71),
        (0x120, 0x4e),
        (0x121, 0x71),
    ]);
    let mut core = TestM68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let mut snapshot = core.save_state().expect("save state succeeds");
    set_snapshot_sr(&mut snapshot, 0xa000);
    core.load_state(&snapshot).expect("load state succeeds");

    let first = core
        .execute_cycles(&mut bus, NOP_CYCLES)
        .expect("first instruction executes");
    assert_eq!(first, NOP_CYCLES);

    let consumed = core
        .execute_cycles(&mut bus, TRACE_ENTRY_CYCLES)
        .expect("pending trace exception is serviced");

    assert_eq!(consumed, TRACE_ENTRY_CYCLES);
    assert_eq!(bus.read_be_u16(0x1ffa), 0xa000);
    assert_eq!(bus.read_be_u32(0x1ffc), 0x0000_0102);

    let snapshot_after = core.save_state().expect("save state succeeds");
    assert_eq!(
        u16::from_be_bytes([snapshot_after[82], snapshot_after[83]]),
        0x2000
    );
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
    let mut core = TestM68k::new();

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
    let mut core = TestM68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let consumed = core
        .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
        .expect("address error is entered as an exception");

    assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);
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
    let mut core = TestM68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let error = core
        .execute_cycles(&mut bus, TRAP_ENTRY_CYCLES)
        .unwrap_err();

    assert!(matches!(
        error,
        M68kError::NestedExceptionFault {
            active_vector: 32,
            nested_vector: 2,
            ..
        }
    ));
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
    let mut core = TestM68k::new();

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
    let mut core = TestM68k::new();

    core.reset(&mut bus).expect("reset succeeds");
    let mut snapshot = core.save_state().expect("save state succeeds");
    set_snapshot_sr(&mut snapshot, 0x2300);
    core.load_state(&snapshot).expect("load state succeeds");

    let first = core
        .execute_cycles(&mut bus, NOP_CYCLES)
        .expect("execute succeeds");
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
    let mut bus = TestBus::with_program(&[
        (0x00, 0x00),
        (0x01, 0x00),
        (0x02, 0x20),
        (0x03, 0x00),
        (0x04, 0x00),
        (0x05, 0x00),
        (0x06, 0x01),
        (0x07, 0x00),
        (0x78, 0x00),
        (0x79, 0x00),
        (0x7a, 0x01),
        (0x7b, 0x20),
        (0x70, 0x00),
        (0x71, 0x00),
        (0x72, 0x01),
        (0x73, 0x20),
        (0x68, 0x00),
        (0x69, 0x00),
        (0x6a, 0x01),
        (0x6b, 0x20),
        (0x100, 0x4e),
        (0x101, 0x71),
        (0x120, 0x4e),
        (0x121, 0x71),
    ]);
    bus.queue_pending_interrupt(2);
    bus.queue_pending_interrupt(4);
    bus.queue_pending_interrupt(6);

    let mut core = TestM68k::new();
    core.reset(&mut bus).expect("reset succeeds");
    let mut snapshot = core.save_state().expect("save state succeeds");
    set_snapshot_sr(&mut snapshot, 0x2400);
    core.load_state(&snapshot).expect("load state succeeds");

    let first = core
        .execute_cycles(&mut bus, INTERRUPT_ENTRY_CYCLES)
        .expect("execute succeeds");
    assert_eq!(first, INTERRUPT_ENTRY_CYCLES);
    assert_eq!(bus.highest_pending_interrupt_level(), Some(4));

    let second = core
        .execute_cycles(&mut bus, NOP_CYCLES)
        .expect("execute succeeds");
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
        .execute_cycles(&mut bus, NOP_CYCLES)
        .expect("execute succeeds");
    assert_eq!(fourth, NOP_CYCLES);
    assert_eq!(bus.highest_pending_interrupt_level(), Some(2));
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

    let (state, memory, consumed) = run_trace_in_house(&program, &[TRAP_ENTRY_CYCLES], &[], None);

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
