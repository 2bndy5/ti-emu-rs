use crate::emulator::instructions::{ShiftCount, ShiftKind};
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
        0x4e71 => Some(Ok(DecodedInstruction::Nop)),
        0x4e70 => Some(Ok(DecodedInstruction::Reset)),
        0x4e75 => Some(Ok(DecodedInstruction::Rts)),
        0x4e73 => Some(Ok(DecodedInstruction::Rte)),
        0x4e77 => Some(Ok(DecodedInstruction::Rtr)),
        0x4e76 => Some(Ok(DecodedInstruction::Trapv)),
        _ if (opcode & 0xffc0) == 0x4e80 => Some(Ok(decode_jsr(cpu, bus, opcode))),
        _ if (opcode & 0xfff8) == 0x4e50 => Some(decode_link(cpu, bus, opcode)),
        _ if (opcode & 0xfff8) == 0x4e58 => Some(Ok(DecodedInstruction::Unlk {
            register: (opcode & 0x07) as usize,
        })),
        _ if (opcode & 0xfff0) == 0x4e60 => Some(Ok(decode_move_usp(opcode))),
        _ if (opcode & 0xffc0) == 0x4ec0 => Some(Ok(decode_jmp(cpu, bus, opcode))),
        0x4afc => Some(Ok(DecodedInstruction::Illegal(opcode))),
        0x46fc => Some(
            cpu.fetch_extension_word(bus)
                .map(DecodedInstruction::MoveWordImmediateToSr),
        ),
        0x4e72 => Some(cpu.fetch_extension_word(bus).map(DecodedInstruction::Stop)),
        0x4239 => Some(
            cpu.fetch_extension_long(bus)
                .map(DecodedInstruction::ClrByteEa),
        ),
        _ if (opcode & 0xffc0) == 0x40c0 => Some(Ok(decode_move_sr_to_ea(cpu, bus, opcode))),
        _ if (opcode & 0xffc0) == 0x44c0 => Some(Ok(decode_move_ea_to_ccr(cpu, bus, opcode))),
        _ if (opcode & 0xffc0) == 0x46c0 => Some(Ok(decode_move_ea_to_sr(cpu, bus, opcode))),
        _ if (opcode & 0xffc0) == 0x4ac0 => Some(Ok(decode_tas(cpu, bus, opcode))),
        _ if (opcode & 0xff00) == 0x4a00 => Some(Ok(decode_tst(cpu, bus, opcode))),
        _ if (opcode & 0xffb8) == 0x4880 => Some(Ok(decode_ext(opcode))),
        _ if (opcode & 0xffc0) == 0x4800 => Some(Ok(decode_nbcd(cpu, bus, opcode))),
        _ if (opcode & 0xff00) == 0x4200 => Some(Ok(decode_clr(cpu, bus, opcode))),
        _ if (opcode & 0xff00) == 0x4000 => Some(Ok(decode_negx(cpu, bus, opcode))),
        _ if (opcode & 0xff00) == 0x4400 => Some(Ok(decode_neg(cpu, bus, opcode))),
        _ if (opcode & 0xff00) == 0x4600 => Some(Ok(decode_not(cpu, bus, opcode))),
        _ if (opcode & 0xfff8) == 0x4840 => Some(Ok(DecodedInstruction::SwapReg {
            register: (opcode & 0x07) as usize,
        })),
        _ if (opcode & 0xffc0) == 0x4840 => Some(Ok(decode_pea(cpu, bus, opcode))),
        _ if (opcode & 0xf1c0) == 0x41c0 => Some(Ok(decode_lea(cpu, bus, opcode))),
        _ if (opcode & 0xfff0) == 0x4e40 => {
            Some(Ok(DecodedInstruction::Trap((opcode & 0x000f) as u8)))
        }
        _ if (opcode & 0xf0c0) == 0xe0c0 => Some(Ok(decode_shift_rotate_ea(cpu, bus, opcode))),
        _ if (opcode & 0xf000) == 0xe000 && ((opcode >> 6) & 0x03) != 3 => {
            Some(Ok(decode_shift_rotate(opcode)))
        }
        _ => None,
    }
}

fn decode_jsr<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    if matches!(mode, 0 | 1 | 3 | 4) {
        return DecodedInstruction::Illegal(opcode);
    }
    let address = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Long) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };
    if matches!(address, EffectiveAddress::Immediate(_)) {
        return DecodedInstruction::Illegal(opcode);
    }
    DecodedInstruction::Jsr(address)
}

fn decode_link<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let register = (opcode & 0x07) as usize;
    let displacement = cpu.fetch_extension_word(bus)? as i16;
    Ok(DecodedInstruction::Link {
        register,
        displacement,
    })
}

fn decode_move_usp(opcode: u16) -> DecodedInstruction {
    let register = (opcode & 0x07) as usize;
    if (opcode & 0x0008) == 0 {
        DecodedInstruction::MoveAnToUsp { register }
    } else {
        DecodedInstruction::MoveUspToAn { register }
    }
}

fn decode_move_sr_to_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    let dest = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Word) {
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
    DecodedInstruction::MoveSrToEa { dest }
}

fn decode_move_ea_to_ccr<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    let source = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Word) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };
    if matches!(
        source,
        EffectiveAddress::AddrReg(_)
            | EffectiveAddress::PcDisplace(_)
            | EffectiveAddress::PcIndex(_)
    ) {
        return DecodedInstruction::Illegal(opcode);
    }
    DecodedInstruction::MoveEaToCcr { source }
}

fn decode_move_ea_to_sr<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    let source = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Word) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };
    if matches!(
        source,
        EffectiveAddress::AddrReg(_)
            | EffectiveAddress::PcDisplace(_)
            | EffectiveAddress::PcIndex(_)
    ) {
        return DecodedInstruction::Illegal(opcode);
    }
    DecodedInstruction::MoveEaToSr { source }
}

