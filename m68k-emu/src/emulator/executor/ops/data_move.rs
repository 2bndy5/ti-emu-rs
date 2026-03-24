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
        DecodedInstruction::ExgDataRegs {
            first_reg,
            second_reg,
        } => Some(Ok(execute_exg_data_regs(cpu, first_reg, second_reg))),
        DecodedInstruction::ExgAddrRegs {
            first_reg,
            second_reg,
        } => Some(Ok(execute_exg_addr_regs(cpu, first_reg, second_reg))),
        DecodedInstruction::ExgDataAddrRegs { data_reg, addr_reg } => {
            Some(Ok(execute_exg_data_addr_regs(cpu, data_reg, addr_reg)))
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
        DecodedInstruction::Movep {
            data_reg,
            addr_reg,
            displacement,
            size,
            memory_to_register,
        } => Some(execute_movep(
            cpu,
            bus,
            data_reg,
            addr_reg,
            displacement,
            size,
            memory_to_register,
        )),
        DecodedInstruction::MovemRegToEa { mask, dest, size } => {
            Some(execute_movem_reg_to_ea(cpu, bus, mask, dest, size))
        }
        DecodedInstruction::MovemEaToReg { mask, source, size } => {
            Some(execute_movem_ea_to_reg(cpu, bus, mask, source, size))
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

fn execute_exg_data_regs<T>(cpu: &mut M68k<T>, first_reg: usize, second_reg: usize) -> u32
where
    T: M68kDebugProbe,
{
    cpu.state.registers.d.swap(first_reg, second_reg);
    EXG_CYCLES
}

fn execute_exg_addr_regs<T>(cpu: &mut M68k<T>, first_reg: usize, second_reg: usize) -> u32
where
    T: M68kDebugProbe,
{
    let first = cpu.read_addr_reg(first_reg);
    let second = cpu.read_addr_reg(second_reg);
    cpu.write_addr_reg(first_reg, second);
    cpu.write_addr_reg(second_reg, first);
    EXG_CYCLES
}

fn execute_exg_data_addr_regs<T>(cpu: &mut M68k<T>, data_reg: usize, addr_reg: usize) -> u32
where
    T: M68kDebugProbe,
{
    let data = cpu.state.registers.d[data_reg];
    let addr = cpu.read_addr_reg(addr_reg);
    cpu.state.registers.d[data_reg] = addr;
    cpu.write_addr_reg(addr_reg, data);
    EXG_CYCLES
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

    let apply_flags = |cpu: &mut M68k<T>| {
        if matches!(dest, EffectiveAddress::AddrReg(_)) {
            return;
        }

        let sign_bit = cpu.sign_bit(size);
        let masked = value & cpu.mask_for_size(size);
        cpu.state.sr.negative = (masked & sign_bit) != 0;
        cpu.state.sr.zero = masked == 0;
        cpu.state.sr.overflow = false;
        cpu.state.sr.carry = false;
    };

    let source_updates_flags_before_write = (matches!(source, EffectiveAddress::AddrIndirect(_))
        && !matches!(dest, EffectiveAddress::AddrPostInc(_)))
        || matches!(
            source,
            EffectiveAddress::AddrPostInc(_)
                | EffectiveAddress::AddrPreDec(_)
                | EffectiveAddress::AddrIndex(_)
                | EffectiveAddress::AbsShort(_)
                | EffectiveAddress::AbsLong(_)
                | EffectiveAddress::PcIndex(_)
        )
        || (matches!(source, EffectiveAddress::DataReg(_) | EffectiveAddress::AddrReg(_))
            && matches!(
                dest,
                EffectiveAddress::AddrPreDec(_)
                    | EffectiveAddress::AddrDisplace { .. }
                    | EffectiveAddress::AddrIndex(_)
                    | EffectiveAddress::AbsShort(_)
                    | EffectiveAddress::AbsLong(_)
            ));

    let old_overflow = cpu.state.sr.overflow;
    let old_carry = cpu.state.sr.carry;
    if source_updates_flags_before_write {
        apply_flags(cpu);
    }

    if let Err(error) = cpu.write_ea(bus, dest, size, value) {
        if matches!(source, EffectiveAddress::DataReg(_) | EffectiveAddress::AddrReg(_)) {
            cpu.state.sr.overflow = old_overflow;
            cpu.state.sr.carry = old_carry;
        }
        if matches!(source, EffectiveAddress::DataReg(_) | EffectiveAddress::AddrReg(_))
            && matches!(
                dest,
                EffectiveAddress::AddrIndirect(_)
                    | EffectiveAddress::AddrPostInc(_)
                    | EffectiveAddress::AddrDisplace { .. }
                    | EffectiveAddress::AddrIndex(_)
            )
        {
            return Err(match error {
                M68kError::CpuAddressError {
                    address,
                    access_size,
                    operation,
                } => M68kError::CpuAddressError {
                    address,
                    access_size,
                    operation: operation.with_preserve_ccr_on_write_fault(true),
                },
                other => other,
            });
        }
        if matches!(source, EffectiveAddress::Immediate(_)) {
            return Err(match error {
                M68kError::CpuAddressError {
                    address,
                    access_size,
                    operation,
                } => M68kError::CpuAddressError {
                    address,
                    access_size,
                    operation: operation.with_preserve_ccr_on_write_fault(true),
                },
                other => other,
            });
        }
        if matches!(source, EffectiveAddress::AddrIndirect(_))
            && matches!(dest, EffectiveAddress::AddrPostInc(_))
        {
            return Err(match error {
                M68kError::CpuAddressError {
                    address,
                    access_size,
                    operation,
                } => M68kError::CpuAddressError {
                    address,
                    access_size,
                    operation: operation.with_clear_negative_on_write_fault(true),
                },
                other => other,
            });
        }
        // Low-word-sign rule for AddrIndex/PcDisplace sources: apply unless dest is indexed/displace/predec
        if matches!(
            source,
            EffectiveAddress::AddrIndex(_) | EffectiveAddress::PcDisplace(_)
        )
            && matches!(size, super::super::OperandSize::Long)
            && !matches!(
                dest,
                EffectiveAddress::AddrIndex(_)
                    | EffectiveAddress::AddrDisplace { .. }
                    | EffectiveAddress::AddrPreDec(_)
            )
        {
            cpu.state.sr.negative = (value & 0x0000_8000) != 0;
        }
        // Low-word-sign rule for AddrDisplace sources: apply only for register-indirect destinations
        if matches!(source, EffectiveAddress::AddrDisplace { .. })
            && matches!(size, super::super::OperandSize::Long)
            && matches!(
                dest,
                EffectiveAddress::AddrIndirect(_) | EffectiveAddress::AddrPostInc(_) | EffectiveAddress::AbsShort(_) | EffectiveAddress::AbsLong(_)
            )
        {
            cpu.state.sr.negative = (value & 0x0000_8000) != 0;
        }
        return Err(error);
    }

    if !source_updates_flags_before_write {
        apply_flags(cpu);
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
    cpu.write_addr_reg(dest_reg, effective);
    Ok(LEA_CYCLES)
}

fn execute_movep<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    data_reg: usize,
    addr_reg: usize,
    displacement: i16,
    size: super::super::OperandSize,
    memory_to_register: bool,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let base = M68k::<T>::apply_displacement(cpu.state.registers.a[addr_reg], displacement);

    if memory_to_register {
        let value = match size {
            super::super::OperandSize::Word => {
                let hi =
                    u32::from(cpu.read_operand(bus, base, super::super::OperandSize::Byte)? as u8);
                let lo = u32::from(cpu.read_operand(
                    bus,
                    base.wrapping_add(2),
                    super::super::OperandSize::Byte,
                )? as u8);
                (hi << 8) | lo
            }
            super::super::OperandSize::Long => {
                let b0 =
                    u32::from(cpu.read_operand(bus, base, super::super::OperandSize::Byte)? as u8);
                let b1 = u32::from(cpu.read_operand(
                    bus,
                    base.wrapping_add(2),
                    super::super::OperandSize::Byte,
                )? as u8);
                let b2 = u32::from(cpu.read_operand(
                    bus,
                    base.wrapping_add(4),
                    super::super::OperandSize::Byte,
                )? as u8);
                let b3 = u32::from(cpu.read_operand(
                    bus,
                    base.wrapping_add(6),
                    super::super::OperandSize::Byte,
                )? as u8);
                (b0 << 24) | (b1 << 16) | (b2 << 8) | b3
            }
            super::super::OperandSize::Byte => 0,
        };

        match size {
            super::super::OperandSize::Word => {
                cpu.state.registers.d[data_reg] =
                    (cpu.state.registers.d[data_reg] & 0xffff_0000) | (value & 0xffff);
                Ok(MOVEP_WORD_CYCLES)
            }
            super::super::OperandSize::Long => {
                cpu.state.registers.d[data_reg] = value;
                Ok(MOVEP_LONG_CYCLES)
            }
            super::super::OperandSize::Byte => Ok(MOVEP_WORD_CYCLES),
        }
    } else {
        let value = cpu.state.registers.d[data_reg];
        match size {
            super::super::OperandSize::Word => {
                cpu.write_operand(
                    bus,
                    base,
                    super::super::OperandSize::Byte,
                    (value >> 8) & 0xff,
                )?;
                cpu.write_operand(
                    bus,
                    base.wrapping_add(2),
                    super::super::OperandSize::Byte,
                    value & 0xff,
                )?;
                Ok(MOVEP_WORD_CYCLES)
            }
            super::super::OperandSize::Long => {
                cpu.write_operand(
                    bus,
                    base,
                    super::super::OperandSize::Byte,
                    (value >> 24) & 0xff,
                )?;
                cpu.write_operand(
                    bus,
                    base.wrapping_add(2),
                    super::super::OperandSize::Byte,
                    (value >> 16) & 0xff,
                )?;
                cpu.write_operand(
                    bus,
                    base.wrapping_add(4),
                    super::super::OperandSize::Byte,
                    (value >> 8) & 0xff,
                )?;
                cpu.write_operand(
                    bus,
                    base.wrapping_add(6),
                    super::super::OperandSize::Byte,
                    value & 0xff,
                )?;
                Ok(MOVEP_LONG_CYCLES)
            }
            super::super::OperandSize::Byte => Ok(MOVEP_WORD_CYCLES),
        }
    }
}

fn movem_step(size: super::super::OperandSize) -> u32 {
    match size {
        super::super::OperandSize::Word => 2,
        super::super::OperandSize::Long => 4,
        super::super::OperandSize::Byte => 1,
    }
}

fn movem_addr_from_ea<T>(cpu: &M68k<T>, ea: EffectiveAddress) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    match ea {
        EffectiveAddress::AddrIndirect(n) => Ok(cpu.read_addr_reg(n)),
        EffectiveAddress::AddrDisplace { reg, displacement } => {
            Ok(M68k::<T>::apply_displacement(cpu.read_addr_reg(reg), displacement))
        }
        EffectiveAddress::AddrIndex(indexed) => Ok(cpu.resolve_brief_indexed_address(indexed)),
        EffectiveAddress::AbsShort(addr)
        | EffectiveAddress::AbsLong(addr)
        | EffectiveAddress::PcDisplace(addr) => Ok(addr),
        EffectiveAddress::PcIndex(indexed) => Ok(cpu.resolve_brief_indexed_address(indexed)),
        _ => Err(M68kError::Unsupported("invalid MOVEM effective address")),
    }
}

fn read_movem_reg<T>(cpu: &M68k<T>, reg: usize) -> u32
where
    T: M68kDebugProbe,
{
    if reg < 8 {
        cpu.state.registers.d[reg]
    } else {
        cpu.state.registers.a[reg - 8]
    }
}

fn write_movem_reg<T>(cpu: &mut M68k<T>, reg: usize, size: super::super::OperandSize, value: u32)
where
    T: M68kDebugProbe,
{
    let written = match size {
        super::super::OperandSize::Word => value as u16 as i16 as i32 as u32,
        _ => value,
    };
    if reg < 8 {
        cpu.state.registers.d[reg] = written;
    } else {
        cpu.state.registers.a[reg - 8] = written;
    }
}

fn execute_movem_reg_to_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    mask: u16,
    dest: EffectiveAddress,
    size: super::super::OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let step = movem_step(size);

    if let EffectiveAddress::AddrPreDec(n) = dest {
        let mut addr = cpu.state.registers.a[n];
        for reg in (0..16).rev() {
            if (mask & (1u16 << reg)) == 0 {
                continue;
            }
            addr = addr.wrapping_sub(step);
            let value = read_movem_reg(cpu, reg);
            cpu.write_operand(bus, addr, size, value)?;
        }
        cpu.state.registers.a[n] = addr;
        return Ok(MOVEM_CYCLES);
    }

    let mut addr = movem_addr_from_ea(cpu, dest)?;
    for reg in 0..16 {
        if (mask & (1u16 << reg)) == 0 {
            continue;
        }
        let value = read_movem_reg(cpu, reg);
        cpu.write_operand(bus, addr, size, value)?;
        addr = addr.wrapping_add(step);
    }

    Ok(MOVEM_CYCLES)
}

