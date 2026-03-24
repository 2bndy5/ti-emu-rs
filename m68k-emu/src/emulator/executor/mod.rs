use super::{
    constants::*,
    instructions::{
        BitOperation, BriefIndexedAddress, BriefIndexedBase, DecodedInstruction,
        EffectiveAddress, OperandSize, ShiftCount, ShiftKind,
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
                Ok(Self::apply_displacement(self.read_addr_reg(reg), displacement))
            }
            EffectiveAddress::AddrIndex(indexed) => Ok(self.resolve_brief_indexed_address(indexed)),
            EffectiveAddress::AbsShort(addr)
            | EffectiveAddress::AbsLong(addr)
            | EffectiveAddress::PcDisplace(addr) => Ok(addr),
            EffectiveAddress::PcIndex(indexed) => Ok(self.resolve_brief_indexed_address(indexed)),
            _ => Err(M68kError::Unsupported("invalid LEA source")),
        }
    }

    fn resolve_brief_indexed_address(&self, indexed: BriefIndexedAddress) -> u32 {
        let base = match indexed.base {
            BriefIndexedBase::AddrReg(reg) => self.read_addr_reg(reg),
            BriefIndexedBase::Pc(pc) => pc,
        };
        let raw_index = if indexed.index_is_address {
            self.read_addr_reg(indexed.index_reg)
        } else {
            self.state.registers.d[indexed.index_reg]
        };
        let index_value = if indexed.index_long {
            raw_index
        } else {
            (raw_index as u16 as i16) as u32
        };
        Self::apply_displacement(base, indexed.displacement).wrapping_add(index_value)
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

        if operation == BitOperation::Test {
            let value = self.read_ea(bus, dest, size)?;
            self.update_bit_test_zero(value, bit);
            return Ok(());
        }

        let (value, write_back) = self.read_ea_for_modify(bus, dest, size)?;
        self.update_bit_test_zero(value, bit);

        let new_value = match operation {
            BitOperation::Change => value ^ (1u32 << bit),
            BitOperation::Clear => value & !(1u32 << bit),
            BitOperation::Set => value | (1u32 << bit),
            BitOperation::Test => unreachable!("handled above"),
        };

        self.write_ea(bus, write_back, size, new_value)?;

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
            // Zero count: operand unchanged, N/Z recomputed, V cleared.
            // For ROXL/ROXR, C mirrors X; for others, C is cleared.
            self.state.sr.negative = (val & sign_bit) != 0;
            self.state.sr.zero = val == 0;
            self.state.sr.overflow = false;
            self.state.sr.carry = if matches!(kind, ShiftKind::Roxl | ShiftKind::Roxr) {
                self.state.sr.extend
            } else {
                false
            };
            return;
        }

        let (result, carry, overflow, extend) = match kind {
            ShiftKind::Asl => {
                let mut result = val;
                let mut carry = false;
                let mut overflow = false;
                for _ in 0..count {
                    let old_msb = (result & sign_bit) != 0;
                    result = (result << 1) & mask;
                    let new_msb = (result & sign_bit) != 0;
                    carry = old_msb;
                    overflow |= old_msb != new_msb;
                }
                (result, carry, overflow, carry)
            }
            ShiftKind::Lsl => {
                let mut result = val;
                let mut carry = false;
                for _ in 0..count {
                    carry = (result & sign_bit) != 0;
                    result = (result << 1) & mask;
                }
                (result, carry, false, carry)
            }
            ShiftKind::Asr => {
                let mut result = val;
                let mut carry = false;
                for _ in 0..count {
                    let msb = (result & sign_bit) != 0;
                    carry = (result & 1) != 0;
                    result = (result >> 1) | if msb { sign_bit } else { 0 };
                }
                (result & mask, carry, false, carry)
            }
            ShiftKind::Lsr => {
                let mut result = val;
                let mut carry = false;
                for _ in 0..count {
                    carry = (result & 1) != 0;
                    result >>= 1;
                }
                (result, carry, false, carry)
            }
            ShiftKind::Roxl => {
                let mut result = val;
                let mut x = self.state.sr.extend;
                let ring = width + 1;
                let effective = count % ring;
                let steps = if effective == 0 { ring } else { effective };
                for _ in 0..steps {
                    let new_x = (result & sign_bit) != 0;
                    result = ((result << 1) & mask) | u32::from(u8::from(x));
                    x = new_x;
                }
                (result, x, false, x)
            }
            ShiftKind::Roxr => {
                let mut result = val;
                let mut x = self.state.sr.extend;
                let ring = width + 1;
                let effective = count % ring;
                let steps = if effective == 0 { ring } else { effective };
                for _ in 0..steps {
                    let new_x = (result & 1) != 0;
                    result = (result >> 1) | (u32::from(u8::from(x)) << (width - 1));
                    x = new_x;
                }
                (result, x, false, x)
            }
            ShiftKind::Rol => {
                let mut result = val;
                let effective = count % width;
                let steps = if effective == 0 { width } else { effective };
                let mut carry = false;
                for _ in 0..steps {
                    let old_msb = (result & sign_bit) != 0;
                    result = ((result << 1) & mask) | u32::from(u8::from(old_msb));
                    carry = old_msb;
                }
                (result, carry, false, self.state.sr.extend)
            }
            ShiftKind::Ror => {
                let mut result = val;
                let effective = count % width;
                let steps = if effective == 0 { width } else { effective };
                let mut carry = false;
                for _ in 0..steps {
                    let old_lsb = (result & 1) != 0;
                    result = (result >> 1) | (u32::from(u8::from(old_lsb)) << (width - 1));
                    carry = old_lsb;
                }
                (result, carry, false, self.state.sr.extend)
            }
        };

        self.write_data_reg_sized(dest_reg, size, result);
        self.state.sr.negative = (result & sign_bit) != 0;
        self.state.sr.zero = (result & mask) == 0;
        self.state.sr.overflow = overflow;
        self.state.sr.carry = carry;
        self.state.sr.extend = extend;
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
                let addr = Self::apply_displacement(self.read_addr_reg(reg), displacement);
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
            EffectiveAddress::AddrIndex(indexed) => {
                let addr = self.resolve_brief_indexed_address(indexed);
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
                                .with_is_read(true)
                                .with_is_read_pc(true)
                                .with_is_displace(true),
                        },
                        other => other,
                    })
            }
            EffectiveAddress::PcIndex(indexed) => {
                let addr = self.resolve_brief_indexed_address(indexed);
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
                let original = self.read_addr_reg(n);
                let addr = original.wrapping_sub(Self::ea_step(n, size));
                if size == OperandSize::Long {
                    // 68000 long predecrement writes fault on the first word access
                    // address (An-2) before the full An-4 commit sequence.
                    self.ensure_alignment(
                        original.wrapping_sub(2),
                        OperandSize::Word,
                        OperationKind::new().with_is_write(true).with_is_predec(true),
                    )?;
                    self.write_operand(bus, addr, size, value)
                        .map_err(|error| match error {
                            M68kError::CpuAddressError {
                                address,
                                access_size,
                                ..
                            } => M68kError::CpuAddressError {
                                address,
                                access_size,
                                operation: OperationKind::new()
                                    .with_is_write(true)
                                    .with_is_predec(true),
                            },
                            other => other,
                        })?;
                    self.write_addr_reg(n, addr);
                    Ok(())
                } else {
                    self.write_addr_reg(n, addr);
                    self.write_operand(bus, addr, size, value)
                        .map_err(|error| match error {
                            M68kError::CpuAddressError {
                                address,
                                access_size,
                                ..
                            } => M68kError::CpuAddressError {
                                address,
                                access_size,
                                operation: OperationKind::new()
                                    .with_is_write(true)
                                    .with_is_predec(true),
                            },
                            other => other,
                        })
                }
            }
            EffectiveAddress::AddrDisplace { reg, displacement } => {
                let addr = Self::apply_displacement(self.read_addr_reg(reg), displacement);
                self.write_operand(bus, addr, size, value).map_err(|error| match error {
                    M68kError::CpuAddressError {
                        address,
                        access_size,
                        ..
                    } => M68kError::CpuAddressError {
                        address,
                        access_size,
                        operation: OperationKind::new()
                            .with_is_write(true)
                            .with_is_displace(true),
                    },
                    other => other,
                })
            }
            EffectiveAddress::AddrIndex(indexed) => {
                let addr = self.resolve_brief_indexed_address(indexed);
                self.write_operand(bus, addr, size, value).map_err(|error| match error {
                    M68kError::CpuAddressError {
                        address,
                        access_size,
                        ..
                    } => M68kError::CpuAddressError {
                        address,
                        access_size,
                        operation: OperationKind::new().with_is_write(true).with_is_index(true),
                    },
                    other => other,
                })
            }
            EffectiveAddress::AbsShort(addr) => {
                self.write_operand(bus, addr, size, value).map_err(|error| match error {
                    M68kError::CpuAddressError {
                        address,
                        access_size,
                        ..
                    } => M68kError::CpuAddressError {
                        address,
                        access_size,
                        operation: OperationKind::new()
                            .with_is_write(true)
                            .with_is_abs_short(true),
                    },
                    other => other,
                })
            }
            EffectiveAddress::AbsLong(addr) => {
                self.write_operand(bus, addr, size, value).map_err(|error| match error {
                    M68kError::CpuAddressError {
                        address,
                        access_size,
                        ..
                    } => M68kError::CpuAddressError {
                        address,
                        access_size,
                        operation: OperationKind::new()
                            .with_is_write(true)
                            .with_is_abs_long(true),
                    },
                    other => other,
                })
            }
            EffectiveAddress::PcDisplace(addr) | EffectiveAddress::Immediate(addr) => {
                // Writing to PC-relative or immediate is not architecturally valid.
                Err(M68kError::AddressNotWriteable(addr))
            }
            EffectiveAddress::PcIndex(indexed) => Err(M68kError::AddressNotWriteable(
                self.resolve_brief_indexed_address(indexed),
            )),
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
                let addr = Self::apply_displacement(self.read_addr_reg(reg), displacement);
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
            EffectiveAddress::AddrIndex(indexed) => {
                let addr = self.resolve_brief_indexed_address(indexed);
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
            EffectiveAddress::PcDisplace(addr) | EffectiveAddress::Immediate(addr) => {
                Err(M68kError::AddressNotWriteable(addr))
            }
            EffectiveAddress::PcIndex(indexed) => Err(M68kError::AddressNotWriteable(
                self.resolve_brief_indexed_address(indexed),
            )),
        }
    }
}
