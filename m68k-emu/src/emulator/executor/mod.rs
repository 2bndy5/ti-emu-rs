use super::{
    constants::*,
    instructions::{
        BitOperation, DecodedInstruction, EffectiveAddress, OperandSize, ShiftCount, ShiftKind,
    },
};
use crate::{M68k, M68kBus, M68kDebugProbe, M68kError, error::OperationKind};

mod ops;

pub(super) trait InstructionsExecutor {
    fn execute_instruction(
        &mut self,
        bus: &mut dyn M68kBus,
        instruction: DecodedInstruction,
        start_pc: u32,
    ) -> Result<u32, M68kError>;
}

impl<T> InstructionsExecutor for M68k<T>
where
    T: M68kDebugProbe,
{
    fn execute_instruction(
        &mut self,
        bus: &mut dyn M68kBus,
        instruction: DecodedInstruction,
        start_pc: u32,
    ) -> Result<u32, M68kError> {
        if let Some(result) = ops::branches::execute(self, bus, instruction) {
            return result;
        }
        if let Some(result) = ops::data_move::execute(self, bus, instruction) {
            return result;
        }
        if let Some(result) = ops::arith::execute(self, bus, instruction, start_pc) {
            return result;
        }
        if let Some(result) = ops::bit_ops::execute(self, bus, instruction) {
            return result;
        }
        if let Some(result) = ops::control::execute(self, bus, instruction, start_pc) {
            return result;
        }

        Ok(ILLEGAL_ENTRY_CYCLES)
    }
}

