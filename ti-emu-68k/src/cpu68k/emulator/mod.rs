use super::{M68kBus, M68kCore, M68kDebugEvent, M68kDebugProbe, M68kDebugRegisters};
use crate::BackendError;

const IN_HOUSE_SNAPSHOT_MAGIC: [u8; 4] = *b"H68K";
const IN_HOUSE_SNAPSHOT_VERSION: u16 = 1;
const NOP_CYCLES: u32 = 4;
const BRA_CYCLES: u32 = 10;
const BSR_CYCLES: u32 = 18;
const MOVE_IMMEDIATE_BYTE_CYCLES: u32 = 12;
const MOVE_IMMEDIATE_WORD_TO_SR_CYCLES: u32 = 12;
const CLR_BYTE_ABS_LONG_CYCLES: u32 = 12;
const JSR_ABS_LONG_CYCLES: u32 = 16;
const RTS_CYCLES: u32 = 16;
const RTE_CYCLES: u32 = 20;
const STOP_CYCLES: u32 = 4;
const TRAP_ENTRY_CYCLES: u32 = 34;
const ILLEGAL_ENTRY_CYCLES: u32 = 34;
const ADDRESS_ERROR_ENTRY_CYCLES: u32 = 34;
const PRIVILEGE_VIOLATION_ENTRY_CYCLES: u32 = 34;
const INTERRUPT_ENTRY_CYCLES: u32 = 44;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum OperandSize {
    Byte,
    Word,
    Long,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum EffectiveAddress {
    AbsoluteLong(u32),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct StatusRegisterModel {
    supervisor: bool,
    trace: bool,
    interrupt_mask: u8,
    extend: bool,
    negative: bool,
    zero: bool,
    overflow: bool,
    carry: bool,
}

impl Default for StatusRegisterModel {
    fn default() -> Self {
        Self {
            supervisor: true,
            trace: false,
            interrupt_mask: 7,
            extend: false,
            negative: false,
            zero: false,
            overflow: false,
            carry: false,
        }
    }
}

impl StatusRegisterModel {
    fn from_u16(value: u16) -> Self {
        Self {
            supervisor: (value & 0x2000) != 0,
            trace: (value & 0x8000) != 0,
            interrupt_mask: ((value >> 8) & 0x07) as u8,
            extend: (value & 0x0010) != 0,
            negative: (value & 0x0008) != 0,
            zero: (value & 0x0004) != 0,
            overflow: (value & 0x0002) != 0,
            carry: (value & 0x0001) != 0,
        }
    }

    fn to_u16(self) -> u16 {
        let mut value = 0_u16;
        if self.trace {
            value |= 0x8000;
        }
        value |= u16::from(self.interrupt_mask & 0x07) << 8;
        if self.supervisor {
            value |= 0x2000;
        }
        if self.extend {
            value |= 0x0010;
        }
        if self.negative {
            value |= 0x0008;
        }
        if self.zero {
            value |= 0x0004;
        }
        if self.overflow {
            value |= 0x0002;
        }
        if self.carry {
            value |= 0x0001;
        }
        value
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct RegisterFile {
    d: [u32; 8],
    a: [u32; 8],
    pc: u32,
    usp: u32,
    ssp: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
struct InHouseCoreState {
    registers: RegisterFile,
    sr: StatusRegisterModel,
    total_cycles: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DecodedInstruction {
    Nop,
    Bra(i16),
    Bsr(i16),
    MoveByteImmediateToEa {
        value: u8,
        destination: EffectiveAddress,
    },
    MoveWordImmediateToSr(u16),
    Stop(u16),
    ClrByteEa(EffectiveAddress),
    JsrAbsLong(u32),
    Rts,
    Rte,
    Trap(u8),
    Illegal(u16),
}

/// Staged in-house Motorola 68000 core scaffold.
///
/// This implementation provides the initial fetch/decode/execute loop,
/// register model, status register model, and deterministic cycle accounting.
#[derive(Default)]
pub struct M68k {
    state: InHouseCoreState,
    debug_probe: Option<Box<dyn M68kDebugProbe>>,
}

impl M68k {
    /// Creates a new in-house core scaffold in power-on state.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Installs a low-level debugger probe for CPU execution events.
    pub fn set_debug_probe(&mut self, probe: Box<dyn M68kDebugProbe>) {
        self.debug_probe = Some(probe);
    }

    /// Removes the currently configured CPU debugger probe.
    pub fn clear_debug_probe(&mut self) {
        self.debug_probe = None;
    }

    fn emit_debug_event(&mut self, event: M68kDebugEvent) {
        if let Some(probe) = self.debug_probe.as_mut() {
            probe.on_event(&event);
        }
    }

    fn decode(
        &mut self,
        bus: &mut dyn M68kBus,
        opcode: u16,
    ) -> Result<DecodedInstruction, BackendError> {
        match opcode {
            0x4e71 => Ok(DecodedInstruction::Nop),
            0x4e75 => Ok(DecodedInstruction::Rts),
            0x4e73 => Ok(DecodedInstruction::Rte),
            0x4eb9 => Ok(DecodedInstruction::JsrAbsLong(
                self.fetch_extension_long(bus)?,
            )),
            0x4afc => Ok(DecodedInstruction::Illegal(opcode)),
            0x13fc => {
                let immediate = self.fetch_extension_word(bus)? as u8;
                let address = self.fetch_extension_long(bus)?;
                Ok(DecodedInstruction::MoveByteImmediateToEa {
                    value: immediate,
                    destination: EffectiveAddress::AbsoluteLong(address),
                })
            }
            0x46fc => Ok(DecodedInstruction::MoveWordImmediateToSr(
                self.fetch_extension_word(bus)?,
            )),
            0x4e72 => Ok(DecodedInstruction::Stop(self.fetch_extension_word(bus)?)),
            0x4239 => Ok(DecodedInstruction::ClrByteEa(
                EffectiveAddress::AbsoluteLong(self.fetch_extension_long(bus)?),
            )),
            _ if (opcode & 0xff00) == 0x6000 => Ok(DecodedInstruction::Bra(
                self.decode_branch_displacement(bus, opcode)?,
            )),
            _ if (opcode & 0xff00) == 0x6100 => Ok(DecodedInstruction::Bsr(
                self.decode_branch_displacement(bus, opcode)?,
            )),
            _ if (opcode & 0xfff0) == 0x4e40 => {
                Ok(DecodedInstruction::Trap((opcode & 0x000f) as u8))
            }
            _ => Ok(DecodedInstruction::Illegal(opcode)),
        }
    }

    fn fetch_opcode(&mut self, bus: &mut dyn M68kBus) -> Result<u16, BackendError> {
        let pc = self.state.registers.pc;
        let opcode = self.read_aligned16(bus, pc)?;
        self.state.registers.pc = pc.wrapping_add(2);
        Ok(opcode)
    }

    fn fetch_extension_word(&mut self, bus: &mut dyn M68kBus) -> Result<u16, BackendError> {
        let pc = self.state.registers.pc;
        let value = self.read_aligned16(bus, pc)?;
        self.state.registers.pc = pc.wrapping_add(2);
        Ok(value)
    }

    fn fetch_extension_long(&mut self, bus: &mut dyn M68kBus) -> Result<u32, BackendError> {
        let upper = u32::from(self.fetch_extension_word(bus)?);
        let lower = u32::from(self.fetch_extension_word(bus)?);
        Ok((upper << 16) | lower)
    }

    fn decode_branch_displacement(
        &mut self,
        bus: &mut dyn M68kBus,
        opcode: u16,
    ) -> Result<i16, BackendError> {
        let displacement = (opcode & 0x00ff) as u8;
        if displacement == 0 {
            Ok(self.fetch_extension_word(bus)? as i16)
        } else {
            Ok((displacement as i8) as i16)
        }
    }

    fn apply_displacement(base: u32, displacement: i16) -> u32 {
        if displacement >= 0 {
            base.wrapping_add(displacement as u32)
        } else {
            base.wrapping_sub((-displacement) as u32)
        }
    }

    fn execute_instruction(
        &mut self,
        bus: &mut dyn M68kBus,
        instruction: DecodedInstruction,
        start_pc: u32,
    ) -> Result<u32, BackendError> {
        match instruction {
            DecodedInstruction::Nop => Ok(NOP_CYCLES),
            DecodedInstruction::Bra(displacement) => {
                self.state.registers.pc =
                    Self::apply_displacement(self.state.registers.pc, displacement);
                Ok(BRA_CYCLES)
            }
            DecodedInstruction::Bsr(displacement) => {
                let return_pc = self.state.registers.pc;
                self.push32(bus, return_pc)?;
                self.state.registers.pc =
                    Self::apply_displacement(self.state.registers.pc, displacement);
                Ok(BSR_CYCLES)
            }
            DecodedInstruction::MoveByteImmediateToEa { value, destination } => {
                self.write_operand(bus, destination, OperandSize::Byte, u32::from(value))?;
                self.state.sr.negative = (value & 0x80) != 0;
                self.state.sr.zero = value == 0;
                self.state.sr.overflow = false;
                self.state.sr.carry = false;
                Ok(MOVE_IMMEDIATE_BYTE_CYCLES)
            }
            DecodedInstruction::MoveWordImmediateToSr(value) => {
                if !self.state.sr.supervisor {
                    self.enter_exception(bus, 8, None)?;
                    self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                        vector: 8,
                        pc: start_pc,
                    });
                    return Ok(PRIVILEGE_VIOLATION_ENTRY_CYCLES);
                }

                self.restore_status_register(value);
                Ok(MOVE_IMMEDIATE_WORD_TO_SR_CYCLES)
            }
            DecodedInstruction::Stop(sr_value) => {
                if !self.state.sr.supervisor {
                    self.enter_exception(bus, 8, None)?;
                    self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                        vector: 8,
                        pc: start_pc,
                    });
                    return Ok(PRIVILEGE_VIOLATION_ENTRY_CYCLES);
                }

                self.restore_status_register(sr_value);
                Ok(STOP_CYCLES)
            }
            DecodedInstruction::ClrByteEa(destination) => {
                let _ = self.read_operand(bus, destination, OperandSize::Byte)?;
                self.write_operand(bus, destination, OperandSize::Byte, 0)?;
                self.state.sr.negative = false;
                self.state.sr.zero = true;
                self.state.sr.overflow = false;
                self.state.sr.carry = false;
                Ok(CLR_BYTE_ABS_LONG_CYCLES)
            }
            DecodedInstruction::JsrAbsLong(address) => {
                let return_pc = self.state.registers.pc;
                self.push32(bus, return_pc)?;
                self.state.registers.pc = address;
                Ok(JSR_ABS_LONG_CYCLES)
            }
            DecodedInstruction::Rts => {
                self.state.registers.pc = self.pop32(bus)?;
                Ok(RTS_CYCLES)
            }
            DecodedInstruction::Rte => {
                if !self.state.sr.supervisor {
                    self.enter_exception(bus, 8, None)?;
                    self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                        vector: 8,
                        pc: start_pc,
                    });
                    return Ok(PRIVILEGE_VIOLATION_ENTRY_CYCLES);
                }

                let restored_sr = self.pop16(bus)?;
                let restored_pc = self.pop32(bus)?;
                self.restore_status_register(restored_sr);
                self.state.registers.pc = restored_pc;
                Ok(RTE_CYCLES)
            }
            DecodedInstruction::Trap(vector) => {
                let _ = start_pc;
                let exception_vector = 32 + u16::from(vector);
                self.enter_exception(bus, exception_vector, None)?;
                self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                    vector: exception_vector,
                    pc: start_pc,
                });
                Ok(TRAP_ENTRY_CYCLES)
            }
            DecodedInstruction::Illegal(opcode) => {
                let _ = opcode;
                let _ = start_pc;
                self.enter_exception(bus, 4, None)?;
                self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                    vector: 4,
                    pc: start_pc,
                });
                Ok(ILLEGAL_ENTRY_CYCLES)
            }
        }
    }

    fn maybe_service_interrupt(&mut self, bus: &mut dyn M68kBus) -> Result<u32, BackendError> {
        let Some(level) = bus.take_autovector_interrupt() else {
            return Ok(0);
        };

        let level = level.clamp(1, 7);
        if level <= self.state.sr.interrupt_mask {
            bus.requeue_autovector_interrupt(level);
            return Ok(0);
        }

        // Autovector table starts at vector 24; level 1..7 maps to 25..31.
        let vector = 24 + u16::from(level);
        self.enter_exception(bus, vector, Some(level))?;
        self.emit_debug_event(M68kDebugEvent::InterruptAccepted { level, vector });

        Ok(INTERRUPT_ENTRY_CYCLES)
    }

    fn enter_exception(
        &mut self,
        bus: &mut dyn M68kBus,
        vector: u16,
        new_interrupt_mask: Option<u8>,
    ) -> Result<(), BackendError> {
        match self.enter_exception_frame(bus, vector, new_interrupt_mask) {
            Ok(()) => Ok(()),
            Err(error) => self.handle_exception_entry_fault(bus, vector, error),
        }
    }

    fn enter_exception_frame(
        &mut self,
        bus: &mut dyn M68kBus,
        vector: u16,
        new_interrupt_mask: Option<u8>,
    ) -> Result<(), BackendError> {
        let captured_sr = self.state.sr.to_u16();
        let captured_pc = self.state.registers.pc;

        self.switch_supervisor(true);
        self.state.sr.trace = false;

        self.push32_with_context(bus, captured_pc, vector, "push-pc")?;
        self.push16_with_context(bus, captured_sr, vector, "push-sr")?;

        let vector_address = u32::from(vector) * 4;
        self.state.registers.pc =
            self.read_aligned32_with_context(bus, vector_address, vector, "fetch-vector")?;

        if let Some(mask) = new_interrupt_mask {
            self.state.sr.interrupt_mask = mask & 0x07;
        }

        Ok(())
    }

    fn handle_exception_entry_fault(
        &mut self,
        bus: &mut dyn M68kBus,
        vector: u16,
        error: BackendError,
    ) -> Result<(), BackendError> {
        if vector == 2 {
            return Err(BackendError::NestedExceptionFault {
                active_vector: vector,
                nested_vector: 2,
                reason: Self::classify_fault_reason(&error),
            });
        }

        if self.enter_exception_frame(bus, 2, None).is_err() {
            return Err(BackendError::NestedExceptionFault {
                active_vector: vector,
                nested_vector: 2,
                reason: Self::classify_fault_reason(&error),
            });
        }

        Err(BackendError::ExceptionEntryFault {
            vector,
            stage: "exception-entry",
            reason: Self::classify_fault_reason(&error),
        })
    }

    fn classify_fault_reason(error: &BackendError) -> &'static str {
        match error {
            BackendError::CpuAddressError { .. } => "address-error",
            BackendError::AddressOutOfRange(_) => "bus-error",
            BackendError::ReadOnlyRegion(_) => "bus-write-protection",
            BackendError::ExceptionEntryFault { reason, .. }
            | BackendError::NestedExceptionFault { reason, .. } => reason,
            _ => "backend-error",
        }
    }

    fn switch_supervisor(&mut self, supervisor: bool) {
        if self.state.sr.supervisor == supervisor {
            return;
        }

        if self.state.sr.supervisor {
            self.state.registers.ssp = self.state.registers.a[7];
            self.state.registers.a[7] = self.state.registers.usp;
        } else {
            self.state.registers.usp = self.state.registers.a[7];
            self.state.registers.a[7] = self.state.registers.ssp;
        }

        self.state.sr.supervisor = supervisor;
    }

    fn restore_status_register(&mut self, raw_sr: u16) {
        let restored = StatusRegisterModel::from_u16(raw_sr);
        self.switch_supervisor(restored.supervisor);
        self.state.sr = restored;
        self.state.registers.a[7] = self.active_sp();
    }

    fn active_sp(&self) -> u32 {
        if self.state.sr.supervisor {
            self.state.registers.ssp
        } else {
            self.state.registers.usp
        }
    }

    fn set_active_sp(&mut self, value: u32) {
        if self.state.sr.supervisor {
            self.state.registers.ssp = value;
            self.state.registers.a[7] = value;
        } else {
            self.state.registers.usp = value;
            self.state.registers.a[7] = value;
        }
    }

    fn push16(&mut self, bus: &mut dyn M68kBus, value: u16) -> Result<(), BackendError> {
        let sp = self.active_sp().wrapping_sub(2);
        self.write_aligned16(bus, sp, value)?;
        self.set_active_sp(sp);
        Ok(())
    }

    fn push16_with_context(
        &mut self,
        bus: &mut dyn M68kBus,
        value: u16,
        vector: u16,
        stage: &'static str,
    ) -> Result<(), BackendError> {
        self.push16(bus, value)
            .map_err(|error| BackendError::ExceptionEntryFault {
                vector,
                stage,
                reason: Self::classify_fault_reason(&error),
            })
    }

    fn push32(&mut self, bus: &mut dyn M68kBus, value: u32) -> Result<(), BackendError> {
        let sp = self.active_sp().wrapping_sub(4);
        self.write_aligned32(bus, sp, value)?;
        self.set_active_sp(sp);
        Ok(())
    }

    fn push32_with_context(
        &mut self,
        bus: &mut dyn M68kBus,
        value: u32,
        vector: u16,
        stage: &'static str,
    ) -> Result<(), BackendError> {
        self.push32(bus, value)
            .map_err(|error| BackendError::ExceptionEntryFault {
                vector,
                stage,
                reason: Self::classify_fault_reason(&error),
            })
    }

    fn pop16(&mut self, bus: &mut dyn M68kBus) -> Result<u16, BackendError> {
        let sp = self.active_sp();
        let value = self.read_aligned16(bus, sp)?;
        self.set_active_sp(sp.wrapping_add(2));
        Ok(value)
    }

    fn pop32(&mut self, bus: &mut dyn M68kBus) -> Result<u32, BackendError> {
        let sp = self.active_sp();
        let value = self.read_aligned32(bus, sp)?;
        self.set_active_sp(sp.wrapping_add(4));
        Ok(value)
    }

    fn resolve_effective_address(&self, ea: EffectiveAddress) -> u32 {
        match ea {
            EffectiveAddress::AbsoluteLong(address) => address,
        }
    }

    fn read_operand(
        &mut self,
        bus: &mut dyn M68kBus,
        source: EffectiveAddress,
        size: OperandSize,
    ) -> Result<u32, BackendError> {
        let address = self.resolve_effective_address(source);
        match size {
            OperandSize::Byte => Ok(u32::from(bus.read8(address)?)),
            OperandSize::Word => Ok(u32::from(self.read_aligned16(bus, address)?)),
            OperandSize::Long => self.read_aligned32(bus, address),
        }
    }

    fn write_operand(
        &mut self,
        bus: &mut dyn M68kBus,
        destination: EffectiveAddress,
        size: OperandSize,
        value: u32,
    ) -> Result<(), BackendError> {
        let address = self.resolve_effective_address(destination);
        match size {
            OperandSize::Byte => bus.write8(address, value as u8),
            OperandSize::Word => self.write_aligned16(bus, address, value as u16),
            OperandSize::Long => self.write_aligned32(bus, address, value),
        }
    }

    fn read_aligned16(&self, bus: &mut dyn M68kBus, address: u32) -> Result<u16, BackendError> {
        self.ensure_alignment(address, OperandSize::Word)?;
        bus.read16(address)
    }

    fn read_aligned32(&self, bus: &mut dyn M68kBus, address: u32) -> Result<u32, BackendError> {
        self.ensure_alignment(address, OperandSize::Long)?;
        bus.read32(address)
    }

    fn read_aligned32_with_context(
        &self,
        bus: &mut dyn M68kBus,
        address: u32,
        vector: u16,
        stage: &'static str,
    ) -> Result<u32, BackendError> {
        self.read_aligned32(bus, address)
            .map_err(|error| BackendError::ExceptionEntryFault {
                vector,
                stage,
                reason: Self::classify_fault_reason(&error),
            })
    }

    fn write_aligned16(
        &self,
        bus: &mut dyn M68kBus,
        address: u32,
        value: u16,
    ) -> Result<(), BackendError> {
        self.ensure_alignment(address, OperandSize::Word)?;
        bus.write16(address, value)
    }

    fn write_aligned32(
        &self,
        bus: &mut dyn M68kBus,
        address: u32,
        value: u32,
    ) -> Result<(), BackendError> {
        self.ensure_alignment(address, OperandSize::Long)?;
        bus.write32(address, value)
    }

    fn ensure_alignment(&self, address: u32, size: OperandSize) -> Result<(), BackendError> {
        if matches!(size, OperandSize::Word | OperandSize::Long) && (address & 1) != 0 {
            let access_size = match size {
                OperandSize::Word => 16,
                OperandSize::Long => 32,
                OperandSize::Byte => 8,
            };
            return Err(BackendError::CpuAddressError {
                address,
                access_size,
                operation: "aligned-access",
            });
        }
        Ok(())
    }

    fn encode_state(&self) -> Vec<u8> {
        let mut bytes = Vec::with_capacity(128);
        bytes.extend_from_slice(&IN_HOUSE_SNAPSHOT_MAGIC);
        bytes.extend_from_slice(&IN_HOUSE_SNAPSHOT_VERSION.to_be_bytes());
        for value in self.state.registers.d {
            bytes.extend_from_slice(&value.to_be_bytes());
        }
        for value in self.state.registers.a {
            bytes.extend_from_slice(&value.to_be_bytes());
        }
        bytes.extend_from_slice(&self.state.registers.pc.to_be_bytes());
        bytes.extend_from_slice(&self.state.registers.usp.to_be_bytes());
        bytes.extend_from_slice(&self.state.registers.ssp.to_be_bytes());
        bytes.extend_from_slice(&self.state.sr.to_u16().to_be_bytes());
        bytes.extend_from_slice(&self.state.total_cycles.to_be_bytes());
        bytes
    }

    fn decode_state(&mut self, bytes: &[u8]) -> Result<(), BackendError> {
        let mut cursor = 0_usize;

        let magic = read_exact(bytes, &mut cursor, 4)?;
        if magic != IN_HOUSE_SNAPSHOT_MAGIC {
            return Err(BackendError::SnapshotFormat(
                "in-house m68k snapshot magic mismatch",
            ));
        }

        let version = read_u16(bytes, &mut cursor)?;
        if version != IN_HOUSE_SNAPSHOT_VERSION {
            return Err(BackendError::SnapshotFormat(
                "in-house m68k snapshot version mismatch",
            ));
        }

        for register in &mut self.state.registers.d {
            *register = read_u32(bytes, &mut cursor)?;
        }
        for register in &mut self.state.registers.a {
            *register = read_u32(bytes, &mut cursor)?;
        }

        self.state.registers.pc = read_u32(bytes, &mut cursor)?;
        self.state.registers.usp = read_u32(bytes, &mut cursor)?;
        self.state.registers.ssp = read_u32(bytes, &mut cursor)?;
        self.state.sr = StatusRegisterModel::from_u16(read_u16(bytes, &mut cursor)?);
        self.state.total_cycles = read_u64(bytes, &mut cursor)?;

        if cursor != bytes.len() {
            return Err(BackendError::SnapshotFormat(
                "in-house m68k snapshot trailing bytes",
            ));
        }

        Ok(())
    }
}

