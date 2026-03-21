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
        _ if (opcode & 0xf138) == 0x0108 => Some(decode_movep(cpu, bus, opcode)),
        _ if (opcode & 0xffc0) == 0x4880
            || (opcode & 0xffc0) == 0x48c0
            || (opcode & 0xffc0) == 0x4c80
            || (opcode & 0xffc0) == 0x4cc0 =>
        {
            Some(decode_movem(cpu, bus, opcode))
        }
        _ if (opcode & 0xf1f8) == 0xc140 => Some(Ok(decode_exg_data_regs(opcode))),
        _ if (opcode & 0xf1f8) == 0xc148 => Some(Ok(decode_exg_addr_regs(opcode))),
        _ if (opcode & 0xf1f8) == 0xc188 => Some(Ok(decode_exg_data_addr_regs(opcode))),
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

fn decode_movep<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let data_reg = ((opcode >> 9) & 0x07) as usize;
    let addr_reg = (opcode & 0x07) as usize;
    let displacement = cpu.fetch_extension_word(bus)? as i16;
    let opmode = (opcode >> 6) & 0x03;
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
    let size = if (opcode & 0x0040) != 0 {
        OperandSize::Long
    } else {
        OperandSize::Word
    };
    let memory_to_registers = (opcode & 0x0400) != 0;
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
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
    DecodedInstruction::ExgDataRegs {
        first_reg: ((opcode >> 9) & 0x07) as usize,
        second_reg: (opcode & 0x07) as usize,
    }
}

fn decode_exg_addr_regs(opcode: u16) -> DecodedInstruction {
    DecodedInstruction::ExgAddrRegs {
        first_reg: ((opcode >> 9) & 0x07) as usize,
        second_reg: (opcode & 0x07) as usize,
    }
}

fn decode_exg_data_addr_regs(opcode: u16) -> DecodedInstruction {
    DecodedInstruction::ExgDataAddrRegs {
        data_reg: ((opcode >> 9) & 0x07) as usize,
        addr_reg: (opcode & 0x07) as usize,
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
