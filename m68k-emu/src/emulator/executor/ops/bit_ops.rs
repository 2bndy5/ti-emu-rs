use super::super::super::constants::*;
use crate::{M68k, M68kBus, M68kDebugProbe, M68kError};

use super::super::{DecodedInstruction, OperandSize};

pub(crate) fn execute<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    instruction: DecodedInstruction,
) -> Option<Result<u32, M68kError>>
where
    T: M68kDebugProbe,
{
    match instruction {
        DecodedInstruction::AndRegReg {
            source_reg,
            dest_reg,
            size,
        } => Some(Ok(execute_and_reg_reg(cpu, source_reg, dest_reg, size))),
        DecodedInstruction::AndEaToDn {
            source,
            dest_reg,
            size,
        } => Some(execute_and_ea_to_dn(cpu, bus, source, dest_reg, size)),
        DecodedInstruction::AndDnToEa {
            source_reg,
            dest,
            size,
        } => Some(execute_and_dn_to_ea(cpu, bus, source_reg, dest, size)),
        DecodedInstruction::OrRegReg {
            source_reg,
            dest_reg,
            size,
        } => Some(Ok(execute_or_reg_reg(cpu, source_reg, dest_reg, size))),
        DecodedInstruction::OrEaToDn {
            source,
            dest_reg,
            size,
        } => Some(execute_or_ea_to_dn(cpu, bus, source, dest_reg, size)),
        DecodedInstruction::OrDnToEa {
            source_reg,
            dest,
            size,
        } => Some(execute_or_dn_to_ea(cpu, bus, source_reg, dest, size)),
        DecodedInstruction::EorRegReg {
            source_reg,
            dest_reg,
            size,
        } => Some(Ok(execute_eor_reg_reg(cpu, source_reg, dest_reg, size))),
        DecodedInstruction::EorDnToEa {
            source_reg,
            dest,
            size,
        } => Some(execute_eor_dn_to_ea(cpu, bus, source_reg, dest, size)),
        DecodedInstruction::OriImmediateEa { value, dest, size } => {
            Some(execute_ori(cpu, bus, value, dest, size))
        }
        DecodedInstruction::AndiImmediateEa { value, dest, size } => {
            Some(execute_andi(cpu, bus, value, dest, size))
        }
        DecodedInstruction::EoriImmediateEa { value, dest, size } => {
            Some(execute_eori(cpu, bus, value, dest, size))
        }
        DecodedInstruction::BitOpImmediateEa {
            operation,
            bit_number,
            dest,
        } => Some(
            cpu.execute_bit_op_on_ea(bus, operation, u32::from(bit_number), dest)
                .map(|_| BIT_OP_IMMEDIATE_REG_CYCLES),
        ),
        DecodedInstruction::BitOpDynamicEa {
            operation,
            bit_reg,
            dest,
        } => {
            let bit_source = cpu.state.registers.d[bit_reg];
            Some(
                cpu.execute_bit_op_on_ea(bus, operation, bit_source, dest)
                    .map(|_| BIT_OP_IMMEDIATE_REG_CYCLES),
            )
        }
        DecodedInstruction::BtstImmediateReg {
            bit_number,
            dest_reg,
        } => Some(Ok(execute_btst(cpu, bit_number, dest_reg))),
        DecodedInstruction::BchgImmediateReg {
            bit_number,
            dest_reg,
        } => Some(Ok(execute_bchg(cpu, bit_number, dest_reg))),
        DecodedInstruction::BclrImmediateReg {
            bit_number,
            dest_reg,
        } => Some(Ok(execute_bclr(cpu, bit_number, dest_reg))),
        DecodedInstruction::BsetImmediateReg {
            bit_number,
            dest_reg,
        } => Some(Ok(execute_bset(cpu, bit_number, dest_reg))),
        _ => None,
    }
}

fn execute_and_reg_reg<T>(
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
    let result = source & dest;
    cpu.write_data_reg_sized(dest_reg, size, result);
    cpu.update_logic_flags(result, size);
    AND_REG_REG_CYCLES
}

fn execute_and_ea_to_dn<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: super::super::EffectiveAddress,
    dest_reg: usize,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = cpu.read_ea(bus, source, size)?;
    let dest = cpu.read_data_reg_sized(dest_reg, size);
    let result = source & dest;
    cpu.write_data_reg_sized(dest_reg, size, result);
    cpu.update_logic_flags(result, size);
    Ok(AND_REG_REG_CYCLES)
}

fn execute_and_dn_to_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source_reg: usize,
    dest: super::super::EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = cpu.read_data_reg_sized(source_reg, size);
    let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
    let result = source & dest_value;
    cpu.write_ea(bus, write_back, size, result)?;
    cpu.update_logic_flags(result, size);
    Ok(AND_REG_REG_CYCLES)
}

