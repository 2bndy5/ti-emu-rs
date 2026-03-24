use super::super::super::constants::*;
use crate::{M68k, M68kBus, M68kDebugEvent, M68kDebugProbe, M68kError, error::OperationKind};

use super::super::{DecodedInstruction, EffectiveAddress, OperandSize};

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
        DecodedInstruction::AddRegReg {
            source_reg,
            dest_reg,
            size,
        } => Some(Ok(execute_add_reg_reg(cpu, source_reg, dest_reg, size))),
        DecodedInstruction::AddEaToDn {
            source,
            dest_reg,
            size,
        } => Some(execute_add_ea_to_dn(cpu, bus, source, dest_reg, size)),
        DecodedInstruction::AddDnToEa {
            source_reg,
            dest,
            size,
        } => Some(execute_add_dn_to_ea(cpu, bus, source_reg, dest, size)),
        DecodedInstruction::SubRegReg {
            source_reg,
            dest_reg,
            size,
        } => Some(Ok(execute_sub_reg_reg(cpu, source_reg, dest_reg, size))),
        DecodedInstruction::SubEaToDn {
            source,
            dest_reg,
            size,
        } => Some(execute_sub_ea_to_dn(cpu, bus, source, dest_reg, size)),
        DecodedInstruction::SubDnToEa {
            source_reg,
            dest,
            size,
        } => Some(execute_sub_dn_to_ea(cpu, bus, source_reg, dest, size)),
        DecodedInstruction::CmpRegReg {
            source_reg,
            dest_reg,
            size,
        } => Some(Ok(execute_cmp_reg_reg(cpu, source_reg, dest_reg, size))),
        DecodedInstruction::CmpEaToDn {
            source,
            dest_reg,
            size,
        } => Some(execute_cmp_ea_to_dn(cpu, bus, source, dest_reg, size)),
        DecodedInstruction::CmpiImmediateEa { value, dest, size } => {
            Some(execute_cmpi_immediate_ea(cpu, bus, value, dest, size))
        }
        DecodedInstruction::Cmpm {
            source_reg,
            dest_reg,
            size,
        } => Some(execute_cmpm(cpu, bus, source_reg, dest_reg, size)),
        DecodedInstruction::Cmpa {
            source,
            dest_reg,
            size,
        } => Some(execute_cmpa(cpu, bus, source, dest_reg, size)),
        DecodedInstruction::ChkEaToDn { source, dest_reg } => {
            Some(execute_chk(cpu, bus, source, dest_reg, start_pc))
        }
        DecodedInstruction::AddqImmediate { value, dest, size } => {
            Some(execute_addq(cpu, bus, value, dest, size))
        }
        DecodedInstruction::SubqImmediate { value, dest, size } => {
            Some(execute_subq(cpu, bus, value, dest, size))
        }
        DecodedInstruction::AddaEaToAn {
            source,
            dest_reg,
            size,
        } => Some(execute_adda(cpu, bus, source, dest_reg, size)),
        DecodedInstruction::SubaEaToAn {
            source,
            dest_reg,
            size,
        } => Some(execute_suba(cpu, bus, source, dest_reg, size)),
        DecodedInstruction::Addx {
            source_reg,
            dest_reg,
            size,
            memory,
        } => Some(execute_addx(cpu, bus, source_reg, dest_reg, size, memory)),
        DecodedInstruction::Subx {
            source_reg,
            dest_reg,
            size,
            memory,
        } => Some(execute_subx(cpu, bus, source_reg, dest_reg, size, memory)),
        DecodedInstruction::Abcd {
            source_reg,
            dest_reg,
            memory,
        } => Some(execute_abcd(cpu, bus, source_reg, dest_reg, memory)),
        DecodedInstruction::Sbcd {
            source_reg,
            dest_reg,
            memory,
        } => Some(execute_sbcd(cpu, bus, source_reg, dest_reg, memory)),
        DecodedInstruction::MuluEaToDn { source, dest_reg } => {
            Some(execute_mulu(cpu, bus, source, dest_reg))
        }
        DecodedInstruction::MulsEaToDn { source, dest_reg } => {
            Some(execute_muls(cpu, bus, source, dest_reg))
        }
        DecodedInstruction::DivuEaToDn { source, dest_reg } => {
            Some(execute_divu(cpu, bus, source, dest_reg, start_pc))
        }
        DecodedInstruction::DivsEaToDn { source, dest_reg } => {
            Some(execute_divs(cpu, bus, source, dest_reg, start_pc))
        }
        DecodedInstruction::AddiImmediate { value, dest, size } => {
            Some(execute_addi(cpu, bus, value, dest, size))
        }
        DecodedInstruction::SubiImmediate { value, dest, size } => {
            Some(execute_subi(cpu, bus, value, dest, size))
        }
        _ => None,
    }
}

fn execute_addx_flags<T>(cpu: &mut M68k<T>, source: u32, dest: u32, result: u32, size: OperandSize)
where
    T: M68kDebugProbe,
{
    let mask = cpu.mask_for_size(size);
    let sign_bit = cpu.sign_bit(size);
    let source_masked = source & mask;
    let dest_masked = dest & mask;
    let result_masked = result & mask;
    let total = u64::from(dest_masked)
        + u64::from(source_masked)
        + u64::from(u8::from(cpu.state.sr.extend));

    cpu.state.sr.negative = (result_masked & sign_bit) != 0;
    if result_masked != 0 {
        cpu.state.sr.zero = false;
    }
    cpu.state.sr.overflow =
        ((!(dest_masked ^ source_masked) & (dest_masked ^ result_masked)) & sign_bit) != 0;
    cpu.state.sr.carry = total > u64::from(mask);
    cpu.state.sr.extend = cpu.state.sr.carry;
}

fn execute_subx_flags<T>(cpu: &mut M68k<T>, source: u32, dest: u32, result: u32, size: OperandSize)
where
    T: M68kDebugProbe,
{
    let mask = cpu.mask_for_size(size);
    let sign_bit = cpu.sign_bit(size);
    let source_masked = source & mask;
    let dest_masked = dest & mask;
    let result_masked = result & mask;
    let extend_in = u64::from(u8::from(cpu.state.sr.extend));

    cpu.state.sr.negative = (result_masked & sign_bit) != 0;
    if result_masked != 0 {
        cpu.state.sr.zero = false;
    }
    cpu.state.sr.overflow =
        (((source_masked ^ dest_masked) & (result_masked ^ dest_masked)) & sign_bit) != 0;
    cpu.state.sr.carry = u64::from(dest_masked) < u64::from(source_masked) + extend_in;
    cpu.state.sr.extend = cpu.state.sr.carry;
}

fn read_x_predecrement_operand<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    register: usize,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let original = cpu.read_addr_reg(register);
    match cpu.read_ea(bus, EffectiveAddress::AddrPreDec(register), size) {
        Ok(value) => Ok(value),
        Err(error) => Err(match error {
            M68kError::CpuAddressError {
                address,
                access_size,
                ..
            } => M68kError::CpuAddressError {
                address: if access_size == 32 {
                    cpu.write_addr_reg(register, original);
                    address.wrapping_add(2)
                } else {
                    address
                },
                access_size,
                operation: OperationKind::new()
                    .with_is_read(true)
                    .with_is_read_x(true)
                    .with_is_predec(true),
            },
            other => {
                cpu.write_addr_reg(register, original);
                other
            }
        }),
    }
}

