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
        DecodedInstruction::Bra(displacement) => {
            cpu.state.registers.pc =
                M68k::<T>::apply_displacement(cpu.state.registers.pc, displacement);
            Some(Ok(BRA_CYCLES))
        }
        DecodedInstruction::Bsr(displacement) => {
            let return_pc = cpu.state.registers.pc;
            Some(cpu.push32(bus, return_pc).map(|_| {
                cpu.state.registers.pc =
                    M68k::<T>::apply_displacement(cpu.state.registers.pc, displacement);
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
} // end tests