fn execute_or_reg_reg<T>(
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
    let result = source | dest;
    cpu.write_data_reg_sized(dest_reg, size, result);
    cpu.update_logic_flags(result, size);
    OR_REG_REG_CYCLES
}

fn execute_or_ea_to_dn<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source: super::super::EffectiveAddress,
    dest_reg: usize,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = cpu.read_ea(bus, source, size)?;
    let dest = cpu.read_data_reg_sized(dest_reg, size);
    let result = source | dest;
    cpu.write_data_reg_sized(dest_reg, size, result);
    cpu.update_logic_flags(result, size);
    Ok(OR_REG_REG_CYCLES)
}

fn execute_or_dn_to_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source_reg: usize,
    dest: super::super::EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = cpu.read_data_reg_sized(source_reg, size);
    let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
    let result = source | dest_value;
    cpu.write_ea(bus, write_back, size, result)?;
    cpu.update_logic_flags(result, size);
    Ok(OR_REG_REG_CYCLES)
}

fn execute_eor_reg_reg<T>(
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
    let result = source ^ dest;
    cpu.write_data_reg_sized(dest_reg, size, result);
    cpu.update_logic_flags(result, size);
    EOR_REG_REG_CYCLES
}

fn execute_eor_dn_to_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    source_reg: usize,
    dest: super::super::EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let source = cpu.read_data_reg_sized(source_reg, size);
    let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
    let result = source ^ dest_value;
    cpu.write_ea(bus, write_back, size, result)?;
    cpu.update_logic_flags(result, size);
    Ok(EOR_REG_REG_CYCLES)
}

fn execute_ori<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    value: u32,
    dest: super::super::EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
    let result = dest_value | (value & cpu.mask_for_size(size));
    cpu.write_ea(bus, write_back, size, result)?;
    cpu.update_logic_flags(result, size);
    Ok(ORI_IMMEDIATE_REG_CYCLES)
}

fn execute_andi<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    value: u32,
    dest: super::super::EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
    let result = dest_value & (value & cpu.mask_for_size(size));
    cpu.write_ea(bus, write_back, size, result)?;
    cpu.update_logic_flags(result, size);
    Ok(ANDI_IMMEDIATE_REG_CYCLES)
}

fn execute_eori<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    value: u32,
    dest: super::super::EffectiveAddress,
    size: OperandSize,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let (dest_value, write_back) = cpu.read_ea_for_modify(bus, dest, size)?;
    let result = dest_value ^ (value & cpu.mask_for_size(size));
    cpu.write_ea(bus, write_back, size, result)?;
    cpu.update_logic_flags(result, size);
    Ok(EORI_IMMEDIATE_REG_CYCLES)
}

fn execute_btst<T>(cpu: &mut M68k<T>, bit_number: u8, dest_reg: usize) -> u32
where
    T: M68kDebugProbe,
{
    let bit = (bit_number & 0x1f) as u32;
    let value = cpu.state.registers.d[dest_reg];
    cpu.update_bit_test_zero(value, bit);
    BIT_OP_IMMEDIATE_REG_CYCLES
}

fn execute_bchg<T>(cpu: &mut M68k<T>, bit_number: u8, dest_reg: usize) -> u32
where
    T: M68kDebugProbe,
{
    let bit = (bit_number & 0x1f) as u32;
    let value = cpu.state.registers.d[dest_reg];
    cpu.update_bit_test_zero(value, bit);
    cpu.state.registers.d[dest_reg] = value ^ (1u32 << bit);
    BIT_OP_IMMEDIATE_REG_CYCLES
}

fn execute_bclr<T>(cpu: &mut M68k<T>, bit_number: u8, dest_reg: usize) -> u32
where
    T: M68kDebugProbe,
{
    let bit = (bit_number & 0x1f) as u32;
    let value = cpu.state.registers.d[dest_reg];
    cpu.update_bit_test_zero(value, bit);
    cpu.state.registers.d[dest_reg] = value & !(1u32 << bit);
    BIT_OP_IMMEDIATE_REG_CYCLES
}

