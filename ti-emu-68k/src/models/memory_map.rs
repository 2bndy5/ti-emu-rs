use crate::CalculatorModel;

const DEFAULT_RAM_SIZE: usize = 256 * 1024;
const TI89_ROM_SIZE: usize = 2 * 1024 * 1024;
const TI89_TITANIUM_ROM_SIZE: usize = 4 * 1024 * 1024;
const TI92_ROM_SIZE: usize = 2 * 1024 * 1024;
const TI92_PLUS_ROM_SIZE: usize = 2 * 1024 * 1024;
const TIV200_ROM_SIZE: usize = 4 * 1024 * 1024;
const LCD_REGISTER_BLOCK_SIZE: u32 = 0x20;
const KEYBOARD_REGISTER_BLOCK_SIZE: u32 = 0x04;
const INTERRUPT_REGISTER_BLOCK_SIZE: u32 = 0x02;
const IO3_REGISTER_BLOCK_SIZE: u32 = 0x100;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// TI-family memory map constants used for address decoding.
pub struct TiMemoryMap {
    /// Calculator model this memory map belongs to.
    pub model: CalculatorModel,

    /// ROM base address.
    pub rom_base: u32,

    /// ROM size in bytes.
    pub rom_size: u32,

    /// RAM base address.
    pub ram_base: u32,

    /// RAM size in bytes.
    pub ram_size: u32,

    /// LCD register block base address.
    pub lcd_register_base: u32,

    /// Keyboard register block base address.
    pub keyboard_register_base: u32,

    /// Interrupt register block base address.
    pub interrupt_register_base: u32,

    /// Interrupt register block size in bytes.
    pub interrupt_register_size: u32,

    /// TI-89 Titanium IO3 register block base address.
    pub io3_register_base: u32,

    /// TI-89 Titanium IO3 register block size in bytes.
    pub io3_register_size: u32,
}

impl TiMemoryMap {
    /// Default TI-89 memory layout.
    pub const DEFAULT: Self = Self {
        model: CalculatorModel::Ti89,
        rom_base: 0x0020_0000,
        rom_size: TI89_ROM_SIZE as u32,
        ram_base: 0x0000_0000,
        ram_size: DEFAULT_RAM_SIZE as u32,
        lcd_register_base: 0x0060_0000,
        keyboard_register_base: 0x0060_0018,
        interrupt_register_base: 0x0060_001c,
        interrupt_register_size: INTERRUPT_REGISTER_BLOCK_SIZE,
        io3_register_base: 0,
        io3_register_size: 0,
    };

    /// TI-92 memory layout.
    pub const TI92: Self = Self {
        model: CalculatorModel::Ti92,
        rom_base: 0x0040_0000,
        rom_size: TI92_ROM_SIZE as u32,
        ram_base: 0x0000_0000,
        ram_size: DEFAULT_RAM_SIZE as u32,
        lcd_register_base: 0x0060_0000,
        keyboard_register_base: 0x0060_0018,
        interrupt_register_base: 0x0060_001c,
        interrupt_register_size: INTERRUPT_REGISTER_BLOCK_SIZE,
        io3_register_base: 0,
        io3_register_size: 0,
    };

    /// TI-92 Plus memory layout.
    pub const TI92_PLUS: Self = Self {
        model: CalculatorModel::Ti92Plus,
        rom_base: 0x0020_0000,
        rom_size: TI92_PLUS_ROM_SIZE as u32,
        ram_base: 0x0000_0000,
        ram_size: DEFAULT_RAM_SIZE as u32,
        lcd_register_base: 0x0060_0000,
        keyboard_register_base: 0x0060_0018,
        interrupt_register_base: 0x0060_0020,
        interrupt_register_size: INTERRUPT_REGISTER_BLOCK_SIZE,
        io3_register_base: 0,
        io3_register_size: 0,
    };

    /// TI-V200 memory layout.
    pub const TIV200: Self = Self {
        model: CalculatorModel::TiV200,
        rom_base: 0x0020_0000,
        rom_size: TIV200_ROM_SIZE as u32,
        ram_base: 0x0000_0000,
        ram_size: DEFAULT_RAM_SIZE as u32,
        lcd_register_base: 0x0060_0000,
        keyboard_register_base: 0x0060_0018,
        interrupt_register_base: 0x0060_0020,
        interrupt_register_size: INTERRUPT_REGISTER_BLOCK_SIZE,
        io3_register_base: 0,
        io3_register_size: 0,
    };