impl<T> M68k<T>
where
    T: M68kDebugProbe,
{
    fn read_addr_reg(&self, reg: usize) -> u32 {
        if reg == 7 {
            self.active_sp()
        } else {
            self.state.registers.a[reg]
        }
    }

    fn write_addr_reg(&mut self, reg: usize, value: u32) {
        if reg == 7 {
            self.set_active_sp(value);
        } else {
            self.state.registers.a[reg] = value;
        }
    }

    fn effective_address_value(&self, ea: EffectiveAddress) -> Result<u32, M68kError> {
        match ea {
            EffectiveAddress::AddrIndirect(n) => Ok(self.read_addr_reg(n)),
            EffectiveAddress::AddrDisplace { reg, displacement } => {
                Ok(self.read_addr_reg(reg).wrapping_add(displacement as u32))
            }
            EffectiveAddress::AddrIndex(addr)
            | EffectiveAddress::AbsShort(addr)
            | EffectiveAddress::AbsLong(addr)
            | EffectiveAddress::PcDisplace(addr)
            | EffectiveAddress::PcIndex(addr) => Ok(addr),
            _ => Err(M68kError::Unsupported("invalid LEA source")),
        }
    }

    fn mask_for_size(&self, size: OperandSize) -> u32 {
        match size {
            OperandSize::Byte => 0x0000_00ff,
            OperandSize::Word => 0x0000_ffff,
            OperandSize::Long => 0xffff_ffff,
        }
    }

    fn sign_bit(&self, size: OperandSize) -> u32 {
        match size {
            OperandSize::Byte => 0x0000_0080,
            OperandSize::Word => 0x0000_8000,
            OperandSize::Long => 0x8000_0000,
        }
    }

    fn read_data_reg_sized(&self, register: usize, size: OperandSize) -> u32 {
        self.state.registers.d[register] & self.mask_for_size(size)
    }

    fn update_logic_flags(&mut self, value: u32, size: OperandSize) {
        let sign_bit = self.sign_bit(size);
        let masked = value & self.mask_for_size(size);
        self.state.sr.negative = (masked & sign_bit) != 0;
        self.state.sr.zero = masked == 0;
        self.state.sr.overflow = false;
        self.state.sr.carry = false;
    }

    fn write_data_reg_sized(&mut self, register: usize, size: OperandSize, value: u32) {
        let current = self.state.registers.d[register];
        let next = match size {
            OperandSize::Byte => (current & 0xffff_ff00) | (value & 0x0000_00ff),
            OperandSize::Word => (current & 0xffff_0000) | (value & 0x0000_ffff),
            OperandSize::Long => value,
        };
        self.state.registers.d[register] = next;
    }

    fn update_bit_test_zero(&mut self, value: u32, bit: u32) {
        self.state.sr.zero = (value & (1u32 << bit)) == 0;
    }

    fn execute_bit_op_on_ea(
        &mut self,
        bus: &mut dyn M68kBus,
        operation: BitOperation,
        bit_source: u32,
        dest: EffectiveAddress,
    ) -> Result<(), M68kError> {
        let is_data_reg = matches!(dest, EffectiveAddress::DataReg(_));
        let bit = if is_data_reg {
            bit_source & 0x1f
        } else {
            bit_source & 0x07
        };
        let size = if is_data_reg {
            OperandSize::Long
        } else {
            OperandSize::Byte
        };

        let value = self.read_ea(bus, dest, size)?;
        self.update_bit_test_zero(value, bit);

        let next = match operation {
            BitOperation::Test => None,
            BitOperation::Change => Some(value ^ (1u32 << bit)),
            BitOperation::Clear => Some(value & !(1u32 << bit)),
            BitOperation::Set => Some(value | (1u32 << bit)),
        };

        if let Some(new_value) = next {
            self.write_ea(bus, dest, size, new_value)?;
        }

        Ok(())
    }

    /// Execute a shift/rotate on data register `dest_reg` with the given count.
    fn execute_shift_rotate(
        &mut self,
        kind: ShiftKind,
        count: u32,
        dest_reg: usize,
        size: OperandSize,
    ) {
        let mask = self.mask_for_size(size);
        let sign_bit = self.sign_bit(size);
        let width = match size {
            OperandSize::Byte => 8u32,
            OperandSize::Word => 16,
            OperandSize::Long => 32,
        };
        let val = self.state.registers.d[dest_reg] & mask;

        if count == 0 {
            // Zero count: N/Z reflect operand, C=0, V=0, X unchanged.
            self.state.sr.negative = (val & sign_bit) != 0;
            self.state.sr.zero = val == 0;
            self.state.sr.overflow = false;
            self.state.sr.carry = false;
            return;
        }

        let (result, carry, overflow) = match kind {
            ShiftKind::Asl => {
                let effective = count.min(width);
                // V = 1 if the sign bit changes at any point during the shift.
                let orig_sign = (val & sign_bit) != 0;
                let mut v = false;
                let mut tmp = val;
                for _ in 0..effective {
                    tmp = (tmp << 1) & mask;
                    v |= ((tmp & sign_bit) != 0) != orig_sign;
                }
                let c = if effective <= width {
                    (val.wrapping_shr(width - effective)) & 1 != 0
                } else {
                    false
                };
                (tmp, c, v)
            }
            ShiftKind::Lsl => {
                let effective = count.min(width);
                let c = if effective <= width {
                    (val.wrapping_shr(width - effective)) & 1 != 0
                } else {
                    false
                };
                let result = if effective >= width {
                    0
                } else {
                    (val << effective) & mask
                };
                (result, c, false)
            }
            ShiftKind::Asr => {
                let effective = count.min(width);
                // Sign-extend within the operand size.
                let signed_val = match size {
                    OperandSize::Byte => (val as u8 as i8 as i32) as u32,
                    OperandSize::Word => (val as u16 as i16 as i32) as u32,
                    OperandSize::Long => val,
                };
                let c = (signed_val.wrapping_shr(effective - 1)) & 1 != 0;
                let shifted = if effective >= width {
                    if (signed_val & sign_bit) != 0 {
                        mask
                    } else {
                        0
                    }
                } else {
                    (signed_val >> effective) & mask
                };
                (shifted, c, false)
            }
            ShiftKind::Lsr => {
                let effective = count.min(width);
                let c = (val.wrapping_shr(effective - 1)) & 1 != 0;
                let result = if effective >= width {
                    0
                } else {
                    val >> effective
                };
                (result, c, false)
            }
            ShiftKind::Roxl => {
                let mut result = val;
                let mut x = self.state.sr.extend;
                for _ in 0..count {
                    let new_x = (result & sign_bit) != 0;
                    result = ((result << 1) & mask) | u32::from(u8::from(x));
                    x = new_x;
                }
                (result, x, false)
            }
            ShiftKind::Roxr => {
                let mut result = val;
                let mut x = self.state.sr.extend;
                for _ in 0..count {
                    let new_x = (result & 1) != 0;
                    result = (result >> 1) | (u32::from(u8::from(x)) << (width - 1));
                    x = new_x;
                }
                (result, x, false)
            }
            ShiftKind::Rol => {
                let effective = count % width;
                let shifted = if effective == 0 {
                    val
                } else {
                    ((val << effective) | (val >> (width - effective))) & mask
                };
                let c = shifted & 1 != 0;
                (shifted, c, false)
            }
            ShiftKind::Ror => {
                let effective = count % width;
                let shifted = if effective == 0 {
                    val
                } else {
                    ((val >> effective) | (val << (width - effective))) & mask
                };
                let c = (shifted & sign_bit) != 0;
                (shifted, c, false)
            }
        };

        self.write_data_reg_sized(dest_reg, size, result);
        self.state.sr.negative = (result & sign_bit) != 0;
        self.state.sr.zero = (result & mask) == 0;
        self.state.sr.overflow = overflow;
        self.state.sr.carry = carry;
        // Extend flag = carry for all shifts except zero-count case (handled above).
        if !matches!(kind, ShiftKind::Rol | ShiftKind::Ror) {
            self.state.sr.extend = carry;
        }
    }

    /// Return the byte increment for pre-decrement / post-increment addressing.
    /// Stack pointer (A7) uses 2 even for byte operands to stay word-aligned.
    fn ea_step(reg: usize, size: OperandSize) -> u32 {
        match size {
            OperandSize::Byte => {
                if reg == 7 {
                    2
                } else {
                    1
                }
            }
            OperandSize::Word => 2,
            OperandSize::Long => 4,
        }
    }

    /// Read a value from an effective address.
    fn read_ea(
        &mut self,
        bus: &mut dyn M68kBus,
        ea: EffectiveAddress,
        size: OperandSize,
    ) -> Result<u32, M68kError> {
        match ea {
            EffectiveAddress::DataReg(n) => Ok(self.read_data_reg_sized(n, size)),
            EffectiveAddress::AddrReg(n) => Ok(self.read_addr_reg(n)),
            EffectiveAddress::AddrIndirect(n) => {
                self.read_operand(bus, self.read_addr_reg(n), size)
            }
            EffectiveAddress::AddrPostInc(n) => {
                let addr = self.read_addr_reg(n);
                let value = self
                    .read_operand(bus, addr, size)
                    .map_err(|error| match error {
                        M68kError::CpuAddressError {
                            address,
                            access_size,
                            ..
                        } => {
                            if access_size == 16 {
                                self.write_addr_reg(n, addr.wrapping_add(Self::ea_step(n, size)));
                            }
                            M68kError::CpuAddressError {
                                address,
                                access_size,
                                operation: OperationKind::new()
                                    .with_is_read(true)
                                    .with_is_postinc(true),
                            }
                        }
                        other => other,
                    })?;
                self.write_addr_reg(n, addr.wrapping_add(Self::ea_step(n, size)));
                Ok(value)
            }
            EffectiveAddress::AddrPreDec(n) => {
                let addr = self.read_addr_reg(n).wrapping_sub(Self::ea_step(n, size));
                self.write_addr_reg(n, addr);
                self.read_operand(bus, addr, size)
                    .map_err(|error| match error {
                        M68kError::CpuAddressError {
                            address,
                            access_size,
                            ..
                        } => M68kError::CpuAddressError {
                            address,
                            access_size,
                            operation: OperationKind::new().with_is_read(true).with_is_predec(true),
                        },
                        other => other,
                    })
            }
            EffectiveAddress::AddrDisplace { reg, displacement } => {
                let addr = self.read_addr_reg(reg).wrapping_add(displacement as u32);
                self.read_operand(bus, addr, size)
                    .map_err(|error| match error {
                        M68kError::CpuAddressError {
                            address,
                            access_size,
                            ..
                        } => M68kError::CpuAddressError {
                            address,
                            access_size,
                            operation: OperationKind::new()
                                .with_is_read(true)
                                .with_is_displace(true),
                        },
                        other => other,
                    })
            }
            EffectiveAddress::AddrIndex(addr) => {
                self.read_operand(bus, addr, size)
                    .map_err(|error| match error {
                        M68kError::CpuAddressError {
                            address,
                            access_size,
                            ..
                        } => M68kError::CpuAddressError {
                            address,
                            access_size,
                            operation: OperationKind::new().with_is_read(true).with_is_index(true),
                        },
                        other => other,
                    })
            }
            EffectiveAddress::AbsShort(addr) | EffectiveAddress::AbsLong(addr) => {
                self.read_operand(bus, addr, size)
            }
            EffectiveAddress::PcDisplace(addr) => {
                self.read_operand(bus, addr, size)
                    .map_err(|error| match error {
                        M68kError::CpuAddressError {
                            address,
                            access_size,
                            ..
                        } => M68kError::CpuAddressError {
                            address,
                            access_size,
                            operation: OperationKind::new()
                                .with_is_read_pc(true)
                                .with_is_displace(true),
                        },
                        other => other,
                    })
            }
            EffectiveAddress::PcIndex(addr) => {
                self.read_operand(bus, addr, size)
                    .map_err(|error| match error {
                        M68kError::CpuAddressError {
                            address,
                            access_size,
                            ..
                        } => M68kError::CpuAddressError {
                            address,
                            access_size,
                            operation: OperationKind::new()
                                .with_is_read_pc(true)
                                .with_is_index(true),
                        },
                        other => other,
                    })
            }
            EffectiveAddress::Immediate(v) => Ok(v & self.mask_for_size(size)),
        }
    }

    /// Write a value to an effective address.
    fn write_ea(
        &mut self,
        bus: &mut dyn M68kBus,
        ea: EffectiveAddress,
        size: OperandSize,
        value: u32,
    ) -> Result<(), M68kError> {
        match ea {
            EffectiveAddress::DataReg(n) => {
                self.write_data_reg_sized(n, size, value);
                Ok(())
            }
            EffectiveAddress::AddrReg(n) => {
                // MOVEA: word operands are sign-extended to fill the full register.
                let next = match size {
                    OperandSize::Word => value as u16 as i16 as u32,
                    _ => value,
                };
                self.write_addr_reg(n, next);
                Ok(())
            }
            EffectiveAddress::AddrIndirect(n) => {
                self.write_operand(bus, self.read_addr_reg(n), size, value)
            }
            EffectiveAddress::AddrPostInc(n) => {
                let addr = self.read_addr_reg(n);
                self.write_operand(bus, addr, size, value)?;
                self.write_addr_reg(n, addr.wrapping_add(Self::ea_step(n, size)));
                Ok(())
            }
            EffectiveAddress::AddrPreDec(n) => {
                let addr = self.read_addr_reg(n).wrapping_sub(Self::ea_step(n, size));
                self.write_addr_reg(n, addr);
                self.write_operand(bus, addr, size, value)
            }
            EffectiveAddress::AddrDisplace { reg, displacement } => {
                let addr = self.read_addr_reg(reg).wrapping_add(displacement as u32);
                self.write_operand(bus, addr, size, value)
            }
            EffectiveAddress::AddrIndex(addr)
            | EffectiveAddress::AbsShort(addr)
            | EffectiveAddress::AbsLong(addr) => self.write_operand(bus, addr, size, value),
            EffectiveAddress::PcDisplace(addr)
            | EffectiveAddress::PcIndex(addr)
            | EffectiveAddress::Immediate(addr) => {
                // Writing to PC-relative or immediate is not architecturally valid.
                Err(M68kError::AddressNotWriteable(addr))
            }
        }
    }

    /// Read an EA for a read-modify-write operation and return a write-back EA
    /// that targets the exact same location without reapplying side effects.
    fn read_ea_for_modify(
        &mut self,
        bus: &mut dyn M68kBus,
        ea: EffectiveAddress,
        size: OperandSize,
    ) -> Result<(u32, EffectiveAddress), M68kError> {
        match ea {
            EffectiveAddress::DataReg(n) => Ok((self.read_data_reg_sized(n, size), ea)),
            EffectiveAddress::AddrReg(n) => Ok((self.read_addr_reg(n), ea)),
            EffectiveAddress::AddrIndirect(n) => {
                let addr = self.read_addr_reg(n);
                let value = self
                    .read_operand(bus, addr, size)
                    .map_err(|error| match error {
                        M68kError::CpuAddressError {
                            address,
                            access_size,
                            ..
                        } => M68kError::CpuAddressError {
                            address,
                            access_size,
                            operation: OperationKind::new().with_is_read(true).with_is_modify(true),
                        },
                        other => other,
                    })?;
                Ok((value, EffectiveAddress::AbsLong(addr)))
            }
            EffectiveAddress::AddrPostInc(n) => {
                let addr = self.read_addr_reg(n);
                let value = self
                    .read_operand(bus, addr, size)
                    .map_err(|error| match error {
                        M68kError::CpuAddressError {
                            address,
                            access_size,
                            ..
                        } => {
                            if access_size == 16 {
                                self.write_addr_reg(n, addr.wrapping_add(Self::ea_step(n, size)));
                            }
                            M68kError::CpuAddressError {
                                address,
                                access_size,
                                operation: OperationKind::new()
                                    .with_is_modify(true)
                                    .with_is_read(true)
                                    .with_is_postinc(true),
                            }
                        }
                        other => other,
                    })?;
                self.write_addr_reg(n, addr.wrapping_add(Self::ea_step(n, size)));
                Ok((value, EffectiveAddress::AbsLong(addr)))
            }
            EffectiveAddress::AddrPreDec(n) => {
                let addr = self.read_addr_reg(n).wrapping_sub(Self::ea_step(n, size));
                self.write_addr_reg(n, addr);
                let value = self
                    .read_operand(bus, addr, size)
                    .map_err(|error| match error {
                        M68kError::CpuAddressError {
                            address,
                            access_size,
                            ..
                        } => M68kError::CpuAddressError {
                            address,
                            access_size,
                            operation: OperationKind::new()
                                .with_is_modify(true)
                                .with_is_read(true)
                                .with_is_predec(true),
                        },
                        other => other,
                    })?;
                Ok((value, EffectiveAddress::AbsLong(addr)))
            }
            EffectiveAddress::AddrDisplace { reg, displacement } => {
                let addr = self.read_addr_reg(reg).wrapping_add(displacement as u32);
                let value = self
                    .read_operand(bus, addr, size)
                    .map_err(|error| match error {
                        M68kError::CpuAddressError {
                            address,
                            access_size,
                            ..
                        } => M68kError::CpuAddressError {
                            address,
                            access_size,
                            operation: OperationKind::new()
                                .with_is_modify(true)
                                .with_is_read(true)
                                .with_is_displace(true),
                        },
                        other => other,
                    })?;
                Ok((value, EffectiveAddress::AbsLong(addr)))
            }
            EffectiveAddress::AddrIndex(addr) => {
                let value = self
                    .read_operand(bus, addr, size)
                    .map_err(|error| match error {
                        M68kError::CpuAddressError {
                            address,
                            access_size,
                            ..
                        } => M68kError::CpuAddressError {
                            address,
                            access_size,
                            operation: OperationKind::new()
                                .with_is_modify(true)
                                .with_is_read(true)
                                .with_is_index(true),
                        },
                        other => other,
                    })?;
                Ok((value, EffectiveAddress::AbsLong(addr)))
            }
            EffectiveAddress::AbsShort(addr) => {
                let value = self
                    .read_operand(bus, addr, size)
                    .map_err(|error| match error {
                        M68kError::CpuAddressError {
                            address,
                            access_size,
                            ..
                        } => M68kError::CpuAddressError {
                            address,
                            access_size,
                            operation: OperationKind::new()
                                .with_is_modify(true)
                                .with_is_read(true)
                                .with_is_abs_short(true),
                        },
                        other => other,
                    })?;
                Ok((value, EffectiveAddress::AbsLong(addr)))
            }
            EffectiveAddress::AbsLong(addr) => {
                let value = self
                    .read_operand(bus, addr, size)
                    .map_err(|error| match error {
                        M68kError::CpuAddressError {
                            address,
                            access_size,
                            ..
                        } => M68kError::CpuAddressError {
                            address,
                            access_size,
                            operation: OperationKind::new()
                                .with_is_modify(true)
                                .with_is_read(true)
                                .with_is_abs_long(true),
                        },
                        other => other,
                    })?;
                Ok((value, EffectiveAddress::AbsLong(addr)))
            }
            EffectiveAddress::PcDisplace(addr)
            | EffectiveAddress::PcIndex(addr)
            | EffectiveAddress::Immediate(addr) => Err(M68kError::AddressNotWriteable(addr)),
        }
    }
}
