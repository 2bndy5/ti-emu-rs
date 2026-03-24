/// Direction and type of a shift or rotate operation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum ShiftKind {
    Asl,
    Asr,
    Lsl,
    Lsr,
    Roxl,
    Roxr,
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

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum BriefIndexedBase {
    AddrReg(usize),
    Pc(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct BriefIndexedAddress {
    pub base: BriefIndexedBase,
    pub index_is_address: bool,
    pub index_reg: usize,
    pub index_long: bool,
    pub displacement: i16,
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
    AddrIndex(BriefIndexedAddress),
    /// Mode 111/000 — absolute short (sign-extended to 32 bits).
    AbsShort(u32),
    /// Mode 111/001 — absolute long.
    AbsLong(u32),
    /// Mode 111/010 — PC-relative with displacement (pre-computed absolute address).
    PcDisplace(u32),
    /// Mode 111/011 — PC-relative with index: d8(PC,Xn)
    PcIndex(BriefIndexedAddress),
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
    Reset,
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
    Dbcc {
        condition: u8,
        register: usize,
        displacement: i16,
    },
    Scc {
        condition: u8,
        dest: EffectiveAddress,
    },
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
    ExgDataRegs {
        first_reg: usize,
        second_reg: usize,
    },
    ExgAddrRegs {
        first_reg: usize,
        second_reg: usize,
    },
    ExgDataAddrRegs {
        data_reg: usize,
        addr_reg: usize,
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
    ChkEaToDn {
        source: EffectiveAddress,
        dest_reg: usize,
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
    AddaEaToAn {
        source: EffectiveAddress,
        dest_reg: usize,
        size: OperandSize,
    },
    SubaEaToAn {
        source: EffectiveAddress,
        dest_reg: usize,
        size: OperandSize,
    },
    Addx {
        source_reg: usize,
        dest_reg: usize,
        size: OperandSize,
        memory: bool,
    },
    Subx {
        source_reg: usize,
        dest_reg: usize,
        size: OperandSize,
        memory: bool,
    },
    Abcd {
        source_reg: usize,
        dest_reg: usize,
        memory: bool,
    },
    Sbcd {
        source_reg: usize,
        dest_reg: usize,
        memory: bool,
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
    OriImmediateEa {
        value: u32,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    AndiImmediateEa {
        value: u32,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    EoriImmediateEa {
        value: u32,
        dest: EffectiveAddress,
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
    TstEa {
        source: EffectiveAddress,
        size: OperandSize,
    },
    TasReg {
        register: usize,
    },
    TasEa {
        dest: EffectiveAddress,
    },
    ExtReg {
        register: usize,
        size: OperandSize,
    },
    ClrReg {
        register: usize,
        size: OperandSize,
    },
    ClrEa {
        dest: EffectiveAddress,
        size: OperandSize,
    },
    NegReg {
        register: usize,
        size: OperandSize,
    },
    NegxReg {
        register: usize,
        size: OperandSize,
    },
    NegEa {
        dest: EffectiveAddress,
        size: OperandSize,
    },
    NegxEa {
        dest: EffectiveAddress,
        size: OperandSize,
    },
    NotReg {
        register: usize,
        size: OperandSize,
    },
    NotEa {
        dest: EffectiveAddress,
        size: OperandSize,
    },
    Nbcd {
        dest: EffectiveAddress,
    },
    MoveAnToUsp {
        register: usize,
    },
    MoveUspToAn {
        register: usize,
    },
    MoveSrToEa {
        dest: EffectiveAddress,
    },
    MoveEaToCcr {
        source: EffectiveAddress,
    },
    MoveEaToSr {
        source: EffectiveAddress,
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
    /// Shift or rotate a word-sized memory operand by one bit.
    ShiftRotateEa {
        kind: ShiftKind,
        dest: EffectiveAddress,
    },
    /// MOVE with at least one non-data-register effective address operand.
    MoveEaEa {
        source: EffectiveAddress,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    /// MOVEP d16(An),Dn and MOVEP Dn,d16(An)
    Movep {
        data_reg: usize,
        addr_reg: usize,
        displacement: i16,
        size: OperandSize,
        memory_to_register: bool,
    },
    MovemRegToEa {
        mask: u16,
        dest: EffectiveAddress,
        size: OperandSize,
    },
    MovemEaToReg {
        mask: u16,
        source: EffectiveAddress,
        size: OperandSize,
    },
    Stop(u16),
    ClrByteEa(u32),
    /// JSR <ea>: Jump to subroutine at a control addressing mode effective address.
    Jsr(EffectiveAddress),
    /// JMP <ea>: Unconditional jump to an effective address
    Jmp(EffectiveAddress),
    /// PEA <ea>: Push effective address longword onto stack.
    Pea(EffectiveAddress),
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
    Trapv,
    OriImmediateCcr(u8),
    AndiImmediateCcr(u8),
    EoriImmediateCcr(u8),
    OriImmediateSr(u16),
    AndiImmediateSr(u16),
    EoriImmediateSr(u16),
    LineA,
    LineF,
    Rts,
    Rte,
    Rtr,
    Trap(u8),
    Illegal(u16),
}
