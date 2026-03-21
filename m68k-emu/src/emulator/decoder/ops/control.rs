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
        0x4e75 => Some(Ok(DecodedInstruction::Rts)),
        0x4e73 => Some(Ok(DecodedInstruction::Rte)),
        _ if (opcode & 0xffc0) == 0x4e80 => Some(Ok(decode_jsr(cpu, bus, opcode))),
        _ if (opcode & 0xfff8) == 0x4e50 => Some(decode_link(cpu, bus, opcode)),
        _ if (opcode & 0xfff8) == 0x4e58 => Some(Ok(DecodedInstruction::Unlk {
            register: (opcode & 0x07) as usize,
        })),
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
        _ if (opcode & 0xff00) == 0x4a00 => Some(Ok(decode_tst(opcode))),
        _ if (opcode & 0xffc0) == 0x4880 => Some(Ok(decode_ext(opcode))),
        _ if (opcode & 0xfff8) == 0x4200
            || (opcode & 0xfff8) == 0x4240
            || (opcode & 0xfff8) == 0x4280 =>
        {
            Some(Ok(decode_clr(opcode)))
        }
        _ if (opcode & 0xfff8) == 0x4400
            || (opcode & 0xfff8) == 0x4440
            || (opcode & 0xfff8) == 0x4480 =>
        {
            Some(Ok(decode_neg(opcode)))
        }
        _ if (opcode & 0xfff8) == 0x4600
            || (opcode & 0xfff8) == 0x4640
            || (opcode & 0xfff8) == 0x4680 =>
        {
            Some(Ok(decode_not(opcode)))
        }
        _ if (opcode & 0xfff8) == 0x4840 => Some(Ok(DecodedInstruction::SwapReg {
            register: (opcode & 0x07) as usize,
        })),
        _ if (opcode & 0xf1c0) == 0x41c0 => Some(Ok(decode_lea(cpu, bus, opcode))),
        _ if (opcode & 0xfff0) == 0x4e40 => {
            Some(Ok(DecodedInstruction::Trap((opcode & 0x000f) as u8)))
        }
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

fn decode_tst(opcode: u16) -> DecodedInstruction {
    let register = (opcode & 0x07) as usize;
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    DecodedInstruction::TstReg { register, size }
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

fn decode_clr(opcode: u16) -> DecodedInstruction {
    let register = (opcode & 0x07) as usize;
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    DecodedInstruction::ClrReg { register, size }
}

fn decode_neg(opcode: u16) -> DecodedInstruction {
    let register = (opcode & 0x07) as usize;
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    DecodedInstruction::NegReg { register, size }
}

fn decode_not(opcode: u16) -> DecodedInstruction {
    let register = (opcode & 0x07) as usize;
    let size = match (opcode >> 6) & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    DecodedInstruction::NotReg { register, size }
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
