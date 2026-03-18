use crate::models::memory_map::TiMemoryMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// TI LCD register block representation.
pub struct LcdRegisters {
    /// LCD control register.
    pub control: u8,

    /// LCD contrast register.
    pub contrast: u8,

    /// Raw LCD timing register high byte exposed at port 0x600012.
    pub timing_high: u8,

    /// Raw LCD scanline register low byte exposed at port 0x600013.
    pub scanline_count: u8,

    /// Framebuffer base address in emulated memory.
    pub framebuffer_address: u32,

    /// Number of bytes per rendered scanline.
    pub row_stride_bytes: u16,
}

impl LcdRegisters {
    const CONTROL_OFFSET: u32 = 0x00;
    const CONTRAST_OFFSET: u32 = 0x01;
    const FRAMEBUFFER_ADDRESS_HIGH_OFFSET: u32 = 0x10;
    const FRAMEBUFFER_ADDRESS_LOW_OFFSET: u32 = 0x11;
    const TIMING_HIGH_OFFSET: u32 = 0x12;
    const SCANLINE_COUNT_OFFSET: u32 = 0x13;
    const TI92_LCD_CONTROL_ALIAS_OFFSET: u32 = 0x1c;
    const TI92_LCD_CONTRAST_ALIAS_OFFSET: u32 = 0x1d;
    const TI92_LCD_WRITE_ONLY_ALIAS_OFFSET: u32 = 0x1e;

    /// Creates LCD registers initialized to TI-89 defaults.
    #[must_use]
    pub const fn new(memory_map: TiMemoryMap) -> Self {
        Self {
            control: 0,
            contrast: 0x10,
            timing_high: 0x31,
            scanline_count: 0x80,
            framebuffer_address: memory_map.ram_base,
            row_stride_bytes: 20,
        }
    }

    pub(crate) fn read(self, offset: u32, memory_map: TiMemoryMap) -> Option<u8> {
        let framebuffer_word =
            ((self.framebuffer_address.saturating_sub(memory_map.ram_base)) >> 3) as u16;

        match offset {
            Self::CONTROL_OFFSET => Some(self.control),
            Self::CONTRAST_OFFSET => Some(self.contrast),
            Self::FRAMEBUFFER_ADDRESS_HIGH_OFFSET => Some((framebuffer_word >> 8) as u8),
            Self::FRAMEBUFFER_ADDRESS_LOW_OFFSET => Some((framebuffer_word & 0x00ff) as u8),
            Self::TIMING_HIGH_OFFSET => Some(self.timing_high),
            Self::SCANLINE_COUNT_OFFSET => Some(self.scanline_count),
            _ => None,
        }
    }

    pub(crate) fn write(&mut self, offset: u32, value: u8, memory_map: TiMemoryMap) -> bool {
        match offset {
            Self::CONTROL_OFFSET => self.control = value,
            Self::CONTRAST_OFFSET => self.contrast = value,
            Self::FRAMEBUFFER_ADDRESS_HIGH_OFFSET => {
                let current =
                    ((self.framebuffer_address.saturating_sub(memory_map.ram_base)) >> 3) as u16;
                let next = (current & 0x00ff) | ((value as u16) << 8);
                self.framebuffer_address = memory_map.ram_base + (u32::from(next) << 3);
            }
            Self::FRAMEBUFFER_ADDRESS_LOW_OFFSET => {
                let current =
                    ((self.framebuffer_address.saturating_sub(memory_map.ram_base)) >> 3) as u16;
                let next = (current & 0xff00) | u16::from(value);
                self.framebuffer_address = memory_map.ram_base + (u32::from(next) << 3);
            }
            Self::TIMING_HIGH_OFFSET => self.timing_high = value & 0x3f,
            Self::SCANLINE_COUNT_OFFSET => self.scanline_count = value,
            _ => return false,
        }

        true
    }

    pub(crate) fn read_ti92_alias(self, offset: u32) -> Option<u8> {
        match offset {
            Self::TI92_LCD_CONTROL_ALIAS_OFFSET => Some(self.control & 0x1f),
            Self::TI92_LCD_CONTRAST_ALIAS_OFFSET => Some((self.contrast >> 1) & 0x0f),
            _ => None,
        }
    }

    pub(crate) fn write_ti92_alias(&mut self, offset: u32, value: u8) -> bool {
        match offset {
            Self::TI92_LCD_CONTROL_ALIAS_OFFSET => {
                self.control = value & 0x1f;
            }
            Self::TI92_LCD_CONTRAST_ALIAS_OFFSET => {
                self.contrast = (value & 0x0f) << 1;
            }
            Self::TI92_LCD_WRITE_ONLY_ALIAS_OFFSET => {
                let _ = value;
            }
            _ => return false,
        }

        true
    }
}
