use crate::emulator::instructions::{ShiftCount, ShiftKind};
use crate::{M68k, M68kBus, M68kDebugProbe, M68kError};

use super::super::{DecodedInstruction, EffectiveAddress, OperandSize};
use super::{
    DIRECTION_BIT, EA_MODE_ADDRESS_POST_INCREMENT, EA_MODE_ADDRESS_PRE_DECREMENT,
    EA_MODE_ADDRESS_REGISTER, EA_MODE_DATA_REGISTER, LOW_NIBBLE_MASK, OpcodeWord,
    REGISTER_MEMORY_FORM_BIT, SHIFT_COUNT_FROM_REGISTER_BIT, SHIFT_IMMEDIATE_EIGHT, SIZE_CODE_LONG,
    SIZE_CODE_WORD, decode_standard_size, opcode_matches,
};

const NOP_OPCODE: u16 = 0x4e71;
const RESET_OPCODE: u16 = 0x4e70;
const RTS_OPCODE: u16 = 0x4e75;
const RTE_OPCODE: u16 = 0x4e73;
const RTR_OPCODE: u16 = 0x4e77;
const TRAPV_OPCODE: u16 = 0x4e76;
const JSR_MASK: u16 = 0xffc0;
const JSR_PATTERN: u16 = 0x4e80;
const LINK_MASK: u16 = 0xfff8;
const LINK_PATTERN: u16 = 0x4e50;
const UNLK_MASK: u16 = 0xfff8;
const UNLK_PATTERN: u16 = 0x4e58;
const MOVE_USP_MASK: u16 = 0xfff0;
const MOVE_USP_PATTERN: u16 = 0x4e60;
const JMP_MASK: u16 = 0xffc0;
const JMP_PATTERN: u16 = 0x4ec0;
const ILLEGAL_OPCODE: u16 = 0x4afc;
const MOVE_IMMEDIATE_TO_SR_OPCODE: u16 = 0x46fc;
const STOP_OPCODE: u16 = 0x4e72;
const CLR_BYTE_ABS_LONG_OPCODE: u16 = 0x4239;
const MOVE_SR_TO_EA_MASK: u16 = 0xffc0;
const MOVE_SR_TO_EA_PATTERN: u16 = 0x40c0;
const MOVE_EA_TO_CCR_MASK: u16 = 0xffc0;
const MOVE_EA_TO_CCR_PATTERN: u16 = 0x44c0;
const MOVE_EA_TO_SR_MASK: u16 = 0xffc0;
const MOVE_EA_TO_SR_PATTERN: u16 = 0x46c0;
const TAS_MASK: u16 = 0xffc0;
const TAS_PATTERN: u16 = 0x4ac0;
const TST_MASK: u16 = 0xff00;
const TST_PATTERN: u16 = 0x4a00;
const EXT_MASK: u16 = 0xffb8;
const EXT_PATTERN: u16 = 0x4880;
const NBCD_MASK: u16 = 0xffc0;
const NBCD_PATTERN: u16 = 0x4800;
const CLR_MASK: u16 = 0xff00;
const CLR_PATTERN: u16 = 0x4200;
const NEGX_MASK: u16 = 0xff00;
const NEGX_PATTERN: u16 = 0x4000;
const NEG_MASK: u16 = 0xff00;
const NEG_PATTERN: u16 = 0x4400;
const NOT_MASK: u16 = 0xff00;
const NOT_PATTERN: u16 = 0x4600;
const SWAP_MASK: u16 = 0xfff8;
const SWAP_PATTERN: u16 = 0x4840;
const PEA_MASK: u16 = 0xffc0;
const PEA_PATTERN: u16 = 0x4840;
const LEA_MASK: u16 = 0xf1c0;
const LEA_PATTERN: u16 = 0x41c0;
const TRAP_MASK: u16 = 0xfff0;
const TRAP_PATTERN: u16 = 0x4e40;
const SHIFT_ROTATE_EA_MASK: u16 = 0xf0c0;
const SHIFT_ROTATE_EA_PATTERN: u16 = 0xe0c0;
const SHIFT_ROTATE_REG_PRIMARY_MASK: u16 = 0xf000;
const SHIFT_ROTATE_REG_PRIMARY_PATTERN: u16 = 0xe000;
const SHIFT_TYPE_ARITHMETIC: u16 = 0;
const SHIFT_TYPE_LOGICAL: u16 = 1;
const SHIFT_TYPE_ROTATE_EXTEND: u16 = 2;
const SHIFT_TYPE_ROTATE: u16 = 3;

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
        NOP_OPCODE => Some(Ok(DecodedInstruction::Nop)),
        RESET_OPCODE => Some(Ok(DecodedInstruction::Reset)),
        RTS_OPCODE => Some(Ok(DecodedInstruction::Rts)),
        RTE_OPCODE => Some(Ok(DecodedInstruction::Rte)),
        RTR_OPCODE => Some(Ok(DecodedInstruction::Rtr)),
        TRAPV_OPCODE => Some(Ok(DecodedInstruction::Trapv)),
        _ if opcode_matches(opcode, JSR_MASK, JSR_PATTERN) => {
            Some(Ok(decode_jsr(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, LINK_MASK, LINK_PATTERN) => Some(decode_link(cpu, bus, opcode)),
        _ if opcode_matches(opcode, UNLK_MASK, UNLK_PATTERN) => {
            Some(Ok(DecodedInstruction::Unlk {
                register: op.reg() as usize,
            }))
        }
        _ if opcode_matches(opcode, MOVE_USP_MASK, MOVE_USP_PATTERN) => {
            Some(Ok(decode_move_usp(opcode)))
        }
        _ if opcode_matches(opcode, JMP_MASK, JMP_PATTERN) => {
            Some(Ok(decode_jmp(cpu, bus, opcode)))
        }
        ILLEGAL_OPCODE => Some(Ok(DecodedInstruction::Illegal(opcode))),
        MOVE_IMMEDIATE_TO_SR_OPCODE => Some(
            cpu.fetch_extension_word(bus)
                .map(DecodedInstruction::MoveWordImmediateToSr),
        ),
        STOP_OPCODE => Some(cpu.fetch_extension_word(bus).map(DecodedInstruction::Stop)),
        CLR_BYTE_ABS_LONG_OPCODE => Some(
            cpu.fetch_extension_long(bus)
                .map(DecodedInstruction::ClrByteEa),
        ),
        _ if opcode_matches(opcode, MOVE_SR_TO_EA_MASK, MOVE_SR_TO_EA_PATTERN) => {
            Some(Ok(decode_move_sr_to_ea(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, MOVE_EA_TO_CCR_MASK, MOVE_EA_TO_CCR_PATTERN) => {
            Some(Ok(decode_move_ea_to_ccr(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, MOVE_EA_TO_SR_MASK, MOVE_EA_TO_SR_PATTERN) => {
            Some(Ok(decode_move_ea_to_sr(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, TAS_MASK, TAS_PATTERN) => {
            Some(Ok(decode_tas(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, TST_MASK, TST_PATTERN) => {
            Some(Ok(decode_tst(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, EXT_MASK, EXT_PATTERN) => Some(Ok(decode_ext(opcode))),
        _ if opcode_matches(opcode, NBCD_MASK, NBCD_PATTERN) => {
            Some(Ok(decode_nbcd(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, CLR_MASK, CLR_PATTERN) => {
            Some(Ok(decode_clr(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, NEGX_MASK, NEGX_PATTERN) => {
            Some(Ok(decode_negx(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, NEG_MASK, NEG_PATTERN) => {
            Some(Ok(decode_neg(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, NOT_MASK, NOT_PATTERN) => {
            Some(Ok(decode_not(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, SWAP_MASK, SWAP_PATTERN) => {
            Some(Ok(DecodedInstruction::SwapReg {
                register: op.reg() as usize,
            }))
        }
        _ if opcode_matches(opcode, PEA_MASK, PEA_PATTERN) => {
            Some(Ok(decode_pea(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, LEA_MASK, LEA_PATTERN) => {
            Some(Ok(decode_lea(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, TRAP_MASK, TRAP_PATTERN) => Some(Ok(DecodedInstruction::Trap(
            (opcode & LOW_NIBBLE_MASK) as u8,
        ))),
        _ if opcode_matches(opcode, SHIFT_ROTATE_EA_MASK, SHIFT_ROTATE_EA_PATTERN) => {
            Some(Ok(decode_shift_rotate_ea(cpu, bus, opcode)))
        }
        _ if opcode_matches(
            opcode,
            SHIFT_ROTATE_REG_PRIMARY_MASK,
            SHIFT_ROTATE_REG_PRIMARY_PATTERN,
        ) && u16::from(op.size_code()) != SHIFT_TYPE_ROTATE =>
        {
            Some(Ok(decode_shift_rotate(opcode)))
        }
        _ => None,
    }
}

fn decode_jsr<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let mode = op.mode();
    let reg = op.reg();
    if matches!(
        mode,
        EA_MODE_DATA_REGISTER
            | EA_MODE_ADDRESS_REGISTER
            | EA_MODE_ADDRESS_POST_INCREMENT
            | EA_MODE_ADDRESS_PRE_DECREMENT
    ) {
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
    let op = OpcodeWord::from_bits(opcode);
    let register = op.reg() as usize;
    let displacement = cpu.fetch_extension_word(bus)? as i16;
    Ok(DecodedInstruction::Link {
        register,
        displacement,
    })
}

fn decode_move_usp(opcode: u16) -> DecodedInstruction {
    let op = OpcodeWord::from_bits(opcode);
    let register = op.reg() as usize;
    if (opcode & REGISTER_MEMORY_FORM_BIT) == 0 {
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
    let op = OpcodeWord::from_bits(opcode);
    let mode = op.mode();
    let reg = op.reg();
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
    let op = OpcodeWord::from_bits(opcode);
    let mode = op.mode();
    let reg = op.reg();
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
    let op = OpcodeWord::from_bits(opcode);
    let mode = op.mode();
    let reg = op.reg();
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
    let op = OpcodeWord::from_bits(opcode);
    let mode = op.mode();
    let reg = op.reg();
    if matches!(
        mode,
        EA_MODE_DATA_REGISTER
            | EA_MODE_ADDRESS_REGISTER
            | EA_MODE_ADDRESS_POST_INCREMENT
            | EA_MODE_ADDRESS_PRE_DECREMENT
    ) {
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
    let op = OpcodeWord::from_bits(opcode);
    let size = match decode_standard_size(op.size_code()) {
        Some(size) => size,
        None => return DecodedInstruction::Illegal(opcode),
    };
    let mode = op.mode();
    let reg = op.reg();

    if mode == EA_MODE_DATA_REGISTER {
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
    let op = OpcodeWord::from_bits(opcode);
    let mode = op.mode();
    let reg = op.reg();

    if mode == EA_MODE_DATA_REGISTER {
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
    let op = OpcodeWord::from_bits(opcode);
    let register = op.reg() as usize;
    let size = match op.size_code() {
        SIZE_CODE_WORD => OperandSize::Word,
        SIZE_CODE_LONG => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    DecodedInstruction::ExtReg { register, size }
}

fn decode_nbcd<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let mode = op.mode();
    let reg = op.reg();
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
    let op = OpcodeWord::from_bits(opcode);
    let size = match decode_standard_size(op.size_code()) {
        Some(size) => size,
        None => return DecodedInstruction::Illegal(opcode),
    };
    let mode = op.mode();
    let reg = op.reg();
    if mode == EA_MODE_DATA_REGISTER {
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
    let op = OpcodeWord::from_bits(opcode);
    let size = match decode_standard_size(op.size_code()) {
        Some(size) => size,
        None => return DecodedInstruction::Illegal(opcode),
    };
    let mode = op.mode();
    let reg = op.reg();
    if mode == EA_MODE_DATA_REGISTER {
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
    let op = OpcodeWord::from_bits(opcode);
    let size = match decode_standard_size(op.size_code()) {
        Some(size) => size,
        None => return DecodedInstruction::Illegal(opcode),
    };
    let mode = op.mode();
    let reg = op.reg();
    if mode == EA_MODE_DATA_REGISTER {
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
    let op = OpcodeWord::from_bits(opcode);
    let size = match op.op_mode() & 0x03 {
        0 => OperandSize::Byte,
        1 => OperandSize::Word,
        2 => OperandSize::Long,
        _ => return DecodedInstruction::Illegal(opcode),
    };
    let mode = op.mode();
    let reg = op.reg();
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
    let op = OpcodeWord::from_bits(opcode);
    let dest_reg = op.x_reg() as usize;
    let mode = op.mode();
    let reg = op.reg();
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
    let op = OpcodeWord::from_bits(opcode);
    let mode = op.mode();
    let reg = op.reg();
    if matches!(
        mode,
        EA_MODE_DATA_REGISTER
            | EA_MODE_ADDRESS_REGISTER
            | EA_MODE_ADDRESS_POST_INCREMENT
            | EA_MODE_ADDRESS_PRE_DECREMENT
    ) {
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
    let op = OpcodeWord::from_bits(opcode);
    let size = match decode_standard_size(op.size_code()) {
        Some(size) => size,
        None => return DecodedInstruction::Illegal(opcode),
    };
    let count_field = op.x_reg() as usize;
    let direction_left = (opcode & DIRECTION_BIT) != 0;
    let count_from_reg = (opcode & SHIFT_COUNT_FROM_REGISTER_BIT) != 0;
    let shift_type = (op.mode() & 0x03) as u16;
    let dest_reg = op.reg() as usize;

    let count = if count_from_reg {
        ShiftCount::Register(count_field)
    } else {
        let imm = if count_field == 0 {
            SHIFT_IMMEDIATE_EIGHT
        } else {
            count_field as u8
        };
        ShiftCount::Immediate(imm)
    };

    let kind = match (shift_type, direction_left) {
        (SHIFT_TYPE_ARITHMETIC, true) => ShiftKind::Asl,
        (SHIFT_TYPE_ARITHMETIC, false) => ShiftKind::Asr,
        (SHIFT_TYPE_LOGICAL, true) => ShiftKind::Lsl,
        (SHIFT_TYPE_LOGICAL, false) => ShiftKind::Lsr,
        (SHIFT_TYPE_ROTATE_EXTEND, true) => ShiftKind::Roxl,
        (SHIFT_TYPE_ROTATE_EXTEND, false) => ShiftKind::Roxr,
        (SHIFT_TYPE_ROTATE, true) => ShiftKind::Rol,
        (SHIFT_TYPE_ROTATE, false) => ShiftKind::Ror,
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
    let op = OpcodeWord::from_bits(opcode);
    let direction_left = (opcode & DIRECTION_BIT) != 0;
    let shift_type = op.x_reg() as u16 & 0x03;
    let kind = match (shift_type, direction_left) {
        (SHIFT_TYPE_ARITHMETIC, true) => ShiftKind::Asl,
        (SHIFT_TYPE_ARITHMETIC, false) => ShiftKind::Asr,
        (SHIFT_TYPE_LOGICAL, true) => ShiftKind::Lsl,
        (SHIFT_TYPE_LOGICAL, false) => ShiftKind::Lsr,
        (SHIFT_TYPE_ROTATE_EXTEND, true) => ShiftKind::Roxl,
        (SHIFT_TYPE_ROTATE_EXTEND, false) => ShiftKind::Roxr,
        (SHIFT_TYPE_ROTATE, true) => ShiftKind::Rol,
        (SHIFT_TYPE_ROTATE, false) => ShiftKind::Ror,
        _ => return DecodedInstruction::Illegal(opcode),
    };

    let mode = op.mode();
    let reg = op.reg();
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
