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
        _ if (opcode & 0xf1c0) == 0x4180 => Some(Ok(decode_chk(cpu, bus, opcode))),
        _ if (opcode & 0xf1f0) == 0x8100 => Some(Ok(decode_sbcd(opcode))),
        _ if (opcode & 0xf130) == 0x9100 => Some(Ok(decode_subx(opcode))),
        _ if (opcode & 0xf000) == 0x9000 => Some(Ok(decode_sub_family(cpu, bus, opcode))),
        _ if (opcode & 0xf1f0) == 0xc100 => Some(Ok(decode_abcd(opcode))),
        _ if (opcode & 0xf130) == 0xd100 => Some(Ok(decode_addx(opcode))),
        _ if (opcode & 0xf000) == 0xd000 => Some(Ok(decode_add_family(cpu, bus, opcode))),
        _ if (opcode & 0xf000) == 0xc000 && matches!(((opcode >> 6) & 0x07) as u8, 3 | 7) => {
            Some(Ok(decode_mul(cpu, bus, opcode)))
        }
        _ if (opcode & 0xf000) == 0xc000
            && ((opcode >> 6) & 0x07) != 3
            && ((opcode >> 6) & 0x07) != 7 =>
        {
            Some(Ok(decode_and(cpu, bus, opcode)))
        }
        _ if (opcode & 0xf000) == 0x8000 && matches!(((opcode >> 6) & 0x07) as u8, 3 | 7) => {
            Some(Ok(decode_div(cpu, bus, opcode)))
        }
        _ if (opcode & 0xf000) == 0x8000
            && ((opcode >> 6) & 0x07) != 3
            && ((opcode >> 6) & 0x07) != 7 =>
        {
            Some(Ok(decode_or(cpu, bus, opcode)))
        }
        _ if (opcode & 0xf000) == 0x5000 => Some(Ok(decode_addq_subq(cpu, bus, opcode))),
        _ if (opcode & 0xf000) == 0xb000
            && (opcode & 0x0100) != 0
            && ((opcode >> 6) & 0x07) >= 4
            && ((opcode >> 6) & 0x07) <= 6
            && (opcode & 0x0038) != 0x0008 =>
        {
            Some(Ok(decode_eor(cpu, bus, opcode)))
        }
        _ if (opcode & 0xf000) == 0xb000 && matches!(((opcode >> 6) & 0x07) as u8, 3 | 7) => {
            Some(Ok(decode_cmpa(cpu, bus, opcode)))
        }
        _ if (opcode & 0xf138) == 0xb108 => Some(Ok(decode_cmpm(opcode))),
        _ if (opcode & 0xf000) == 0xb000
            && (opcode & 0x0100) == 0
            && ((opcode >> 6) & 0x07) <= 2 =>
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
    let dest_reg = ((opcode >> 9) & 0x07) as usize;
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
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
    DecodedInstruction::Abcd {
        source_reg: (opcode & 0x07) as usize,
        dest_reg: ((opcode >> 9) & 0x07) as usize,
        memory: (opcode & 0x0008) != 0,
    }
}

fn decode_sbcd(opcode: u16) -> DecodedInstruction {
    DecodedInstruction::Sbcd {
        source_reg: (opcode & 0x07) as usize,
        dest_reg: ((opcode >> 9) & 0x07) as usize,
        memory: (opcode & 0x0008) != 0,
    }
}

fn decode_addx(opcode: u16) -> DecodedInstruction {
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };

    DecodedInstruction::Addx {
        source_reg: (opcode & 0x07) as usize,
        dest_reg: ((opcode >> 9) & 0x07) as usize,
        size,
        memory: (opcode & 0x0008) != 0,
    }
}

fn decode_subx(opcode: u16) -> DecodedInstruction {
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };

    DecodedInstruction::Subx {
        source_reg: (opcode & 0x07) as usize,
        dest_reg: ((opcode >> 9) & 0x07) as usize,
        size,
        memory: (opcode & 0x0008) != 0,
    }
}

fn decode_sub_family<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let dest_reg = ((opcode >> 9) & 0x07) as usize;
    let opmode = ((opcode >> 6) & 0x07) as u8;
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    if opmode == 3 || opmode == 7 {
        let size = if opmode == 3 {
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
    let dest_reg = ((opcode >> 9) & 0x07) as usize;
    let opmode = ((opcode >> 6) & 0x07) as u8;
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    if opmode == 3 || opmode == 7 {
        let size = if opmode == 3 {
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
    let dest_reg = ((opcode >> 9) & 0x07) as usize;
    let opmode = ((opcode >> 6) & 0x07) as u8;
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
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
    let dest_reg = ((opcode >> 9) & 0x07) as usize;
    let opmode = ((opcode >> 6) & 0x07) as u8;
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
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
    let imm = ((opcode >> 9) & 0x07) as u32;
    let value = if imm == 0 { 8 } else { imm };
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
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

    if (opcode & 0x0100) == 0 {
        DecodedInstruction::AddqImmediate { value, dest, size }
    } else {
        DecodedInstruction::SubqImmediate { value, dest, size }
    }
}

fn decode_eor<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let source_reg = ((opcode >> 9) & 0x07) as usize;
    let opmode = ((opcode >> 6) & 0x07) as u8;
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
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
    let dest_reg = ((opcode >> 9) & 0x07) as usize;
    let opmode = ((opcode >> 6) & 0x07) as u8;
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    let size = match opmode {
        3 => OperandSize::Word,
        7 => OperandSize::Long,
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
    let dest_reg = ((opcode >> 9) & 0x07) as usize;
    let source_reg = (opcode & 0x07) as usize;
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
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
    let dest_reg = ((opcode >> 9) & 0x07) as usize;
    let opmode = ((opcode >> 6) & 0x07) as u8;
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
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
