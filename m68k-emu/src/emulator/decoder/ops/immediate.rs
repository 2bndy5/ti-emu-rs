use crate::{M68k, M68kBus, M68kDebugProbe, M68kError};

use crate::emulator::instructions::BitOperation;

use super::super::{DecodedInstruction, EffectiveAddress};

pub(crate) fn decode<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Option<Result<DecodedInstruction, M68kError>>
where
    T: M68kDebugProbe,
{
    match opcode {
        0x13fc => Some(decode_move_byte_immediate(cpu, bus)),
        0x003c => Some(decode_ori_ccr(cpu, bus)),
        0x023c => Some(decode_andi_ccr(cpu, bus)),
        0x0a3c => Some(decode_eori_ccr(cpu, bus)),
        0x007c => Some(decode_ori_sr(cpu, bus)),
        0x027c => Some(decode_andi_sr(cpu, bus)),
        0x0a7c => Some(decode_eori_sr(cpu, bus)),
        _ if (opcode & 0xff00) == 0x0000 => Some(decode_ori(cpu, bus, opcode)),
        _ if (opcode & 0xff00) == 0x0200 => Some(decode_andi(cpu, bus, opcode)),
        _ if (opcode & 0xff00) == 0x0600 => Some(decode_addi(cpu, bus, opcode)),
        _ if (opcode & 0xff00) == 0x0400 => Some(decode_subi(cpu, bus, opcode)),
        _ if (opcode & 0xff00) == 0x0a00 => Some(decode_eori(cpu, bus, opcode)),
        _ if (opcode & 0xff00) == 0x0c00 => Some(decode_cmpi(cpu, bus, opcode)),
        _ if (opcode & 0xff00) == 0x0800 => Some(decode_bit_immediate(cpu, bus, opcode)),
        _ => None,
    }
}

fn decode_ori_ccr<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let value = (cpu.fetch_extension_word(bus)? & 0x00ff) as u8;
    Ok(DecodedInstruction::OriImmediateCcr(value))
}

fn decode_andi_ccr<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let value = (cpu.fetch_extension_word(bus)? & 0x00ff) as u8;
    Ok(DecodedInstruction::AndiImmediateCcr(value))
}

fn decode_eori_ccr<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let value = (cpu.fetch_extension_word(bus)? & 0x00ff) as u8;
    Ok(DecodedInstruction::EoriImmediateCcr(value))
}

fn decode_ori_sr<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let value = cpu.fetch_extension_word(bus)?;
    Ok(DecodedInstruction::OriImmediateSr(value))
}

fn decode_andi_sr<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let value = cpu.fetch_extension_word(bus)?;
    Ok(DecodedInstruction::AndiImmediateSr(value))
}

fn decode_eori_sr<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let value = cpu.fetch_extension_word(bus)?;
    Ok(DecodedInstruction::EoriImmediateSr(value))
}

fn decode_move_byte_immediate<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let value = cpu.fetch_extension_word(bus)? as u8;
    let destination = cpu.fetch_extension_long(bus)?;
    Ok(DecodedInstruction::MoveByteImmediateToEa { value, destination })
}

fn decode_ori<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let size = match M68k::<T>::decode_size(opcode) {
        Some(s) => s,
        None => return Ok(DecodedInstruction::Illegal(opcode)),
    };
    let (mode, reg) = M68k::<T>::extract_mode_and_register(opcode);
    let value = cpu.fetch_immediate_value(bus, size)?;
    let dest = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return Ok(DecodedInstruction::Illegal(opcode)),
    };

    if matches!(
        dest,
        EffectiveAddress::AddrReg(_)
            | EffectiveAddress::PcDisplace(_)
            | EffectiveAddress::PcIndex(_)
            | EffectiveAddress::Immediate(_)
    ) {
        return Ok(DecodedInstruction::Illegal(opcode));
    }

    Ok(DecodedInstruction::OriImmediateEa { value, dest, size })
}

fn decode_andi<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let size = match M68k::<T>::decode_size(opcode) {
        Some(s) => s,
        None => return Ok(DecodedInstruction::Illegal(opcode)),
    };
    let (mode, reg) = M68k::<T>::extract_mode_and_register(opcode);
    let value = cpu.fetch_immediate_value(bus, size)?;
    let dest = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return Ok(DecodedInstruction::Illegal(opcode)),
    };

    if matches!(
        dest,
        EffectiveAddress::AddrReg(_)
            | EffectiveAddress::PcDisplace(_)
            | EffectiveAddress::PcIndex(_)
            | EffectiveAddress::Immediate(_)
    ) {
        return Ok(DecodedInstruction::Illegal(opcode));
    }

    Ok(DecodedInstruction::AndiImmediateEa { value, dest, size })
}

