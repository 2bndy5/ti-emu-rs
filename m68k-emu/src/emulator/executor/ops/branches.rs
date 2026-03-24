use super::super::super::constants::*;
use crate::{M68k, M68kBus, M68kDebugProbe, M68kError};

use super::super::DecodedInstruction;

pub(crate) fn execute<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    instruction: DecodedInstruction,
) -> Option<Result<u32, M68kError>>
where
    T: M68kDebugProbe,
{
    let _ = bus;

    match instruction {
        DecodedInstruction::Dbcc {
            condition,
            register,
            displacement,
        } => Some(Ok(execute_dbcc(cpu, condition, register, displacement))),
        DecodedInstruction::Scc { condition, dest } => Some(execute_scc(cpu, bus, condition, dest)),
        DecodedInstruction::Bra(displacement) => {
            cpu.state.registers.pc =
                M68k::<T>::apply_displacement(cpu.state.registers.pc, displacement);
            Some(Ok(BRA_CYCLES))
        }
        DecodedInstruction::Bsr(displacement) => {
            let return_pc = cpu.state.registers.pc;
            Some(cpu.push32(bus, return_pc).map(|_| {
                let target = M68k::<T>::apply_displacement(cpu.state.registers.pc, displacement);
                cpu.state.registers.pc = target;
                BSR_CYCLES
            }))
        }
        DecodedInstruction::Bhi(displacement) => Some(Ok(
            cpu.branch_if(displacement, !cpu.state.sr.carry && !cpu.state.sr.zero)
        )),
        DecodedInstruction::Bls(displacement) => Some(Ok(
            cpu.branch_if(displacement, cpu.state.sr.carry || cpu.state.sr.zero)
        )),
        DecodedInstruction::Bcc(displacement) => {
            Some(Ok(cpu.branch_if(displacement, !cpu.state.sr.carry)))
        }
        DecodedInstruction::Bcs(displacement) => {
            Some(Ok(cpu.branch_if(displacement, cpu.state.sr.carry)))
        }
        DecodedInstruction::Beq(displacement) => {
            Some(Ok(cpu.branch_if(displacement, cpu.state.sr.zero)))
        }
        DecodedInstruction::Bne(displacement) => {
            Some(Ok(cpu.branch_if(displacement, !cpu.state.sr.zero)))
        }
        DecodedInstruction::Bvc(displacement) => {
            Some(Ok(cpu.branch_if(displacement, !cpu.state.sr.overflow)))
        }
        DecodedInstruction::Bvs(displacement) => {
            Some(Ok(cpu.branch_if(displacement, cpu.state.sr.overflow)))
        }
        DecodedInstruction::Bpl(displacement) => {
            Some(Ok(cpu.branch_if(displacement, !cpu.state.sr.negative)))
        }
        DecodedInstruction::Bmi(displacement) => {
            Some(Ok(cpu.branch_if(displacement, cpu.state.sr.negative)))
        }
        DecodedInstruction::Ble(displacement) => Some(Ok(cpu.branch_if(
            displacement,
            cpu.state.sr.zero || (cpu.state.sr.negative != cpu.state.sr.overflow),
        ))),
        DecodedInstruction::Blt(displacement) => Some(Ok(
            cpu.branch_if(displacement, cpu.state.sr.negative != cpu.state.sr.overflow)
        )),
        DecodedInstruction::Bge(displacement) => Some(Ok(
            cpu.branch_if(displacement, cpu.state.sr.negative == cpu.state.sr.overflow)
        )),
        DecodedInstruction::Bgt(displacement) => Some(Ok(cpu.branch_if(
            displacement,
            !cpu.state.sr.zero && (cpu.state.sr.negative == cpu.state.sr.overflow),
        ))),
        _ => None,
    }
}

fn condition_true<T>(cpu: &M68k<T>, condition: u8) -> bool
where
    T: M68kDebugProbe,
{
    match condition {
        0 => true,
        1 => false,
        2 => !cpu.state.sr.carry && !cpu.state.sr.zero,
        3 => cpu.state.sr.carry || cpu.state.sr.zero,
        4 => !cpu.state.sr.carry,
        5 => cpu.state.sr.carry,
        6 => !cpu.state.sr.zero,
        7 => cpu.state.sr.zero,
        8 => !cpu.state.sr.overflow,
        9 => cpu.state.sr.overflow,
        10 => !cpu.state.sr.negative,
        11 => cpu.state.sr.negative,
        12 => cpu.state.sr.negative == cpu.state.sr.overflow,
        13 => cpu.state.sr.negative != cpu.state.sr.overflow,
        14 => !cpu.state.sr.zero && (cpu.state.sr.negative == cpu.state.sr.overflow),
        15 => cpu.state.sr.zero || (cpu.state.sr.negative != cpu.state.sr.overflow),
        _ => false,
    }
}

