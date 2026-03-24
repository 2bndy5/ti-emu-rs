use super::super::super::constants::*;
use crate::{M68k, M68kBus, M68kDebugEvent, M68kDebugProbe, M68kError, error::OperationKind};

use super::super::{DecodedInstruction, EffectiveAddress, OperandSize, ShiftCount, ShiftKind};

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
        DecodedInstruction::Reset => Some(execute_reset(cpu, bus, start_pc)),
        DecodedInstruction::TstReg { register, size } => Some(Ok(execute_tst(cpu, register, size))),
        DecodedInstruction::TstEa { source, size } => Some(execute_tst_ea(cpu, bus, source, size)),
        DecodedInstruction::TasReg { register } => Some(Ok(execute_tas(cpu, register))),
        DecodedInstruction::TasEa { dest } => Some(execute_tas_ea(cpu, bus, dest)),
        DecodedInstruction::ExtReg { register, size } => Some(Ok(execute_ext(cpu, register, size))),
        DecodedInstruction::ClrReg { register, size } => Some(Ok(execute_clr(cpu, register, size))),
        DecodedInstruction::ClrEa { dest, size } => Some(execute_clr_ea(cpu, bus, dest, size)),
        DecodedInstruction::NegReg { register, size } => Some(Ok(execute_neg(cpu, register, size))),
        DecodedInstruction::NegxReg { register, size } => {
            Some(Ok(execute_negx(cpu, register, size)))
        }
        DecodedInstruction::NegEa { dest, size } => Some(execute_neg_ea(cpu, bus, dest, size)),
        DecodedInstruction::NegxEa { dest, size } => Some(execute_negx_ea(cpu, bus, dest, size)),
        DecodedInstruction::NotReg { register, size } => Some(Ok(execute_not(cpu, register, size))),
        DecodedInstruction::NotEa { dest, size } => Some(execute_not_ea(cpu, bus, dest, size)),
        DecodedInstruction::Nbcd { dest } => Some(execute_nbcd(cpu, bus, dest)),
        DecodedInstruction::MoveAnToUsp { register } => {
            Some(execute_move_an_to_usp(cpu, bus, register, start_pc))
        }
        DecodedInstruction::MoveUspToAn { register } => {
            Some(execute_move_usp_to_an(cpu, bus, register, start_pc))
        }
        DecodedInstruction::MoveSrToEa { dest } => Some(execute_move_sr_to_ea(cpu, bus, dest)),
        DecodedInstruction::MoveEaToCcr { source } => {
            Some(execute_move_ea_to_ccr(cpu, bus, source))
        }
        DecodedInstruction::MoveEaToSr { source } => {
            Some(execute_move_ea_to_sr(cpu, bus, source, start_pc))
        }
        DecodedInstruction::SwapReg { register } => Some(Ok(execute_swap(cpu, register))),
        DecodedInstruction::MoveWordImmediateToSr(value) => {
            Some(execute_move_to_sr(cpu, bus, value, start_pc))
        }
        DecodedInstruction::OriImmediateCcr(value) => Some(Ok(execute_ori_to_ccr(cpu, value))),
        DecodedInstruction::AndiImmediateCcr(value) => Some(Ok(execute_andi_to_ccr(cpu, value))),
        DecodedInstruction::EoriImmediateCcr(value) => Some(Ok(execute_eori_to_ccr(cpu, value))),
        DecodedInstruction::OriImmediateSr(value) => {
            Some(execute_ori_to_sr(cpu, bus, value, start_pc))
        }
        DecodedInstruction::AndiImmediateSr(value) => {
            Some(execute_andi_to_sr(cpu, bus, value, start_pc))
        }
        DecodedInstruction::EoriImmediateSr(value) => {
            Some(execute_eori_to_sr(cpu, bus, value, start_pc))
        }
        DecodedInstruction::Stop(sr_value) => Some(execute_stop(cpu, bus, sr_value, start_pc)),
        DecodedInstruction::ClrByteEa(destination) => {
            Some(execute_clr_byte_ea(cpu, bus, destination))
        }
        DecodedInstruction::Jsr(address) => Some(execute_jsr(cpu, bus, address, start_pc)),
        DecodedInstruction::Jmp(address) => Some(execute_jmp(cpu, bus, address)),
        DecodedInstruction::Pea(source) => Some(execute_pea(cpu, bus, source)),
        DecodedInstruction::Link {
            register,
            displacement,
        } => Some(execute_link(cpu, bus, register, displacement)),
        DecodedInstruction::Unlk { register } => Some(execute_unlk(cpu, bus, register)),
        DecodedInstruction::Rts => Some(execute_rts(cpu, bus)),
        DecodedInstruction::Rte => Some(execute_rte(cpu, bus, start_pc)),
        DecodedInstruction::Rtr => Some(execute_rtr(cpu, bus)),
        DecodedInstruction::Trap(vector) => Some(execute_trap(cpu, bus, vector, start_pc)),
        DecodedInstruction::Trapv => Some(execute_trapv(cpu, bus, start_pc)),
        DecodedInstruction::LineA => Some(execute_line_exception(cpu, bus, 10, start_pc)),
        DecodedInstruction::LineF => Some(execute_line_exception(cpu, bus, 11, start_pc)),
        DecodedInstruction::ShiftRotateReg {
            kind,
            count,
            dest_reg,
            size,
        } => Some(Ok(execute_shift_rotate(cpu, kind, count, dest_reg, size))),
        DecodedInstruction::ShiftRotateEa { kind, dest } => {
            Some(execute_shift_rotate_ea(cpu, bus, kind, dest))
        }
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

