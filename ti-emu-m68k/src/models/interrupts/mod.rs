use crate::CalculatorModel;

pub(super) mod state;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ModelInterruptControl {
    pub(super) control: u8,
    pub(super) pending_periodic: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ModelInterruptRegisterProfile {
    pub control_offset: u32,
    pub status_offset: u32,
    pub enable_mask: u8,
    pub pending_mask: u8,
    /// Periodic interrupt rate in Hz.
    pub periodic_hz: u32,
    /// Autovector interrupt level delivered to the CPU (1–7).
    pub interrupt_level: u8,
}

impl ModelInterruptRegisterProfile {
    pub(super) const fn for_model(model: CalculatorModel) -> Option<Self> {
        match model {
            CalculatorModel::Ti89
            | CalculatorModel::Ti89Ti
            | CalculatorModel::Ti92
            | CalculatorModel::Ti92Plus
            | CalculatorModel::TiV200 => None,
        }
    }
}

impl ModelInterruptControl {
    pub(super) const PERIODIC_ENABLE_MASK: u8 = 0x01;
    pub(super) const PERIODIC_PENDING_MASK: u8 = 0x80;

    pub(super) const fn new(periodic_enabled: bool) -> Self {
        Self {
            control: if periodic_enabled {
                Self::PERIODIC_ENABLE_MASK
            } else {
                0
            },
            pending_periodic: false,
        }
    }

    pub(super) const fn periodic_enabled(self) -> bool {
        (self.control & Self::PERIODIC_ENABLE_MASK) != 0
    }

    pub(super) fn set_periodic_enabled(&mut self, enabled: bool) {
        if enabled {
            self.control |= Self::PERIODIC_ENABLE_MASK;
        } else {
            self.control &= !Self::PERIODIC_ENABLE_MASK;
            self.pending_periodic = false;
        }
    }

    pub(super) fn write_control(&mut self, value: u8) {
        self.set_periodic_enabled((value & Self::PERIODIC_ENABLE_MASK) != 0);
        if (value & Self::PERIODIC_PENDING_MASK) != 0 {
            self.pending_periodic = false;
        }
    }

    pub(super) const fn status(self) -> u8 {
        (self.control & Self::PERIODIC_ENABLE_MASK)
            | if self.pending_periodic {
                Self::PERIODIC_PENDING_MASK
            } else {
                0
            }
    }
    pub(super) fn clear_periodic_pending(&mut self) {
        self.pending_periodic = false;
    }
}

#[cfg(test)]
mod tests {
    use m68k_emu::M68k;

    use super::super::test_fixtures::NullDebugProbe;
    use crate::{CalculatorModel, EmulationBackend, EmulationTiming, M68kBus, ModelBackend};

    fn write_be_u32(buffer: &mut [u8], offset: usize, value: u32) {
        buffer[offset] = ((value >> 24) & 0xff) as u8;
        buffer[offset + 1] = ((value >> 16) & 0xff) as u8;
        buffer[offset + 2] = ((value >> 8) & 0xff) as u8;
        buffer[offset + 3] = (value & 0xff) as u8;
    }

    #[test]
    fn tiv200_does_not_generate_scaffold_interrupts_when_port_0x15_is_disabled() {
        let mut backend = ModelBackend::with_model_cpu_and_timing(
            CalculatorModel::TiV200,
            M68k::<NullDebugProbe>::new(),
            EmulationTiming {
                cpu_clock_hz: 12_000_000,
                lcd_refresh_hz: 70,
            },
        );

        let _ = backend.step_cycles(12_000_000).unwrap();
        assert_eq!(backend.state.take_autovector_interrupt(), None);
    }

    #[test]
    fn tiv200_auto_interrupt_1_uses_port_0x15_gating() {
        let mut backend = ModelBackend::with_model_cpu_and_timing(
            CalculatorModel::TiV200,
            M68k::<NullDebugProbe>::new(),
            EmulationTiming {
                cpu_clock_hz: 12_000_000,
                lcd_refresh_hz: 70,
            },
        );
        let base = backend.memory_map().lcd_register_base;

        backend.write_byte(base + 0x15, 0x02).unwrap();
        let _ = backend.step_cycles(732 * 64).unwrap();
        assert_eq!(backend.state.take_autovector_interrupt(), Some(1));

        backend.write_byte(base + 0x15, 0x82).unwrap();
        let _ = backend.step_cycles(732 * 64).unwrap();
        assert_eq!(backend.state.take_autovector_interrupt(), None);
    }

    #[test]
    fn interrupt_register_raises_autovector_and_runs_handler() {
        let mut backend = ModelBackend::<NullDebugProbe>::new();
        let map = backend.memory_map();
        let code_base = map.rom_base + 0x100;
        let irq1_handler = map.rom_base + 0x120;
        let mut rom = vec![0_u8; 0x300];
        let target = map.ram_base + 0x20;

        write_be_u32(&mut rom, 0x00, map.ram_base + 0x2000);
        write_be_u32(&mut rom, 0x04, code_base);

        // MOVE.W #$2000, SR ; BRA.S -2
        rom[0x100] = 0x46;
        rom[0x101] = 0xfc;
        rom[0x102] = 0x20;
        rom[0x103] = 0x00;
        rom[0x104] = 0x60;
        rom[0x105] = 0xfe;

        // IRQ1 handler: CLR.B target ; RTE
        rom[0x120] = 0x42;
        rom[0x121] = 0x39;
        write_be_u32(&mut rom, 0x122, target);
        rom[0x126] = 0x4e;
        rom[0x127] = 0x73;

        backend.load_rom_bytes(&rom).unwrap();
        backend.reset().unwrap();
        backend.write_byte(target, 0xaa).unwrap();
        backend
            .write_byte(0x64, ((irq1_handler >> 24) & 0xff) as u8)
            .unwrap();
        backend
            .write_byte(0x65, ((irq1_handler >> 16) & 0xff) as u8)
            .unwrap();
        backend
            .write_byte(0x66, ((irq1_handler >> 8) & 0xff) as u8)
            .unwrap();
        backend
            .write_byte(0x67, (irq1_handler & 0xff) as u8)
            .unwrap();

        backend.write_byte(map.interrupt_register_base, 1).unwrap();
        let frame = backend.step_cycles(128).unwrap();

        assert!(frame.cycles_executed > 0);
        assert_eq!(backend.read_byte(target).unwrap(), 0x00);
        assert_eq!(
            backend.read_byte(map.interrupt_register_base).unwrap(),
            0x00
        );
    }
}