impl M68kCore for M68k {
    fn reset(&mut self, bus: &mut dyn M68kBus) -> Result<(), BackendError> {
        self.state = InHouseCoreState::default();

        self.state.registers.ssp = bus.read32(0x0000_0000)?;
        self.state.registers.pc = bus.read32(0x0000_0004)?;
        self.state.registers.a[7] = self.state.registers.ssp;

        self.state.sr.supervisor = true;
        self.state.sr.trace = false;
        self.state.sr.interrupt_mask = 7;

        Ok(())
    }

    fn execute_cycles(
        &mut self,
        bus: &mut dyn M68kBus,
        cycle_budget: u32,
    ) -> Result<u32, BackendError> {
        if cycle_budget == 0 {
            return Ok(0);
        }

        let mut consumed = 0_u32;
        while consumed < cycle_budget {
            let irq_cycles = self.maybe_service_interrupt(bus)?;
            if irq_cycles != 0 {
                consumed = consumed.saturating_add(irq_cycles);
                continue;
            }

            let start_pc = self.state.registers.pc;

            // Wrap the entire fetch-decode-execute cycle to catch address errors
            let instruction_cycles = match (|| {
                let opcode = self.fetch_opcode(bus)?;
                self.emit_debug_event(M68kDebugEvent::InstructionStart {
                    pc: start_pc,
                    opcode,
                });
                let instruction = self.decode(bus, opcode)?;

                // Try to execute instruction; catch address errors and convert to vector 3.
                match self.execute_instruction(bus, instruction, start_pc) {
                    Ok(cycles) => {
                        self.emit_debug_event(M68kDebugEvent::InstructionEnd {
                            start_pc,
                            end_pc: self.state.registers.pc,
                            opcode,
                            cycles,
                        });
                        Ok(cycles)
                    }
                    Err(BackendError::CpuAddressError { .. }) => {
                        self.enter_exception(bus, 3, None)?;
                        self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                            vector: 3,
                            pc: start_pc,
                        });
                        Ok(ADDRESS_ERROR_ENTRY_CYCLES)
                    }
                    Err(e) => Err(e),
                }
            })() {
                Ok(cycles) => cycles,
                Err(BackendError::CpuAddressError { .. }) => {
                    // Address error during fetch/decode - enter vector 3
                    self.enter_exception(bus, 3, None)?;
                    self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                        vector: 3,
                        pc: start_pc,
                    });
                    ADDRESS_ERROR_ENTRY_CYCLES
                }
                Err(e) => return Err(e),
            };

            consumed = consumed.saturating_add(instruction_cycles);
        }

        self.state.total_cycles = self.state.total_cycles.saturating_add(u64::from(consumed));
        Ok(consumed)
    }

    fn save_state(&self) -> Result<Vec<u8>, BackendError> {
        Ok(self.encode_state())
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), BackendError> {
        self.decode_state(bytes)
    }

    fn set_debug_probe(
        &mut self,
        probe: Option<Box<dyn M68kDebugProbe>>,
    ) -> Result<(), BackendError> {
        self.debug_probe = probe;
        Ok(())
    }

    fn debug_registers(&self) -> Result<M68kDebugRegisters, BackendError> {
        Ok(M68kDebugRegisters {
            d: self.state.registers.d,
            a: self.state.registers.a,
            pc: self.state.registers.pc,
            sr: self.state.sr.to_u16(),
        })
    }
}

