use crate::{M68k, M68kBus, M68kDebugProbe, M68kError};

use super::super::{DecodedInstruction, EffectiveAddress, OperandSize};
use super::{
    DIRECTION_BIT, OpcodeWord, QUICK_IMMEDIATE_EIGHT, REGISTER_MEMORY_FORM_BIT,
    decode_standard_size, opcode_matches,
};

const CHK_MASK: u16 = 0xf1c0;
const CHK_PATTERN: u16 = 0x4180;
const SBCD_MASK: u16 = 0xf1f0;
const SBCD_PATTERN: u16 = 0x8100;
const SUBX_MASK: u16 = 0xf130;
const SUBX_PATTERN: u16 = 0x9100;
const SUB_PRIMARY_MASK: u16 = 0xf000;
const SUB_PRIMARY_PATTERN: u16 = 0x9000;
const ABCD_MASK: u16 = 0xf1f0;
const ABCD_PATTERN: u16 = 0xc100;
const ADDX_MASK: u16 = 0xf130;
const ADDX_PATTERN: u16 = 0xd100;
const ADD_PRIMARY_MASK: u16 = 0xf000;
const ADD_PRIMARY_PATTERN: u16 = 0xd000;
const MUL_AND_PRIMARY_MASK: u16 = 0xf000;
const MUL_AND_PRIMARY_PATTERN: u16 = 0xc000;
const DIV_OR_PRIMARY_MASK: u16 = 0xf000;
const DIV_OR_PRIMARY_PATTERN: u16 = 0x8000;
const ADDQ_SUBQ_PRIMARY_MASK: u16 = 0xf000;
const ADDQ_SUBQ_PRIMARY_PATTERN: u16 = 0x5000;
const CMP_PRIMARY_MASK: u16 = 0xf000;
const CMP_PRIMARY_PATTERN: u16 = 0xb000;
const EOR_DIRECTION_BIT: u16 = 0x0100;
const EOR_DEST_MODE_MASK: u16 = 0x0038;
const EOR_ADDR_REG_DEST_PATTERN: u16 = 0x0008;
const CMPM_MASK: u16 = 0xf138;
const CMPM_PATTERN: u16 = 0xb108;
const ADDRESS_OPMODE_WORD: u8 = 3;
const ADDRESS_OPMODE_LONG: u8 = 7;
const EA_DEST_OPMODE_BYTE: u8 = 4;
const EA_DEST_OPMODE_WORD: u8 = 5;
const EA_DEST_OPMODE_LONG: u8 = 6;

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
        _ if opcode_matches(opcode, CHK_MASK, CHK_PATTERN) => {
            Some(Ok(decode_chk(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, SBCD_MASK, SBCD_PATTERN) => Some(Ok(decode_sbcd(opcode))),
        _ if opcode_matches(opcode, SUBX_MASK, SUBX_PATTERN) && (4..=6).contains(&op.op_mode()) => {
            Some(Ok(decode_subx(opcode)))
        }
        _ if opcode_matches(opcode, SUB_PRIMARY_MASK, SUB_PRIMARY_PATTERN) => {
            Some(Ok(decode_sub_family(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, ABCD_MASK, ABCD_PATTERN) => Some(Ok(decode_abcd(opcode))),
        _ if opcode_matches(opcode, ADDX_MASK, ADDX_PATTERN) && (4..=6).contains(&op.op_mode()) => {
            Some(Ok(decode_addx(opcode)))
        }
        _ if opcode_matches(opcode, ADD_PRIMARY_MASK, ADD_PRIMARY_PATTERN) => {
            Some(Ok(decode_add_family(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, MUL_AND_PRIMARY_MASK, MUL_AND_PRIMARY_PATTERN)
            && matches!(op.op_mode(), 3 | 7) =>
        {
            Some(Ok(decode_mul(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, MUL_AND_PRIMARY_MASK, MUL_AND_PRIMARY_PATTERN)
            && !matches!(op.op_mode(), 3 | 7) =>
        {
            Some(Ok(decode_and(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, DIV_OR_PRIMARY_MASK, DIV_OR_PRIMARY_PATTERN)
            && matches!(op.op_mode(), 3 | 7) =>
        {
            Some(Ok(decode_div(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, DIV_OR_PRIMARY_MASK, DIV_OR_PRIMARY_PATTERN)
            && !matches!(op.op_mode(), 3 | 7) =>
        {
            Some(Ok(decode_or(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, ADDQ_SUBQ_PRIMARY_MASK, ADDQ_SUBQ_PRIMARY_PATTERN) => {
            Some(Ok(decode_addq_subq(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, CMP_PRIMARY_MASK, CMP_PRIMARY_PATTERN)
            && (opcode & EOR_DIRECTION_BIT) != 0
            && (4..=6).contains(&op.op_mode())
            && (opcode & EOR_DEST_MODE_MASK) != EOR_ADDR_REG_DEST_PATTERN =>
        {
            Some(Ok(decode_eor(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, CMP_PRIMARY_MASK, CMP_PRIMARY_PATTERN)
            && matches!(op.op_mode(), 3 | 7) =>
        {
            Some(Ok(decode_cmpa(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, CMPM_MASK, CMPM_PATTERN) => Some(Ok(decode_cmpm(opcode))),
        _ if opcode_matches(opcode, CMP_PRIMARY_MASK, CMP_PRIMARY_PATTERN)
            && (opcode & EOR_DIRECTION_BIT) == 0
            && op.op_mode() <= 2 =>
        {
            Some(Ok(decode_cmp(cpu, bus, opcode)))
        }
        _ => None,
    }
}

fn decode_chk<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let dest_reg = op.x_reg() as usize;
    let mode = op.mode();
    let reg = op.reg();
    let source = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Word) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if matches!(source, EffectiveAddress::AddrReg(_)) {
        return DecodedInstruction::Illegal(opcode);
    }

    DecodedInstruction::ChkEaToDn { source, dest_reg }
}

fn decode_abcd(opcode: u16) -> DecodedInstruction {
    let op = OpcodeWord::from_bits(opcode);
    DecodedInstruction::Abcd {
        source_reg: op.reg() as usize,
        dest_reg: op.x_reg() as usize,
        memory: (opcode & REGISTER_MEMORY_FORM_BIT) != 0,
    }
}

fn decode_sbcd(opcode: u16) -> DecodedInstruction {
    let op = OpcodeWord::from_bits(opcode);
    DecodedInstruction::Sbcd {
        source_reg: op.reg() as usize,
        dest_reg: op.x_reg() as usize,
        memory: (opcode & REGISTER_MEMORY_FORM_BIT) != 0,
    }
}

fn decode_addx(opcode: u16) -> DecodedInstruction {
    let op = OpcodeWord::from_bits(opcode);
    let size = match decode_standard_size(op.size_code()) {
        Some(size) => size,
        None => return DecodedInstruction::Illegal(opcode),
    };

    DecodedInstruction::Addx {
        source_reg: op.reg() as usize,
        dest_reg: op.x_reg() as usize,
        size,
        memory: (opcode & REGISTER_MEMORY_FORM_BIT) != 0,
    }
}

fn decode_subx(opcode: u16) -> DecodedInstruction {
    let op = OpcodeWord::from_bits(opcode);
    let size = match decode_standard_size(op.size_code()) {
        Some(size) => size,
        None => return DecodedInstruction::Illegal(opcode),
    };

    DecodedInstruction::Subx {
        source_reg: op.reg() as usize,
        dest_reg: op.x_reg() as usize,
        size,
        memory: (opcode & REGISTER_MEMORY_FORM_BIT) != 0,
    }
}

fn decode_sub_family<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let dest_reg = op.x_reg() as usize;
    let opmode = op.op_mode();
    let mode = op.mode();
    let reg = op.reg();
    if opmode == ADDRESS_OPMODE_WORD || opmode == ADDRESS_OPMODE_LONG {
        let size = if opmode == ADDRESS_OPMODE_WORD {
            OperandSize::Word
        } else {
            OperandSize::Long
        };
        let source = match cpu.decode_ea_field(bus, mode, reg, size) {
            Ok(ea) => ea,
            Err(_) => return DecodedInstruction::Illegal(opcode),
        };
        return DecodedInstruction::SubaEaToAn {
            source,
            dest_reg,
            size,
        };
    }
    if (4..=6).contains(&opmode) {
        let size = match opmode {
            EA_DEST_OPMODE_BYTE => OperandSize::Byte,
            EA_DEST_OPMODE_WORD => OperandSize::Word,
            EA_DEST_OPMODE_LONG => OperandSize::Long,
            _ => return DecodedInstruction::Illegal(opcode),
        };
        let dest = match cpu.decode_ea_field(bus, mode, reg, size) {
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

        if let EffectiveAddress::DataReg(actual_dest_reg) = dest {
            return DecodedInstruction::SubRegReg {
                source_reg: dest_reg,
                dest_reg: actual_dest_reg,
                size,
            };
        }

        return DecodedInstruction::SubDnToEa {
            source_reg: dest_reg,
            dest,
            size,
        };
    }
    let size = match decode_standard_size(opmode) {
        Some(size) => size,
        None => return DecodedInstruction::Illegal(opcode),
    };
    let source = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if size == OperandSize::Byte && matches!(source, EffectiveAddress::AddrReg(_)) {
        return DecodedInstruction::Illegal(opcode);
    }

    if let EffectiveAddress::DataReg(source_reg) = source {
        DecodedInstruction::SubRegReg {
            source_reg,
            dest_reg,
            size,
        }
    } else {
        DecodedInstruction::SubEaToDn {
            source,
            dest_reg,
            size,
        }
    }
}

fn decode_add_family<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let dest_reg = op.x_reg() as usize;
    let opmode = op.op_mode();
    let mode = op.mode();
    let reg = op.reg();
    if opmode == ADDRESS_OPMODE_WORD || opmode == ADDRESS_OPMODE_LONG {
        let size = if opmode == ADDRESS_OPMODE_WORD {
            OperandSize::Word
        } else {
            OperandSize::Long
        };
        let source = match cpu.decode_ea_field(bus, mode, reg, size) {
            Ok(ea) => ea,
            Err(_) => return DecodedInstruction::Illegal(opcode),
        };
        return DecodedInstruction::AddaEaToAn {
            source,
            dest_reg,
            size,
        };
    }
    if (4..=6).contains(&opmode) {
        let size = match opmode {
            EA_DEST_OPMODE_BYTE => OperandSize::Byte,
            EA_DEST_OPMODE_WORD => OperandSize::Word,
            EA_DEST_OPMODE_LONG => OperandSize::Long,
            _ => return DecodedInstruction::Illegal(opcode),
        };
        let dest = match cpu.decode_ea_field(bus, mode, reg, size) {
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

        if let EffectiveAddress::DataReg(actual_dest_reg) = dest {
            return DecodedInstruction::AddRegReg {
                source_reg: dest_reg,
                dest_reg: actual_dest_reg,
                size,
            };
        }

        return DecodedInstruction::AddDnToEa {
            source_reg: dest_reg,
            dest,
            size,
        };
    }
    let size = match decode_standard_size(opmode) {
        Some(size) => size,
        None => return DecodedInstruction::Illegal(opcode),
    };
    let source = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if size == OperandSize::Byte && matches!(source, EffectiveAddress::AddrReg(_)) {
        return DecodedInstruction::Illegal(opcode);
    }

    if let EffectiveAddress::DataReg(source_reg) = source {
        DecodedInstruction::AddRegReg {
            source_reg,
            dest_reg,
            size,
        }
    } else {
        DecodedInstruction::AddEaToDn {
            source,
            dest_reg,
            size,
        }
    }
}

fn decode_mul<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let dest_reg = op.x_reg() as usize;
    let opmode = op.op_mode();
    let mode = op.mode();
    let reg = op.reg();
    let source = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Word) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if matches!(source, EffectiveAddress::AddrReg(_)) {
        return DecodedInstruction::Illegal(opcode);
    }

    match opmode {
        3 => DecodedInstruction::MuluEaToDn { source, dest_reg },
        7 => DecodedInstruction::MulsEaToDn { source, dest_reg },
        _ => DecodedInstruction::Illegal(opcode),
    }
}

fn decode_and<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let dest_reg = op.x_reg() as usize;
    let opmode = op.op_mode();
    let mode = op.mode();
    let reg = op.reg();

    if (4..=6).contains(&opmode) {
        let size = match opmode {
            4 => OperandSize::Byte,
            5 => OperandSize::Word,
            6 => OperandSize::Long,
            _ => return DecodedInstruction::Illegal(opcode),
        };
        let dest = match cpu.decode_ea_field(bus, mode, reg, size) {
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

        if let EffectiveAddress::DataReg(actual_dest_reg) = dest {
            return DecodedInstruction::AndRegReg {
                source_reg: dest_reg,
                dest_reg: actual_dest_reg,
                size,
            };
        }

        return DecodedInstruction::AndDnToEa {
            source_reg: dest_reg,
            dest,
            size,
        };
    }

    let size = match opmode {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let source = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if size == OperandSize::Byte && matches!(source, EffectiveAddress::AddrReg(_)) {
        return DecodedInstruction::Illegal(opcode);
    }

    if let EffectiveAddress::DataReg(source_reg) = source {
        DecodedInstruction::AndRegReg {
            source_reg,
            dest_reg,
            size,
        }
    } else {
        DecodedInstruction::AndEaToDn {
            source,
            dest_reg,
            size,
        }
    }
}

fn decode_div<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let dest_reg = op.x_reg() as usize;
    let opmode = op.op_mode();
    let mode = op.mode();
    let reg = op.reg();
    let source = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Word) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if matches!(source, EffectiveAddress::AddrReg(_)) {
        return DecodedInstruction::Illegal(opcode);
    }

    match opmode {
        3 => DecodedInstruction::DivuEaToDn { source, dest_reg },
        7 => DecodedInstruction::DivsEaToDn { source, dest_reg },
        _ => DecodedInstruction::Illegal(opcode),
    }
}

fn decode_or<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let dest_reg = ((opcode >> 9) & 0x07) as usize;
    let opmode = ((opcode >> 6) & 0x07) as u8;
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;

    if (4..=6).contains(&opmode) {
        let size = match opmode {
            4 => OperandSize::Byte,
            5 => OperandSize::Word,
            6 => OperandSize::Long,
            _ => return DecodedInstruction::Illegal(opcode),
        };
        let dest = match cpu.decode_ea_field(bus, mode, reg, size) {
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

        if let EffectiveAddress::DataReg(actual_dest_reg) = dest {
            return DecodedInstruction::OrRegReg {
                source_reg: dest_reg,
                dest_reg: actual_dest_reg,
                size,
            };
        }

        return DecodedInstruction::OrDnToEa {
            source_reg: dest_reg,
            dest,
            size,
        };
    }

    let size = match opmode {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let source = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if size == OperandSize::Byte && matches!(source, EffectiveAddress::AddrReg(_)) {
        return DecodedInstruction::Illegal(opcode);
    }

    if let EffectiveAddress::DataReg(source_reg) = source {
        DecodedInstruction::OrRegReg {
            source_reg,
            dest_reg,
            size,
        }
    } else {
        DecodedInstruction::OrEaToDn {
            source,
            dest_reg,
            size,
        }
    }
}

fn decode_addq_subq<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let imm = op.x_reg() as u32;
    let value = if imm == 0 { QUICK_IMMEDIATE_EIGHT } else { imm };
    let size = match decode_standard_size(op.size_code()) {
        Some(size) => size,
        None => return DecodedInstruction::Illegal(opcode),
    };
    let mode = op.mode();
    let reg = op.reg();
    let dest = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if size == OperandSize::Byte && matches!(dest, EffectiveAddress::AddrReg(_)) {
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

    if (opcode & DIRECTION_BIT) == 0 {
        DecodedInstruction::AddqImmediate { value, dest, size }
    } else {
        DecodedInstruction::SubqImmediate { value, dest, size }
    }
}

fn decode_eor<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let source_reg = op.x_reg() as usize;
    let opmode = op.op_mode();
    let mode = op.mode();
    let reg = op.reg();
    let size = match opmode {
        EA_DEST_OPMODE_BYTE => OperandSize::Byte,
        EA_DEST_OPMODE_WORD => OperandSize::Word,
        EA_DEST_OPMODE_LONG => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let dest = match cpu.decode_ea_field(bus, mode, reg, size) {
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

    if let EffectiveAddress::DataReg(dest_reg) = dest {
        DecodedInstruction::EorRegReg {
            source_reg,
            dest_reg,
            size,
        }
    } else {
        DecodedInstruction::EorDnToEa {
            source_reg,
            dest,
            size,
        }
    }
}

fn decode_cmpa<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let dest_reg = op.x_reg() as usize;
    let opmode = op.op_mode();
    let mode = op.mode();
    let reg = op.reg();
    let size = match opmode {
        ADDRESS_OPMODE_WORD => OperandSize::Word,
        ADDRESS_OPMODE_LONG => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let source = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    DecodedInstruction::Cmpa {
        source,
        dest_reg,
        size,
    }
}

fn decode_cmpm(opcode: u16) -> DecodedInstruction {
    let op = OpcodeWord::from_bits(opcode);
    let dest_reg = op.x_reg() as usize;
    let source_reg = op.reg() as usize;
    let size = match decode_standard_size(op.size_code()) {
        Some(size) => size,
        None => return DecodedInstruction::Illegal(opcode),
    };
    DecodedInstruction::Cmpm {
        source_reg,
        dest_reg,
        size,
    }
}

fn decode_cmp<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let dest_reg = op.x_reg() as usize;
    let opmode = op.op_mode();
    let mode = op.mode();
    let reg = op.reg();
    let size = match opmode {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let source = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if size == OperandSize::Byte && matches!(source, EffectiveAddress::AddrReg(_)) {
        return DecodedInstruction::Illegal(opcode);
    }

    if let EffectiveAddress::DataReg(source_reg) = source {
        DecodedInstruction::CmpRegReg {
            source_reg,
            dest_reg,
            size,
        }
    } else {
        DecodedInstruction::CmpEaToDn {
            source,
            dest_reg,
            size,
        }
    }
}