fn execute_addx<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source_reg: usize,
    dest_reg: usize,
    size: OperandSize,
    memory: bool,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if memory {
        let source = read_x_predecrement_operand(cpu, bus, source_reg, size)?;
        let dest = read_x_predecrement_operand(cpu, bus, dest_reg, size)?;
        let result = dest
            .wrapping_add(source)
            .wrapping_add(u32::from(u8::from(cpu.state.sr.extend)));
        cpu.write_ea(bus, EffectiveAddress::AddrIndirect(dest_reg), size, result)?;
        execute_addx_flags(cpu, source, dest, result, size);
        Ok(ADDX_MEM_CYCLES)
    } else {
        let source = cpu.read_data_reg_sized(source_reg, size);
        let dest = cpu.read_data_reg_sized(dest_reg, size);
        let result = dest
            .wrapping_add(source)
            .wrapping_add(u32::from(u8::from(cpu.state.sr.extend)));
        cpu.write_data_reg_sized(dest_reg, size, result);
        execute_addx_flags(cpu, source, dest, result, size);
        Ok(ADDX_REG_CYCLES)
    }
}

fn execute_subx<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source_reg: usize,
    dest_reg: usize,
    size: OperandSize,
    memory: bool,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if memory {
        let source = read_x_predecrement_operand(cpu, bus, source_reg, size)?;
        let dest = read_x_predecrement_operand(cpu, bus, dest_reg, size)?;
        let result = dest
            .wrapping_sub(source)
            .wrapping_sub(u32::from(u8::from(cpu.state.sr.extend)));
        cpu.write_ea(bus, EffectiveAddress::AddrIndirect(dest_reg), size, result)?;
        execute_subx_flags(cpu, source, dest, result, size);
        Ok(SUBX_MEM_CYCLES)
    } else {
        let source = cpu.read_data_reg_sized(source_reg, size);
        let dest = cpu.read_data_reg_sized(dest_reg, size);
        let result = dest
            .wrapping_sub(source)
            .wrapping_sub(u32::from(u8::from(cpu.state.sr.extend)));
        cpu.write_data_reg_sized(dest_reg, size, result);
        execute_subx_flags(cpu, source, dest, result, size);
        Ok(SUBX_REG_CYCLES)
    }
}

fn bcd_byte_to_decimal(value: u8) -> u8 {
    ((value >> 4) & 0x0f) * 10 + (value & 0x0f)
}

fn decimal_to_bcd_byte(value: u8) -> u8 {
    ((value / 10) << 4) | (value % 10)
}

fn execute_abcd_value<T>(cpu: &mut M68k<T>, source: u8, dest: u8) -> u8
where
    T: M68kDebugProbe,
{
    let extend_in = u8::from(cpu.state.sr.extend);
    let low = u16::from(source & 0x0f) + u16::from(dest & 0x0f) + u16::from(extend_in);
    let mut sum = u16::from(source) + u16::from(dest) + u16::from(extend_in);
    let pre_adjust = (sum & 0x00ff) as u8;

    if low > 0x09 {
        sum = sum.wrapping_add(0x06);
    }

    let carry = sum > 0x9f;
    if carry {
        sum = sum.wrapping_add(0x60);
    }
    let result = (sum & 0x00ff) as u8;

    cpu.state.sr.negative = (result & 0x80) != 0;
    // Z flag is cleared if result is non-zero
    if result != 0 {
        cpu.state.sr.zero = false;
    }
    cpu.state.sr.overflow = (pre_adjust & 0x80) == 0 && (result & 0x80) != 0;
    cpu.state.sr.carry = carry;
    cpu.state.sr.extend = carry;

    result
}

fn execute_sbcd_value<T>(cpu: &mut M68k<T>, source: u8, dest: u8) -> u8
where
    T: M68kDebugProbe,
{
    let extend_in = u8::from(cpu.state.sr.extend);
    let source_decimal = bcd_byte_to_decimal(source);
    let dest_decimal = bcd_byte_to_decimal(dest);
    let subtrahend = source_decimal.wrapping_add(extend_in);
    let (result_decimal, borrow) = if dest_decimal >= subtrahend {
        (dest_decimal - subtrahend, false)
    } else {
        (
            dest_decimal.wrapping_add(100).wrapping_sub(subtrahend),
            true,
        )
    };
    let result = decimal_to_bcd_byte(result_decimal);

    cpu.state.sr.negative = (result & 0x80) != 0;
    if result != 0 {
        cpu.state.sr.zero = false;
    }
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = borrow;
    cpu.state.sr.extend = borrow;

    result
}

fn execute_abcd<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source_reg: usize,
    dest_reg: usize,
    memory: bool,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if memory {
        let source = read_x_predecrement_operand(cpu, bus, source_reg, OperandSize::Byte)? as u8;
        let dest = read_x_predecrement_operand(cpu, bus, dest_reg, OperandSize::Byte)? as u8;
        let result = execute_abcd_value(cpu, source, dest);
        cpu.write_ea(
            bus,
            EffectiveAddress::AddrIndirect(dest_reg),
            OperandSize::Byte,
            u32::from(result),
        )?;
        Ok(BCD_MEM_CYCLES)
    } else {
        let source = cpu.read_data_reg_sized(source_reg, OperandSize::Byte) as u8;
        let dest = cpu.read_data_reg_sized(dest_reg, OperandSize::Byte) as u8;
        let result = execute_abcd_value(cpu, source, dest);
        cpu.write_data_reg_sized(dest_reg, OperandSize::Byte, u32::from(result));
        Ok(BCD_REG_CYCLES)
    }
}

fn execute_sbcd<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source_reg: usize,
    dest_reg: usize,
    memory: bool,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if memory {
        let source = read_x_predecrement_operand(cpu, bus, source_reg, OperandSize::Byte)? as u8;
        let dest = read_x_predecrement_operand(cpu, bus, dest_reg, OperandSize::Byte)? as u8;
        let result = execute_sbcd_value(cpu, source, dest);
        cpu.write_ea(
            bus,
            EffectiveAddress::AddrIndirect(dest_reg),
            OperandSize::Byte,
            u32::from(result),
        )?;
        Ok(BCD_MEM_CYCLES)
    } else {
        let source = cpu.read_data_reg_sized(source_reg, OperandSize::Byte) as u8;
        let dest = cpu.read_data_reg_sized(dest_reg, OperandSize::Byte) as u8;
        let result = execute_sbcd_value(cpu, source, dest);
        cpu.write_data_reg_sized(dest_reg, OperandSize::Byte, u32::from(result));
        Ok(BCD_REG_CYCLES)
    }
}

fn execute_chk<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    dest_reg: usize,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let upper = cpu.read_ea(bus, source, OperandSize::Word)? as u16 as i16;
    let value = (cpu.state.registers.d[dest_reg] & 0xffff) as u16 as i16;

    if value < 0 {
        cpu.state.sr.negative = true;
        cpu.state.sr.zero = false;
        cpu.state.sr.overflow = false;
        cpu.state.sr.carry = false;
        cpu.enter_exception(bus, 6, None)?;
        cpu.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 6,
            pc: start_pc,
        })?;
        return Ok(TRAP_ENTRY_CYCLES);
    }

    if value > upper {
        cpu.state.sr.negative = false;
        cpu.state.sr.zero = false;
        cpu.state.sr.overflow = false;
        cpu.state.sr.carry = false;
        cpu.enter_exception(bus, 6, None)?;
        cpu.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 6,
            pc: start_pc,
        })?;
        return Ok(TRAP_ENTRY_CYCLES);
    }

    cpu.state.sr.negative = false;
    cpu.state.sr.zero = false;
    cpu.state.sr.overflow = false;
    cpu.state.sr.carry = false;

    Ok(CHK_CYCLES)
}
fn execute_add_reg_reg<T>(
    cpu: &mut M68k<T>,
    source_reg: usize,
    dest_reg: usize,
    size: OperandSize,
) -> u32
where
    T: M68kDebugProbe,
{
    let source = cpu.read_data_reg_sized(source_reg, size);
    let dest = cpu.read_data_reg_sized(dest_reg, size);
    let result = dest.wrapping_add(source);
    cpu.write_data_reg_sized(dest_reg, size, result);
    cpu.update_flags_add(source, dest, result, size);
    ADD_CYCLES
}

