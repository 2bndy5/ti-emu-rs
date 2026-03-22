use super::super::super::constants::*;
use crate::{M68k, M68kBus, M68kDebugEvent, M68kDebugProbe, M68kError};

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
        let source = cpu.read_ea(bus, EffectiveAddress::AddrPreDec(source_reg), size)?;
        let dest = cpu.read_ea(bus, EffectiveAddress::AddrPreDec(dest_reg), size)?;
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
        let source = cpu.read_ea(bus, EffectiveAddress::AddrPreDec(source_reg), size)?;
        let dest = cpu.read_ea(bus, EffectiveAddress::AddrPreDec(dest_reg), size)?;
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
    let extend_in = u16::from(u8::from(cpu.state.sr.extend));
    let source_decimal = u16::from(bcd_byte_to_decimal(source));
    let dest_decimal = u16::from(bcd_byte_to_decimal(dest));
    let sum = source_decimal + dest_decimal + extend_in;
    let carry = sum >= 100;
    let result = decimal_to_bcd_byte(if carry { (sum - 100) as u8 } else { sum as u8 });

    cpu.state.sr.negative = (result & 0x80) != 0;
    // Z flag is cleared if result is non-zero
    if result != 0 {
        cpu.state.sr.zero = false;
    }
    // V flag is unchanged for ABCD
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
    // V flag is unchanged for SBCD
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
        let source = cpu.read_ea(
            bus,
            EffectiveAddress::AddrPreDec(source_reg),
            OperandSize::Byte,
        )? as u8;
        let dest = cpu.read_ea(
            bus,
            EffectiveAddress::AddrPreDec(dest_reg),
            OperandSize::Byte,
        )? as u8;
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
        let source = cpu.read_ea(
            bus,
            EffectiveAddress::AddrPreDec(source_reg),
            OperandSize::Byte,
        )? as u8;
        let dest = cpu.read_ea(
            bus,
            EffectiveAddress::AddrPreDec(dest_reg),
            OperandSize::Byte,
        )? as u8;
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
        cpu.enter_exception(bus, 6, None)?;
        cpu.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 6,
            pc: start_pc,
        })?;
        return Ok(TRAP_ENTRY_CYCLES);
    }

    if value > upper {
        cpu.state.sr.negative = false;
        cpu.enter_exception(bus, 6, None)?;
        cpu.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 6,
            pc: start_pc,
        })?;
        return Ok(TRAP_ENTRY_CYCLES);
    }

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
    let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size).map_err(|error| {
        match error {
            M68kError::CpuAddressError {
                address,
                access_size,
                operation,
            } => {
                let tagged = match operation {
                    "modify-read-index" => "modify-read-add-dn-ea-index",
                    "modify-read-displace" => "modify-read-add-dn-ea-displace",
                    "modify-read-abs-short" => "modify-read-add-dn-ea-abs-short",
                    "modify-read-abs-long" => "modify-read-add-dn-ea-abs-long",
                    _ => "modify-read-add-dn-ea",
                };
                M68kError::CpuAddressError {
                    address,
                    access_size,
                    operation: tagged,
                }
            }
            other => other,
        }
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
    let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size).map_err(|error| {
        match error {
            M68kError::CpuAddressError {
                address,
                access_size,
                operation,
            } => {
                let tagged = match operation {
                    "modify-read-index" => "modify-read-sub-dn-ea-index",
                    "modify-read-displace" => "modify-read-sub-dn-ea-displace",
                    "modify-read-abs-short" => "modify-read-sub-dn-ea-abs-short",
                    "modify-read-abs-long" => "modify-read-sub-dn-ea-abs-long",
                    _ => "modify-read-sub-dn-ea",
                };
                M68kError::CpuAddressError {
                    address,
                    access_size,
                    operation: tagged,
                }
            }
            other => other,
        }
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
    cpu.update_flags_sub(source, dest, result, size);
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
    cpu.update_flags_sub(source, dest, result, size);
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
    cpu.update_flags_sub(source, dest_value, result, size);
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
    let source = cpu.read_ea(bus, EffectiveAddress::AddrPostInc(source_reg), size)?;
    let dest = cpu.read_ea(bus, EffectiveAddress::AddrPostInc(dest_reg), size)?;
    let result = dest.wrapping_sub(source);
    cpu.update_flags_sub(source, dest, result, size);
    Ok(CMP_CYCLES)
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
    cpu.update_flags_sub(source, dest, result, OperandSize::Long);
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
        let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size).map_err(|error| {
            match error {
                M68kError::CpuAddressError {
                    address,
                    access_size,
                    operation,
                } => {
                    let tagged = match operation {
                        "modify-read-index" => "modify-read-addq-index",
                        "modify-read-displace" => "modify-read-addq-displace",
                        "modify-read-abs-short" => "modify-read-addq-abs-short",
                        "modify-read-abs-long" => "modify-read-addq-abs-long",
                        _ => "modify-read-addq",
                    };
                    M68kError::CpuAddressError {
                        address,
                        access_size,
                        operation: tagged,
                    }
                }
                other => other,
            }
        })?;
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
        let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size).map_err(|error| {
            match error {
                M68kError::CpuAddressError {
                    address,
                    access_size,
                    operation,
                } => {
                    let tagged = match operation {
                        "modify-read-index" => "modify-read-subq-index",
                        "modify-read-displace" => "modify-read-subq-displace",
                        "modify-read-abs-short" => "modify-read-subq-abs-short",
                        "modify-read-abs-long" => "modify-read-subq-abs-long",
                        _ => "modify-read-subq",
                    };
                    M68kError::CpuAddressError {
                        address,
                        access_size,
                        operation: tagged,
                    }
                }
                other => other,
            }
        })?;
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
    cpu.state.registers.a[dest_reg] = cpu.state.registers.a[dest_reg].wrapping_add(source);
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
    let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size).map_err(|error| {
        match error {
            M68kError::CpuAddressError {
                address,
                access_size,
                operation,
            } => {
                let tagged = match operation {
                    "modify-read-index" => "modify-read-addi-index",
                    "modify-read-displace" => "modify-read-addi-displace",
                    "modify-read-abs-short" => "modify-read-addi-abs-short",
                    "modify-read-abs-long" => "modify-read-addi-abs-long",
                    _ => "modify-read-addi",
                };
                M68kError::CpuAddressError {
                    address,
                    access_size,
                    operation: tagged,
                }
            }
            other => other,
        }
    })?;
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
    let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size).map_err(|error| {
        match error {
            M68kError::CpuAddressError {
                address,
                access_size,
                operation,
            } => {
                let tagged = match operation {
                    "modify-read-index" => "modify-read-subi-index",
                    "modify-read-displace" => "modify-read-subi-displace",
                    "modify-read-abs-short" => "modify-read-subi-abs-short",
                    "modify-read-abs-long" => "modify-read-subi-abs-long",
                    _ => "modify-read-subi",
                };
                M68kError::CpuAddressError {
                    address,
                    access_size,
                    operation: tagged,
                }
            }
            other => other,
        }
    })?;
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