    /// TI-89 Titanium memory layout.
    pub const TI89_TITANIUM: Self = Self {
        model: CalculatorModel::Ti89Ti,
        rom_base: 0x0080_0000,
        rom_size: TI89_TITANIUM_ROM_SIZE as u32,
        ram_base: 0x0000_0000,
        ram_size: DEFAULT_RAM_SIZE as u32,
        lcd_register_base: 0x0060_0000,
        keyboard_register_base: 0x0060_0018,
        interrupt_register_base: 0x0060_001c,
        interrupt_register_size: INTERRUPT_REGISTER_BLOCK_SIZE,
        io3_register_base: 0x0071_0000,
        io3_register_size: IO3_REGISTER_BLOCK_SIZE,
    };

    /// Returns the default memory map for a given calculator model.
    #[must_use]
    pub const fn for_model(model: CalculatorModel) -> Self {
        match model {
            CalculatorModel::Ti89 => Self::DEFAULT,
            CalculatorModel::Ti89Ti => Self::TI89_TITANIUM,
            CalculatorModel::Ti92 => Self::TI92,
            CalculatorModel::Ti92Plus => Self::TI92_PLUS,
            CalculatorModel::TiV200 => Self::TIV200,
        }
    }

    /// Returns end address (exclusive) for the LCD register block.
    #[must_use]
    pub const fn lcd_register_end(self) -> u32 {
        self.lcd_register_base + LCD_REGISTER_BLOCK_SIZE
    }

    /// Returns end address (exclusive) for the keyboard register block.
    #[must_use]
    pub const fn keyboard_register_end(self) -> u32 {
        self.keyboard_register_base + KEYBOARD_REGISTER_BLOCK_SIZE
    }

    /// Returns end address (exclusive) for the interrupt register block.
    #[must_use]
    pub const fn interrupt_register_end(self) -> u32 {
        self.interrupt_register_base + self.interrupt_register_size
    }

    /// Returns end address (exclusive) for the IO3 register block.
    #[must_use]
    pub const fn io3_register_end(self) -> u32 {
        self.io3_register_base + self.io3_register_size
    }

