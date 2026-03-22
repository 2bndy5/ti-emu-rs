use crate::{M68k, M68kBus, M68kDebugProbe, M68kError};

use super::super::{DecodedInstruction, EffectiveAddress, OperandSize};
use super::{
    EA_MODE_DATA_REGISTER, LOW_BYTE_MASK, MOVEM_LONG_SIZE_BIT, MOVEM_MEMORY_TO_REGISTER_BIT,
    OpcodeWord, opcode_matches,
};

const MOVEP_MASK: u16 = 0xf138;
const MOVEP_PATTERN: u16 = 0x0108;
const MOVEM_WORD_TO_MEMORY_MASK: u16 = 0xffc0;
const MOVEM_WORD_TO_MEMORY_PATTERN: u16 = 0x4880;
const MOVEM_LONG_TO_MEMORY_PATTERN: u16 = 0x48c0;
const MOVEM_WORD_FROM_MEMORY_PATTERN: u16 = 0x4c80;
const MOVEM_LONG_FROM_MEMORY_PATTERN: u16 = 0x4cc0;
const EXG_DATA_MASK: u16 = 0xf1f8;
const EXG_DATA_PATTERN: u16 = 0xc140;
const EXG_ADDR_PATTERN: u16 = 0xc148;
const EXG_DATA_ADDR_PATTERN: u16 = 0xc188;
const MOVEQ_MASK: u16 = 0xf100;
const MOVEQ_PATTERN: u16 = 0x7000;
const MOVE_PRIMARY_MASK: u16 = 0xf000;
const MOVE_BYTE_PRIMARY: u16 = 0x1000;
const MOVE_LONG_PRIMARY: u16 = 0x2000;
const MOVE_WORD_PRIMARY: u16 = 0x3000;

pub(crate) fn decode<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Option<Result<DecodedInstruction, M68kError>>
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    match opcode {
        _ if opcode_matches(opcode, MOVEP_MASK, MOVEP_PATTERN) => {
            Some(decode_movep(cpu, bus, opcode))
        }
        _ if opcode_matches(
            opcode,
            MOVEM_WORD_TO_MEMORY_MASK,
            MOVEM_WORD_TO_MEMORY_PATTERN,
        ) || opcode_matches(
            opcode,
            MOVEM_WORD_TO_MEMORY_MASK,
            MOVEM_LONG_TO_MEMORY_PATTERN,
        ) || opcode_matches(
            opcode,
            MOVEM_WORD_TO_MEMORY_MASK,
            MOVEM_WORD_FROM_MEMORY_PATTERN,
        ) || opcode_matches(
            opcode,
            MOVEM_WORD_TO_MEMORY_MASK,
            MOVEM_LONG_FROM_MEMORY_PATTERN,
        ) =>
        {
            Some(decode_movem(cpu, bus, opcode))
        }
        _ if opcode_matches(opcode, EXG_DATA_MASK, EXG_DATA_PATTERN) => {
            Some(Ok(decode_exg_data_regs(opcode)))
        }
        _ if opcode_matches(opcode, EXG_DATA_MASK, EXG_ADDR_PATTERN) => {
            Some(Ok(decode_exg_addr_regs(opcode)))
        }
        _ if opcode_matches(opcode, EXG_DATA_MASK, EXG_DATA_ADDR_PATTERN) => {
            Some(Ok(decode_exg_data_addr_regs(opcode)))
        }
        _ if opcode_matches(opcode, MOVEQ_MASK, MOVEQ_PATTERN) => {
            Some(Ok(DecodedInstruction::Moveq {
                value: (opcode & LOW_BYTE_MASK) as u8,
                register: op.x_reg() as usize,
            }))
        }
        _ if is_move_primary(opcode)
            && op.op_mode() == EA_MODE_DATA_REGISTER
            && op.mode() == EA_MODE_DATA_REGISTER =>
        {
            Some(Ok(decode_move_reg_reg(opcode)))
        }
        _ if is_move_primary(opcode) => Some(Ok(decode_move_ea_ea(cpu, bus, opcode))),
        _ => None,
    }
}

