use crate::DisplayGeometry;

/// A calculator that can be emulated.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum CalculatorModel {
    /// The TI-89 with hardware 2.
    Ti89,
    /// The TI-89 Titanium, which has hardware 3.
    Ti89Ti,
    /// The TI-92 Plus with hardware 2.
    Ti92Plus,
    /// The Voyage 200.
    TiV200,
    /// The original TI-92, which has a ROM instead of flash.
    Ti92,
}

/// What differs between the models, apart from the screen and the keys.
#[derive(Debug, Clone, Copy)]
pub(crate) struct ModelSpec {
    /// Where the flash or ROM starts.
    pub flash_base: u32,
    /// The size of the flash or ROM in bytes, a power of two.
    pub flash_size: usize,
    /// The code of the company that made the flash chip, or `None` for a ROM.
    pub flash_maker: Option<u8>,
    /// The model's number in a ROM's hardware block.
    pub hardware_id: u32,
    /// The hardware version.
    pub gate_array: u32,
    /// The size of the RAM in bytes, a power of two.
    pub ram_size: usize,
    /// The clocks between two ticks of the hardware.
    pub tick: u64,
    /// The speed of the CPU.
    pub clocks_per_second: u64,
}

impl CalculatorModel {
    /// Every model.
    pub const ALL: [Self; 5] = [
        Self::Ti89,
        Self::Ti89Ti,
        Self::Ti92Plus,
        Self::TiV200,
        Self::Ti92,
    ];

    /// The size of the screen.
    #[must_use]
    pub const fn display_geometry(self) -> DisplayGeometry {
        let (width, height) = match self {
            Self::Ti89 | Self::Ti89Ti => (160, 100),
            Self::Ti92 | Self::Ti92Plus | Self::TiV200 => (240, 128),
        };
        DisplayGeometry { width, height }
    }

    /// How many clocks of the CPU there are in a second.
    ///
    /// [`Calculator::run`](crate::Calculator::run) takes clocks, so apps need
    /// this to keep time.
    #[must_use]
    pub const fn clocks_per_second(self) -> u64 {
        self.spec().clocks_per_second
    }

    pub(crate) const fn spec(self) -> ModelSpec {
        const MB: usize = 1 << 20;
        let (flash_base, flash_size, flash_maker, hardware_id, gate_array) = match self {
            Self::Ti89 => (0x20_0000, 2 * MB, Some(0x89), 3, 2),
            Self::Ti89Ti => (0x80_0000, 4 * MB, Some(0xB0), 9, 3),
            Self::Ti92Plus => (0x40_0000, 2 * MB, Some(0x89), 1, 2),
            Self::TiV200 => (0x20_0000, 4 * MB, Some(0xB0), 8, 2),
            Self::Ti92 => (0x40_0000, MB, None, 1, 1),
        };
        let (ram_size, tick, clocks_per_second) = match self {
            Self::Ti92 => (0x2_0000, 427, 10_000_000),
            _ => (0x4_0000, 732, 12_000_000),
        };
        ModelSpec {
            flash_base,
            flash_size,
            flash_maker,
            hardware_id,
            gate_array,
            ram_size,
            tick,
            clocks_per_second,
        }
    }
}

impl core::fmt::Display for CalculatorModel {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(match self {
            Self::Ti89 => "TI-89",
            Self::Ti89Ti => "TI-89 Titanium",
            Self::Ti92Plus => "TI-92 Plus",
            Self::TiV200 => "Voyage 200",
            Self::Ti92 => "TI-92",
        })
    }
}

#[cfg(test)]
mod tests {
    use super::CalculatorModel;

    #[test]
    fn each_model_has_its_own_flash_and_screen() {
        let facts = |model: CalculatorModel| {
            let (spec, screen) = (model.spec(), model.display_geometry());
            (
                spec.flash_base,
                spec.flash_size >> 20,
                spec.flash_maker,
                spec.hardware_id,
                spec.gate_array,
                screen.width,
                screen.height,
            )
        };
        assert_eq!(
            CalculatorModel::ALL.map(facts),
            [
                (0x20_0000, 2, Some(0x89), 3, 2, 160, 100),
                (0x80_0000, 4, Some(0xB0), 9, 3, 160, 100),
                (0x40_0000, 2, Some(0x89), 1, 2, 240, 128),
                (0x20_0000, 4, Some(0xB0), 8, 2, 240, 128),
                (0x40_0000, 1, None, 1, 1, 240, 128),
            ]
        );
    }

    #[test]
    fn every_model_knows_its_speed_and_memory() {
        for model in CalculatorModel::ALL {
            let (speed, ram_size, tick) = match model {
                CalculatorModel::Ti92 => (10_000_000, 0x2_0000, 427),
                _ => (12_000_000, 0x4_0000, 732),
            };
            let spec = model.spec();
            assert_eq!(model.clocks_per_second(), speed, "{model}");
            assert_eq!((spec.ram_size, spec.tick), (ram_size, tick), "{model}");
        }
    }
}
