use crate::{M68k, M68kBus, M68kDebugProbe, M68kError};

use crate::emulator::instructions::BitOperation;

use super::super::{DecodedInstruction, EffectiveAddress, OperandSize};
use super::{OpcodeWord, opcode_matches};

const MOVEP_MASK: u16 = 0xf138;
const MOVEP_PATTERN: u16 = 0x0108;
const DYNAMIC_BIT_OP_MASK: u16 = 0xf100;
const DYNAMIC_BIT_OP_PATTERN: u16 = 0x0100;

pub(crate) fn decode<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Option<Result<DecodedInstruction, M68kError>>
where
    T: M68kDebugProbe,
{
    match opcode {
        _ if opcode_matches(opcode, MOVEP_MASK, MOVEP_PATTERN) => None,
        _ if opcode_matches(opcode, DYNAMIC_BIT_OP_MASK, DYNAMIC_BIT_OP_PATTERN) => {
            Some(Ok(decode_dynamic_bit_op(cpu, bus, opcode)))
        }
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
    let op = OpcodeWord::from_bits(opcode);
    let operation = match op.size_code() {
        0 => BitOperation::Test,
        1 => BitOperation::Change,
        2 => BitOperation::Clear,
        3 => BitOperation::Set,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let bit_reg = op.x_reg() as usize;
    let mode = op.mode();
    let reg = op.reg();
    let dest = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Byte) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if matches!(dest, EffectiveAddress::AddrReg(_)) {
        return DecodedInstruction::Illegal(opcode);
    }
    if !matches!(operation, BitOperation::Test)
        && matches!(
            dest,
            EffectiveAddress::PcDisplace(_)
                | EffectiveAddress::PcIndex(_)
                | EffectiveAddress::Immediate(_)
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