fn execute_dbcc<T>(cpu: &mut M68k<T>, condition: u8, register: usize, displacement: i16) -> u32
where
    T: M68kDebugProbe,
{
    if condition_true(cpu, condition) {
        return DBCC_CONDITION_TRUE_CYCLES;
    }

    let current = cpu.state.registers.d[register];
    let next_low = (current as u16).wrapping_sub(1);

    if next_low != 0xffff {
        let target = M68k::<T>::apply_displacement(cpu.state.registers.pc, displacement)
            .wrapping_sub(2);
        // When the taken branch target is even, commit the Dn write-back
        // before updating PC; if the target is odd, the write-back is
        // modelled as occurring after any address-error entry (i.e. not
        // committed now).
        if (target & 1) == 0 {
            cpu.state.registers.d[register] = (current & 0xffff_0000) | u32::from(next_low);
        }
        cpu.state.registers.pc = target;
        DBCC_BRANCH_TAKEN_CYCLES
    } else {
        cpu.state.registers.d[register] = (current & 0xffff_0000) | u32::from(next_low);
        DBCC_FALLTHROUGH_CYCLES
    }
}

fn execute_scc<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    condition: u8,
    dest: super::super::EffectiveAddress,
) -> Result<u32, M68kError>
where
    T: M68kDebugProbe,
{
    let value = if condition_true(cpu, condition) {
        0xff
    } else {
        0x00
    };
    cpu.write_ea(bus, dest, super::super::OperandSize::Byte, value)?;
    Ok(SCC_CYCLES)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::M68kCore;
    use crate::emulator::test_fixtures::{TestBus, TestM68k};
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
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 40).expect("execute succeeds");

        assert_eq!(bus.read8(target).expect("target read succeeds"), 0x00);
    }

    #[test]
    fn execute_cycles_runs_dbf_loop_until_counter_expires() {
        let mut bus = TestBus::with_program(&[
            (0x00, 0x00),
            (0x01, 0x00),
            (0x02, 0x20),
            (0x03, 0x00),
            (0x04, 0x00),
            (0x05, 0x00),
            (0x06, 0x01),
            (0x07, 0x00),
            // MOVEQ #2,D0
            (0x100, 0x70),
            (0x101, 0x02),
            // DBF D0,$0102
            (0x102, 0x51),
            (0x103, 0xc8),
            (0x104, 0xff),
            (0x105, 0xfc),
            // NOP after loop
            (0x106, 0x4e),
            (0x107, 0x71),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 38).expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.d[0], 1);
        assert_eq!(regs.pc, 256);
    }

    #[test]
    fn execute_cycles_dbcc_true_condition_does_not_decrement() {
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
            // DBCC D0,$0102 (CC true when C=0)
            (0x102, 0x54),
            (0x103, 0xc8),
            (0x104, 0xff),
            (0x105, 0xfc),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 16).expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.d[0], 0x0000_0001);
        assert_eq!(regs.pc, 0x0000_0106);
    }

    #[test]
    fn execute_cycles_runs_scs_to_data_register() {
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
            // ORI #$01,CCR (set carry)
            (0x102, 0x00),
            (0x103, 0x3c),
            (0x104, 0x00),
            (0x105, 0x01),
            // SCS D0
            (0x106, 0x55),
            (0x107, 0xc0),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        let regs = core
            .debug_registers()
            .expect("register inspection succeeds");
        assert_eq!(regs.d[0], 0x0000_00ff);
        assert_eq!(regs.pc, 0x0000_0108);
    }

    #[test]
    fn execute_cycles_runs_scc_to_memory_when_condition_false() {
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
            // ORI #$01,CCR (set carry)
            (0x100, 0x00),
            (0x101, 0x3c),
            (0x102, 0x00),
            (0x103, 0x01),
            // SCC $00000300 (condition 4 = CC, should be false when carry=1)
            (0x104, 0x54),
            (0x105, 0xf9),
            (0x106, 0x00),
            (0x107, 0x00),
            (0x108, 0x03),
            (0x109, 0x00),
            (target, 0xaa),
        ]);
        let mut core = TestM68k::new();

        core.reset(&mut bus).expect("reset succeeds");
        core.execute_cycles(&mut bus, 20).expect("execute succeeds");

        assert_eq!(bus.read8(target).expect("target read succeeds"), 0x00);
    }
} // end tests
