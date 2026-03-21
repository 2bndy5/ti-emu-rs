use super::super::super::constants::*;
use crate::{M68k, M68kBus, M68kDebugProbe, M68kError};

use super::super::{DecodedInstruction, EffectiveAddress};

pub(crate) fn execute<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    instruction: DecodedInstruction,
) -> Option<Result<u32, M68kError>>
where
    T: M68kDebugProbe,
{
    match instruction {
        DecodedInstruction::Moveq { value, register } => {
            Some(Ok(execute_moveq(cpu, value, register)))
        }
        DecodedInstruction::MoveRegReg {
            source_reg,
            dest_reg,
            size,
        } => Some(Ok(execute_move_reg_reg(cpu, source_reg, dest_reg, size))),
        DecodedInstruction::MoveByteImmediateToEa { value, destination } => Some(
            execute_move_byte_immediate_to_ea(cpu, bus, value, destination),
        ),
        DecodedInstruction::MoveEaEa { source, dest, size } => {
            Some(execute_move_ea_ea(cpu, bus, source, dest, size))
        }
        DecodedInstruction::LeaReg { source, dest_reg } => Some(execute_lea(cpu, source, dest_reg)),
        _ => None,
    }
}

fn execute_moveq<T>(cpu: &mut M68k<T>, value: u8, register: usize) -> u32
where
    T: M68kDebugProbe,
{
    let data = i32::from(value as i8) as u32;
    cpu.state.registers.d[register] = data;
    cpu.state.sr.negative = (data & 0x80000000) != 0;
    cpu.state.sr.zero = data == 0;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    MOVEQ_CYCLES
}

fn execute_move_reg_reg<T>(
    cpu: &mut M68k<T>,
    source_reg: usize,
    dest_reg: usize,
    size: super::super::OperandSize,
) -> u32
where
    T: M68kDebugProbe,
{
    let source = cpu.read_data_reg_sized(source_reg, size);
    cpu.write_data_reg_sized(dest_reg, size, source);
    let sign_bit = cpu.sign_bit(size);
    let masked = cpu.mask_for_size(size) & source;
    cpu.state.sr.negative = (masked & sign_bit) != 0;
    cpu.state.sr.zero = masked == 0;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    MOVE_REG_REG_CYCLES
}

fn execute_move_byte_immediate_to_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    value: u8,
    destination: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    cpu.write_operand(
        bus,
        destination,
        super::super::OperandSize::Byte,
        u32::from(value),
    )?;
    cpu.state.sr.negative = (value & 0x80) != 0;
    cpu.state.sr.zero = value == 0;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    Ok(MOVE_IMMEDIATE_BYTE_CYCLES)
}

fn execute_move_ea_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    dest: EffectiveAddress,
    size: super::super::OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let value = cpu.read_ea(bus, source, size)?;
    cpu.write_ea(bus, dest, size, value)?;
    if !matches!(dest, EffectiveAddress::AddrReg(_)) {
        let sign_bit = cpu.sign_bit(size);
        let masked = value & cpu.mask_for_size(size);
        cpu.state.sr.negative = (masked & sign_bit) != 0;
        cpu.state.sr.zero = masked == 0;
        cpu.state.sr.overflow = false;
        cpu.state.sr.carry = false;
    }
    Ok(MOVE_EA_CYCLES)
}

fn execute_lea<T>(
    cpu: &mut M68k<T>,
    source: EffectiveAddress,
    dest_reg: usize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let effective = cpu.effective_address_value(source)?;
    cpu.state.registers.a[dest_reg] = effective;
    Ok(LEA_CYCLES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::M68kCore;
    use crate::emulator::test_fixtures::{TestBus, TestM68k};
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
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let consumed = core
            .execute_cycles(&mut bus, MOVE_IMMEDIATE_BYTE_CYCLES)
            .expect("execute succeeds");

        assert_eq!(consumed, MOVE_IMMEDIATE_BYTE_CYCLES);
        assert_eq!(bus.read8(target).expect("target read succeeds"), 0x7a);
    }

    #[test]
    fn execute_cycles_runs_movea_and_postincrement_move() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x100, 0x30),
            (0x101, 0x7c),
            (0x102, 0x03),
            (0x103, 0x00),
            (0x104, 0x12),
            (0x105, 0x18),
            (0x300, 0xaa),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 12).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[0], 0x0000_0301);
        assert_eq!(registers.d[1] & 0xff, 0xaa);
        assert_eq!(registers.pc, 0x0000_0106);
    }

    #[test]
    fn execute_cycles_runs_move_long_immediate_to_indirect() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x100, 0x30),
            (0x101, 0x7c),
            (0x102, 0x03),
            (0x103, 0x00),
            (0x104, 0x20),
            (0x105, 0xbc),
            (0x106, 0x12),
            (0x107, 0x34),
            (0x108, 0x56),
            (0x109, 0x78),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 32).expect("execute succeeds");

        assert_eq!(bus.read_be_u32(0x300), 0x1234_5678);
    }

    #[test]
    fn execute_cycles_runs_predecrement_move_byte() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x100, 0x70),
            (0x101, 0xff),
            (0x102, 0x30),
            (0x103, 0x7c),
            (0x104, 0x03),
            (0x105, 0x01),
            (0x106, 0x11),
            (0x107, 0x00),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[0], 0x0000_0300);
        assert_eq!(bus.read8(0x300).expect("memory read succeeds"), 0xff);
    }

    #[test]
    fn execute_cycles_runs_indexed_move_word() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x100, 0x72),
            (0x101, 0x04),
            (0x102, 0x30),
            (0x103, 0x7c),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x106, 0x34),
            (0x107, 0x30),
            (0x108, 0x10),
            (0x109, 0x04),
            (0x308, 0x12),
            (0x309, 0x34),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 16).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[2] & 0xffff, 0x1234);
    }

    #[test]
    fn execute_cycles_runs_pc_indexed_move_word() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x100, 0x72),
            (0x101, 0x02),
            (0x102, 0x34),
            (0x103, 0x3b),
            (0x104, 0x10),
            (0x105, 0x04),
            (0x10a, 0xbe),
            (0x10b, 0xef),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 12).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[2] & 0xffff, 0xbeef);
        assert_eq!(registers.pc, 0x0000_0106);
    }

    #[test]
    fn execute_cycles_runs_lea_absolute_short_effective_address() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // LEA ($0300).W,A0
            (0x100, 0x41),
            (0x101, 0xf8),
            (0x102, 0x03),
            (0x103, 0x00),
            // MOVE.B (A0),D1
            (0x104, 0x12),
            (0x105, 0x10),
            (0x300, 0xaa),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[0], 0x0000_0300);
        assert_eq!(registers.d[1] & 0xff, 0xaa);
    }
} // end tests