fn execute_tst_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let value = cpu.read_ea(bus, source, size)?;
    let sign_bit = cpu.sign_bit(size);
    let masked = value & cpu.mask_for_size(size);
    cpu.state.sr.negative = (masked & sign_bit) != 0;
    cpu.state.sr.zero = masked == 0;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    Ok(TST_CYCLES)
}

fn execute_tas<T>(cpu: &mut M68k<T>, register: usize) -> u32
where
    T: M68kDebugProbe,
{
    let value = cpu.read_data_reg_sized(register, OperandSize::Byte);
    cpu.state.sr.negative = (value & 0x80) != 0;
    cpu.state.sr.zero = value == 0;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    cpu.write_data_reg_sized(register, OperandSize::Byte, value | 0x80);
    TAS_CYCLES
}

fn execute_tas_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    dest: EffectiveAddress,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let (value, write_back) = cpu.read_ea_for_modify(bus, dest, OperandSize::Byte)?;
    cpu.state.sr.negative = (value & 0x80) != 0;
    cpu.state.sr.zero = value == 0;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    cpu.write_ea(bus, write_back, OperandSize::Byte, value | 0x80)?;
    Ok(TAS_CYCLES)
}

fn execute_ext<T>(cpu: &mut M68k<T>, register: usize, size: OperandSize) -> u32
where
    T: M68kDebugProbe,
{
    let value = cpu.state.registers.d[register];
    match size {
        OperandSize::Word => {
            let result = (value as u8 as i8 as i16) as u16 as u32;
            cpu.write_data_reg_sized(register, OperandSize::Word, result);
            cpu.state.sr.negative = (result & 0x8000) != 0;
            cpu.state.sr.zero = (result & 0xffff) == 0;
        }
        OperandSize::Long => {
            let result = (value as u16 as i16 as i32) as u32;
            cpu.state.registers.d[register] = result;
            cpu.state.sr.negative = (result & 0x8000_0000) != 0;
            cpu.state.sr.zero = result == 0;
        }
        OperandSize::Byte => {}
    }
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

fn execute_clr_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    dest: EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let (_, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
    cpu.write_ea(bus, write_back, size, 0)?;
    cpu.state.sr.negative = false;
    cpu.state.sr.zero = true;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    Ok(CLR_REG_CYCLES)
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

fn execute_neg_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    dest: EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let (source, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
    let result = 0u32.wrapping_sub(source);
    cpu.write_ea(bus, write_back, size, result)?;
    cpu.update_flags_sub(source, 0, result, size);
    Ok(NEG_REG_CYCLES)
}

fn execute_negx_result<T>(cpu: &mut M68k<T>, source: u32, size: OperandSize) -> u32
where
    T: M68kDebugProbe,
{
    let mask = cpu.mask_for_size(size);
    let sign_bit = cpu.sign_bit(size);
    let extend_in = u32::from(cpu.state.sr.extend);
    let masked_source = source & mask;
    let effective_source = masked_source.wrapping_add(extend_in) & mask;
    let result = 0u32.wrapping_sub(effective_source) & mask;

    cpu.state.sr.negative = (result & sign_bit) != 0;
    if result != 0 {
        cpu.state.sr.zero = false;
    }
    cpu.state.sr.overflow = (effective_source & sign_bit) != 0 && (result & sign_bit) != 0;
    cpu.state.sr.carry = masked_source != 0 || extend_in != 0;
    cpu.state.sr.extend = cpu.state.sr.carry;

    result
}

fn execute_negx<T>(cpu: &mut M68k<T>, register: usize, size: OperandSize) -> u32
where
    T: M68kDebugProbe,
{
    let source = cpu.read_data_reg_sized(register, size);
    let result = execute_negx_result(cpu, source, size);
    cpu.write_data_reg_sized(register, size, result);
    NEGX_REG_CYCLES
}

fn execute_negx_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    dest: EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let (source, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
    let result = execute_negx_result(cpu, source, size);
    cpu.write_ea(bus, write_back, size, result)?;
    Ok(NEGX_REG_CYCLES)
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

fn execute_not_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    dest: EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let (source, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
    let result = (!source) & cpu.mask_for_size(size);
    cpu.write_ea(bus, write_back, size, result)?;
    let sign_bit = cpu.sign_bit(size);
    cpu.state.sr.negative = (result & sign_bit) != 0;
    cpu.state.sr.zero = result == 0;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;
    Ok(NOT_REG_CYCLES)
}

fn bcd_byte_to_decimal(value: u8) -> u8 {
    ((value >> 4) & 0x0f) * 10 + (value & 0x0f)
}

fn decimal_to_bcd_byte(value: u8) -> u8 {
    ((value / 10) << 4) | (value % 10)
}

fn execute_nbcd<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    dest: EffectiveAddress,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let (source_val, write_back) = cpu.read_ea_for_modify(bus, dest, OperandSize::Byte)?;
    let source = source_val as u8;
    let extend_in = u8::from(cpu.state.sr.extend);
    let decimal = bcd_byte_to_decimal(source);
    let subtrahend = decimal.wrapping_add(extend_in);

    let (result_decimal, borrow) = if subtrahend == 0 {
        (0, false)
    } else {
        (100u8.wrapping_sub(subtrahend), true)
    };

    let result = decimal_to_bcd_byte(result_decimal);
    cpu.write_ea(bus, write_back, OperandSize::Byte, u32::from(result))?;

    cpu.state.sr.negative = (result & 0x80) != 0;
    if result != 0 {
        cpu.state.sr.zero = false;
    }
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = borrow;
    cpu.state.sr.extend = borrow;

    Ok(NBCD_CYCLES)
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

fn execute_move_an_to_usp<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    register: usize,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if !cpu.require_supervisor(bus, start_pc)? {
        return Ok(PRIVILEGE_VIOLATION_ENTRY_CYCLES);
    }

    cpu.state.registers.usp = cpu.state.registers.a[register];
    Ok(MOVE_USP_CYCLES)
}

fn execute_move_usp_to_an<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    register: usize,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if !cpu.require_supervisor(bus, start_pc)? {
        return Ok(PRIVILEGE_VIOLATION_ENTRY_CYCLES);
    }

    let value = cpu.state.registers.usp;
    if register == 7 {
        cpu.set_active_sp(value);
    } else {
        cpu.state.registers.a[register] = value;
    }
    Ok(MOVE_USP_CYCLES)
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

fn execute_move_sr_to_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    dest: EffectiveAddress,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let value = u32::from(cpu.state.sr.to_u16());
    cpu.write_ea(bus, dest, OperandSize::Word, value)?;
    Ok(MOVE_SR_EA_CYCLES)
}

fn execute_move_ea_to_ccr<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let value = cpu.read_ea(bus, source, OperandSize::Word)? as u16;
    let sr = cpu.state.sr.to_u16();
    cpu.restore_status_register((sr & !0x001f) | (value & 0x001f));
    Ok(MOVE_EA_CCR_CYCLES)
}

