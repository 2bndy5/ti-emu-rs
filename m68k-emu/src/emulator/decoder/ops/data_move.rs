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
        _ if (opcode & 0xf100) == 0x7000 => Some(Ok(DecodedInstruction::Moveq {
            value: (opcode & 0x00ff) as u8,
            register: ((opcode >> 9) & 0x07) as usize,
        })),
        _ if ((opcode & 0xf000) == 0x1000
            || (opcode & 0xf000) == 0x2000
            || (opcode & 0xf000) == 0x3000)
            && ((opcode >> 6) & 0x07) == 0
            && ((opcode >> 3) & 0x07) == 0 =>
        {
            Some(Ok(decode_move_reg_reg(opcode)))
        }
        _ if (opcode & 0xf000) == 0x1000
            || (opcode & 0xf000) == 0x2000
            || (opcode & 0xf000) == 0x3000 =>
        {
            Some(Ok(decode_move_ea_ea(cpu, bus, opcode)))
        }
        _ => None,
    }
}

fn decode_move_reg_reg(opcode: u16) -> DecodedInstruction {
    let size = match (opcode >> 12) & 0x03 {
        0x1 => OperandSize::Byte,
        0x3 => OperandSize::Word,
        0x2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let dest_reg = ((opcode >> 9) & 0x07) as usize;
    let source_reg = (opcode & 0x07) as usize;
    DecodedInstruction::MoveRegReg {
        source_reg,
        dest_reg,
        size,
    }
}

fn decode_move_ea_ea<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let size = match (opcode >> 12) & 0x0f {
        0x1 => OperandSize::Byte,
        0x3 => OperandSize::Word,
        0x2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let src_mode = ((opcode >> 3) & 0x07) as u8;
    let src_reg = (opcode & 0x07) as u8;
    let dst_mode = ((opcode >> 6) & 0x07) as u8;
    let dst_reg = ((opcode >> 9) & 0x07) as u8;

    let source = match cpu.decode_ea_field(bus, src_mode, src_reg, size) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };
    let dest = match cpu.decode_ea_field(bus, dst_mode, dst_reg, size) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if size == OperandSize::Byte
        && (matches!(source, EffectiveAddress::AddrReg(_))
            || matches!(dest, EffectiveAddress::AddrReg(_)))
    {
        return DecodedInstruction::Illegal(opcode);
    }

    if matches!(
        dest,
        EffectiveAddress::PcDisplace(_)
            | EffectiveAddress::PcIndex(_)
            | EffectiveAddress::Immediate(_)
    ) {
        return DecodedInstruction::Illegal(opcode);
    }

    DecodedInstruction::MoveEaEa { source, dest, size }
}
