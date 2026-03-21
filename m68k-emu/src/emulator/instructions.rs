/// Direction and type of a shift or rotate operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShiftKind {
    Asl,
    Asr,
    Lsl,
    Lsr,
    Rol,
    Ror,
}

/// Source of the shift count.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShiftCount {
    /// Immediate count 1-8 (0 in the opcode encodes as 8).
    Immediate(u8),
    /// Count taken from lower 6 bits of data register.
    Register(usize),
}

/// A fully-decoded M68000 effective address.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum EffectiveAddress {
    /// Mode 000 — data register direct: Dn
    DataReg(usize),
    /// Mode 001 — address register direct: An
    AddrReg(usize),
    /// Mode 010 — address register indirect: (An)
    AddrIndirect(usize),
    /// Mode 011 — address register indirect with post-increment: (An)+
    AddrPostInc(usize),
    /// Mode 100 — address register indirect with pre-decrement: -(An)
    AddrPreDec(usize),
    /// Mode 101 — address register indirect with 16-bit displacement: d16(An)
    AddrDisplace { reg: usize, displacement: i16 },
    /// Mode 110 — address register indirect with index: d8(An,Xn)
    AddrIndex(u32),
    /// Mode 111/000 — absolute short (sign-extended to 32 bits).
    AbsShort(u32),
    /// Mode 111/001 — absolute long.
    AbsLong(u32),
    /// Mode 111/010 — PC-relative with displacement (pre-computed absolute address).
    PcDisplace(u32),
    /// Mode 111/011 — PC-relative with index: d8(PC,Xn)
    PcIndex(u32),
    /// Mode 111/100 — immediate operand.
    Immediate(u32),
}

/// Operand size specification for instructions
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum OperandSize {
    Byte,
    Word,
    Long,
}

/// Bit operation type for BTST/BCHG/BCLR/BSET.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BitOperation {
    Test,
    Change,
    Clear,
    Set,
}

