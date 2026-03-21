use crate::{M68k, M68kBus, M68kDebugProbe, M68kError};

use crate::emulator::instructions::BitOperation;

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
        _ if (opcode & 0xf138) == 0x0108 => None,
        _ if (opcode & 0xf100) == 0x0100 => Some(Ok(decode_dynamic_bit_op(cpu, bus, opcode))),
        _ => None,
    }
}

fn decode_dynamic_bit_op<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let operation = match (opcode >> 6) & 0x03 {
        0 => BitOperation::Test,
        1 => BitOperation::Change,
        2 => BitOperation::Clear,
        3 => BitOperation::Set,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let bit_reg = ((opcode >> 9) & 0x07) as usize;
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    let dest = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Byte) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if matches!(
        dest,
        EffectiveAddress::AddrReg(_) | EffectiveAddress::Immediate(_)
    ) {
        return DecodedInstruction::Illegal(opcode);
    }
    if !matches!(operation, BitOperation::Test)
        && matches!(
            dest,
            EffectiveAddress::PcDisplace(_) | EffectiveAddress::PcIndex(_)
        )
    {
        return DecodedInstruction::Illegal(opcode);
    }

    DecodedInstruction::BitOpDynamicEa {
        operation,
        bit_reg,
        dest,
    }
}
