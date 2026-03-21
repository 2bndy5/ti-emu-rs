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
        DecodedInstruction::AddqImmediate { value, dest, size } => {
            Some(execute_addq(cpu, bus, value, dest, size))
        }
        DecodedInstruction::SubqImmediate { value, dest, size } => {
            Some(execute_subq(cpu, bus, value, dest, size))
        }
        DecodedInstruction::AddaReg {
            source_reg,
            dest_reg,
            size,
        } => Some(Ok(execute_adda(cpu, source_reg, dest_reg, size))),
        DecodedInstruction::SubaReg {
            source_reg,
            dest_reg,
            size,
        } => Some(Ok(execute_suba(cpu, source_reg, dest_reg, size))),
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
    let dest_value = cpu.read_ea(bus, dest, size)?;
    let result = dest_value.wrapping_add(source);
    cpu.write_ea(bus, dest, size, result)?;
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
    let dest_value = cpu.read_ea(bus, dest, size)?;
    let result = dest_value.wrapping_sub(source);
    cpu.write_ea(bus, dest, size, result)?;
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
        cpu.state.registers.a[reg] = cpu.state.registers.a[reg].wrapping_add(value);
    } else {
        let source = value & cpu.mask_for_size(size);
        let dest_value = cpu.read_ea(bus, dest, size)?;
        let result = dest_value.wrapping_add(source);
        cpu.write_ea(bus, dest, size, result)?;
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
        cpu.state.registers.a[reg] = cpu.state.registers.a[reg].wrapping_sub(value);
    } else {
        let source = value & cpu.mask_for_size(size);
        let dest_value = cpu.read_ea(bus, dest, size)?;
        let result = dest_value.wrapping_sub(source);
        cpu.write_ea(bus, dest, size, result)?;
        cpu.update_flags_sub(source, dest_value, result, size);
    }
    Ok(SUBQ_CYCLES)
}

fn execute_adda<T>(cpu: &mut M68k<T>, source_reg: usize, dest_reg: usize, size: OperandSize) -> u32
where
    T: M68kDebugProbe,
{
    let source = match size {
        OperandSize::Word => (cpu.state.registers.d[source_reg] & 0xffff) as i16 as u32,
        _ => cpu.state.registers.d[source_reg],
    };
    cpu.state.registers.a[dest_reg] = cpu.state.registers.a[dest_reg].wrapping_add(source);
    ADDA_CYCLES
}

fn execute_suba<T>(cpu: &mut M68k<T>, source_reg: usize, dest_reg: usize, size: OperandSize) -> u32
where
    T: M68kDebugProbe,
{
    let source = match size {
        OperandSize::Word => (cpu.state.registers.d[source_reg] & 0xffff) as i16 as u32,
        _ => cpu.state.registers.d[source_reg],
    };
    cpu.state.registers.a[dest_reg] = cpu.state.registers.a[dest_reg].wrapping_sub(source);
    SUBA_CYCLES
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
    let dest_value = cpu.read_ea(bus, dest, size)?;
    let result = dest_value.wrapping_add(source_masked);
    cpu.write_ea(bus, dest, size, result)?;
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
    let dest_value = cpu.read_ea(bus, dest, size)?;
    let result = dest_value.wrapping_sub(source_masked);
    cpu.write_ea(bus, dest, size, result)?;
    cpu.update_flags_sub(source_masked, dest_value, result, size);
    Ok(SUBI_CYCLES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::M68kCore;
    use crate::emulator::test_fixtures::{TestBus, TestM68k, set_snapshot_sr};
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