fn execute_movem_ea_to_reg<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    mask: u16,
    source: EffectiveAddress,
    size: super::super::OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let step = movem_step(size);

    if let EffectiveAddress::AddrPostInc(n) = source {
        let mut addr = cpu.state.registers.a[n];
        for reg in 0..16 {
            if (mask & (1u16 << reg)) == 0 {
                continue;
            }
            let value = cpu.read_operand(bus, addr, size)?;
            write_movem_reg(cpu, reg, size, value);
            addr = addr.wrapping_add(step);
        }
        cpu.state.registers.a[n] = addr;
        return Ok(MOVEM_CYCLES);
    }

    let mut addr = movem_addr_from_ea(cpu, source)?;
    for reg in 0..16 {
        if (mask & (1u16 << reg)) == 0 {
            continue;
        }
        let value = cpu.read_operand(bus, addr, size)?;
        write_movem_reg(cpu, reg, size, value);
        addr = addr.wrapping_add(step);
    }

    Ok(MOVEM_CYCLES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::M68kCore;
    use crate::emulator::test_fixtures::{TestBus, TestM68k, set_snapshot_sr};

    #[test]
    fn execute_cycles_runs_exg_data_registers_without_touching_ccr() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #1,D0
            (0x100, 0x70),
            (0x101, 0x01),
            // MOVEQ #2,D1
            (0x102, 0x72),
            (0x103, 0x02),
            // EXG D0,D1
            (0x104, 0xc1),
            (0x105, 0x41),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 8).expect("setup succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        set_snapshot_sr(&mut snapshot, 0x201f);
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, EXG_CYCLES)
            .expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.d[0], 0x0000_0002);
        assert_eq!(regs.d[1], 0x0000_0001);
        assert_eq!(regs.sr & 0x001f, 0x001f);
        assert_eq!(regs.pc, 0x0000_0106);
    }

    #[test]
    fn execute_cycles_runs_exg_address_registers() {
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
            // MOVEA.W #$0400,A1
            (0x104, 0x32),
            (0x105, 0x7c),
            (0x106, 0x04),
            (0x107, 0x00),
            // EXG A0,A1
            (0x108, 0xc1),
            (0x109, 0x49),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 16).expect("setup succeeds");
        core.execute_cycles(&mut bus, EXG_CYCLES)
            .expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.a[0], 0x0000_0400);
        assert_eq!(regs.a[1], 0x0000_0300);
        assert_eq!(regs.pc, 0x0000_010a);
    }

    #[test]
    fn execute_cycles_runs_exg_data_and_address_registers() {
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
            // MOVEA.W #$0300,A1
            (0x102, 0x32),
            (0x103, 0x7c),
            (0x104, 0x03),
            (0x105, 0x00),
            // EXG D0,A1
            (0x106, 0xc1),
            (0x107, 0x89),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 14).expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.d[0], 0x0000_0300);
        assert_eq!(regs.a[1], 0x0000_0005);
    }

    #[test]
    fn execute_cycles_runs_movep_word_memory_to_register() {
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
            // MOVEP.W 0(A0),D1
            (0x104, 0x03),
            (0x105, 0x08),
            (0x106, 0x00),
            (0x107, 0x00),
            (0x300, 0x12),
            (0x302, 0x34),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 24).expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.d[1] & 0xffff, 0x1234);
        assert_eq!(regs.pc, 0x0000_0108);
    }

    #[test]
    fn execute_cycles_runs_movep_long_register_to_memory() {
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
            // ORI.L #$12345678,D1
            (0x104, 0x00),
            (0x105, 0x81),
            (0x106, 0x12),
            (0x107, 0x34),
            (0x108, 0x56),
            (0x109, 0x78),
            // MOVEP.L D1,0(A0)
            (0x10a, 0x03),
            (0x10b, 0xc8),
            (0x10c, 0x00),
            (0x10d, 0x00),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 40).expect("execute succeeds");

        assert_eq!(bus.read8(0x300).expect("read succeeds"), 0x12);
        assert_eq!(bus.read8(0x302).expect("read succeeds"), 0x34);
        assert_eq!(bus.read8(0x304).expect("read succeeds"), 0x56);
        assert_eq!(bus.read8(0x306).expect("read succeeds"), 0x78);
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

    #[test]
    fn execute_cycles_runs_movem_long_registers_to_absolute_long() {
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
            // MOVEQ #1,D0
            (0x100, 0x70),
            (0x101, 0x01),
            // MOVEQ #2,D1
            (0x102, 0x72),
            (0x103, 0x02),
            // MOVEM.L D0/D1,$00000300
            (0x104, 0x48),
            (0x105, 0xf9),
            (0x106, 0x00),
            (0x107, 0x03),
            (0x108, 0x00),
            (0x109, 0x00),
            (0x10a, 0x03),
            (0x10b, 0x00),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        assert_eq!(bus.read_be_u32(target), 0x0000_0001);
        assert_eq!(bus.read_be_u32(target + 4), 0x0000_0002);
    }

    #[test]
    fn execute_cycles_runs_movem_word_memory_to_registers() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEM.W $00000300,D0/D1
            (0x100, 0x4c),
            (0x101, 0xb9),
            (0x102, 0x00),
            (0x103, 0x03),
            (0x104, 0x00),
            (0x105, 0x00),
            (0x106, 0x03),
            (0x107, 0x00),
            (0x300, 0xff),
            (0x301, 0xfe),
            (0x302, 0x00),
            (0x303, 0x7f),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, MOVEM_CYCLES)
            .expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.d[0], 0xffff_fffe);
        assert_eq!(regs.d[1], 0x0000_007f);
    }
} // end tests