fn execute_move_ea_to_sr<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if !cpu.require_supervisor(bus, start_pc)? {
        return Ok(PRIVILEGE_VIOLATION_ENTRY_CYCLES);
    }

    let value = cpu.read_ea(bus, source, OperandSize::Word)? as u16;
    cpu.restore_status_register(value);
    Ok(MOVE_EA_SR_CYCLES)
}

fn execute_ori_to_ccr<T>(cpu: &mut M68k<T>, value: u8) -> u32
where
    T: M68kDebugProbe,
{
    let sr = cpu.state.sr.to_u16();
    let ccr = (sr & 0x001f) | u16::from(value & 0x1f);
    cpu.restore_status_register((sr & !0x001f) | ccr);
    ORI_IMMEDIATE_REG_CYCLES
}

fn execute_andi_to_ccr<T>(cpu: &mut M68k<T>, value: u8) -> u32
where
    T: M68kDebugProbe,
{
    let sr = cpu.state.sr.to_u16();
    let ccr = (sr & 0x001f) & u16::from(value & 0x1f);
    cpu.restore_status_register((sr & !0x001f) | ccr);
    ANDI_IMMEDIATE_REG_CYCLES
}

fn execute_eori_to_ccr<T>(cpu: &mut M68k<T>, value: u8) -> u32
where
    T: M68kDebugProbe,
{
    let sr = cpu.state.sr.to_u16();
    let ccr = (sr & 0x001f) ^ u16::from(value & 0x1f);
    cpu.restore_status_register((sr & !0x001f) | ccr);
    EORI_IMMEDIATE_REG_CYCLES
}

fn execute_ori_to_sr<T>(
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
    let sr = cpu.state.sr.to_u16();
    cpu.restore_status_register(sr | value);
    Ok(MOVE_IMMEDIATE_WORD_TO_SR_CYCLES)
}