fn decode_jmp<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    if matches!(mode, 0 | 1 | 3 | 4) {
        return DecodedInstruction::Illegal(opcode);
    }
    let address = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Long) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };
    if matches!(address, EffectiveAddress::Immediate(_)) {
        return DecodedInstruction::Illegal(opcode);
    }
    DecodedInstruction::Jmp(address)
}

fn decode_tst<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;

    if mode == 0 {
        return DecodedInstruction::TstReg {
            register: reg as usize,
            size,
        };
    }

    let source = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };
    if matches!(
        source,
        EffectiveAddress::AddrReg(_)
            | EffectiveAddress::PcDisplace(_)
            | EffectiveAddress::PcIndex(_)
            | EffectiveAddress::Immediate(_)
    ) {
        return DecodedInstruction::Illegal(opcode);
    }
    DecodedInstruction::TstEa { source, size }
}

fn decode_tas<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;

    if mode == 0 {
        return DecodedInstruction::TasReg {
            register: reg as usize,
        };
    }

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

    DecodedInstruction::TasEa { dest }
}

fn decode_ext(opcode: u16) -> DecodedInstruction {
    let register = (opcode & 0x07) as usize;
    let size = match (opcode >> 6) & 0x03 {
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    DecodedInstruction::ExtReg { register, size }
}

fn decode_nbcd<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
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
    DecodedInstruction::Nbcd { dest }
}

fn decode_clr<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    if mode == 0 {
        return DecodedInstruction::ClrReg {
            register: reg as usize,
            size,
        };
    }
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
    DecodedInstruction::ClrEa { dest, size }
}

fn decode_neg<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    if mode == 0 {
        return DecodedInstruction::NegReg {
            register: reg as usize,
            size,
        };
    }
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
    DecodedInstruction::NegEa { dest, size }
}

fn decode_negx<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    if mode == 0 {
        return DecodedInstruction::NegxReg {
            register: reg as usize,
            size,
        };
    }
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
    DecodedInstruction::NegxEa { dest, size }
}

fn decode_not<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    if mode == 0 {
        return DecodedInstruction::NotReg {
            register: reg as usize,
            size,
        };
    }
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
    DecodedInstruction::NotEa { dest, size }
}

fn decode_lea<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let dest_reg = ((opcode >> 9) & 0x07) as usize;
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    let source = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Long) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if matches!(
        source,
        EffectiveAddress::DataReg(_)
            | EffectiveAddress::AddrReg(_)
            | EffectiveAddress::AddrPostInc(_)
            | EffectiveAddress::AddrPreDec(_)
            | EffectiveAddress::Immediate(_)
    ) {
        return DecodedInstruction::Illegal(opcode);
    }

    DecodedInstruction::LeaReg { source, dest_reg }
}

fn decode_pea<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    if matches!(mode, 0 | 1 | 3 | 4) {
        return DecodedInstruction::Illegal(opcode);
    }
    let source = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Long) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };
    if matches!(source, EffectiveAddress::Immediate(_)) {
        return DecodedInstruction::Illegal(opcode);
    }
    DecodedInstruction::Pea(source)
}

fn decode_shift_rotate(opcode: u16) -> DecodedInstruction {
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let count_field = ((opcode >> 9) & 0x07) as usize;
    let direction_left = ((opcode >> 8) & 0x01) != 0;
    let count_from_reg = ((opcode >> 5) & 0x01) != 0;
    let shift_type = (opcode >> 3) & 0x03;
    let dest_reg = (opcode & 0x07) as usize;

    let count = if count_from_reg {
        ShiftCount::Register(count_field)
    } else {
        let imm = if count_field == 0 {
            8
        } else {
            count_field as u8
        };
        ShiftCount::Immediate(imm)
    };

    let kind = match (shift_type, direction_left) {
        (0, true) => ShiftKind::Asl,
        (0, false) => ShiftKind::Asr,
        (1, true) => ShiftKind::Lsl,
        (1, false) => ShiftKind::Lsr,
        (2, true) => ShiftKind::Roxl,
        (2, false) => ShiftKind::Roxr,
        (3, true) => ShiftKind::Rol,
        (3, false) => ShiftKind::Ror,
        _ => return DecodedInstruction::Illegal(opcode),
    };

    DecodedInstruction::ShiftRotateReg {
        kind,
        count,
        dest_reg,
        size,
    }
}

fn decode_shift_rotate_ea<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let direction_left = ((opcode >> 8) & 0x01) != 0;
    let shift_type = (opcode >> 9) & 0x03;
    let kind = match (shift_type, direction_left) {
        (0, true) => ShiftKind::Asl,
        (0, false) => ShiftKind::Asr,
        (1, true) => ShiftKind::Lsl,
        (1, false) => ShiftKind::Lsr,
        (2, true) => ShiftKind::Roxl,
        (2, false) => ShiftKind::Roxr,
        (3, true) => ShiftKind::Rol,
        (3, false) => ShiftKind::Ror,
        _ => return DecodedInstruction::Illegal(opcode),
    };

    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    let dest = match cpu.decode_ea_field(bus, mode, reg, OperandSize::Word) {
        Ok(ea) => ea,
        Err(_) => return DecodedInstruction::Illegal(opcode),
    };

    if matches!(
        dest,
        EffectiveAddress::DataReg(_)
            | EffectiveAddress::AddrReg(_)
            | EffectiveAddress::PcDisplace(_)
            | EffectiveAddress::PcIndex(_)
            | EffectiveAddress::Immediate(_)
    ) {
        return DecodedInstruction::Illegal(opcode);
    }

    DecodedInstruction::ShiftRotateEa { kind, dest }
}
