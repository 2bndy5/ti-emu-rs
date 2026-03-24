/// Instruction cycle counts
pub(super) const NOP_CYCLES: u32 = 4;
pub(super) const BRA_CYCLES: u32 = 10;
pub(super) const BSR_CYCLES: u32 = 18;
pub(super) const DBCC_CONDITION_TRUE_CYCLES: u32 = 12;
pub(super) const DBCC_BRANCH_TAKEN_CYCLES: u32 = 10;
pub(super) const DBCC_FALLTHROUGH_CYCLES: u32 = 14;
pub(super) const SCC_CYCLES: u32 = 8;
pub(super) const MOVE_IMMEDIATE_BYTE_CYCLES: u32 = 12;
pub(super) const MOVE_IMMEDIATE_WORD_TO_SR_CYCLES: u32 = 12;
pub(super) const MOVE_SR_EA_CYCLES: u32 = 6;
pub(super) const MOVE_EA_CCR_CYCLES: u32 = 12;
pub(super) const MOVE_EA_SR_CYCLES: u32 = 12;
pub(super) const CLR_BYTE_ABS_LONG_CYCLES: u32 = 12;
pub(super) const JSR_ABS_LONG_CYCLES: u32 = 16;
pub(super) const RTS_CYCLES: u32 = 16;
pub(super) const RTE_CYCLES: u32 = 20;
pub(super) const RTR_CYCLES: u32 = 20;
pub(super) const STOP_CYCLES: u32 = 4;
pub(super) const RESET_CYCLES: u32 = 132;
pub(super) const MOVE_USP_CYCLES: u32 = 4;
pub(super) const TRAPV_CYCLES: u32 = 4;
pub(super) const TRAP_ENTRY_CYCLES: u32 = 34;
pub(super) const TRACE_ENTRY_CYCLES: u32 = 34;
pub(super) const ILLEGAL_ENTRY_CYCLES: u32 = 34;
pub(super) const ADDRESS_ERROR_ENTRY_CYCLES: u32 = 34;
pub(super) const PRIVILEGE_VIOLATION_ENTRY_CYCLES: u32 = 34;
pub(super) const INTERRUPT_ENTRY_CYCLES: u32 = 44;
pub(super) const MOVEQ_CYCLES: u32 = 4;
pub(super) const EXG_CYCLES: u32 = 6;
pub(super) const ADD_CYCLES: u32 = 4;
pub(super) const SUB_CYCLES: u32 = 4;
pub(super) const CMP_CYCLES: u32 = 4;
pub(super) const CHK_CYCLES: u32 = 10;
pub(super) const TST_CYCLES: u32 = 4;
pub(super) const TAS_CYCLES: u32 = 4;
pub(super) const EXT_CYCLES: u32 = 4;
pub(super) const LEA_CYCLES: u32 = 4;
pub(super) const ADDQ_CYCLES: u32 = 4;
pub(super) const SUBQ_CYCLES: u32 = 4;
pub(super) const ADDA_CYCLES: u32 = 8;
pub(super) const SUBA_CYCLES: u32 = 8;
pub(super) const ADDX_REG_CYCLES: u32 = 4;
pub(super) const SUBX_REG_CYCLES: u32 = 4;
pub(super) const ADDX_MEM_CYCLES: u32 = 18;
pub(super) const SUBX_MEM_CYCLES: u32 = 18;
pub(super) const BCD_REG_CYCLES: u32 = 6;
pub(super) const BCD_MEM_CYCLES: u32 = 18;
pub(super) const MULU_CYCLES: u32 = 70;
pub(super) const MULS_CYCLES: u32 = 70;
pub(super) const DIVU_CYCLES: u32 = 140;
pub(super) const DIVS_CYCLES: u32 = 140;
pub(super) const MOVE_REG_REG_CYCLES: u32 = 4;
pub(super) const MOVEP_WORD_CYCLES: u32 = 16;
pub(super) const MOVEP_LONG_CYCLES: u32 = 24;
pub(super) const CLR_REG_CYCLES: u32 = 4;
pub(super) const NEG_REG_CYCLES: u32 = 4;
pub(super) const NEGX_REG_CYCLES: u32 = 4;
pub(super) const NOT_REG_CYCLES: u32 = 4;
pub(super) const NBCD_CYCLES: u32 = 6;
pub(super) const SWAP_REG_CYCLES: u32 = 4;
pub(super) const AND_REG_REG_CYCLES: u32 = 4;
pub(super) const OR_REG_REG_CYCLES: u32 = 4;
pub(super) const EOR_REG_REG_CYCLES: u32 = 4;
pub(super) const ORI_IMMEDIATE_REG_CYCLES: u32 = 8;
pub(super) const ANDI_IMMEDIATE_REG_CYCLES: u32 = 8;
pub(super) const EORI_IMMEDIATE_REG_CYCLES: u32 = 8;
pub(super) const BIT_OP_IMMEDIATE_REG_CYCLES: u32 = 8;
/// Shift/rotate register form: approximate base cost (exact cost is 6+2n or 8+2n).
pub(super) const SHIFT_ROTATE_REG_CYCLES: u32 = 8;
/// Shift/rotate memory form: base cost (actual varies by addressing mode).
pub(super) const SHIFT_ROTATE_EA_CYCLES: u32 = 8;
/// MOVE with at least one memory/EA operand: base cost (actual varies by mode).
pub(super) const MOVE_EA_CYCLES: u32 = 8;
pub(super) const MOVEM_CYCLES: u32 = 12;
/// JMP <ea>: Unconditional jump to effective address.
pub(super) const JMP_CYCLES: u32 = 8;
pub(super) const PEA_CYCLES: u32 = 12;
/// LINK An,#d16: Save An and setup stack frame.
pub(super) const LINK_CYCLES: u32 = 16;
/// UNLK An: Restore stack frame.
pub(super) const UNLK_CYCLES: u32 = 12;
/// ADDI #imm,<ea>: Add immediate (base cost, varies by address mode).
pub(super) const ADDI_CYCLES: u32 = 16;
/// SUBI #imm,<ea>: Subtract immediate (base cost, varies by address mode).
pub(super) const SUBI_CYCLES: u32 = 16;