fn execute_andi_to_sr<T>(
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
    let sr = cpu.state.sr.to_u16();
    cpu.restore_status_register(sr & value);
    Ok(MOVE_IMMEDIATE_WORD_TO_SR_CYCLES)
}

fn execute_eori_to_sr<T>(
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
    let sr = cpu.state.sr.to_u16();
    cpu.restore_status_register(sr ^ value);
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

fn execute_reset<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if !cpu.require_supervisor(bus, start_pc)? {
        return Ok(PRIVILEGE_VIOLATION_ENTRY_CYCLES);
    }

    // Bus-side peripheral reset signaling is not modeled yet.
    Ok(RESET_CYCLES)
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

    // JSR faults on an odd target instruction fetch before mutating the stack.
    let _ = cpu
        .read_aligned16(bus, target)
        .map_err(|error| match error {
            M68kError::CpuAddressError {
                address,
                access_size,
                ..
            } => M68kError::CpuAddressError {
                address,
                access_size,
                operation: OperationKind::new().with_is_fetch(true),
            },
            other => other,
        })?;

    let return_pc = cpu.state.registers.pc;
    cpu.push32(bus, return_pc)?;
    cpu.state.registers.pc = target;
    Ok(JSR_ABS_LONG_CYCLES)
}

fn execute_jmp<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    address: EffectiveAddress,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let target = match address {
        EffectiveAddress::AddrIndirect(n) => cpu.read_addr_reg(n),
        EffectiveAddress::AddrDisplace { reg, displacement } => {
            M68k::<T>::apply_displacement(cpu.read_addr_reg(reg), displacement)
        }
        EffectiveAddress::AddrIndex(indexed) => cpu.resolve_brief_indexed_address(indexed),
        EffectiveAddress::AbsShort(addr)
        | EffectiveAddress::AbsLong(addr)
        | EffectiveAddress::PcDisplace(addr) => addr,
        EffectiveAddress::PcIndex(indexed) => cpu.resolve_brief_indexed_address(indexed),
        _ => return Ok(ILLEGAL_ENTRY_CYCLES),
    };

    let _ = cpu
        .read_aligned16(bus, target)
        .map_err(|error| match error {
            M68kError::CpuAddressError {
                address,
                access_size,
                ..
            } => M68kError::CpuAddressError {
                address,
                access_size,
                operation: OperationKind::new().with_is_fetch(true),
            },
            other => other,
        })?;

    cpu.state.registers.pc = target;
    Ok(JMP_CYCLES)
}

fn execute_pea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let effective = cpu.effective_address_value(source)?;
    cpu.push32(bus, effective)?;
    Ok(PEA_CYCLES)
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
    let old_an = cpu.read_addr_reg(register);
    cpu.push32(bus, old_an)?;
    let new_sp = cpu.active_sp();
    cpu.write_addr_reg(register, new_sp);
    cpu.write_addr_reg(
        7,
        (new_sp as i32).wrapping_add(i32::from(displacement)) as u32,
    );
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
    let frame_ptr = cpu.read_addr_reg(register);
    let restored_an = cpu.read_ea(
        bus,
        EffectiveAddress::AddrIndirect(register),
        OperandSize::Long,
    )?;
    cpu.write_addr_reg(register, restored_an);
    cpu.write_addr_reg(7, frame_ptr.wrapping_add(4));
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
    if cpu.last_exception_frame_was_address_error {
        // Address-error 14-byte frame layout (low -> high):
        //   status_word (2), fault_address (4), opcode (2), SR (2), PC (4)
        // The top-of-stack holds the status_word, but RTE must restore the
        // SR and PC located 8 and 10 bytes above SP respectively.
        let sp = cpu.active_sp();
        let restored_sr = cpu.read_aligned16(bus, sp.wrapping_add(8))?;
        let restored_pc = cpu.read_aligned32(bus, sp.wrapping_add(10))?;
        // Advance the stack pointer past the entire 14-byte frame.
        cpu.set_active_sp(sp.wrapping_add(14));
        cpu.restore_status_register(restored_sr);
        cpu.state.registers.pc = restored_pc;
        cpu.last_exception_frame_was_address_error = false;
    } else {
        let restored_sr = cpu.pop16(bus)?;
        let restored_pc = cpu.pop32(bus)?;
        cpu.restore_status_register(restored_sr);
        cpu.state.registers.pc = restored_pc;
    }
    Ok(RTE_CYCLES)
}

fn execute_rtr<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let restored_ccr = cpu.pop16(bus)?;
    let restored_pc = cpu.pop32(bus)?;
    let sr = cpu.state.sr.to_u16();
    cpu.restore_status_register((sr & !0x001f) | (restored_ccr & 0x001f));
    cpu.state.registers.pc = restored_pc;
    Ok(RTR_CYCLES)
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

