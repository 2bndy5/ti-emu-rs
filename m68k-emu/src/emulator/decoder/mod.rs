use super::{DecodedInstruction, M68k, OperandSize, instructions::EffectiveAddress};
use crate::{M68kBus, M68kDebugProbe, M68kError};

mod ops;

pub(super) trait InstructionDecoder {
    /// Decodes the instruction at the current PC and returns a structured
    /// representation of the instruction along with its size in bytes.
    fn decode(
        &mut self,
        bus: &mut dyn M68kBus,
        opcode: u16,
    ) -> Result<DecodedInstruction, M68kError>;
}

impl<T> InstructionDecoder for M68k<T>
where
    T: M68kDebugProbe,
{
    fn decode(
        &mut self,
        bus: &mut dyn M68kBus,
        opcode: u16,
    ) -> Result<DecodedInstruction, M68kError> {
        if let Some(result) = ops::control::decode(self, bus, opcode) {
            return result;
        }
        if let Some(result) = ops::immediate::decode(self, bus, opcode) {
            return result;
        }
        if let Some(result) = ops::bit_ops::decode(self, bus, opcode) {
            return result;
        }
        if let Some(result) = ops::branches::decode(self, bus, opcode) {
            return result;
        }
        if let Some(result) = ops::data_move::decode(self, bus, opcode) {
            return result;
        }
        if let Some(result) = ops::arith::decode(self, bus, opcode) {
            return result;
        }

        if (opcode & 0xf000) == 0xa000 {
            return Ok(DecodedInstruction::LineA);
        }
        if (opcode & 0xf000) == 0xf000 {
            return Ok(DecodedInstruction::LineF);
        }

        Ok(DecodedInstruction::Illegal(opcode))
    }
}

impl<T> M68k<T>
where
    T: M68kDebugProbe,
{
    /// Decode a single 6-bit effective address field (mode:reg) consuming any
    /// required extension word(s) from the instruction stream.
    fn decode_ea_field(
        &mut self,
        bus: &mut dyn M68kBus,
        mode: u8,
        reg: u8,
        size: OperandSize,
    ) -> Result<EffectiveAddress, M68kError> {
        match mode {
            0 => Ok(EffectiveAddress::DataReg(reg as usize)),
            1 => Ok(EffectiveAddress::AddrReg(reg as usize)),
            2 => Ok(EffectiveAddress::AddrIndirect(reg as usize)),
            3 => Ok(EffectiveAddress::AddrPostInc(reg as usize)),
            4 => Ok(EffectiveAddress::AddrPreDec(reg as usize)),
            5 => {
                let displacement = self.fetch_extension_word(bus)? as i16;
                Ok(EffectiveAddress::AddrDisplace {
                    reg: reg as usize,
                    displacement,
                })
            }
            6 => Ok(EffectiveAddress::AddrIndex(
                self.decode_brief_indexed_address(
                    bus,
                    if reg as usize == 7 {
                        self.active_sp()
                    } else {
                        self.state.registers.a[reg as usize]
                    },
                )?,
            )),
            7 => match reg {
                0 => {
                    // Absolute short: 16-bit address sign-extended to 32 bits.
                    let abs = self.fetch_extension_word(bus)? as i16 as u32;
                    Ok(EffectiveAddress::AbsShort(abs))
                }
                1 => {
                    let abs = self.fetch_extension_long(bus)?;
                    Ok(EffectiveAddress::AbsLong(abs))
                }
                2 => {
                    // PC-relative: displacement is relative to the address of the
                    // extension word (i.e., the current PC before we fetch it).
                    let base_pc = self.state.registers.pc;
                    let displacement = self.fetch_extension_word(bus)? as i16;
                    let effective = base_pc.wrapping_add(displacement as u32);
                    Ok(EffectiveAddress::PcDisplace(effective))
                }
                3 => Ok(EffectiveAddress::PcIndex(
                    self.decode_brief_indexed_address(bus, self.state.registers.pc)?,
                )),
                4 => {
                    let value = match size {
                        OperandSize::Byte => (self.fetch_extension_word(bus)? & 0x00ff) as u32,
                        OperandSize::Word => self.fetch_extension_word(bus)? as u32,
                        OperandSize::Long => self.fetch_extension_long(bus)?,
                    };
                    Ok(EffectiveAddress::Immediate(value))
                }
                _ => Err(M68kError::UnsupportedModeRegister { mode, reg }),
            },
            _ => Err(M68kError::UnsupportedMode(mode)),
        }
    }

    fn decode_brief_indexed_address(
        &mut self,
        bus: &mut dyn M68kBus,
        base: u32,
    ) -> Result<u32, M68kError> {
        let extension = self.fetch_extension_word(bus)?;
        if (extension & 0x0100) != 0
            && matches!(
                self.model,
                crate::M68kModel::Mc68020 | crate::M68kModel::Mc68030 | crate::M68kModel::Mc68040
            )
        {
            return Err(M68kError::Unsupported(
                "68020 full-format indexed EA unsupported",
            ));
        }

        let index_is_address = (extension & 0x8000) != 0;
        let index_reg = ((extension >> 12) & 0x07) as usize;
        let index_long = (extension & 0x0800) != 0;
        let displacement = (extension & 0x00ff) as u8 as i8 as i16;

        let raw_index = if index_is_address {
            if index_reg == 7 {
                self.active_sp()
            } else {
                self.state.registers.a[index_reg]
            }
        } else {
            self.state.registers.d[index_reg]
        };
        let index_value = if index_long {
            raw_index
        } else {
            (raw_index as u16 as i16) as u32
        };

        Ok(Self::apply_displacement(base, displacement).wrapping_add(index_value))
    }
}