fn execute_add_ea_to_dn<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    dest_reg: usize,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = cpu.read_ea(bus, source, size)?;
    let dest = cpu.read_data_reg_sized(dest_reg, size);
    let result = dest.wrapping_add(source);
    cpu.write_data_reg_sized(dest_reg, size, result);
    cpu.update_flags_add(source, dest, result, size);
    Ok(ADD_CYCLES)
}

fn execute_add_dn_to_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source_reg: usize,
    dest: EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = cpu.read_data_reg_sized(source_reg, size);
    let (dest_value, write_back) =
        cpu.read_ea_for_modify(bus, dest, size)
            .map_err(|error| match error {
                M68kError::CpuAddressError { .. } => error,
                other => other,
            })?;
    let result = dest_value.wrapping_add(source);
    cpu.write_ea(bus, write_back, size, result)?;
    cpu.update_flags_add(source, dest_value, result, size);
    Ok(ADD_CYCLES)
}

fn execute_sub_reg_reg<T>(
    cpu: &mut M68k<T>,
    source_reg: usize,
    dest_reg: usize,
    size: OperandSize,
) -> u32
where
    T: M68kDebugProbe,
{
    let source = cpu.read_data_reg_sized(source_reg, size);
    let dest = cpu.read_data_reg_sized(dest_reg, size);
    let result = dest.wrapping_sub(source);
    cpu.write_data_reg_sized(dest_reg, size, result);
    cpu.update_flags_sub(source, dest, result, size);
    SUB_CYCLES
}

fn execute_sub_ea_to_dn<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    dest_reg: usize,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = cpu.read_ea(bus, source, size)?;
    let dest = cpu.read_data_reg_sized(dest_reg, size);
    let result = dest.wrapping_sub(source);
    cpu.write_data_reg_sized(dest_reg, size, result);
    cpu.update_flags_sub(source, dest, result, size);
    Ok(SUB_CYCLES)
}

fn execute_sub_dn_to_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source_reg: usize,
    dest: EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = cpu.read_data_reg_sized(source_reg, size);
    let (dest_value, write_back) =
        cpu.read_ea_for_modify(bus, dest, size)
            .map_err(|error| match error {
                M68kError::CpuAddressError { .. } => error,
                other => other,
            })?;
    let result = dest_value.wrapping_sub(source);
    cpu.write_ea(bus, write_back, size, result)?;
    cpu.update_flags_sub(source, dest_value, result, size);
    Ok(SUB_CYCLES)
}

fn execute_cmp_reg_reg<T>(
    cpu: &mut M68k<T>,
    source_reg: usize,
    dest_reg: usize,
    size: OperandSize,
) -> u32
where
    T: M68kDebugProbe,
{
    let source = cpu.read_data_reg_sized(source_reg, size);
    let dest = cpu.read_data_reg_sized(dest_reg, size);
    let result = dest.wrapping_sub(source);
    let extend = cpu.state.sr.extend;
    cpu.update_flags_sub(source, dest, result, size);
    cpu.state.sr.extend = extend;
    CMP_CYCLES
}

fn execute_cmp_ea_to_dn<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    dest_reg: usize,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = cpu.read_ea(bus, source, size)?;
    let dest = cpu.read_data_reg_sized(dest_reg, size);
    let result = dest.wrapping_sub(source);
    let extend = cpu.state.sr.extend;
    cpu.update_flags_sub(source, dest, result, size);
    cpu.state.sr.extend = extend;
    Ok(CMP_CYCLES)
}

fn execute_cmpi_immediate_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    value: u32,
    dest: EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = value & cpu.mask_for_size(size);
    let dest_value = cpu.read_ea(bus, dest, size)?;
    let result = dest_value.wrapping_sub(source);
    let extend = cpu.state.sr.extend;
    cpu.update_flags_sub(source, dest_value, result, size);
    cpu.state.sr.extend = extend;
    Ok(CMP_CYCLES)
}

fn execute_cmpm<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source_reg: usize,
    dest_reg: usize,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = read_cmpm_postinc_operand(cpu, bus, source_reg, size, 2, 2, true)?;
    let dest = read_cmpm_postinc_operand(cpu, bus, dest_reg, size, 0, 0, true)?;
    let result = dest.wrapping_sub(source);
    let extend = cpu.state.sr.extend;
    cpu.update_flags_sub(source, dest, result, size);
    cpu.state.sr.extend = extend;
    Ok(CMP_CYCLES)
}

fn read_cmpm_postinc_operand<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    register: usize,
    size: OperandSize,
    word_fault_increment: u32,
    long_fault_increment: u32,
    tag_dn_ea: bool,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let addr = cpu.read_addr_reg(register);
    let value = cpu.read_operand(bus, addr, size).map_err(|error| match error {
        M68kError::CpuAddressError {
            address,
            access_size,
            ..
        } => {
            if access_size == 16 && word_fault_increment != 0 {
                cpu.write_addr_reg(register, addr.wrapping_add(word_fault_increment));
            } else if access_size == 32 && size == OperandSize::Long && long_fault_increment != 0 {
                cpu.write_addr_reg(register, addr.wrapping_add(long_fault_increment));
            }
            M68kError::CpuAddressError {
                address,
                access_size,
                operation: OperationKind::new()
                    .with_is_read(true)
                    .with_is_postinc(true)
                    .with_has_dn_ea(tag_dn_ea),
            }
        }
        other => other,
    })?;
    cpu.write_addr_reg(register, addr.wrapping_add(M68k::<T>::ea_step(register, size)));
    Ok(value)
}

fn execute_cmpa<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    dest_reg: usize,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = cpu.read_ea(bus, source, size)?;
    let source = match size {
        OperandSize::Word => (source as u16 as i16) as u32,
        OperandSize::Long => source,
        OperandSize::Byte => unreachable!("CMPA does not support byte size"),
    };
    let dest = cpu.state.registers.a[dest_reg];
    let result = dest.wrapping_sub(source);
    let extend = cpu.state.sr.extend;
    cpu.update_flags_sub(source, dest, result, OperandSize::Long);
    cpu.state.sr.extend = extend;
    Ok(CMP_CYCLES)
}

fn execute_addq<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    value: u32,
    dest: EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if let EffectiveAddress::AddrReg(reg) = dest {
        let current = cpu.read_addr_reg(reg);
        cpu.write_addr_reg(reg, current.wrapping_add(value));
    } else {
        let source = value & cpu.mask_for_size(size);
        let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
        let result = dest_value.wrapping_add(source);
        cpu.write_ea(bus, write_back, size, result)?;
        cpu.update_flags_add(source, dest_value, result, size);
    }
    Ok(ADDQ_CYCLES)
}

fn execute_subq<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    value: u32,
    dest: EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    if let EffectiveAddress::AddrReg(reg) = dest {
        let current = cpu.read_addr_reg(reg);
        cpu.write_addr_reg(reg, current.wrapping_sub(value));
    } else {
        let source = value & cpu.mask_for_size(size);
        let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
        let result = dest_value.wrapping_sub(source);
        cpu.write_ea(bus, write_back, size, result)?;
        cpu.update_flags_sub(source, dest_value, result, size);
    }
    Ok(SUBQ_CYCLES)
}

fn execute_adda<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    dest_reg: usize,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = match size {
        OperandSize::Word => (cpu.read_ea(bus, source, OperandSize::Word)? & 0xffff) as i16 as u32,
        _ => cpu.read_ea(bus, source, OperandSize::Long)?,
    };
    let dest = cpu.read_addr_reg(dest_reg);
    cpu.write_addr_reg(dest_reg, dest.wrapping_add(source));
    Ok(ADDA_CYCLES)
}