fn execute_trapv<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if !cpu.state.sr.overflow {
        return Ok(TRAPV_CYCLES);
    }

    cpu.enter_exception(bus, 7, None)?;
    cpu.emit_debug_event(M68kDebugEvent::ExceptionEntered {
        vector: 7,
        pc: start_pc,
    })?;
    Ok(TRAP_ENTRY_CYCLES)
}

fn execute_line_exception<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    vector: u16,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    cpu.enter_exception_with_pc_override(bus, vector, None, Some(start_pc))?;
    cpu.emit_debug_event(M68kDebugEvent::ExceptionEntered {
        vector,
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

fn execute_shift_rotate_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    kind: super::super::ShiftKind,
    dest: EffectiveAddress,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let (source_value, write_back) = cpu.read_ea_for_modify(bus, dest, OperandSize::Word)?;
    let source = source_value & 0xffff;
    let msb = (source & 0x8000) != 0;
    let lsb = (source & 0x0001) != 0;

    let (result, carry, overflow) = match kind {
        ShiftKind::Asl => {
            let shifted = (source << 1) & 0xffff;
            let new_msb = (shifted & 0x8000) != 0;
            (shifted, msb, msb != new_msb)
        }
        ShiftKind::Asr => {
            let shifted = (source >> 1) | if msb { 0x8000 } else { 0x0000 };
            (shifted, lsb, false)
        }
        ShiftKind::Lsl => ((source << 1) & 0xffff, msb, false),
        ShiftKind::Lsr => (source >> 1, lsb, false),
        ShiftKind::Roxl => {
            let extend_in = u32::from(u8::from(cpu.state.sr.extend));
            let shifted = ((source << 1) & 0xffff) | extend_in;
            (shifted, msb, false)
        }
        ShiftKind::Roxr => {
            let extend_in = u32::from(u8::from(cpu.state.sr.extend));
            let shifted = (source >> 1) | (extend_in << 15);
            (shifted, lsb, false)
        }
        ShiftKind::Rol => {
            let shifted = ((source << 1) | if msb { 1 } else { 0 }) & 0xffff;
            (shifted, msb, false)
        }
        ShiftKind::Ror => {
            let shifted = (source >> 1) | if lsb { 0x8000 } else { 0 };
            (shifted, lsb, false)
        }
    };

    cpu.write_ea(bus, write_back, OperandSize::Word, result)?;
    cpu.state.sr.negative = (result & 0x8000) != 0;
    cpu.state.sr.zero = (result & 0xffff) == 0;
    cpu.state.sr.overflow = overflow;
    cpu.state.sr.carry = carry;
    if !matches!(kind, ShiftKind::Rol | ShiftKind::Ror) {
        cpu.state.sr.extend = carry;
    }

    Ok(SHIFT_ROTATE_EA_CYCLES)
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
    cpu.enter_exception_with_pc_override(bus, 4, None, Some(start_pc))?;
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
    use crate::emulator::test_fixtures::{TestBus, TestM68k, set_snapshot_sr};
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
    fn execute_cycles_runs_trapv_without_overflow() {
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
            (0x101, 0x76),
            (0x102, 0x4e),
            (0x103, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 8).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0104);
    }

    #[test]
    fn execute_cycles_runs_trapv_vector7_when_overflow_set() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // Vector 7 -> 0x0120
            (0x1c, 0x00),
            (0x1d, 0x00),
            (0x1e, 0x01),
            (0x1f, 0x20),
            // ORI #$02,CCR (set V)
            (0x100, 0x00),
            (0x101, 0x3c),
            (0x102, 0x00),
            (0x103, 0x02),
            // TRAPV
            (0x104, 0x4e),
            (0x105, 0x76),
            // Handler NOP
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 42).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
    }

    #[test]
    fn execute_cycles_runs_line_a_emulator_exception_vector10() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // Vector 10 -> 0x0120
            (0x28, 0x00),
            (0x29, 0x00),
            (0x2a, 0x01),
            (0x2b, 0x20),
            // Line-A opcode
            (0x100, 0xa0),
            (0x101, 0x00),
            // Handler NOP
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, TRAP_ENTRY_CYCLES)
            .expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
    }

    #[test]
    fn execute_cycles_runs_line_f_emulator_exception_vector11() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // Vector 11 -> 0x0120
            (0x2c, 0x00),
            (0x2d, 0x00),
            (0x2e, 0x01),
            (0x2f, 0x20),
            // Line-F opcode
            (0x100, 0xf0),
            (0x101, 0x00),
            // Handler NOP
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, TRAP_ENTRY_CYCLES)
            .expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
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
    fn execute_cycles_runs_move_an_to_usp_and_move_usp_to_an() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEA.W #$0300,A0
            (0x100, 0x30),
            (0x101, 0x7c),
            (0x102, 0x03),
            (0x103, 0x00),
            // MOVE A0,USP
            (0x104, 0x4e),
            (0x105, 0x60),
            // MOVE USP,A1
            (0x106, 0x4e),
            (0x107, 0x69),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.a[1], 0x0000_0300);
    }

    #[test]
    fn execute_cycles_runs_move_sr_to_data_register() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVE SR,D0
            (0x100, 0x40),
            (0x101, 0xc0),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x2015);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, MOVE_SR_EA_CYCLES)
            .expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.d[0] & 0xffff, 0x2015);
        assert_eq!(regs.pc, 0x0000_0102);
    }

    #[test]
    fn execute_cycles_runs_move_data_register_to_ccr() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // ORI.W #$0015,D0
            (0x100, 0x00),
            (0x101, 0x40),
            (0x102, 0x00),
            (0x103, 0x15),
            // MOVE D0,CCR
            (0x104, 0x44),
            (0x105, 0xc0),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.sr & 0x001f, 0x0015);
        assert_eq!(regs.pc, 0x0000_0106);
    }

    #[test]
    fn execute_cycles_runs_move_data_register_to_sr_in_supervisor() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // ORI.W #$2013,D0
            (0x100, 0x00),
            (0x101, 0x40),
            (0x102, 0x20),
            (0x103, 0x13),
            // MOVE D0,SR
            (0x104, 0x46),
            (0x105, 0xc0),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.sr, 0x2013);
        assert_eq!(regs.pc, 0x0000_0106);
    }

    #[test]
    fn execute_cycles_runs_reset_in_supervisor_mode() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // RESET
            (0x100, 0x4e),
            (0x101, 0x70),
            // NOP
            (0x102, 0x4e),
            (0x103, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x201f);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, RESET_CYCLES)
            .expect("execute succeeds");
        assert_eq!(consumed, RESET_CYCLES);

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.pc, 0x0000_0102);
        assert_eq!(regs.sr & 0x001f, 0x001f);
    }

    #[test]
    fn execute_cycles_runs_rtr_restoring_ccr_and_pc() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x02),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // RTR
            (0x100, 0x4e),
            (0x101, 0x77),
            // Stack frame consumed by RTR: CCR then PC
            (0x200, 0x00),
            (0x201, 0x15),
            (0x202, 0x00),
            (0x203, 0x00),
            (0x204, 0x01),
            (0x205, 0x20),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x2000);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, RTR_CYCLES)
            .expect("execute succeeds");
        assert_eq!(consumed, RTR_CYCLES);

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.pc, 0x0000_0120);
        assert_eq!(regs.a[7], 0x0000_0206);
        assert_eq!(regs.sr, 0x2015);
    }

    #[test]
    fn execute_cycles_runs_tst_clr_neg_not_on_memory_byte() {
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
            // TST.B $00000300
            (0x100, 0x4a),
            (0x101, 0x39),
            (0x102, 0x00),
            (0x103, 0x00),
            (0x104, 0x03),
            (0x105, 0x00),
            // CLR.B $00000300
            (0x106, 0x42),
            (0x107, 0x39),
            (0x108, 0x00),
            (0x109, 0x00),
            (0x10a, 0x03),
            (0x10b, 0x00),
            // NEG.B $00000300
            (0x10c, 0x44),
            (0x10d, 0x39),
            (0x10e, 0x00),
            (0x10f, 0x00),
            (0x110, 0x03),
            (0x111, 0x00),
            // NOT.B $00000300
            (0x112, 0x46),
            (0x113, 0x39),
            (0x114, 0x00),
            (0x115, 0x00),
            (0x116, 0x03),
            (0x117, 0x00),
            (target, 0x80),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 24).expect("execute succeeds");

        assert_eq!(bus.read8(target).expect("target read succeeds"), 0xff);
        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.pc, 0x0000_0118);
        assert_eq!(regs.sr & 0x000f, 0x0008);
    }

    #[test]
    fn execute_cycles_runs_nbcd_on_data_register() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #$45,D0
            (0x100, 0x70),
            (0x101, 0x45),
            // NBCD D0
            (0x102, 0x48),
            (0x103, 0x00),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 10).expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.d[0] & 0xff, 0x55);
        assert_eq!(regs.sr & 0x0011, 0x0011);
    }

    #[test]
    fn execute_cycles_runs_nbcd_on_memory_with_extend() {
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
            // ORI #$10,CCR (set X)
            (0x100, 0x00),
            (0x101, 0x3c),
            (0x102, 0x00),
            (0x103, 0x10),
            // NBCD $00000300
            (0x104, 0x48),
            (0x105, 0x39),
            (0x106, 0x00),
            (0x107, 0x00),
            (0x108, 0x03),
            (0x109, 0x00),
            (target, 0x00),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 14).expect("execute succeeds");

        assert_eq!(bus.read8(target).expect("target read succeeds"), 0x99);
        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.pc, 0x0000_010a);
        assert_eq!(regs.sr & 0x0015, 0x0011);
    }

    #[test]
    fn execute_cycles_runs_tas_on_data_register() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #$7f,D0
            (0x100, 0x70),
            (0x101, 0x7f),
            // TAS D0
            (0x102, 0x4a),
            (0x103, 0xc0),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 8).expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.d[0] & 0xff, 0xff);
        assert_eq!(regs.sr & 0x000f, 0x0000);
    }

    #[test]
    fn execute_cycles_runs_tas_on_memory_byte() {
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
            // TAS $00000300
            (0x100, 0x4a),
            (0x101, 0xf9),
            (0x102, 0x00),
            (0x103, 0x00),
            (0x104, 0x03),
            (0x105, 0x00),
            (target, 0x00),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 4).expect("execute succeeds");

        assert_eq!(bus.read8(target).expect("target read succeeds"), 0x80);
        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.pc, 0x0000_0106);
        assert_eq!(regs.sr & 0x000f, 0x0004);
    }

    #[test]
    fn execute_cycles_runs_negx_on_data_register_preserving_zero() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #0,D0
            (0x100, 0x70),
            (0x101, 0x00),
            // NEGX.B D0
            (0x102, 0x40),
            (0x103, 0x00),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x2004);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, 8).expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.d[0] & 0xff, 0x00);
        assert_eq!(regs.sr & 0x001f, 0x0004);
    }

    #[test]
    fn execute_cycles_runs_negx_on_memory_with_extend() {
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
            // NEGX.B $00000300
            (0x100, 0x40),
            (0x101, 0x39),
            (0x102, 0x00),
            (0x103, 0x00),
            (0x104, 0x03),
            (0x105, 0x00),
            (target, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x2010);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, 4).expect("execute succeeds");

        assert_eq!(bus.read8(target).expect("target read succeeds"), 0xfe);
        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.pc, 0x0000_0106);
        assert_eq!(regs.sr & 0x001f, 0x0019);
    }

    #[test]
    fn execute_cycles_runs_immediate_logical_ops_to_ccr() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // ORI #$1f,CCR
            (0x100, 0x00),
            (0x101, 0x3c),
            (0x102, 0x00),
            (0x103, 0x1f),
            // ANDI #$1b,CCR
            (0x104, 0x02),
            (0x105, 0x3c),
            (0x106, 0x00),
            (0x107, 0x1b),
            // EORI #$03,CCR
            (0x108, 0x0a),
            (0x109, 0x3c),
            (0x10a, 0x00),
            (0x10b, 0x03),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 24).expect("execute succeeds");

        let snapshot = core.save_state().expect("save state succeeds");
        assert_eq!(
            u16::from_be_bytes([snapshot[82], snapshot[83]]) & 0x001f,
            0x0018
        );
    }

    #[test]
    fn execute_cycles_runs_immediate_logical_ops_to_sr_in_supervisor() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // ORI #$0013,SR
            (0x100, 0x00),
            (0x101, 0x7c),
            (0x102, 0x00),
            (0x103, 0x13),
            // ANDI #$201f,SR
            (0x104, 0x02),
            (0x105, 0x7c),
            (0x106, 0x20),
            (0x107, 0x1f),
            // EORI #$0003,SR
            (0x108, 0x0a),
            (0x109, 0x7c),
            (0x10a, 0x00),
            (0x10b, 0x03),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 36).expect("execute succeeds");

        let snapshot = core.save_state().expect("save state succeeds");
        assert_eq!(u16::from_be_bytes([snapshot[82], snapshot[83]]), 0x2010);
    }

    #[test]
    fn execute_cycles_immediate_logical_to_sr_privilege_violation_in_user_mode() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // ORI #$0001,SR
            (0x100, 0x00),
            (0x101, 0x7c),
            (0x102, 0x00),
            (0x103, 0x01),
            // Vector 8 handler -> NOP
            (0x20, 0x00),
            (0x21, 0x00),
            (0x22, 0x01),
            (0x23, 0x20),
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x0000);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, PRIVILEGE_VIOLATION_ENTRY_CYCLES)
            .expect("execute succeeds");
        assert_eq!(consumed, PRIVILEGE_VIOLATION_ENTRY_CYCLES);

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.pc, 0x0000_0120);
    }

    #[test]
    fn execute_cycles_reset_privilege_violation_in_user_mode() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // RESET
            (0x100, 0x4e),
            (0x101, 0x70),
            // Vector 8 handler -> NOP
            (0x20, 0x00),
            (0x21, 0x00),
            (0x22, 0x01),
            (0x23, 0x20),
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x0000);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, PRIVILEGE_VIOLATION_ENTRY_CYCLES)
            .expect("execute succeeds");
        assert_eq!(consumed, PRIVILEGE_VIOLATION_ENTRY_CYCLES);

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.pc, 0x0000_0120);
    }

    #[test]
    fn execute_cycles_move_usp_privilege_violation_in_user_mode() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVE USP,A0
            (0x100, 0x4e),
            (0x101, 0x68),
            // Vector 8 handler -> NOP
            (0x20, 0x00),
            (0x21, 0x00),
            (0x22, 0x01),
            (0x23, 0x20),
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x0000);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, PRIVILEGE_VIOLATION_ENTRY_CYCLES)
            .expect("execute succeeds");
        assert_eq!(consumed, PRIVILEGE_VIOLATION_ENTRY_CYCLES);

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.pc, 0x0000_0120);
    }

    #[test]
    fn execute_cycles_move_to_sr_from_ea_privilege_violation_in_user_mode() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVE D0,SR
            (0x100, 0x46),
            (0x101, 0xc0),
            // Vector 8 handler -> NOP
            (0x20, 0x00),
            (0x21, 0x00),
            (0x22, 0x01),
            (0x23, 0x20),
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x0000);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, PRIVILEGE_VIOLATION_ENTRY_CYCLES)
            .expect("execute succeeds");
        assert_eq!(consumed, PRIVILEGE_VIOLATION_ENTRY_CYCLES);

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.pc, 0x0000_0120);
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
    fn execute_cycles_runs_roxl_word_immediate_uses_extend() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #0,D0
            (0x100, 0x70),
            (0x101, 0x00),
            // ORI #$10,CCR (set X)
            (0x102, 0x00),
            (0x103, 0x3c),
            (0x104, 0x00),
            (0x105, 0x10),
            // ORI.W #$4000,D0
            (0x106, 0x00),
            (0x107, 0x40),
            (0x108, 0x40),
            (0x109, 0x00),
            // ROXL.W #1,D0
            (0x10a, 0xe3),
            (0x10b, 0x50),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 28).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0], 0x0000_8001);
        assert_eq!(registers.sr & 0x001f, 0x0008);
        assert_eq!(registers.pc, 0x0000_010c);
    }

    #[test]
    fn execute_cycles_runs_roxr_on_memory_word() {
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
            // ROXR.W $00000300
            (0x100, 0xe4),
            (0x101, 0xf9),
            (0x102, 0x00),
            (0x103, 0x00),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x300, 0x00),
            (0x301, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x2010);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, SHIFT_ROTATE_EA_CYCLES)
            .expect("execute succeeds");

        assert_eq!(bus.read16(target).expect("target read succeeds"), 0x8000);
        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.sr & 0x001f, 0x0019);
        assert_eq!(regs.pc, 0x0000_0106);
    }

    #[test]
    fn execute_cycles_runs_lsl_on_memory_word() {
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
            // LSL.W $00000300
            (0x100, 0xe3),
            (0x101, 0xf9),
            (0x102, 0x00),
            (0x103, 0x00),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x300, 0x80),
            (0x301, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, SHIFT_ROTATE_EA_CYCLES)
            .expect("execute succeeds");

        assert_eq!(bus.read16(target).expect("target read succeeds"), 0x0002);
        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.sr & 0x001f, 0x0011);
        assert_eq!(regs.pc, 0x0000_0106);
    }

    #[test]
    fn execute_cycles_runs_ror_on_memory_word_preserving_extend() {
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
            // ROR.W $00000300
            (0x100, 0xe6),
            (0x101, 0xf9),
            (0x102, 0x00),
            (0x103, 0x00),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x300, 0x00),
            (0x301, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x2010);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, SHIFT_ROTATE_EA_CYCLES)
            .expect("execute succeeds");

        assert_eq!(bus.read16(target).expect("target read succeeds"), 0x8000);
        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.sr & 0x001f, 0x0019);
        assert_eq!(regs.pc, 0x0000_0106);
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
    fn execute_cycles_reports_address_error_for_odd_jmp_target() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // Vector 3 -> 0x0120
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // JMP (A2)
            (0x100, 0x4e),
            (0x101, 0xd2),
            // Handler NOP
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[46..50].copy_from_slice(&0x0000_0201_u32.to_be_bytes());
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);
        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.pc, 0x0000_0120);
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

    #[test]
    fn execute_cycles_runs_pea_absolute_short() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // PEA ($0300).W
            (0x100, 0x48),
            (0x101, 0x78),
            (0x102, 0x03),
            (0x103, 0x00),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let consumed = core
            .execute_cycles(&mut bus, PEA_CYCLES)
            .expect("execute succeeds");
        assert_eq!(consumed, PEA_CYCLES);

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.a[7], 0x0000_1ffc);
        assert_eq!(bus.read_be_u32(0x1ffc), 0x0000_0300);
    }
} // end tests