fn execute_bset<T>(cpu: &mut M68k<T>, bit_number: u8, dest_reg: usize) -> u32
where
    T: M68kDebugProbe,
{
    let bit = (bit_number & 0x1f) as u32;
    let value = cpu.state.registers.d[dest_reg];
    cpu.update_bit_test_zero(value, bit);
    cpu.state.registers.d[dest_reg] = value | (1u32 << bit);
    BIT_OP_IMMEDIATE_REG_CYCLES
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::M68kCore;
    use crate::emulator::test_fixtures::{TestBus, TestM68k};
    #[test]
    fn execute_cycles_runs_immediate_bit_ops_on_data_register() {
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
            (0x101, 0x00),
            (0x102, 0x08),
            (0x103, 0xc0),
            (0x104, 0x00),
            (0x105, 0x05),
            (0x106, 0x08),
            (0x107, 0x00),
            (0x108, 0x00),
            (0x109, 0x05),
            (0x10a, 0x08),
            (0x10b, 0x40),
            (0x10c, 0x00),
            (0x10d, 0x05),
            (0x10e, 0x08),
            (0x10f, 0x80),
            (0x110, 0x00),
            (0x111, 0x05),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 36).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0], 0x0000_0000);
        assert_eq!(registers.sr & 0x0004, 0x0004);
        assert_eq!(registers.pc, 0x0000_0112);
    }

    #[test]
    fn execute_cycles_bit_ops_wrap_immediate_index_for_register_targets() {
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
            (0x102, 0x08),
            (0x103, 0xc0),
            (0x104, 0x00),
            (0x105, 0x21),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 16).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0], 0x0000_0003);
    }

    #[test]
    fn execute_cycles_runs_dynamic_bit_ops_on_data_register() {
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
            (0x101, 0x01),
            (0x102, 0x70),
            (0x103, 0x00),
            (0x104, 0x03),
            (0x105, 0xc0),
            (0x106, 0x03),
            (0x107, 0x00),
            (0x108, 0x03),
            (0x109, 0x40),
            (0x10a, 0x03),
            (0x10b, 0x80),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 40).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.d[0], 0x0000_0000);
        assert_eq!(registers.d[1], 0x0000_0001);
        assert_eq!(registers.sr & 0x0004, 0x0004);
        assert_eq!(registers.pc, 0x0000_010c);
    }

    #[test]
    fn execute_cycles_runs_immediate_bit_ops_on_memory_byte() {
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
            (0x104, 0x08),
            (0x105, 0xd0),
            (0x106, 0x00),
            (0x107, 0x00),
            (0x108, 0x08),
            (0x109, 0x10),
            (0x10a, 0x00),
            (0x10b, 0x00),
            (0x300, 0x00),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        assert_eq!(bus.read8(0x300).expect("memory read succeeds"), 0x01);
        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.sr & 0x0004, 0x0000);
        assert_eq!(registers.pc, 0x0000_010c);
    }

    #[test]
    fn execute_cycles_and_byte_predecrement_destination_commits_once() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // AND.B D7,-(A3)
            (0x100, 0xcf),
            (0x101, 0x23),
            (0x3002, 0x3b),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        let mut snapshot = core.save_state().expect("save state succeeds");
        snapshot[34] = 0x27;
        snapshot[35] = 0xd9;
        snapshot[36] = 0x28;
        snapshot[37] = 0xef;
        snapshot[50] = 0x00;
        snapshot[51] = 0x00;
        snapshot[52] = 0x30;
        snapshot[53] = 0x03;
        core.load_state(&snapshot).expect("load state succeeds");

        core.execute_cycles(&mut bus, 8).expect("execute succeeds");

        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.a[3], 0x0000_3002);
        assert_eq!(bus.read8(0x3002).expect("memory read succeeds"), 0x2b);
    }

    #[test]
    fn execute_cycles_runs_immediate_logical_ops_on_memory_byte() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // ORI.B #$0f,$00000300
            (0x100, 0x00),
            (0x101, 0x39),
            (0x102, 0x00),
            (0x103, 0x0f),
            (0x104, 0x00),
            (0x105, 0x00),
            (0x106, 0x03),
            (0x107, 0x00),
            // ANDI.B #$f0,$00000300
            (0x108, 0x02),
            (0x109, 0x39),
            (0x10a, 0x00),
            (0x10b, 0xf0),
            (0x10c, 0x00),
            (0x10d, 0x00),
            (0x10e, 0x03),
            (0x10f, 0x00),
            // EORI.B #$aa,$00000300
            (0x110, 0x0a),
            (0x111, 0x39),
            (0x112, 0x00),
            (0x113, 0xaa),
            (0x114, 0x00),
            (0x115, 0x00),
            (0x116, 0x03),
            (0x117, 0x00),
            (0x300, 0x00),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 24).expect("execute succeeds");

        assert_eq!(bus.read8(0x300).expect("memory read succeeds"), 0xaa);
        let registers = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(registers.pc, 0x0000_0118);
        assert_eq!(registers.sr & 0x000f, 0x0008);
    }
} // end tests
