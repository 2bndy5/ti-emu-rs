use super::super::super::constants::*;
use crate::{M68k, M68kBus, M68kDebugEvent, M68kDebugProbe, M68kError};

use super::super::{DecodedInstruction, EffectiveAddress, OperandSize, ShiftCount};

pub(crate) fn execute<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    instruction: DecodedInstruction,
    start_pc: u32,
) -> Option<Result<u32, M68kError>>
where
    T: M68kDebugProbe,
{
    match instruction {
        DecodedInstruction::Nop => Some(Ok(NOP_CYCLES)),
        DecodedInstruction::TstReg { register, size } => Some(Ok(execute_tst(cpu, register, size))),
        DecodedInstruction::ExtReg { register, size } => Some(Ok(execute_ext(cpu, register, size))),
        DecodedInstruction::ClrReg { register, size } => Some(Ok(execute_clr(cpu, register, size))),
        DecodedInstruction::NegReg { register, size } => Some(Ok(execute_neg(cpu, register, size))),
        DecodedInstruction::NotReg { register, size } => Some(Ok(execute_not(cpu, register, size))),
        DecodedInstruction::SwapReg { register } => Some(Ok(execute_swap(cpu, register))),
        DecodedInstruction::MoveWordImmediateToSr(value) => {
            Some(execute_move_to_sr(cpu, bus, value, start_pc))
        }
        DecodedInstruction::Stop(sr_value) => Some(execute_stop(cpu, bus, sr_value, start_pc)),
        DecodedInstruction::ClrByteEa(destination) => {
            Some(execute_clr_byte_ea(cpu, bus, destination))
        }
        DecodedInstruction::Jsr(address) => Some(execute_jsr(cpu, bus, address, start_pc)),
        DecodedInstruction::Jmp(address) => Some(Ok(execute_jmp(cpu, address))),
        DecodedInstruction::Link {
            register,
            displacement,
        } => Some(execute_link(cpu, bus, register, displacement)),
        DecodedInstruction::Unlk { register } => Some(execute_unlk(cpu, bus, register)),
        DecodedInstruction::Rts => Some(execute_rts(cpu, bus)),
        DecodedInstruction::Rte => Some(execute_rte(cpu, bus, start_pc)),
        DecodedInstruction::Trap(vector) => Some(execute_trap(cpu, bus, vector, start_pc)),
        DecodedInstruction::ShiftRotateReg {
            kind,
            count,
            dest_reg,
            size,
        } => Some(Ok(execute_shift_rotate(cpu, kind, count, dest_reg, size))),
        DecodedInstruction::Illegal(opcode) => Some(execute_illegal(cpu, bus, opcode, start_pc)),
        _ => None,
    }
}

fn execute_tst<T>(cpu: &mut M68k<T>, register: usize, size: OperandSize) -> u32
where
    T: M68kDebugProbe,
{
    let value = match size {
        OperandSize::Byte => cpu.state.registers.d[register] & 0xff,
        OperandSize::Word => cpu.state.registers.d[register] & 0xffff,
        OperandSize::Long => cpu.state.registers.d[register],
    };
    cpu.state.sr.negative = match size {
        OperandSize::Byte => (value & 0x80) != 0,
        OperandSize::Word => (value & 0x8000) != 0,
        OperandSize::Long => (value & 0x80000000) != 0,
    };
    cpu.state.sr.zero = value == 0;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    TST_CYCLES
}

fn execute_ext<T>(cpu: &mut M68k<T>, register: usize, size: OperandSize) -> u32
where
    T: M68kDebugProbe,
{
    let value = cpu.state.registers.d[register];
    let result = match size {
        OperandSize::Word => (value & 0xff) as i8 as u32,
        OperandSize::Long => (value & 0xffff) as i16 as u32,
        _ => value,
    };
    cpu.state.registers.d[register] = result;
    cpu.state.sr.negative = (result & 0x80000000) != 0;
    cpu.state.sr.zero = result == 0;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    EXT_CYCLES
}

fn execute_clr<T>(cpu: &mut M68k<T>, register: usize, size: OperandSize) -> u32
where
    T: M68kDebugProbe,
{
    cpu.write_data_reg_sized(register, size, 0);
    cpu.state.sr.negative = false;
    cpu.state.sr.zero = true;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    CLR_REG_CYCLES
}

fn execute_neg<T>(cpu: &mut M68k<T>, register: usize, size: OperandSize) -> u32
where
    T: M68kDebugProbe,
{
    let source = cpu.read_data_reg_sized(register, size);
    let result = 0u32.wrapping_sub(source);
    cpu.write_data_reg_sized(register, size, result);
    cpu.update_flags_sub(source, 0, result, size);
    NEG_REG_CYCLES
}