fn read_exact<'a>(
    bytes: &'a [u8],
    cursor: &mut usize,
    len: usize,
) -> Result<&'a [u8], BackendError> {
    let end = cursor.checked_add(len).ok_or(BackendError::SnapshotFormat(
        "in-house m68k cursor overflow",
    ))?;
    let slice = bytes.get(*cursor..end).ok_or(BackendError::SnapshotFormat(
        "in-house m68k snapshot truncated",
    ))?;
    *cursor = end;
    Ok(slice)
}

fn read_u16(bytes: &[u8], cursor: &mut usize) -> Result<u16, BackendError> {
    let raw = read_exact(bytes, cursor, 2)?;
    Ok(u16::from_be_bytes([raw[0], raw[1]]))
}

fn read_u32(bytes: &[u8], cursor: &mut usize) -> Result<u32, BackendError> {
    let raw = read_exact(bytes, cursor, 4)?;
    Ok(u32::from_be_bytes([raw[0], raw[1], raw[2], raw[3]]))
}

fn read_u64(bytes: &[u8], cursor: &mut usize) -> Result<u64, BackendError> {
    let raw = read_exact(bytes, cursor, 8)?;
    Ok(u64::from_be_bytes([
        raw[0], raw[1], raw[2], raw[3], raw[4], raw[5], raw[6], raw[7],
    ]))
}
