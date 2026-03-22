use crate::{M68k, M68kBus, M68kDebugProbe, M68kError};

use super::super::{DecodedInstruction, EffectiveAddress, OperandSize};
use super::{OpcodeWord, opcode_matches};

const DBCC_MASK: u16 = 0xf0f8;
const DBCC_PATTERN: u16 = 0x50c8;
const SCC_MASK: u16 = 0xf0c0;
const SCC_PATTERN: u16 = 0x50c0;
const BRA_MASK: u16 = 0xff00;
const BRA_PATTERN: u16 = 0x6000;
const BSR_PATTERN: u16 = 0x6100;
const BHI_PATTERN: u16 = 0x6200;
const BLS_PATTERN: u16 = 0x6300;
const BCC_PATTERN: u16 = 0x6400;
const BCS_PATTERN: u16 = 0x6500;
const BNE_PATTERN: u16 = 0x6600;
const BEQ_PATTERN: u16 = 0x6700;
const BVC_PATTERN: u16 = 0x6800;
const BVS_PATTERN: u16 = 0x6900;
const BPL_PATTERN: u16 = 0x6a00;
const BMI_PATTERN: u16 = 0x6b00;
const BGE_PATTERN: u16 = 0x6c00;
const BLT_PATTERN: u16 = 0x6d00;
const BGT_PATTERN: u16 = 0x6e00;
const BLE_PATTERN: u16 = 0x6f00;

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
        _ if opcode_matches(opcode, DBCC_MASK, DBCC_PATTERN) => Some(
            cpu.fetch_extension_word(bus)
                .map(|word| DecodedInstruction::Dbcc {
                    condition: op.condition_code(),
                    register: op.reg() as usize,
                    displacement: word as i16,
                }),
        ),
        _ if opcode_matches(opcode, SCC_MASK, SCC_PATTERN) => {
            Some(Ok(decode_scc(cpu, bus, opcode)))
        }
        _ if opcode_matches(opcode, BRA_MASK, BRA_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bra),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BSR_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bsr),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BHI_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bhi),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BLS_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bls),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BCC_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bcc),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BCS_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bcs),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BEQ_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Beq),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BNE_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bne),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BVC_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bvc),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BVS_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bvs),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BPL_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bpl),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BMI_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bmi),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BLE_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Ble),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BLT_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Blt),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BGE_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bge),
        ),
        _ if opcode_matches(opcode, BRA_MASK, BGT_PATTERN) => Some(
            cpu.decode_branch_displacement(bus, opcode)
                .map(DecodedInstruction::Bgt),
        ),
        _ => None,
    }
}

fn decode_scc<T>(cpu: &mut M68k<T>, bus: &mut dyn M68kBus, opcode: u16) -> DecodedInstruction
where
    T: M68kDebugProbe,
{
    let op = OpcodeWord::from_bits(opcode);
    let condition = op.condition_code();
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

    DecodedInstruction::Scc { condition, dest }
}
