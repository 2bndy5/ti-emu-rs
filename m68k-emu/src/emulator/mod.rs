use super::{M68kBus, M68kCore, M68kDebugEvent, M68kDebugProbe, M68kDebugRegisters};
use crate::{M68kError, M68kModel, error::OperationKind};

mod constants;
use constants::*;

mod executor;
use executor::InstructionsExecutor;

mod instructions;
use instructions::{DecodedInstruction, OperandSize};

mod decoder;
use decoder::InstructionDecoder;

pub mod snapshot;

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
struct CoreState {
    registers: RegisterFile,
    sr: StatusRegisterModel,
    total_cycles: u64,
}

/// Staged in-house Motorola 68000 core scaffold.
///
/// This implementation provides the initial fetch/decode/execute loop,
/// register model, status register model, and deterministic cycle accounting.
pub struct M68k<T>
where
    T: M68kDebugProbe,
{
    model: M68kModel,
    state: CoreState,
    debug_probe: Option<T>,
    pending_trace_pc: Option<u32>,
    // Set when an exception entry pushed the 14-byte MC68000 address-error frame
    // so `RTE` can restore using the extended layout instead of the normal
    // (SR,PC) pair at the top of the stack.
    last_exception_frame_was_address_error: bool,
}

impl<T> Default for M68k<T>
where
    T: M68kDebugProbe,
{
    fn default() -> Self {
        Self {
            model: M68kModel::Mc68000,
            state: CoreState::default(),
            debug_probe: None,
            pending_trace_pc: None,
            last_exception_frame_was_address_error: false,
        }
    }
}