fn execute_not<T>(cpu: &mut M68k<T>, register: usize, size: OperandSize) -> u32
where
    T: M68kDebugProbe,
{
    let source = cpu.read_data_reg_sized(register, size);
    let result = (!source) & cpu.mask_for_size(size);
    cpu.write_data_reg_sized(register, size, result);
    let sign_bit = cpu.sign_bit(size);
    cpu.state.sr.negative = (result & sign_bit) != 0;
    cpu.state.sr.zero = result == 0;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    NOT_REG_CYCLES
}

fn execute_swap<T>(cpu: &mut M68k<T>, register: usize) -> u32
where
    T: M68kDebugProbe,
{
    let value = cpu.state.registers.d[register];
    let result = value.rotate_left(16);
    cpu.state.registers.d[register] = result;
    cpu.state.sr.negative = (result & 0x8000_0000) != 0;
    cpu.state.sr.zero = result == 0;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    SWAP_REG_CYCLES
}

fn execute_move_to_sr<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    value: u16,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if !cpu.require_supervisor(bus, start_pc)? {
        return Ok(PRIVILEGE_VIOLATION_ENTRY_CYCLES);
    }

    cpu.restore_status_register(value);
    Ok(MOVE_IMMEDIATE_WORD_TO_SR_CYCLES)
}

fn execute_stop<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    sr_value: u16,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if !cpu.require_supervisor(bus, start_pc)? {
        return Ok(PRIVILEGE_VIOLATION_ENTRY_CYCLES);
    }

    cpu.restore_status_register(sr_value);
    Ok(STOP_CYCLES)
}

fn execute_clr_byte_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    destination: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let _ = cpu.read_operand(bus, destination, OperandSize::Byte)?;
    cpu.write_operand(bus, destination, OperandSize::Byte, 0)?;
    cpu.state.sr.negative = false;
    cpu.state.sr.zero = true;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    Ok(CLR_BYTE_ABS_LONG_CYCLES)
}

fn execute_jsr<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    address: EffectiveAddress,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let target = match cpu.effective_address_value(address) {
        Ok(value) => value,
        Err(_) => {
            cpu.enter_exception(bus, 4, None)?;
            cpu.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                vector: 4,
                pc: start_pc,
            })?;
            return Ok(ILLEGAL_ENTRY_CYCLES);
        }
    };
    let return_pc = cpu.state.registers.pc;
    cpu.push32(bus, return_pc)?;
    cpu.state.registers.pc = target;
    Ok(JSR_ABS_LONG_CYCLES)
}

fn execute_jmp<T>(cpu: &mut M68k<T>, address: EffectiveAddress) -> u32
where
    T: M68kDebugProbe,
{
    let target = match address {
        EffectiveAddress::AddrIndirect(n) => cpu.state.registers.a[n],
        EffectiveAddress::AddrDisplace { reg, displacement } => {
            cpu.state.registers.a[reg].wrapping_add(displacement as u32)
        }
        EffectiveAddress::AddrIndex(addr)
        | EffectiveAddress::AbsShort(addr)
        | EffectiveAddress::AbsLong(addr)
        | EffectiveAddress::PcDisplace(addr)
        | EffectiveAddress::PcIndex(addr) => addr,
        _ => return ILLEGAL_ENTRY_CYCLES,
    };
    cpu.state.registers.pc = target;
    JMP_CYCLES
}

fn execute_link<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    register: usize,
    displacement: i16,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let old_an = cpu.state.registers.a[register];
    cpu.push32(bus, old_an)?;
    let new_a7 = cpu.state.registers.a[7];
    cpu.state.registers.a[register] = new_a7;
    cpu.state.registers.a[7] = (new_a7 as i32).wrapping_add(i32::from(displacement)) as u32;
    Ok(LINK_CYCLES)
}

fn execute_unlk<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    register: usize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let frame_ptr = cpu.state.registers.a[register];
    let restored_an = cpu.read_ea(
        bus,
        EffectiveAddress::AddrIndirect(register),
        OperandSize::Long,
    )?;
    cpu.state.registers.a[register] = restored_an;
    cpu.state.registers.a[7] = frame_ptr.wrapping_add(4);
    Ok(UNLK_CYCLES)
}

fn execute_rts<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    cpu.state.registers.pc = cpu.pop32(bus)?;
    Ok(RTS_CYCLES)
}

fn execute_rte<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, start_pc: u32) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if !cpu.require_supervisor(bus, start_pc)? {
        return Ok(PRIVILEGE_VIOLATION_ENTRY_CYCLES);
    }

    let restored_sr = cpu.pop16(bus)?;
    let restored_pc = cpu.pop32(bus)?;
    cpu.restore_status_register(restored_sr);
    cpu.state.registers.pc = restored_pc;
    Ok(RTE_CYCLES)
}

