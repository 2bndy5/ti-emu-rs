use crate::{M68k, M68kBus, M68kDebugProbe, M68kError};

use super::super::{DecodedInstruction, EffectiveAddress, OperandSize};

pub(crate) fn decode<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Option<Result<DecodedInstruction, M68kError>>
where
    T: M68kDebugProbe,
{
    match opcode {
        _ if (opcode & 0xf0f8) == 0x50c8 => {
            Some(
                cpu.fetch_extension_word(bus)
                    .map(|word| DecodedInstruction::Dbcc {
                        condition: ((opcode >> 8) & 0x0f) as u8,
                        register: (opcode & 0x07) as usize,
                        displacement: word as i16,
                    }),
            )
        }
        _ if (opcode & 0xf0c0) == 0x50c0 => Some(Ok(decode_scc(cpu, bus, opcode))),
        _ if (opcode & 0xff00) == 0x6000 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bra),
        ),
        _ if (opcode & 0xff00) == 0x6100 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bsr),
        ),
        _ if (opcode & 0xff00) == 0x6200 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bhi),
        ),
        _ if (opcode & 0xff00) == 0x6300 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bls),
        ),
        _ if (opcode & 0xff00) == 0x6400 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bcc),
        ),
        _ if (opcode & 0xff00) == 0x6500 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bcs),
        ),
        _ if (opcode & 0xff00) == 0x6700 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Beq),
        ),
        _ if (opcode & 0xff00) == 0x6600 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bne),
        ),
        _ if (opcode & 0xff00) == 0x6800 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bvc),
        ),
        _ if (opcode & 0xff00) == 0x6900 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bvs),
        ),
        _ if (opcode & 0xff00) == 0x6a00 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bpl),
        ),
        _ if (opcode & 0xff00) == 0x6b00 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bmi),
        ),
        _ if (opcode & 0xff00) == 0x6f00 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Ble),
        ),
        _ if (opcode & 0xff00) == 0x6d00 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Blt),
        ),
        _ if (opcode & 0xff00) == 0x6c00 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bge),
        ),
        _ if (opcode & 0xff00) == 0x6e00 => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bgt),
        ),
        _ => None,
    }
}

fn decode_scc<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let condition = ((opcode >> 8) & 0x0f) as u8;
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;

    let dest = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Byte) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if matches!(
        dest,
        EffectiveAddress::AddrReg(_)
            | EffectiveAddress::PcDisplace(_)
            | EffectiveAddress::PcIndex(_)
            | EffectiveAddress::Immediate(_)
    ) {
        return DecodedInstruction::Illegal(opcode);
    }

    DecodedInstruction::Scc { condition, dest }
}