fn decode_movep<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let data_reg = op.x_reg() as usize;
    let addr_reg = op.reg() as usize;
    let displacement = cpu.fetch_extension_word(bus)? as i16;
    let opmode = op.size_code();
    let (size, memory_to_register) = match opmode {
        0 => (OperandSize::Word, true),
        1 => (OperandSize::Long, true),
        2 => (OperandSize::Word, false),
        3 => (OperandSize::Long, false),
        _ => return Ok(DecodedInstruction::Illegal(opcode)),
    };

    Ok(DecodedInstruction::Movep {
        data_reg,
        addr_reg,
        displacement,
        size,
        memory_to_register,
    })
}

fn decode_movem<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let size = if (opcode & MOVEM_LONG_SIZE_BIT) != 0 {
        OperandSize::Long
    } else {
        OperandSize::Word
    };
    let memory_to_registers = (opcode & MOVEM_MEMORY_TO_REGISTER_BIT) != 0;
    let op = OpcodeWord::from_bits(opcode);
    let mode = op.mode();
    let reg = op.reg();
    let mask = cpu.fetch_extension_word(bus)?;

    let ea = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return Ok(DecodedInstruction::Illegal(opcode)),
    };

    if memory_to_registers {
        if matches!(
            ea,
            EffectiveAddress::DataReg(_)
                | EffectiveAddress::AddrReg(_)
                | EffectiveAddress::AddrPreDec(_)
                | EffectiveAddress::Immediate(_)
        ) {
            return Ok(DecodedInstruction::Illegal(opcode));
        }
        Ok(DecodedInstruction::MovemEaToReg {
            mask,
            source: ea,
            size,
        })
    } else {
        if matches!(
            ea,
            EffectiveAddress::DataReg(_)
                | EffectiveAddress::AddrReg(_)
                | EffectiveAddress::AddrPostInc(_)
                | EffectiveAddress::PcDisplace(_)
                | EffectiveAddress::PcIndex(_)
                | EffectiveAddress::Immediate(_)
        ) {
            return Ok(DecodedInstruction::Illegal(opcode));
        }
        Ok(DecodedInstruction::MovemRegToEa {
            mask,
            dest: ea,
            size,
        })
    }
}

fn decode_exg_data_regs(opcode: u16) -> DecodedInstruction {
    let op = OpcodeWord::from_bits(opcode);
    DecodedInstruction::ExgDataRegs {
        first_reg: op.x_reg() as usize,
        second_reg: op.reg() as usize,
    }
}

fn decode_exg_addr_regs(opcode: u16) -> DecodedInstruction {
    let op = OpcodeWord::from_bits(opcode);
    DecodedInstruction::ExgAddrRegs {
        first_reg: op.x_reg() as usize,
        second_reg: op.reg() as usize,
    }
}

fn decode_exg_data_addr_regs(opcode: u16) -> DecodedInstruction {
    let op = OpcodeWord::from_bits(opcode);
    DecodedInstruction::ExgDataAddrRegs {
        data_reg: op.x_reg() as usize,
        addr_reg: op.reg() as usize,
    }
}

fn decode_move_reg_reg(opcode: u16) -> DecodedInstruction {
    let op = OpcodeWord::from_bits(opcode);
    let size = match decode_move_size(op) {
        Some(size) => size,
        None => return DecodedInstruction::Illegal(opcode),
    };
    let dest_reg = op.x_reg() as usize;
    let source_reg = op.reg() as usize;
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
    let op = OpcodeWord::from_bits(opcode);
    let size = match decode_move_size(op) {
        Some(size) => size,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let src_mode = op.mode();
    let src_reg = op.reg();
    let dst_mode = op.op_mode();
    let dst_reg = op.x_reg();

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

fn decode_move_size(opcode: OpcodeWord) -> Option<OperandSize> {
    match opcode.primary() {
        0x1 => Some(OperandSize::Byte),
        0x3 => Some(OperandSize::Word),
        0x2 => Some(OperandSize::Long),
        _ => None,
    }
}

fn is_move_primary(opcode: u16) -> bool {
    opcode_matches(opcode, MOVE_PRIMARY_MASK, MOVE_BYTE_PRIMARY)
        || opcode_matches(opcode, MOVE_PRIMARY_MASK, MOVE_LONG_PRIMARY)
        || opcode_matches(opcode, MOVE_PRIMARY_MASK, MOVE_WORD_PRIMARY)
}