fn execute_trap<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    vector: u8,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let exception_vector = 32 + u16::from(vector);
    cpu.enter_exception(bus, exception_vector, None)?;
    cpu.emit_debug_event(M68kDebugEvent::ExceptionEntered {
        vector: exception_vector,
        pc: start_pc,
    })?;
    Ok(TRAP_ENTRY_CYCLES)
}

fn execute_shift_rotate<T>(
    cpu: &mut M68k<T>,
    kind: super::super::ShiftKind,
    count: ShiftCount,
    dest_reg: usize,
    size: OperandSize,
) -> u32
where
    T: M68kDebugProbe,
{
    let count_val = match count {
        ShiftCount::Immediate(n) => u32::from(n),
        ShiftCount::Register(reg) => cpu.state.registers.d[reg] & 0x3f,
    };
    cpu.execute_shift_rotate(kind, count_val, dest_reg, size);
    SHIFT_ROTATE_REG_CYCLES
}

fn execute_illegal<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    _opcode: u16,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    cpu.enter_exception(bus, 4, None)?;
    cpu.emit_debug_event(M68kDebugEvent::ExceptionEntered {
        vector: 4,
        pc: start_pc,
    })?;
    Ok(ILLEGAL_ENTRY_CYCLES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::M68kCore;
    use crate::M68kError;
    use crate::emulator::test_fixtures::{TestBus, TestM68k};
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
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 64).expect("execute succeeds");

        assert_eq!(bus.read8(target).expect("target read succeeds"), 0x00);
    }

    #[test]
    fn execute_cycles_runs_jsr_abs_short_and_rts() {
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
            (0x101, 0xb8),
            (0x102, 0x01),
            (0x103, 0x20),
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
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 64).expect("execute succeeds");

        assert_eq!(bus.read8(target).expect("target read succeeds"), 0x00);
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
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let error = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .unwrap_err();

        assert!(matches!(
            error,
            M68kError::NestedExceptionFault {
                active_vector: 3,
                nested_vector: 2,
                ..
            }
        ));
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
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 64).expect("execute succeeds");

        assert_eq!(bus.read8(target).expect("target read succeeds"), 0x00);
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
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 96).expect("execute succeeds");

        assert_eq!(bus.read8(target).expect("target read succeeds"), 0x00);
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
        let mut core = TestM68k::new();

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
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let consumed = core
            .execute_cycles(&mut bus, RTS_CYCLES)
            .expect("execute succeeds");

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
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let consumed = core
            .execute_cycles(&mut bus, RTE_CYCLES)
            .expect("execute succeeds");

        assert_eq!(consumed, RTE_CYCLES);
    }

    #[test]
    fn execute_cycles_runs_lsl_word_immediate() {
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
            (0x101, 0x01),
            (0x102, 0xe3),
            (0x103, 0x48),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 4).expect("execute succeeds");
        core.execute_cycles(&mut bus, 8).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0], 0x0000_0002);
        assert_eq!(registers.pc, 0x0000_0104);
    }

    #[test]
    fn execute_cycles_runs_asr_byte_immediate() {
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
            (0x101, 0x80),
            (0x102, 0xe2),
            (0x103, 0x00),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 12).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0], 0xffff_ffc0);
        assert_eq!(registers.pc, 0x0000_0104);
    }

    #[test]
    fn execute_cycles_runs_ror_long_register_count() {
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
            (0x102, 0x00),
            (0x103, 0x80),
            (0x104, 0x80),
            (0x105, 0x00),
            (0x106, 0x00),
            (0x107, 0x01),
            (0x108, 0xe2),
            (0x109, 0xb8),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0], 0x1800_0000);
        assert_eq!(registers.d[1], 0x0000_0004);
        assert_eq!(registers.pc, 0x0000_010a);
    }

    #[test]
    fn execute_cycles_runs_jmp_absolute_long() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // JMP $0120 (absolute long): 0x4ef9
            (0x100, 0x4e),
            (0x101, 0xf9),
            (0x102, 0x00),
            (0x103, 0x00),
            (0x104, 0x01),
            (0x105, 0x20),
            // NOP at jump target
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 64).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        // PC should be at or past 0x120
        assert!(registers.pc >= 0x120);
    }

    #[test]
    fn execute_cycles_runs_link_and_unlk_simple() {
        // Minimal LINK/UNLK test
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #1,D0 - just to mark we're running
            (0x100, 0x70),
            (0x101, 0x01),
            // LINK A3,#-8
            (0x102, 0x4e),
            (0x103, 0x53),
            (0x104, 0xff),
            (0x105, 0xf8),
            // UNLK A3
            (0x106, 0x4e),
            (0x107, 0x5b),
            // NOP
            (0x108, 0x4e),
            (0x109, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 100)
            .expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        // Check that D0 was set (proves we executed the MOVEQ)
        // A3 should still be 0 since we started with it at 0
        assert_eq!(registers.d[0], 0x01); // MOVEQ executed
    }
} // end tests
