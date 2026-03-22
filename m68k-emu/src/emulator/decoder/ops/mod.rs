use bitfield_struct::bitfield;

use super::super::OperandSize;

pub(super) mod arith;
pub(super) mod bit_ops;
pub(super) mod branches;
pub(super) mod control;
pub(super) mod data_move;
pub(super) mod immediate;

/// Canonical bitfield view for a 16-bit M68k opcode word.
#[bitfield(u16)]
pub(super) struct OpcodeWord {
    #[bits(3)]
    pub reg: u8,
    #[bits(3)]
    pub mode: u8,
    #[bits(3)]
    pub op_mode: u8,
    #[bits(3)]
    pub x_reg: u8,
    #[bits(4)]
    pub primary: u8,
}

impl OpcodeWord {
    pub const fn size_code(self) -> u8 {
        self.op_mode() & SIZE_CODE_MASK
    }

    pub const fn condition_code(self) -> u8 {
        (self.x_reg() << 1) | (self.op_mode() >> 2)
    }
}

pub(super) const fn opcode_matches(opcode: u16, mask: u16, pattern: u16) -> bool {
    (opcode & mask) == pattern
}

pub(super) const SIZE_CODE_MASK: u8 = 0x03;
pub(super) const SIZE_CODE_BYTE: u8 = 0;
pub(super) const SIZE_CODE_WORD: u8 = 1;
pub(super) const SIZE_CODE_LONG: u8 = 2;

pub(super) const EA_MODE_DATA_REGISTER: u8 = 0;
pub(super) const EA_MODE_ADDRESS_REGISTER: u8 = 1;
pub(super) const EA_MODE_ADDRESS_POST_INCREMENT: u8 = 3;
pub(super) const EA_MODE_ADDRESS_PRE_DECREMENT: u8 = 4;

pub(super) const LOW_BYTE_MASK: u16 = 0x00ff;
pub(super) const LOW_NIBBLE_MASK: u16 = 0x000f;
pub(super) const REGISTER_MEMORY_FORM_BIT: u16 = 0x0008;
pub(super) const DIRECTION_BIT: u16 = 0x0100;
pub(super) const MOVEM_LONG_SIZE_BIT: u16 = 0x0040;
pub(super) const MOVEM_MEMORY_TO_REGISTER_BIT: u16 = 0x0400;
pub(super) const SHIFT_COUNT_FROM_REGISTER_BIT: u16 = 0x0020;
pub(super) const QUICK_IMMEDIATE_EIGHT: u32 = 8;
pub(super) const SHIFT_IMMEDIATE_EIGHT: u8 = 8;

pub(super) const fn decode_standard_size(size_code: u8) -> Option<OperandSize> {
    match size_code {
        SIZE_CODE_BYTE => Some(OperandSize::Byte),
        SIZE_CODE_WORD => Some(OperandSize::Word),
        SIZE_CODE_LONG => Some(OperandSize::Long),
        _ => None,
    }
}