fn decode_addi<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let size = match M68k::<T>::decode_size(opcode) {
        Some(s) => s,
        None => return Ok(DecodedInstruction::Illegal(opcode)),
    };
    let (mode, reg) = M68k::<T>::extract_mode_and_register(opcode);
    let value = cpu.fetch_immediate_value(bus, size)?;
    let dest = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return Ok(DecodedInstruction::Illegal(opcode)),
    };

    if matches!(
        dest,
        EffectiveAddress::AddrReg(_)
            | EffectiveAddress::PcDisplace(_)
            | EffectiveAddress::PcIndex(_)
            | EffectiveAddress::Immediate(_)
    ) {
        return Ok(DecodedInstruction::Illegal(opcode));
    }

    Ok(DecodedInstruction::AddiImmediate { value, dest, size })
}

fn decode_subi<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let size = match M68k::<T>::decode_size(opcode) {
        Some(s) => s,
        None => return Ok(DecodedInstruction::Illegal(opcode)),
    };
    let (mode, reg) = M68k::<T>::extract_mode_and_register(opcode);
    let value = cpu.fetch_immediate_value(bus, size)?;
    let dest = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return Ok(DecodedInstruction::Illegal(opcode)),
    };

    if matches!(
        dest,
        EffectiveAddress::AddrReg(_)
            | EffectiveAddress::PcDisplace(_)
            | EffectiveAddress::PcIndex(_)
            | EffectiveAddress::Immediate(_)
    ) {
        return Ok(DecodedInstruction::Illegal(opcode));
    }

    Ok(DecodedInstruction::SubiImmediate { value, dest, size })
}

fn decode_eori<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let size = match M68k::<T>::decode_size(opcode) {
        Some(s) => s,
        None => return Ok(DecodedInstruction::Illegal(opcode)),
    };
    let (mode, reg) = M68k::<T>::extract_mode_and_register(opcode);
    let value = cpu.fetch_immediate_value(bus, size)?;
    let dest = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return Ok(DecodedInstruction::Illegal(opcode)),
    };

    if matches!(
        dest,
        EffectiveAddress::AddrReg(_)
            | EffectiveAddress::PcDisplace(_)
            | EffectiveAddress::PcIndex(_)
            | EffectiveAddress::Immediate(_)
    ) {
        return Ok(DecodedInstruction::Illegal(opcode));
    }

    Ok(DecodedInstruction::EoriImmediateEa { value, dest, size })
}

fn decode_cmpi<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let size = match M68k::<T>::decode_size(opcode) {
        Some(s) => s,
        None => return Ok(DecodedInstruction::Illegal(opcode)),
    };
    let (mode, reg) = M68k::<T>::extract_mode_and_register(opcode);
    let value = cpu.fetch_immediate_value(bus, size)?;
    let dest = match cpu.decode_ea_field(bus, mode, reg, size) {
        Ok(ea) => ea,
        Err(_) => return Ok(DecodedInstruction::Illegal(opcode)),
    };

    if matches!(
        dest,
        EffectiveAddress::AddrReg(_)
            | EffectiveAddress::PcDisplace(_)
            | EffectiveAddress::PcIndex(_)
            | EffectiveAddress::Immediate(_)
    ) {
        return Ok(DecodedInstruction::Illegal(opcode));
    }

    Ok(DecodedInstruction::CmpiImmediateEa { value, dest, size })
}

fn decode_bit_immediate<T>(
    cpu: &mut M68k<T>,
    bus: &mut dyn M68kBus,
    opcode: u16,
) -> Result<DecodedInstruction, M68kError>
where
    T: M68kDebugProbe,
{
    let operation = match (opcode >> 6) & 0x03 {
        0 => BitOperation::Test,
        1 => BitOperation::Change,
        2 => BitOperation::Clear,
        3 => BitOperation::Set,
        _ => return Ok(DecodedInstruction::Illegal(opcode)),
    };
    let mode = ((opcode >> 3) & 0x07) as u8;
    let reg = (opcode & 0x07) as u8;
    let bit_number = (cpu.fetch_extension_word(bus)? & 0x00ff) as u8;
    let dest = match cpu.decode_ea_field(bus, mode, reg, super::super::OperandSize::Byte) {
        Ok(ea) => ea,
        Err(_) => return Ok(DecodedInstruction::Illegal(opcode)),
    };

    if matches!(
        dest,
        EffectiveAddress::AddrReg(_) | EffectiveAddress::Immediate(_)
    ) {
        return Ok(DecodedInstruction::Illegal(opcode));
    }
    if !matches!(operation, BitOperation::Test)
        && matches!(
            dest,
            EffectiveAddress::PcDisplace(_) | EffectiveAddress::PcIndex(_)
        )
    {
        return Ok(DecodedInstruction::Illegal(opcode));
    }

    if let EffectiveAddress::DataReg(dest_reg) = dest {
        return Ok(match operation {
            BitOperation::Test => DecodedInstruction::BtstImmediateReg {
                bit_number,
                dest_reg,
            },
            BitOperation::Change => DecodedInstruction::BchgImmediateReg {
                bit_number,
                dest_reg,
            },
            BitOperation::Clear => DecodedInstruction::BclrImmediateReg {
                bit_number,
                dest_reg,
            },
            BitOperation::Set => DecodedInstruction::BsetImmediateReg {
                bit_number,
                dest_reg,
            },
        });
    }

    Ok(DecodedInstruction::BitOpImmediateEa {
        operation,
        bit_number,
        dest,
    })
}