/// Decoded M68000 instruction representation
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum DecodedInstruction {
    Nop,
    Bra(i16),
    Bsr(i16),
    Bhi(i16),
    Bls(i16),
    Bcc(i16),
    Bcs(i16),
    Beq(i16),
    Bne(i16),
    Bvc(i16),
    Bvs(i16),
    Bpl(i16),
    Bmi(i16),
    Ble(i16),
    Blt(i16),
    Bge(i16),
    Bgt(i16),
    MoveRegReg {
        source_reg: usize,
        dest_reg: usize,
        size: OperandSize,
    },
    MoveByteImmediateToEa {
        value: u8,
        destination: u32,
    },
    MoveWordImmediateToSr(u16),
    Moveq {
        value: u8,
        register: usize,
    },
    AddRegReg {
        source_reg: usize,
        dest_reg: usize,
        size: OperandSize,
    },
    AddEaToDn {
        source: EffectiveAddress,
        dest_reg: usize,
        size: OperandSize,
    },
    AddDnToEa {
        source_reg: usize,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    SubRegReg {
        source_reg: usize,
        dest_reg: usize,
        size: OperandSize,
    },
    SubEaToDn {
        source: EffectiveAddress,
        dest_reg: usize,
        size: OperandSize,
    },
    SubDnToEa {
        source_reg: usize,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    CmpRegReg {
        source_reg: usize,
        dest_reg: usize,
        size: OperandSize,
    },
    CmpEaToDn {
        source: EffectiveAddress,
        dest_reg: usize,
        size: OperandSize,
    },
    CmpiImmediateEa {
        value: u32,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    Cmpm {
        source_reg: usize,
        dest_reg: usize,
        size: OperandSize,
    },
    MuluEaToDn {
        source: EffectiveAddress,
        dest_reg: usize,
    },
    MulsEaToDn {
        source: EffectiveAddress,
        dest_reg: usize,
    },
    DivuEaToDn {
        source: EffectiveAddress,
        dest_reg: usize,
    },
    DivsEaToDn {
        source: EffectiveAddress,
        dest_reg: usize,
    },
    Cmpa {
        source: EffectiveAddress,
        dest_reg: usize,
        size: OperandSize,
    },
    AddqImmediate {
        value: u32,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    SubqImmediate {
        value: u32,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    AddaReg {
        source_reg: usize,
        dest_reg: usize,
        size: OperandSize,
    },
    SubaReg {
        source_reg: usize,
        dest_reg: usize,
        size: OperandSize,
    },
    AndRegReg {
        source_reg: usize,
        dest_reg: usize,
        size: OperandSize,
    },
    AndEaToDn {
        source: EffectiveAddress,
        dest_reg: usize,
        size: OperandSize,
    },
    AndDnToEa {
        source_reg: usize,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    OrRegReg {
        source_reg: usize,
        dest_reg: usize,
        size: OperandSize,
    },
    OrEaToDn {
        source: EffectiveAddress,
        dest_reg: usize,
        size: OperandSize,
    },
    OrDnToEa {
        source_reg: usize,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    EorRegReg {
        source_reg: usize,
        dest_reg: usize,
        size: OperandSize,
    },
    EorDnToEa {
        source_reg: usize,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    OriImmediateReg {
        value: u32,
        dest_reg: usize,
        size: OperandSize,
    },
    AndiImmediateReg {
        value: u32,
        dest_reg: usize,
        size: OperandSize,
    },
    EoriImmediateReg {
        value: u32,
        dest_reg: usize,
        size: OperandSize,
    },
    BitOpImmediateEa {
        operation: BitOperation,
        bit_number: u8,
        dest: EffectiveAddress,
    },
    BitOpDynamicEa {
        operation: BitOperation,
        bit_reg: usize,
        dest: EffectiveAddress,
    },
    BtstImmediateReg {
        bit_number: u8,
        dest_reg: usize,
    },
    BchgImmediateReg {
        bit_number: u8,
        dest_reg: usize,
    },
    BclrImmediateReg {
        bit_number: u8,
        dest_reg: usize,
    },
    BsetImmediateReg {
        bit_number: u8,
        dest_reg: usize,
    },
    TstReg {
        register: usize,
        size: OperandSize,
    },
    ExtReg {
        register: usize,
        size: OperandSize,
    },
    ClrReg {
        register: usize,
        size: OperandSize,
    },
    NegReg {
        register: usize,
        size: OperandSize,
    },
    NotReg {
        register: usize,
        size: OperandSize,
    },
    SwapReg {
        register: usize,
    },
    LeaReg {
        source: EffectiveAddress,
        dest_reg: usize,
    },
    /// Shift or rotate a data register (ASL/ASR/LSL/LSR/ROL/ROR, register forms only).
    ShiftRotateReg {
        kind: ShiftKind,
        count: ShiftCount,
        dest_reg: usize,
        size: OperandSize,
    },
    /// MOVE with at least one non-data-register effective address operand.
    MoveEaEa {
        source: EffectiveAddress,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    Stop(u16),
    ClrByteEa(u32),
    /// JSR <ea>: Jump to subroutine at a control addressing mode effective address.
    Jsr(EffectiveAddress),
    /// JMP <ea>: Unconditional jump to an effective address
    Jmp(EffectiveAddress),
    /// LINK An,#d16: Save old An, compute new A7, store offset in An
    Link {
        register: usize,
        displacement: i16,
    },
    /// UNLK An: Restore An and A7 from stack
    Unlk {
        register: usize,
    },
    /// ADDI #imm,<ea>: Add immediate to EA (register-only forms also exist as ADDQ)
    AddiImmediate {
        value: u32,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    /// SUBI #imm,<ea>: Subtract immediate from EA
    SubiImmediate {
        value: u32,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    Rts,
    Rte,
    Trap(u8),
    Illegal(u16),
}