impl<T> M68k<T>
where
    T: M68kDebugProbe,
{
    /// Creates a new in-house core scaffold in power-on state.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Creates a new in-house core scaffold for the provided 68k model.
    #[must_use]
    pub fn new_with_model(model: M68kModel) -> Self {
        Self {
            model,
            ..Self::default()
        }
    }

    /// Returns the configured CPU model variant for this core instance.
    #[must_use]
    pub const fn model(&self) -> M68kModel {
        self.model
    }

    /// Installs a low-level debugger probe for CPU execution events.
    pub fn set_debug_probe(&mut self, probe: Option<T>) {
        self.debug_probe = probe;
    }

    /// Removes the currently configured CPU debugger probe.
    pub fn clear_debug_probe(&mut self) {
        self.debug_probe = None;
    }

    pub(crate) fn emit_debug_event(&mut self, event: M68kDebugEvent) -> Result<(), M68kError> {
        if let Some(probe) = self.debug_probe.as_mut() {
            probe.on_event(&event)?;
        }
        Ok(())
    }

    fn fetch_opcode(&mut self, bus: &mut dyn M68kBus) -> Result<u16, M68kError> {
        let pc = self.state.registers.pc;
        let opcode = self.read_aligned16(bus, pc)?;
        self.state.registers.pc = pc.wrapping_add(2);
        Ok(opcode)
    }

    fn fetch_extension_word(&mut self, bus: &mut dyn M68kBus) -> Result<u16, M68kError> {
        let pc = self.state.registers.pc;
        let value = self.read_aligned16(bus, pc)?;
        self.state.registers.pc = pc.wrapping_add(2);
        Ok(value)
    }

    fn fetch_extension_long(&mut self, bus: &mut dyn M68kBus) -> Result<u32, M68kError> {
        let upper = u32::from(self.fetch_extension_word(bus)?);
        let lower = u32::from(self.fetch_extension_word(bus)?);
        Ok((upper << 16) | lower)
    }

    fn decode_branch_displacement(
        &mut self,
        bus: &mut dyn M68kBus,
        opcode: u16,
    ) -> Result<i16, M68kError> {
        let displacement = (opcode & 0x00ff) as u8;
        if displacement == 0 {
            Ok((self.fetch_extension_word(bus)? as i16).wrapping_sub(2))
        } else {
            Ok((displacement as i8) as i16)
        }
    }

    fn apply_displacement(base: u32, displacement: i16) -> u32 {
        base.wrapping_add_signed(i32::from(displacement))
    }

    fn move_source_fault_frame_pc(start_pc: u32, opcode: u16) -> u32 {
        let mode = (opcode >> 3) & 0x0007;
        let reg = opcode & 0x0007;
        match (mode, reg) {
            (7, 0) => start_pc.wrapping_add(4),
            (7, 1) => start_pc.wrapping_add(6),
            _ => start_pc.wrapping_add(2),
        }
    }

    /// Fetches immediate value from bus, masked to size.
    fn fetch_immediate_value(
        &mut self,
        bus: &mut dyn M68kBus,
        size: OperandSize,
    ) -> Result<u32, M68kError> {
        match size {
            OperandSize::Byte => Ok((self.fetch_extension_word(bus)? & 0x00ff) as u32),
            OperandSize::Word => Ok(self.fetch_extension_word(bus)? as u32),
            OperandSize::Long => self.fetch_extension_long(bus),
        }
    }

    /// Applies a PC-relative branch if the condition is true.
    fn branch_if(&mut self, displacement: i16, condition: bool) -> u32 {
        if condition {
            self.state.registers.pc =
                Self::apply_displacement(self.state.registers.pc, displacement);
        }
        BRA_CYCLES
    }

    /// Checks that the CPU is in supervisor mode. If not, enters the privilege
    /// violation exception and returns false. Returns true if supervisor mode.
    fn require_supervisor(&mut self, bus: &mut dyn M68kBus, pc: u32) -> Result<bool, M68kError> {
        if self.state.sr.supervisor {
            return Ok(true);
        }

        // Privilege violations stack the faulting instruction PC rather than
        // the post-fetch PC.
        self.state.registers.pc = pc;
        self.enter_exception(bus, 8, None)?;
        self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 8, pc })?;
        Ok(false)
    }

    fn update_flags_add(&mut self, source: u32, dest: u32, result: u32, size: OperandSize) {
        let sign_bit = match size {
            OperandSize::Byte => 0x80u32,
            OperandSize::Word => 0x8000u32,
            OperandSize::Long => 0x80000000u32,
        };
        let mask = match size {
            OperandSize::Byte => 0xFFu32,
            OperandSize::Word => 0xFFFFu32,
            OperandSize::Long => 0xFFFFFFFFu32,
        };

        let source = source & mask;
        let dest = dest & mask;
        let result = result & mask;

        let src_sign = (source & sign_bit) != 0;
        let dst_sign = (dest & sign_bit) != 0;
        let res_sign = (result & sign_bit) != 0;

        self.state.sr.negative = res_sign;
        self.state.sr.zero = result == 0;
        self.state.sr.overflow = src_sign == dst_sign && src_sign != res_sign;
        self.state.sr.carry = (u64::from(dest) + u64::from(source)) > u64::from(mask);
        self.state.sr.extend = self.state.sr.carry;
    }

    fn update_flags_sub(&mut self, source: u32, dest: u32, result: u32, size: OperandSize) {
        let sign_bit = match size {
            OperandSize::Byte => 0x80u32,
            OperandSize::Word => 0x8000u32,
            OperandSize::Long => 0x80000000u32,
        };
        let mask = match size {
            OperandSize::Byte => 0xFFu32,
            OperandSize::Word => 0xFFFFu32,
            OperandSize::Long => 0xFFFFFFFFu32,
        };

        let src_sign = (source & sign_bit) != 0;
        let dst_sign = (dest & sign_bit) != 0;
        let res_sign = (result & sign_bit) != 0;

        self.state.sr.negative = res_sign;
        self.state.sr.zero = (result & mask) == 0;
        self.state.sr.overflow = src_sign != dst_sign && dst_sign != res_sign;
        self.state.sr.carry = src_sign && !dst_sign || res_sign && (src_sign || !dst_sign);
        self.state.sr.extend = self.state.sr.carry;
    }

    fn maybe_service_interrupt(&mut self, bus: &mut dyn M68kBus) -> Result<u32, M68kError> {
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
        self.emit_debug_event(M68kDebugEvent::InterruptAccepted { level, vector })?;

        Ok(INTERRUPT_ENTRY_CYCLES)
    }

    fn enter_exception(
        &mut self,
        bus: &mut dyn M68kBus,
        vector: u16,
        new_interrupt_mask: Option<u8>,
    ) -> Result<(), M68kError> {
        self.enter_exception_with_pc_override(bus, vector, new_interrupt_mask, None)
    }

    fn enter_exception_with_pc_override(
        &mut self,
        bus: &mut dyn M68kBus,
        vector: u16,
        new_interrupt_mask: Option<u8>,
        captured_pc_override: Option<u32>,
    ) -> Result<(), M68kError> {
        match self.enter_exception_frame(bus, vector, new_interrupt_mask, captured_pc_override) {
            Ok(()) => Ok(()),
            Err(error) => self.handle_exception_entry_fault(bus, vector, error),
        }
    }

    fn enter_execution_address_error(
        &mut self,
        bus: &mut dyn M68kBus,
        opcode: u16,
        fault_address: u32,
        operation: OperationKind,
        frame_pc_override: Option<u32>,
        status_word_override: Option<u16>,
    ) -> Result<(), M68kError> {
        match self.enter_execution_address_error_frame(
            bus,
            opcode,
            fault_address,
            operation,
            frame_pc_override,
            status_word_override,
        ) {
            Ok(()) => Ok(()),
            Err(error) => self.handle_exception_entry_fault(bus, 3, error),
        }
    }

    fn enter_execution_address_error_frame(
        &mut self,
        bus: &mut dyn M68kBus,
        opcode: u16,
        fault_address: u32,
        operation: OperationKind,
        frame_pc_override: Option<u32>,
        status_word_override: Option<u16>,
    ) -> Result<(), M68kError> {
        let is_write_fault = operation.is_write();
        let is_fetch_fault = operation.is_fetch();
        let is_program_space_fault = is_fetch_fault || operation.is_read_pc();
        let mut frame_sr = self.state.sr.to_u16();
        if is_write_fault && !operation.preserve_ccr_on_write_fault() {
            // For write-fault address errors, fixtures preserve X/N and clear Z/V/C.
            frame_sr &= !0x0007;
            if operation.clear_negative_on_write_fault() {
                frame_sr &= !0x0008;
            }
        }
        let frame_pc = frame_pc_override.unwrap_or_else(|| {
            if is_write_fault {
                self.state.registers.pc.wrapping_add(2)
            } else {
                self.state.registers.pc
            }
        });
        let fc_nibble: u16 = if is_program_space_fault {
            if self.state.sr.supervisor { 0x6 } else { 0x2 }
        } else if self.state.sr.supervisor {
            0x5
        } else {
            0x1
        };
        let status_word = status_word_override.unwrap_or_else(|| {
            let base = (opcode & 0xffe0) | fc_nibble;
            if is_write_fault { base } else { base | 0x0010 }
        });

        self.switch_supervisor(true);
        self.state.sr.trace = false;
        if is_write_fault && !operation.preserve_ccr_on_write_fault() {
            if operation.clear_negative_on_write_fault() {
                self.state.sr.negative = false;
            }
            self.state.sr.zero = false;
            self.state.sr.overflow = false;
            self.state.sr.carry = false;
        }

        // Diagnostic: emit debug event with the frame PC so test probe
        // can print and help diagnose DBcc/Bcc parity issues.
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 3,
            pc: frame_pc,
        });

        // Extra diagnostics: emit computed frame values so test logs can
        // be correlated with actual pushes (helps debug RTE/stack parity).
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 0x0f10,
            pc: frame_pc,
        });
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 0x0f11,
            pc: u32::from(frame_sr),
        });
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 0x0f12,
            pc: u32::from(opcode),
        });
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 0x0f13,
            pc: fault_address,
        });
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 0x0f14,
            pc: u32::from(status_word),
        });

        // 14-byte address-error frame (MC68000):
        //   status word, fault address, opcode, SR, PC
        // Push in reverse of the logical order so the final memory layout
        // (low->high) becomes: status_word, fault_address, opcode, SR, PC.
        self.push32_with_context(bus, frame_pc, 3, "push-pc")?;
        self.push16_with_context(bus, frame_sr, 3, "push-sr")?;
        self.push16_with_context(bus, opcode, 3, "push-opcode")?;
        self.push32_with_context(bus, fault_address, 3, "push-fault-address")?;
        // Emit the computed status_word so the PrintProbe shows its value
        // and we can compare with the fixture expectation.
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 3,
            pc: u32::from(status_word),
        });
        // Extra: emit the addresses and byte values for the status_word
        // as it will be pushed so we can directly correlate with bus writes.
        // The status word will be written by the next 16-bit push, which
        // decrements the active SP by 2. Compute that address for
        // diagnostics so emitted addresses match the bus writes.
        let status_addr = self.active_sp().wrapping_sub(2);
        let s_b0 = ((status_word >> 8) & 0xff) as u8;
        let s_b1 = (status_word & 0xff) as u8;
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 0x0f20,
            pc: status_addr,
        });
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 0x0f21,
            pc: u32::from(s_b0),
        });
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
            vector: 0x0f22,
            pc: u32::from(s_b1),
        });
        self.push16_with_context(bus, status_word, 3, "push-status-word")?;

        let vector_address = 12;
        self.state.registers.pc =
            self.read_aligned32_with_context(bus, vector_address, 3, "fetch-vector")?;

        // Mark that we pushed the MC68000 14-byte address-error frame so
        // `RTE` can restore the correct (SR,PC) pair which live deeper in
        // the frame rather than at the top of the stack.
        self.last_exception_frame_was_address_error = true;

        Ok(())
    }

    fn enter_exception_frame(
        &mut self,
        bus: &mut dyn M68kBus,
        vector: u16,
        new_interrupt_mask: Option<u8>,
        captured_pc_override: Option<u32>,
    ) -> Result<(), M68kError> {
        let captured_sr = self.state.sr.to_u16();
        let captured_pc = captured_pc_override.unwrap_or(self.state.registers.pc);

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

        // Normal exception frame pushed; clear the address-error frame flag.
        self.last_exception_frame_was_address_error = false;

        Ok(())
    }

    fn handle_exception_entry_fault(
        &mut self,
        bus: &mut dyn M68kBus,
        vector: u16,
        error: M68kError,
    ) -> Result<(), M68kError> {
        if vector == 2 {
            return Err(M68kError::NestedExceptionFault {
                active_vector: vector,
                nested_vector: 2,
                reason: Self::classify_fault_reason(&error),
            })?;
        }

        if self.enter_exception_frame(bus, 2, None, None).is_err() {
            return Err(M68kError::NestedExceptionFault {
                active_vector: vector,
                nested_vector: 2,
                reason: Self::classify_fault_reason(&error),
            })?;
        }

        Err(M68kError::ExceptionEntryFault {
            vector,
            stage: "exception-entry",
            reason: Self::classify_fault_reason(&error),
        })
    }

    fn classify_fault_reason(error: &M68kError) -> &'static str {
        match error {
            M68kError::CpuAddressError { .. } => "address-error",
            M68kError::AddressOutOfRange(_) => "bus-error",
            M68kError::ReadOnlyRegion(_) => "bus-write-protection",
            M68kError::ExceptionEntryFault { reason, .. }
            | M68kError::NestedExceptionFault { reason, .. } => reason,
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

    fn push16(&mut self, bus: &mut dyn M68kBus, value: u16) -> Result<(), M68kError> {
        let sp = self.active_sp().wrapping_sub(2);
        // Emit debug events for the two bytes that will be written by the
        // aligned write so probes can correlate pushes to memory writes.
        let addr0 = self.external_bus_address(sp);
        let b0 = ((value >> 8) & 0xff) as u8;
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0400, pc: addr0 });
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0401, pc: u32::from(b0) });

        let addr1 = self.external_bus_address(sp.wrapping_add(1));
        let b1 = (value & 0xff) as u8;
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0400, pc: addr1 });
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0401, pc: u32::from(b1) });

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
    ) -> Result<(), M68kError> {
        // Emit debug event with the address that will be written so test
        // probe can log the push ordering.
        let sp = self.active_sp().wrapping_sub(2);
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector, pc: sp });
        // Also emit the 16-bit value being pushed for diagnosis.
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: vector.wrapping_add(0x100), pc: u32::from(value) });
        self.push16(bus, value).map_err(|error| M68kError::ExceptionEntryFault {
            vector,
            stage,
            reason: Self::classify_fault_reason(&error),
        })
    }

    fn push32(&mut self, bus: &mut dyn M68kBus, value: u32) -> Result<(), M68kError> {
        let sp = self.active_sp().wrapping_sub(4);
        // Emit debug events for the four bytes that will be written by the
        // aligned write so probes can correlate pushes to memory writes.
        let b0_addr = self.external_bus_address(sp);
        let b0 = ((value >> 24) & 0xff) as u8;
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0400, pc: b0_addr });
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0401, pc: u32::from(b0) });

        let b1_addr = self.external_bus_address(sp.wrapping_add(1));
        let b1 = ((value >> 16) & 0xff) as u8;
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0400, pc: b1_addr });
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0401, pc: u32::from(b1) });

        let b2_addr = self.external_bus_address(sp.wrapping_add(2));
        let b2 = ((value >> 8) & 0xff) as u8;
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0400, pc: b2_addr });
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0401, pc: u32::from(b2) });

        let b3_addr = self.external_bus_address(sp.wrapping_add(3));
        let b3 = (value & 0xff) as u8;
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0400, pc: b3_addr });
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0401, pc: u32::from(b3) });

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
    ) -> Result<(), M68kError> {
        let sp = self.active_sp().wrapping_sub(4);
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector, pc: sp });
        // Also emit the 32-bit value being pushed for diagnosis.
        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: vector.wrapping_add(0x200), pc: value });
        self.push32(bus, value).map_err(|error| M68kError::ExceptionEntryFault {
            vector,
            stage,
            reason: Self::classify_fault_reason(&error),
        })
    }

    fn pop16(&mut self, bus: &mut dyn M68kBus) -> Result<u16, M68kError> {
        let sp = self.active_sp();
        let value = self.read_aligned16(bus, sp)?;
        self.set_active_sp(sp.wrapping_add(2));
        Ok(value)
    }

    fn pop32(&mut self, bus: &mut dyn M68kBus) -> Result<u32, M68kError> {
        let sp = self.active_sp();
        let value = self.read_aligned32(bus, sp)?;
        self.set_active_sp(sp.wrapping_add(4));
        Ok(value)
    }

    fn read_operand(
        &mut self,
        bus: &mut dyn M68kBus,
        source: u32,
        size: OperandSize,
    ) -> Result<u32, M68kError> {
        match size {
            OperandSize::Byte => Ok(u32::from(bus.read8(self.external_bus_address(source))?)),
            OperandSize::Word => Ok(u32::from(self.read_aligned16(bus, source)?)),
            OperandSize::Long => self.read_aligned32(bus, source),
        }
    }

    fn write_operand(
        &mut self,
        bus: &mut dyn M68kBus,
        destination: u32,
        size: OperandSize,
        value: u32,
    ) -> Result<(), M68kError> {
        match size {
            OperandSize::Byte => {
                let addr = self.external_bus_address(destination);
                let byte = value as u8;
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0400, pc: addr });
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0401, pc: u32::from(byte) });
                bus.write8(addr, byte)
            }
            OperandSize::Word => {
                // Enforce alignment for word writes so misaligned accesses
                // generate a CPU address error on MC68000.
                self.ensure_alignment(destination, OperandSize::Word, OperationKind::new().with_is_write(true))?;
                let addr = self.external_bus_address(destination);
                let b0 = ((value >> 8) & 0xff) as u8;
                let b1 = (value & 0xff) as u8;
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0400, pc: addr });
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0401, pc: u32::from(b0) });
                bus.write8(addr, b0)?;
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0400, pc: addr.wrapping_add(1) });
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0401, pc: u32::from(b1) });
                bus.write8(addr.wrapping_add(1), b1)
            }
            OperandSize::Long => {
                // Enforce alignment for long writes so misaligned accesses
                // generate a CPU address error on MC68000.
                self.ensure_alignment(destination, OperandSize::Long, OperationKind::new().with_is_write(true))?;
                let addr = self.external_bus_address(destination);
                let b0 = ((value >> 24) & 0xff) as u8;
                let b1 = ((value >> 16) & 0xff) as u8;
                let b2 = ((value >> 8) & 0xff) as u8;
                let b3 = (value & 0xff) as u8;
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0400, pc: addr });
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0401, pc: u32::from(b0) });
                bus.write8(addr, b0)?;
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0400, pc: addr.wrapping_add(1) });
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0401, pc: u32::from(b1) });
                bus.write8(addr.wrapping_add(1), b1)?;
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0400, pc: addr.wrapping_add(2) });
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0401, pc: u32::from(b2) });
                bus.write8(addr.wrapping_add(2), b2)?;
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0400, pc: addr.wrapping_add(3) });
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered { vector: 0x0401, pc: u32::from(b3) });
                bus.write8(addr.wrapping_add(3), b3)
            }
        }
    }

    fn read_aligned16(&self, bus: &mut dyn M68kBus, address: u32) -> Result<u16, M68kError> {
        self.ensure_alignment(
            address,
            OperandSize::Word,
            OperationKind::new().with_is_read(true),
        )?;
        let hi = u16::from(bus.read8(self.external_bus_address(address))?);
        let lo = u16::from(bus.read8(self.external_bus_address(address.wrapping_add(1)))?);
        Ok((hi << 8) | lo)
    }

    fn read_aligned32(&self, bus: &mut dyn M68kBus, address: u32) -> Result<u32, M68kError> {
        self.ensure_alignment(
            address,
            OperandSize::Long,
            OperationKind::new().with_is_read(true),
        )?;
        let b0 = u32::from(bus.read8(self.external_bus_address(address))?);
        let b1 = u32::from(bus.read8(self.external_bus_address(address.wrapping_add(1)))?);
        let b2 = u32::from(bus.read8(self.external_bus_address(address.wrapping_add(2)))?);
        let b3 = u32::from(bus.read8(self.external_bus_address(address.wrapping_add(3)))?);
        Ok((b0 << 24) | (b1 << 16) | (b2 << 8) | b3)
    }

    fn read_aligned32_with_context(
        &self,
        bus: &mut dyn M68kBus,
        address: u32,
        vector: u16,
        stage: &'static str,
    ) -> Result<u32, M68kError> {
        self.read_aligned32(bus, address)
            .map_err(|error| M68kError::ExceptionEntryFault {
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
    ) -> Result<(), M68kError> {
        self.ensure_alignment(
            address,
            OperandSize::Word,
            OperationKind::new().with_is_write(true),
        )?;
        bus.write8(
            self.external_bus_address(address),
            ((value >> 8) & 0xff) as u8,
        )?;
        bus.write8(
            self.external_bus_address(address.wrapping_add(1)),
            (value & 0xff) as u8,
        )
    }

    fn write_aligned32(
        &self,
        bus: &mut dyn M68kBus,
        address: u32,
        value: u32,
    ) -> Result<(), M68kError> {
        self.ensure_alignment(
            address,
            OperandSize::Long,
            OperationKind::new().with_is_write(true),
        )?;
        bus.write8(
            self.external_bus_address(address),
            ((value >> 24) & 0xff) as u8,
        )?;
        bus.write8(
            self.external_bus_address(address.wrapping_add(1)),
            ((value >> 16) & 0xff) as u8,
        )?;
        bus.write8(
            self.external_bus_address(address.wrapping_add(2)),
            ((value >> 8) & 0xff) as u8,
        )?;
        bus.write8(
            self.external_bus_address(address.wrapping_add(3)),
            (value & 0xff) as u8,
        )
    }

    fn external_bus_address(&self, address: u32) -> u32 {
        match self.model {
            M68kModel::Mc68000 | M68kModel::Mc68010 => address & 0x00ff_ffff,
            M68kModel::Mc68020 | M68kModel::Mc68030 | M68kModel::Mc68040 => address,
        }
    }

    fn ensure_alignment(
        &self,
        address: u32,
        size: OperandSize,
        operation: OperationKind,
    ) -> Result<(), M68kError> {
        if matches!(size, OperandSize::Word | OperandSize::Long) && (address & 1) != 0 {
            let access_size = match size {
                OperandSize::Word => 16,
                OperandSize::Long => 32,
                OperandSize::Byte => 8,
            };
            return Err(M68kError::CpuAddressError {
                address,
                access_size,
                operation,
            });
        }
        Ok(())
    }
}

impl<T> M68kCore<T> for M68k<T>
where
    T: M68kDebugProbe,
{
    fn reset(&mut self, bus: &mut dyn M68kBus) -> Result<(), M68kError> {
        self.state = CoreState::default();
        self.pending_trace_pc = None;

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
    ) -> Result<u32, M68kError> {
        if cycle_budget == 0 {
            return Ok(0);
        }

        let mut consumed = 0_u32;
        while consumed < cycle_budget {
            if let Some(trace_pc) = self.pending_trace_pc.take() {
                self.enter_exception(bus, 9, None)?;
                self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                    vector: 9,
                    pc: trace_pc,
                })?;
                consumed = consumed.saturating_add(TRACE_ENTRY_CYCLES);
                continue;
            }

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
                })?;
                // Emit SR snapshot before instruction executes (diagnostic only).
                let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                    vector: 0x0200,
                    pc: u32::from(self.state.sr.to_u16()),
                });
                let instruction = self.decode(bus, opcode)?;

                // Try to execute instruction; catch address errors and convert to vector 3.
                match self.execute_instruction(bus, instruction, start_pc) {
                    Ok(cycles) => {
                        if (self.state.registers.pc & 1) != 0 {
                            let is_dbcc = (opcode & 0xf0f8) == 0x50c8;
                            let odd_fetch_pc = self.state.registers.pc;
                            let frame_pc_override = if (opcode & 0xff00) == 0x6100 {
                                Some(odd_fetch_pc)
                            } else if is_dbcc {
                                Some(start_pc.wrapping_add(4))
                            } else if (opcode & 0xf000) == 0x6000 {
                                Some(start_pc.wrapping_add(2))
                            // RTE special-case: use post-word PC (start_pc + 2)
                            // when RTE leads to an address-error so the
                            // pushed frame matches fixture expectations.
                            } else if opcode == 0x4e73 {
                                Some(start_pc.wrapping_add(2))
                            } else {
                                Some(start_pc)
                            };
                            self.enter_execution_address_error(
                                bus,
                                opcode,
                                odd_fetch_pc,
                                OperationKind::new().with_is_fetch(true),
                                frame_pc_override,
                                None,
                            )?;
                            self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                                vector: 3,
                                pc: start_pc,
                            })?;
                            return Ok(ADDRESS_ERROR_ENTRY_CYCLES);
                        }

                        if self.state.sr.trace {
                            self.pending_trace_pc = Some(start_pc);
                        }

                        // Emit SR snapshot after instruction executes (diagnostic only).
                        let _ = self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                            vector: 0x0201,
                            pc: u32::from(self.state.sr.to_u16()),
                        });

                        self.emit_debug_event(M68kDebugEvent::InstructionEnd {
                            start_pc,
                            end_pc: self.state.registers.pc,
                            opcode,
                            cycles,
                        })?;
                        Ok(cycles)
                    }
                    Err(M68kError::CpuAddressError {
                        address,
                        access_size,
                        operation,
                    }) => {
                        let frame_pc_override = if matches!(opcode & 0xf000, 0x1000 | 0x2000 | 0x3000)
                            && operation.is_read()
                            && !operation.is_write()
                            && !operation.is_modify()
                        {
                            Some(Self::move_source_fault_frame_pc(start_pc, opcode))
                        } else if (opcode & 0xffc0) == 0x4ec0 && operation.is_fetch() {
                            Some(start_pc.wrapping_add(2))
                        } else {
                            operation.frame_pc_override(self.state.registers.pc, access_size)
                        };
                        self.enter_execution_address_error(
                            bus,
                            opcode,
                            address,
                            operation,
                            frame_pc_override,
                            None,
                        )?;
                        self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                            vector: 3,
                            pc: start_pc,
                        })?;
                        Ok(ADDRESS_ERROR_ENTRY_CYCLES)
                    }
                    Err(e) => Err(e),
                }
            })() {
                Ok(cycles) => cycles,
                Err(M68kError::CpuAddressError { .. }) => {
                    // Address error during fetch/decode - enter vector 3
                    self.enter_exception(bus, 3, None)?;
                    self.emit_debug_event(M68kDebugEvent::ExceptionEntered {
                        vector: 3,
                        pc: start_pc,
                    })?;
                    ADDRESS_ERROR_ENTRY_CYCLES
                }
                Err(e) => return Err(e),
            };

            consumed = consumed.saturating_add(instruction_cycles);
        }

        self.state.total_cycles = self.state.total_cycles.saturating_add(u64::from(consumed));
        Ok(consumed)
    }

    fn save_state(&self) -> Result<[u8; 92], M68kError> {
        Ok(self.encode_state())
    }

    fn load_state(&mut self, bytes: &[u8]) -> Result<(), M68kError> {
        self.decode_state(bytes)?;
        self.pending_trace_pc = None;
        Ok(())
    }

    fn set_debug_probe(&mut self, probe: Option<T>) -> Result<(), M68kError> {
        self.debug_probe = probe;
        Ok(())
    }

    fn debug_registers(&self) -> Result<M68kDebugRegisters, M68kError> {
        Ok(M68kDebugRegisters {
            d: self.state.registers.d,
            a: self.state.registers.a,
            pc: self.state.registers.pc,
            sr: self.state.sr.to_u16(),
        })
    }
}

#[cfg(test)]
mod test_fixtures;

#[cfg(test)]
mod tests;