fn execute_suba<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    dest_reg: usize,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = match size {
        OperandSize::Word => (cpu.read_ea(bus, source, OperandSize::Word)? & 0xffff) as i16 as u32,
        _ => cpu.read_ea(bus, source, OperandSize::Long)?,
    };
    cpu.state.registers.a[dest_reg] = cpu.state.registers.a[dest_reg].wrapping_sub(source);
    Ok(SUBA_CYCLES)
}

fn execute_mulu<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    dest_reg: usize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = cpu.read_ea(bus, source, OperandSize::Word)? & 0x0000_ffff;
    let dest = cpu.state.registers.d[dest_reg] & 0x0000_ffff;
    let result = source.wrapping_mul(dest);
    cpu.state.registers.d[dest_reg] = result;
    cpu.update_logic_flags(result, OperandSize::Long);
    Ok(MULU_CYCLES)
}

fn execute_muls<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    dest_reg: usize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = cpu.read_ea(bus, source, OperandSize::Word)? as u16 as i16 as i32;
    let dest = (cpu.state.registers.d[dest_reg] & 0x0000_ffff) as u16 as i16 as i32;
    let result = source.wrapping_mul(dest) as u32;
    cpu.state.registers.d[dest_reg] = result;
    cpu.update_logic_flags(result, OperandSize::Long);
    Ok(MULS_CYCLES)
}

fn execute_divu<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    dest_reg: usize,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let divisor = cpu.read_ea(bus, source, OperandSize::Word)? as u16;
    if divisor == 0 {
        cpu.enter_exception(bus, 5, None)?;
        cpu.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 5,
            pc: start_pc,
        })?;
        return Ok(TRAP_ENTRY_CYCLES);
    }

    let dividend = cpu.state.registers.d[dest_reg];
    let quotient = dividend / u32::from(divisor);
    let remainder = dividend % u32::from(divisor);

    if quotient > 0xffff {
        cpu.state.sr.negative = true;
        cpu.state.sr.zero = false;
        cpu.state.sr.overflow = true;
        cpu.state.sr.carry = false;
        Ok(DIVU_CYCLES)
    } else {
        let result = ((remainder & 0xffff) << 16) | (quotient & 0xffff);
        cpu.state.registers.d[dest_reg] = result;
        cpu.state.sr.negative = (quotient & 0x8000) != 0;
        cpu.state.sr.zero = (quotient & 0xffff) == 0;
        cpu.state.sr.overflow = false;
        cpu.state.sr.carry = false;
        Ok(DIVU_CYCLES)
    }
}

fn execute_divs<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: EffectiveAddress,
    dest_reg: usize,
    start_pc: u32,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let divisor = cpu.read_ea(bus, source, OperandSize::Word)? as u16 as i16;
    if divisor == 0 {
        cpu.enter_exception(bus, 5, None)?;
        cpu.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 5,
            pc: start_pc,
        })?;
        return Ok(TRAP_ENTRY_CYCLES);
    }

    let dividend = cpu.state.registers.d[dest_reg] as i32;
    let quotient = dividend / i32::from(divisor);
    let remainder = dividend % i32::from(divisor);

    if quotient < i32::from(i16::MIN) || quotient > i32::from(i16::MAX) {
        cpu.state.sr.negative = true;
        cpu.state.sr.zero = false;
        cpu.state.sr.overflow = true;
        cpu.state.sr.carry = false;
        Ok(DIVS_CYCLES)
    } else {
        let result = ((remainder as i16 as u16 as u32) << 16) | (quotient as i16 as u16 as u32);
        cpu.state.registers.d[dest_reg] = result;
        cpu.state.sr.negative = ((quotient as i16) & i16::MIN) != 0;
        cpu.state.sr.zero = (quotient as i16) == 0;
        cpu.state.sr.overflow = false;
        cpu.state.sr.carry = false;
        Ok(DIVS_CYCLES)
    }
}

fn execute_addi<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    value: u32,
    dest: EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source_masked = value & cpu.mask_for_size(size);
    let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
    let result = dest_value.wrapping_add(source_masked);
    cpu.write_ea(bus, write_back, size, result)?;
    cpu.update_flags_add(source_masked, dest_value, result, size);
    Ok(ADDI_CYCLES)
}