    /// Resolves which memory region owns an address.
    #[must_use]
    pub const fn region_for(self, address: u32) -> MemoryRegion {
        match self.model {
            CalculatorModel::Ti89 | CalculatorModel::Ti92Plus | CalculatorModel::TiV200 => {
                if address <= 0x001f_ffff {
                    return MemoryRegion::Ram;
                }

                if address >= 0x0020_0000 && address <= 0x005f_ffff {
                    return MemoryRegion::Rom;
                }
            }
            CalculatorModel::Ti92 => {
                if address <= 0x001f_ffff {
                    return MemoryRegion::Ram;
                }

                if address >= self.rom_base && address < self.rom_base + self.rom_size {
                    return MemoryRegion::Rom;
                }
            }
            CalculatorModel::Ti89Ti => {
                if (address <= 0x0003_ffff)
                    || (address >= 0x0020_0000 && address <= 0x0023_ffff)
                    || (address >= 0x0040_0000 && address <= 0x0043_ffff)
                {
                    return MemoryRegion::Ram;
                }

                if address >= 0x0080_0000 && address <= 0x00bf_ffff {
                    return MemoryRegion::Rom;
                }
            }
        }

        if address >= self.keyboard_register_base && address < self.keyboard_register_end() {
            return MemoryRegion::KeyboardRegisters;
        }

        if self.interrupt_register_size != 0
            && address >= self.interrupt_register_base
            && address < self.interrupt_register_end()
        {
            return MemoryRegion::InterruptRegisters;
        }

        if self.io3_register_size != 0
            && address >= self.io3_register_base
            && address < self.io3_register_end()
        {
            return MemoryRegion::Io3Registers;
        }

        if address >= self.lcd_register_base && address < self.lcd_register_end() {
            return MemoryRegion::LcdRegisters;
        }

        MemoryRegion::Unmapped
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Decoded TI-family memory region.
pub enum MemoryRegion {
    /// ROM image storage.
    Rom,

    /// System RAM.
    Ram,

    /// LCD control registers.
    LcdRegisters,

    /// Keyboard matrix and status registers.
    KeyboardRegisters,

    /// Interrupt control registers.
    InterruptRegisters,

    /// TI-89 Titanium IO3 / RTC registers.
    Io3Registers,

    /// Unmapped address space.
    Unmapped,
}

#[cfg(test)]
mod tests {
    use super::{MemoryRegion, TiMemoryMap};
    use crate::CalculatorModel;

    #[test]
    fn decodes_core_ti89_regions() {
        let map = TiMemoryMap::DEFAULT;

        assert_eq!(map.region_for(map.rom_base), MemoryRegion::Rom);
        assert_eq!(map.region_for(map.ram_base), MemoryRegion::Ram);
        assert_eq!(
            map.region_for(map.lcd_register_base),
            MemoryRegion::LcdRegisters
        );
        assert_eq!(
            map.region_for(map.keyboard_register_base),
            MemoryRegion::KeyboardRegisters
        );
        assert_eq!(
            map.region_for(map.interrupt_register_base),
            MemoryRegion::InterruptRegisters
        );
        assert_eq!(map.region_for(0x00ff_ffff), MemoryRegion::Unmapped);
    }

    #[test]
    fn ti_memory_map_for_models_and_boundaries() {
        let ti89 = TiMemoryMap::for_model(CalculatorModel::Ti89);
        assert_eq!(ti89.rom_base, 0x0020_0000);
        assert_eq!(ti89.ram_base, 0x0000_0000);
        assert_eq!(ti89.lcd_register_base, 0x0060_0000);
        assert_eq!(ti89.interrupt_register_base, 0x0060_001c);

        assert_eq!(ti89.region_for(ti89.ram_base), MemoryRegion::Ram);
        assert_eq!(ti89.region_for(ti89.rom_base), MemoryRegion::Rom);
        assert_eq!(
            ti89.region_for(ti89.lcd_register_base),
            MemoryRegion::LcdRegisters
        );
        assert_eq!(
            ti89.region_for(ti89.keyboard_register_base),
            MemoryRegion::KeyboardRegisters
        );

        let ti92 = TiMemoryMap::for_model(CalculatorModel::Ti92);
        assert_eq!(ti92.rom_base, 0x0040_0000);
        assert_eq!(ti92.ram_base, 0x0000_0000);
        assert_eq!(ti92.interrupt_register_base, 0x0060_001c);

        assert_eq!(ti92.region_for(0x0000_1000), MemoryRegion::Ram);
        assert_eq!(ti92.region_for(0x0020_0001), MemoryRegion::Unmapped);
        assert_eq!(ti92.region_for(0x0040_0001), MemoryRegion::Rom);
        assert_eq!(
            ti92.region_for(0x0060_001c),
            MemoryRegion::InterruptRegisters
        );

        let ti92_plus = TiMemoryMap::for_model(CalculatorModel::Ti92Plus);
        assert_eq!(ti92_plus.rom_base, 0x0020_0000);
        assert_eq!(ti92_plus.ram_base, 0x0000_0000);
        assert_eq!(ti92_plus.interrupt_register_base, 0x0060_0020);

        assert_eq!(ti92_plus.region_for(0x0000_1000), MemoryRegion::Ram);
        assert_eq!(ti92_plus.region_for(0x0020_0001), MemoryRegion::Rom);
        assert_eq!(ti92_plus.region_for(0x0040_0001), MemoryRegion::Rom);
        assert_eq!(
            ti92_plus.region_for(0x0060_0020),
            MemoryRegion::InterruptRegisters
        );

        let tiv200 = TiMemoryMap::for_model(CalculatorModel::TiV200);
        assert_eq!(tiv200.rom_size, (4 * 1024 * 1024) as u32);
        assert_eq!(tiv200.rom_base, ti92_plus.rom_base);

        let ti89ti = TiMemoryMap::for_model(CalculatorModel::Ti89Ti);
        assert_eq!(ti89ti.rom_base, 0x0080_0000);
        assert_eq!(ti89ti.region_for(0x0000_0055), MemoryRegion::Ram);
        assert_eq!(ti89ti.region_for(0x0020_0055), MemoryRegion::Ram);
        assert_eq!(ti89ti.region_for(0x0040_0055), MemoryRegion::Ram);
        assert_eq!(ti89ti.region_for(0x0080_0000), MemoryRegion::Rom);
        assert_eq!(ti89ti.region_for(0x0071_0000), MemoryRegion::Io3Registers);
        assert_eq!(ti89ti.region_for(0x0010_0000), MemoryRegion::Unmapped);
    }
}