fn execute_subi<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    value: u32,
    dest: EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source_masked = value & cpu.mask_for_size(size);
    let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
    let result = dest_value.wrapping_sub(source_masked);
    cpu.write_ea(bus, write_back, size, result)?;
    cpu.update_flags_sub(source_masked, dest_value, result, size);
    Ok(SUBI_CYCLES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::M68kCore;
    use crate::emulator::test_fixtures::{TestBus, TestM68k, set_snapshot_sr};

    #[test]
    fn execute_cycles_runs_addx_register_with_extend_and_zero_chain() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #-1,D0
            (0x100, 0x70),
            (0x101, 0xff),
            // MOVEQ #0,D1
            (0x102, 0x72),
            (0x103, 0x00),
            // ADDX.B D1,D0
            (0x104, 0xd1),
            (0x105, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x2014);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, 12).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0] & 0xff, 0x00);
        assert_eq!(registers.sr & 0x001f, 0x0015);
    }

    #[test]
    fn execute_cycles_runs_addx_register_fixture_direction() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // ADDX.B D2,D3
            (0x100, 0xd7),
            (0x101, 0x02),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[14..18].copy_from_slice(&2324915324u32.to_be_bytes());
        snapshot[18..22].copy_from_slice(&4058951795u32.to_be_bytes());
        set_snapshot_sr(&mut snapshot, 34311);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, 4).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[2], 2324915324);
        assert_eq!(registers.d[3], 4058951919);
        assert_eq!(registers.sr & 0x001f, 0x000a);
    }

    #[test]
    fn execute_cycles_addx_long_memory_source_address_error_preserves_source_register() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // Address-error vector -> handler at 0x0120.
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // ADDX.L -(A5),-(A0)
            (0x100, 0xd1),
            (0x101, 0x8d),
            // Handler NOP.
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[38] = 0x00;
        snapshot[39] = 0x00;
        snapshot[40] = 0x30;
        snapshot[41] = 0x10;
        snapshot[58] = 0x00;
        snapshot[59] = 0x00;
        snapshot[60] = 0x00;
        snapshot[61] = 0x05;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x21;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x2608);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
        assert_eq!(registers.a[0], 0x0000_3010);
        assert_eq!(registers.a[5], 0x0000_0005);
        assert_eq!(registers.a[7], 0x0000_20f2);

        assert_eq!(bus.read_be_u32(0x20f4), 0x0000_0003);
        assert_eq!(bus.read_be_u32(0x20fc), 0x0000_0104);
    }

    #[test]
    fn execute_cycles_addx_word_memory_source_address_error_commits_source_register() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // Address-error vector -> handler at 0x0120.
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // ADDX.W -(A1),-(A0)
            (0x100, 0xd1),
            (0x101, 0x49),
            // Handler NOP.
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[38] = 0x00;
        snapshot[39] = 0x00;
        snapshot[40] = 0x30;
        snapshot[41] = 0x10;
        snapshot[42] = 0x00;
        snapshot[43] = 0x00;
        snapshot[44] = 0x00;
        snapshot[45] = 0x05;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x21;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x201f);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
        assert_eq!(registers.a[0], 0x0000_3010);
        assert_eq!(registers.a[1], 0x0000_0003);
        assert_eq!(registers.a[7], 0x0000_20f2);

        assert_eq!(bus.read_be_u32(0x20f4), 0x0000_0003);
        assert_eq!(bus.read_be_u32(0x20fc), 0x0000_0104);
    }

    #[test]
    fn execute_cycles_runs_subx_register_direct() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #5,D0
            (0x100, 0x70),
            (0x101, 0x05),
            // MOVEQ #2,D1
            (0x102, 0x72),
            (0x103, 0x02),
            // SUBX.B D1,D0
            (0x104, 0x91),
            (0x105, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 12).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0] & 0xff, 0x03);
        assert_eq!(registers.sr & 0x001f, 0x0000);
    }

    #[test]
    fn execute_cycles_runs_addx_memory_predecrement() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEA.W #$0301,A0
            (0x100, 0x30),
            (0x101, 0x7c),
            (0x102, 0x03),
            (0x103, 0x01),
            // MOVEA.W #$0401,A1
            (0x104, 0x32),
            (0x105, 0x7c),
            (0x106, 0x04),
            (0x107, 0x01),
            // ADDX.B -(A1),-(A0)
            (0x108, 0xd1),
            (0x109, 0x09),
            (0x300, 0x02),
            (0x400, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 26).expect("execute succeeds");

        assert_eq!(bus.read8(0x300).expect("dest read succeeds"), 0x03);
        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[0], 0x0000_0300);
        assert_eq!(registers.a[1], 0x0000_0400);
    }

    #[test]
    fn execute_cycles_runs_subx_memory_predecrement_with_extend() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEA.W #$0301,A0
            (0x100, 0x30),
            (0x101, 0x7c),
            (0x102, 0x03),
            (0x103, 0x01),
            // MOVEA.W #$0401,A1
            (0x104, 0x32),
            (0x105, 0x7c),
            (0x106, 0x04),
            (0x107, 0x01),
            // SUBX.B -(A1),-(A0)
            (0x108, 0x91),
            (0x109, 0x09),
            (0x300, 0x05),
            (0x400, 0x02),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x2010);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, 26).expect("execute succeeds");

        assert_eq!(bus.read8(0x300).expect("dest read succeeds"), 0x02);
        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[0], 0x0000_0300);
        assert_eq!(registers.a[1], 0x0000_0400);
        assert_eq!(registers.sr & 0x001f, 0x0000);
    }

    #[test]
    fn execute_cycles_runs_abcd_register_with_extend_and_zero_chain() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #$99,D0
            (0x100, 0x70),
            (0x101, 0x99),
            // MOVEQ #0,D1
            (0x102, 0x72),
            (0x103, 0x00),
            // ABCD D1,D0
            (0x104, 0xc1),
            (0x105, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x2014);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, 14).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0] & 0xff, 0x00);
        assert_eq!(registers.sr & 0x001f, 0x0015);
    }

    #[test]
    fn execute_cycles_runs_sbcd_register_direct() {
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
            // MOVEQ #$12,D1
            (0x102, 0x72),
            (0x103, 0x12),
            // SBCD D1,D0
            (0x104, 0x81),
            (0x105, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 14).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0] & 0xff, 0x33);
        assert_eq!(registers.sr & 0x001f, 0x0000);
    }

    #[test]
    fn execute_cycles_runs_abcd_memory_predecrement() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEA.W #$0301,A0
            (0x100, 0x30),
            (0x101, 0x7c),
            (0x102, 0x03),
            (0x103, 0x01),
            // MOVEA.W #$0401,A1
            (0x104, 0x32),
            (0x105, 0x7c),
            (0x106, 0x04),
            (0x107, 0x01),
            // ABCD -(A1),-(A0)
            (0x108, 0xc1),
            (0x109, 0x09),
            (0x300, 0x45),
            (0x400, 0x27),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 26).expect("execute succeeds");

        assert_eq!(bus.read8(0x300).expect("dest read succeeds"), 0x72);
        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[0], 0x0000_0300);
        assert_eq!(registers.a[1], 0x0000_0400);
    }

    #[test]
    fn execute_cycles_runs_sbcd_memory_predecrement_with_extend() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEA.W #$0301,A0
            (0x100, 0x30),
            (0x101, 0x7c),
            (0x102, 0x03),
            (0x103, 0x01),
            // MOVEA.W #$0401,A1
            (0x104, 0x32),
            (0x105, 0x7c),
            (0x106, 0x04),
            (0x107, 0x01),
            // SBCD -(A1),-(A0)
            (0x108, 0x81),
            (0x109, 0x09),
            (0x300, 0x45),
            (0x400, 0x12),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x2010);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, 26).expect("execute succeeds");

        assert_eq!(bus.read8(0x300).expect("dest read succeeds"), 0x32);
        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[0], 0x0000_0300);
        assert_eq!(registers.a[1], 0x0000_0400);
        assert_eq!(registers.sr & 0x001f, 0x0000);
    }

    #[test]
    fn execute_cycles_runs_add_ea_to_dn_word() {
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
            (0x102, 0x30),
            (0x103, 0x7c),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x106, 0xd0),
            (0x107, 0x50),
            (0x108, 0x4e),
            (0x109, 0x71),
            (0x300, 0x00),
            (0x301, 0x02),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0] & 0xffff, 0x0003);
    }

    #[test]
    fn execute_cycles_runs_sub_ea_to_dn_word() {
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
            (0x101, 0x05),
            (0x102, 0x30),
            (0x103, 0x7c),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x106, 0x90),
            (0x107, 0x50),
            (0x108, 0x4e),
            (0x109, 0x71),
            (0x300, 0x00),
            (0x301, 0x02),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0] & 0xffff, 0x0003);
    }

    #[test]
    fn execute_cycles_runs_add_dn_to_ea_word() {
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
            (0x101, 0x02),
            (0x102, 0x30),
            (0x103, 0x7c),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x106, 0xd1),
            (0x107, 0x50),
            (0x108, 0x4e),
            (0x109, 0x71),
            (0x300, 0x00),
            (0x301, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        assert_eq!(bus.read_be_u16(0x300), 0x0003);
    }

    #[test]
    fn execute_cycles_runs_sub_dn_to_ea_word() {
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
            (0x101, 0x02),
            (0x102, 0x30),
            (0x103, 0x7c),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x106, 0x91),
            (0x107, 0x50),
            (0x108, 0x4e),
            (0x109, 0x71),
            (0x300, 0x00),
            (0x301, 0x05),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        assert_eq!(bus.read_be_u16(0x300), 0x0003);
    }

    #[test]
    fn execute_cycles_runs_and_ea_to_dn_word() {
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
            (0x101, 0x03),
            (0x102, 0x30),
            (0x103, 0x7c),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x106, 0xc0),
            (0x107, 0x50),
            (0x108, 0x4e),
            (0x109, 0x71),
            (0x300, 0x00),
            (0x301, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0] & 0xffff, 0x0001);
    }

    #[test]
    fn execute_cycles_runs_and_dn_to_ea_word() {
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
            (0x101, 0x03),
            (0x102, 0x30),
            (0x103, 0x7c),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x106, 0xc1),
            (0x107, 0x50),
            (0x108, 0x4e),
            (0x109, 0x71),
            (0x300, 0x00),
            (0x301, 0x05),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        assert_eq!(bus.read_be_u16(0x300), 0x0001);
    }

    #[test]
    fn execute_cycles_runs_or_ea_to_dn_word() {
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
            (0x101, 0x02),
            (0x102, 0x30),
            (0x103, 0x7c),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x106, 0x80),
            (0x107, 0x50),
            (0x108, 0x4e),
            (0x109, 0x71),
            (0x300, 0x00),
            (0x301, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0] & 0xffff, 0x0003);
    }

    #[test]
    fn execute_cycles_runs_or_dn_to_ea_word() {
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
            (0x101, 0x02),
            (0x102, 0x30),
            (0x103, 0x7c),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x106, 0x81),
            (0x107, 0x50),
            (0x108, 0x4e),
            (0x109, 0x71),
            (0x300, 0x00),
            (0x301, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        assert_eq!(bus.read_be_u16(0x300), 0x0003);
    }

    #[test]
    fn execute_cycles_runs_eor_dn_to_ea_word() {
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
            (0x101, 0x03),
            (0x102, 0x30),
            (0x103, 0x7c),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x106, 0xb1),
            (0x107, 0x50),
            (0x108, 0x4e),
            (0x109, 0x71),
            (0x300, 0x00),
            (0x301, 0x05),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        assert_eq!(bus.read_be_u16(0x300), 0x0006);
    }

    #[test]
    fn execute_cycles_runs_eor_register_direct_word() {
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
            (0x101, 0x03),
            (0x102, 0x72),
            (0x103, 0x05),
            (0x104, 0xb3),
            (0x105, 0x40),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 12).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0] & 0xffff, 0x0006);
    }

    #[test]
    fn execute_cycles_runs_cmp_ea_to_dn_word_without_modifying_dest() {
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
            (0x101, 0x02),
            (0x102, 0x30),
            (0x103, 0x7c),
            (0x104, 0x03),
            (0x105, 0x00),
            (0x106, 0xb0),
            (0x107, 0x50),
            (0x108, 0x4e),
            (0x109, 0x71),
            (0x300, 0x00),
            (0x301, 0x02),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0] & 0xffff, 0x0002);
        assert_eq!(registers.sr & 0x0004, 0x0004);
    }

    #[test]
    fn execute_cycles_runs_cmpa_word_immediate_with_sign_extension() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x100, 0xbe),
            (0x101, 0xfc),
            (0x102, 0xff),
            (0x103, 0xff),
            (0x104, 0x4e),
            (0x105, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 4).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[7], 0x0000_2000);
        assert_eq!(registers.sr & 0x0004, 0x0000);
    }

    #[test]
    fn execute_cycles_runs_cmpa_long_immediate() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x100, 0xbf),
            (0x101, 0xfc),
            (0x102, 0x00),
            (0x103, 0x00),
            (0x104, 0x20),
            (0x105, 0x01),
            (0x106, 0x4e),
            (0x107, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 4).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[7], 0x0000_2000);
        assert_eq!(registers.sr & 0x000f, 0x0009);
    }

    #[test]
    fn execute_cycles_runs_adda_word_immediate_with_sign_extension() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x100, 0xd0),
            (0x101, 0xfc),
            (0x102, 0xff),
            (0x103, 0xff),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x2015);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, 8).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[0], 0xffff_ffff);
        assert_eq!(registers.sr, 0x2015);
    }

    #[test]
    fn execute_cycles_runs_suba_long_absolute_short_source() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x100, 0x91),
            (0x101, 0xf8),
            (0x102, 0x03),
            (0x103, 0x00),
            (0x300, 0x00),
            (0x301, 0x00),
            (0x302, 0x00),
            (0x303, 0x02),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x2008);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, 8).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[0], 0xffff_fffe);
        assert_eq!(registers.sr, 0x2008);
    }

    #[test]
    fn execute_cycles_runs_cmpi_word_to_data_register() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x100, 0x0c),
            (0x101, 0x40),
            (0x102, 0x00),
            (0x103, 0x00),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 4).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0], 0x0000_0000);
        assert_eq!(registers.sr & 0x000f, 0x0004);
    }

    #[test]
    fn execute_cycles_runs_cmpi_word_to_memory_without_writeback() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x100, 0x0c),
            (0x101, 0x57),
            (0x102, 0x00),
            (0x103, 0x03),
            (0x2000, 0x00),
            (0x2001, 0x02),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 4).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(bus.read_be_u16(0x2000), 0x0002);
        assert_eq!(registers.sr & 0x000f, 0x0009);
    }

    #[test]
    fn execute_cycles_runs_cmpm_word_postincrement() {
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
            (0x104, 0x32),
            (0x105, 0x7c),
            (0x106, 0x03),
            (0x107, 0x02),
            (0x108, 0xb3),
            (0x109, 0x48),
            (0x300, 0x00),
            (0x301, 0x01),
            (0x302, 0x00),
            (0x303, 0x03),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[0], 0x0000_0302);
        assert_eq!(registers.a[1], 0x0000_0304);
        assert_eq!(registers.sr & 0x000f, 0x0000);
    }

    #[test]
    fn execute_cycles_runs_cmpm_byte_negative_result() {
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
            (0x104, 0x32),
            (0x105, 0x7c),
            (0x106, 0x03),
            (0x107, 0x02),
            (0x108, 0xb3),
            (0x109, 0x08),
            (0x300, 0x05),
            (0x302, 0x02),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[0], 0x0000_0301);
        assert_eq!(registers.a[1], 0x0000_0303);
        assert_eq!(registers.sr & 0x000f, 0x0009);
    }

    #[test]
    fn execute_cycles_runs_mulu_word_data_register_source() {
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
            (0x101, 0x03),
            (0x102, 0x32),
            (0x103, 0x3c),
            (0x104, 0x00),
            (0x105, 0x05),
            (0x106, 0xc2),
            (0x107, 0xc0),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 80).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[1], 0x0000_000f);
        assert_eq!(registers.sr & 0x000f, 0x0000);
    }

    #[test]
    fn execute_cycles_runs_muls_word_negative_result() {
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
            (0x101, 0xfd),
            (0x102, 0x32),
            (0x103, 0x3c),
            (0x104, 0x00),
            (0x105, 0x05),
            (0x106, 0xc3),
            (0x107, 0xc0),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 80).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[1], 0xffff_fff1);
        assert_eq!(registers.sr & 0x000f, 0x0008);
    }

    #[test]
    fn execute_cycles_runs_divu_word_register_source() {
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
            (0x101, 0x0a),
            (0x102, 0x32),
            (0x103, 0x3c),
            (0x104, 0x00),
            (0x105, 0x03),
            (0x106, 0x80),
            (0x107, 0xc1),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 200)
            .expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0], 0x0001_0003);
        assert_eq!(registers.sr & 0x000f, 0x0000);
    }

    #[test]
    fn execute_cycles_runs_divs_word_negative_result() {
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
            (0x101, 0xf1),
            (0x102, 0x32),
            (0x103, 0x3c),
            (0x104, 0x00),
            (0x105, 0x04),
            (0x106, 0x81),
            (0x107, 0xc1),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 200)
            .expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0], 0xfffd_fffd);
        assert_eq!(registers.sr & 0x000f, 0x0008);
    }

    #[test]
    fn execute_cycles_runs_divu_by_zero_enters_vector5_handler() {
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
            (0x14, 0x00),
            (0x15, 0x00),
            (0x16, 0x01),
            (0x17, 0x20),
            (0x100, 0x70),
            (0x101, 0x01),
            (0x102, 0x72),
            (0x103, 0x00),
            (0x104, 0x80),
            (0x105, 0xc1),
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
        core.execute_cycles(&mut bus, 200)
            .expect("execute succeeds");

        assert_eq!(bus.read8(target).expect("target read succeeds"), 0x00);
    }

    #[test]
    fn execute_cycles_runs_chk_without_trap_when_in_bounds() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #5,D1
            (0x100, 0x72),
            (0x101, 0x05),
            // MOVEQ #3,D0
            (0x102, 0x70),
            (0x103, 0x03),
            // CHK.W D1,D0
            (0x104, 0x41),
            (0x105, 0x81),
            // NOP
            (0x106, 0x4e),
            (0x107, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0108);
        assert_eq!(registers.a[7], 0x0000_2000);
    }

    #[test]
    fn execute_cycles_runs_chk_negative_trap_vector6() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // Vector 6 -> 0x0120
            (0x18, 0x00),
            (0x19, 0x00),
            (0x1a, 0x01),
            (0x1b, 0x20),
            // MOVEQ #5,D1
            (0x100, 0x72),
            (0x101, 0x05),
            // MOVEQ #-1,D0
            (0x102, 0x70),
            (0x103, 0xff),
            // CHK.W D1,D0
            (0x104, 0x41),
            (0x105, 0x81),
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
    fn execute_cycles_runs_addi_immediate_data_register_word() {
        // Test ADDI.W #3,D2
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #5,D2
            (0x100, 0x74),
            (0x101, 0x05),
            // ADDI.W #3,D2: opcode 0x0642 (Word, D2)
            (0x102, 0x06),
            (0x103, 0x42),
            (0x104, 0x00),
            (0x105, 0x03),
            // NOP
            (0x106, 0x4e),
            (0x107, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[2] & 0xffff, 0x0008); // 5 + 3 = 8
    }

    #[test]
    fn execute_cycles_addi_byte_sets_overflow_without_carry_for_7f_plus_1() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #0x7f,D0
            (0x100, 0x70),
            (0x101, 0x7f),
            // ADDI.B #1,D0
            (0x102, 0x06),
            (0x103, 0x00),
            (0x104, 0x00),
            (0x105, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 16).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0] & 0xff, 0x80);
        // V set, C clear for 0x7f + 1 in byte width.
        assert_eq!(registers.sr & 0x0003, 0x0002);
    }

    #[test]
    fn execute_cycles_addi_long_displace_address_error_stacks_extension_word_pc() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // Address-error vector -> handler at 0x0120.
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // ADDI.L #$A95AA448, ($A1D9,A6)
            (0x100, 0x06),
            (0x101, 0xae),
            (0x102, 0xa9),
            (0x103, 0x5a),
            (0x104, 0xa4),
            (0x105, 0x48),
            (0x106, 0xa1),
            (0x107, 0xd9),
            // Handler NOP.
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[62] = 0x51;
        snapshot[63] = 0xac;
        snapshot[64] = 0x00;
        snapshot[65] = 0x00;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x21;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x8310);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
        assert_eq!(registers.a[7], 0x0000_20f2);

        assert_eq!(bus.read_be_u16(0x20f2), 0x06b1);
        assert_eq!(bus.read_be_u32(0x20f4), 0x51ab_a1d9);
        assert_eq!(bus.read_be_u16(0x20f8), 0x06ae);
        assert_eq!(bus.read_be_u16(0x20fa), 0x8310);
        assert_eq!(bus.read_be_u32(0x20fc), 0x0000_0106);
    }

    #[test]
    fn execute_cycles_add_word_predecrement_read_address_error_stacks_next_prefetch_pc() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // Address-error vector -> handler at 0x0120.
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // ADD.W -(A3),D1
            (0x100, 0xd2),
            (0x101, 0x63),
            // Handler NOP.
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[50] = 0xea;
        snapshot[51] = 0x1d;
        snapshot[52] = 0x9a;
        snapshot[53] = 0x39;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x21;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x8415);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
        assert_eq!(registers.a[3], 0xea1d_9a37);
        assert_eq!(registers.a[7], 0x0000_20f2);

        assert_eq!(bus.read_be_u16(0x20f2), 0xd271);
        assert_eq!(bus.read_be_u32(0x20f4), 0xea1d_9a37);
        assert_eq!(bus.read_be_u16(0x20f8), 0xd263);
        assert_eq!(bus.read_be_u16(0x20fa), 0x8415);
        assert_eq!(bus.read_be_u32(0x20fc), 0x0000_0104);
    }

    #[test]
    fn execute_cycles_add_long_postincrement_read_address_error_keeps_post_opcode_pc() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // Address-error vector -> handler at 0x0120.
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // ADD.L (A1)+,D1
            (0x100, 0xd2),
            (0x101, 0x99),
            // Handler NOP.
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[42] = 0xa2;
        snapshot[43] = 0x92;
        snapshot[44] = 0x4a;
        snapshot[45] = 0x69;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x21;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x2508);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
        assert_eq!(registers.a[1], 0xa292_4a69);
        assert_eq!(registers.a[7], 0x0000_20f2);

        assert_eq!(bus.read_be_u16(0x20f2), 0xd295);
        assert_eq!(bus.read_be_u32(0x20f4), 0xa292_4a69);
        assert_eq!(bus.read_be_u16(0x20f8), 0xd299);
        assert_eq!(bus.read_be_u16(0x20fa), 0x2508);
        assert_eq!(bus.read_be_u32(0x20fc), 0x0000_0102);
    }

    #[test]
    fn execute_cycles_add_long_predecrement_read_address_error_keeps_post_opcode_pc() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // Address-error vector -> handler at 0x0120.
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // ADD.L -(A0),D2
            (0x100, 0xd4),
            (0x101, 0xa0),
            // Handler NOP.
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[38] = 0x6a;
        snapshot[39] = 0xf0;
        snapshot[40] = 0x71;
        snapshot[41] = 0x15;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x21;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x841b);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
        assert_eq!(registers.a[0], 0x6af0_7111);
        assert_eq!(registers.a[7], 0x0000_20f2);

        assert_eq!(bus.read_be_u16(0x20f2), 0xd4b1);
        assert_eq!(bus.read_be_u32(0x20f4), 0x6af0_7111);
        assert_eq!(bus.read_be_u16(0x20f8), 0xd4a0);
        assert_eq!(bus.read_be_u16(0x20fa), 0x841b);
        assert_eq!(bus.read_be_u32(0x20fc), 0x0000_0102);
    }

    #[test]
    fn execute_cycles_add_word_modify_postincrement_address_error_commits_increment() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // ADD.W D2,(A6)+
            (0x100, 0xd5),
            (0x101, 0x5e),
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[14] = 0x00;
        snapshot[15] = 0x01;
        snapshot[62] = 0x00;
        snapshot[63] = 0x00;
        snapshot[64] = 0x03;
        snapshot[65] = 0x01;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x21;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x070f);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
        assert_eq!(registers.a[6], 0x0000_0303);
    }

    #[test]
    fn execute_cycles_add_long_modify_postincrement_address_error_keeps_register() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // ADD.L D6,(A1)+
            (0x100, 0xdd),
            (0x101, 0x99),
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[30] = 0xa8;
        snapshot[31] = 0xb1;
        snapshot[32] = 0x40;
        snapshot[33] = 0x46;
        snapshot[42] = 0x00;
        snapshot[43] = 0x00;
        snapshot[44] = 0x03;
        snapshot[45] = 0x01;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x21;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x8016);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
        assert_eq!(registers.a[1], 0x0000_0301);
    }

    #[test]
    fn execute_cycles_add_word_modify_predecrement_address_error_stacks_next_prefetch_pc() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // ADD.W D1,-(A1)
            (0x100, 0xd3),
            (0x101, 0x61),
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[10] = 0xde;
        snapshot[11] = 0xad;
        snapshot[12] = 0x7f;
        snapshot[13] = 0x0d;
        snapshot[42] = 0x80;
        snapshot[43] = 0x21;
        snapshot[44] = 0x83;
        snapshot[45] = 0xc3;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x21;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x830c);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
        assert_eq!(registers.a[1], 0x8021_83c1);
        assert_eq!(registers.a[7], 0x0000_20f2);

        assert_eq!(bus.read_be_u16(0x20f2), 0xd371);
        assert_eq!(bus.read_be_u32(0x20f4), 0x8021_83c1);
        assert_eq!(bus.read_be_u16(0x20f8), 0xd361);
        assert_eq!(bus.read_be_u16(0x20fa), 0x830c);
        assert_eq!(bus.read_be_u32(0x20fc), 0x0000_0104);
    }

    #[test]
    fn execute_cycles_addq_word_modify_predecrement_address_error_stacks_next_prefetch_pc() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // ADDQ.W #6,-(A6)
            (0x100, 0x5c),
            (0x101, 0x66),
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[62] = 0x00;
        snapshot[63] = 0x00;
        snapshot[64] = 0x03;
        snapshot[65] = 0x01;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x21;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x851c);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
        assert_eq!(registers.a[6], 0x0000_02ff);
        assert_eq!(registers.a[7], 0x0000_20f2);

        assert_eq!(bus.read_be_u16(0x20f2), 0x5c71);
        assert_eq!(bus.read_be_u32(0x20f4), 0x0000_02ff);
        assert_eq!(bus.read_be_u16(0x20f8), 0x5c66);
        assert_eq!(bus.read_be_u16(0x20fa), 0x851c);
        assert_eq!(bus.read_be_u32(0x20fc), 0x0000_0104);
    }

    #[test]
    fn execute_cycles_add_word_source_postincrement_address_error_commits_increment() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // ADD.W (A3)+,D5
            (0x100, 0xda),
            (0x101, 0x5b),
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[50] = 0x00;
        snapshot[51] = 0x00;
        snapshot[52] = 0x03;
        snapshot[53] = 0x01;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x21;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x241b);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
        assert_eq!(registers.a[3], 0x0000_0303);
        assert_eq!(registers.a[7], 0x0000_20f2);

        assert_eq!(bus.read_be_u16(0x20f2), 0xda55);
        assert_eq!(bus.read_be_u32(0x20f4), 0x0000_0301);
        assert_eq!(bus.read_be_u16(0x20f8), 0xda5b);
        assert_eq!(bus.read_be_u16(0x20fa), 0x241b);
        assert_eq!(bus.read_be_u32(0x20fc), 0x0000_0102);
    }

    #[test]
    fn execute_cycles_addi_word_modify_postincrement_address_error_keeps_decoded_pc() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // ADDI.W #$0702,(A4)+
            (0x100, 0x06),
            (0x101, 0x5c),
            (0x102, 0x07),
            (0x103, 0x02),
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[54] = 0x27;
        snapshot[55] = 0xec;
        snapshot[56] = 0x35;
        snapshot[57] = 0xc3;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x21;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x841d);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
        assert_eq!(registers.a[4], 0x27ec_35c5);
        assert_eq!(registers.a[7], 0x0000_20f2);

        assert_eq!(bus.read_be_u16(0x20f2), 0x0651);
        assert_eq!(bus.read_be_u32(0x20f4), 0x27ec_35c3);
        assert_eq!(bus.read_be_u16(0x20f8), 0x065c);
        assert_eq!(bus.read_be_u16(0x20fa), 0x841d);
        assert_eq!(bus.read_be_u32(0x20fc), 0x0000_0104);
    }

    #[test]
    fn execute_cycles_addi_word_modify_indirect_address_error_keeps_decoded_pc() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            (0x0c, 0x00),
            (0x0d, 0x00),
            (0x0e, 0x01),
            (0x0f, 0x20),
            // ADDI.W #$0702,(A6)
            (0x100, 0x06),
            (0x101, 0x56),
            (0x102, 0x07),
            (0x103, 0x02),
            (0x120, 0x4e),
            (0x121, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[62] = 0x27;
        snapshot[63] = 0xec;
        snapshot[64] = 0x35;
        snapshot[65] = 0xc3;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x21;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x841d);
        core.load_state(&snapshot).expect("load state succeeds");

        let consumed = core
            .execute_cycles(&mut bus, ADDRESS_ERROR_ENTRY_CYCLES)
            .expect("address error is entered as an exception");

        assert_eq!(consumed, ADDRESS_ERROR_ENTRY_CYCLES);

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0120);
        assert_eq!(registers.a[6], 0x27ec_35c3);
        assert_eq!(registers.a[7], 0x0000_20f2);

        assert_eq!(bus.read_be_u16(0x20f2), 0x0651);
        assert_eq!(bus.read_be_u32(0x20f4), 0x27ec_35c3);
        assert_eq!(bus.read_be_u16(0x20f8), 0x0656);
        assert_eq!(bus.read_be_u16(0x20fa), 0x841d);
        assert_eq!(bus.read_be_u32(0x20fc), 0x0000_0104);
    }

    #[test]
    fn execute_cycles_adda_long_immediate_to_a7_updates_usp_in_user_mode() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // ADDA.L #$00000004,A7
            (0x100, 0xdf),
            (0x101, 0xfc),
            (0x102, 0x00),
            (0x103, 0x00),
            (0x104, 0x00),
            (0x105, 0x04),
            (0x106, 0x4e),
            (0x107, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[74] = 0x00;
        snapshot[75] = 0x00;
        snapshot[76] = 0x10;
        snapshot[77] = 0x00;
        snapshot[74] = 0x00;
        snapshot[75] = 0x00;
        snapshot[76] = 0x10;
        snapshot[77] = 0x00;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x20;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x0000);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, 8).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[7], 0x0000_1004);

        let saved = core.save_state().expect("save state succeeds");
        assert_eq!(
            u32::from_be_bytes([saved[74], saved[75], saved[76], saved[77]]),
            0x0000_1004
        );
        assert_eq!(
            u32::from_be_bytes([saved[78], saved[79], saved[80], saved[81]]),
            0x0000_2000
        );
    }

    #[test]
    fn execute_cycles_adda_long_address_register_to_a7_updates_ssp_in_supervisor_mode() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // ADDA.L A5,A7
            (0x100, 0xdf),
            (0x101, 0xcd),
            (0x102, 0x4e),
            (0x103, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");

        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[58] = 0x00;
        snapshot[59] = 0x00;
        snapshot[60] = 0x00;
        snapshot[61] = 0x05;
        snapshot[74] = 0x00;
        snapshot[75] = 0x00;
        snapshot[76] = 0x10;
        snapshot[77] = 0x00;
        snapshot[78] = 0x00;
        snapshot[79] = 0x00;
        snapshot[80] = 0x20;
        snapshot[81] = 0x00;
        set_snapshot_sr(&mut snapshot, 0x2000);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, 8).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0102);
        assert_eq!(registers.a[7], 0x0000_2005);

        let saved = core.save_state().expect("save state succeeds");
        assert_eq!(
            u32::from_be_bytes([saved[74], saved[75], saved[76], saved[77]]),
            0x0000_1000
        );
        assert_eq!(
            u32::from_be_bytes([saved[78], saved[79], saved[80], saved[81]]),
            0x0000_2005
        );
    }

    #[test]
    fn execute_cycles_add_byte_reg_reg_does_not_carry_into_upper_byte() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #-1,D0
            (0x100, 0x70),
            (0x101, 0xff),
            // ANDI.L #0x123456ff,D0
            (0x102, 0x02),
            (0x103, 0x80),
            (0x104, 0x12),
            (0x105, 0x34),
            (0x106, 0x56),
            (0x107, 0xff),
            // MOVEQ #1,D1
            (0x108, 0x72),
            (0x109, 0x01),
            // ADD.B D1,D0
            (0x10a, 0xd0),
            (0x10b, 0x01),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 32).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0], 0x1234_5600);
    }

    #[test]
    fn execute_cycles_addq_word_to_address_register_preserves_ccr() {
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
            // ADDQ.W #1,A0
            (0x104, 0x52),
            (0x105, 0x48),
            // NOP padding so any extra cycles do not modify CCR
            (0x106, 0x4e),
            (0x107, 0x71),
            (0x108, 0x4e),
            (0x109, 0x71),
            (0x10a, 0x4e),
            (0x10b, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        // Supervisor with all CCR bits set.
        set_snapshot_sr(&mut snapshot, 0x201f);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[0], 0x0000_0301);
        assert_eq!(registers.sr & 0x001f, 0x001f);
    }
} // end tests
