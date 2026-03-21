pub(super) const PROGRAMMABLE_TIMER_HIGH_OFFSET: u32 = 0x16;
pub(super) const PROGRAMMABLE_TIMER_LOW_OFFSET: u32 = 0x17;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Core timing configuration for CPU and LCD scheduling.
pub struct EmulationTiming {
    /// CPU clock in hertz.
    pub cpu_clock_hz: u32,

    /// LCD refresh rate in hertz.
    pub lcd_refresh_hz: u32,
}

impl Default for EmulationTiming {
    /// Returns default timing used for TI-89 emulation.
    fn default() -> Self {
        Self {
            cpu_clock_hz: 12_000_000,
            lcd_refresh_hz: 70,
        }
    }
}

impl EmulationTiming {
    /// Returns nominal CPU cycles per LCD frame.
    #[must_use]
    pub const fn cycles_per_lcd_frame(self) -> u64 {
        if self.lcd_refresh_hz == 0 {
            return 1;
        }

        let value = self.cpu_clock_hz / self.lcd_refresh_hz;
        if value == 0 { 1 } else { value as u64 }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ProgrammableTimer {
    pub init_value: u8,
    pub current_value: u8,
    pub cycle_accumulator: u64,
}

impl ProgrammableTimer {
    pub(super) const fn new() -> Self {
        Self {
            init_value: 0,
            current_value: 0,
            cycle_accumulator: 0,
        }
    }

    pub(super) fn read(self, offset: u32) -> Option<u8> {
        match offset {
            PROGRAMMABLE_TIMER_HIGH_OFFSET => Some(0),
            PROGRAMMABLE_TIMER_LOW_OFFSET => Some(self.current_value),
            _ => None,
        }
    }

    pub(super) fn write(&mut self, offset: u32, value: u8) -> bool {
        match offset {
            PROGRAMMABLE_TIMER_HIGH_OFFSET => true,
            PROGRAMMABLE_TIMER_LOW_OFFSET => {
                self.init_value = value;
                self.current_value = value;
                true
            }
            _ => false,
        }
    }

    pub(super) fn advance_hardware_tick(&mut self) -> ProgrammableTimerEvents {
        let mut events = ProgrammableTimerEvents::default();
        if self.current_value == 0 {
            self.current_value = self.init_value;
        } else {
            self.current_value = self.current_value.wrapping_add(1);
        }

        if self.current_value == 0 {
            events.auto_interrupt_5 = true;
        }

        events
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct ProgrammableTimerEvents {
    pub(super) auto_interrupt_5: bool,
}

#[cfg(test)]
mod tests {
    use m68k_emu::M68k;

    use crate::{
        CalculatorModel, EmulationBackend, EmulationTiming, M68kBus, ModelBackend, TiMemoryMap,
    };

    use super::super::{machine_state::LCD_PIXEL_ON, test_fixtures::NullDebugProbe};

    const HW2_UPDATE_TICK_CYCLES: u64 = CalculatorModel::TIEMU_HW2_UPDATE_PERIOD_CYCLES;

    #[test]
    fn programmable_timer_port_exposes_current_value_on_low_byte() {
        let backend = ModelBackend::<NullDebugProbe>::new();
        let base = backend.memory_map().lcd_register_base;

        assert_eq!(backend.read_byte(base + 0x16).unwrap(), 0x00);
        assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x00);
    }

    #[test]
    fn programmable_timer_write_sets_reload_value_for_next_tick() {
        let base = TiMemoryMap::DEFAULT.lcd_register_base;
        let mut backend = ModelBackend::with_cpu_and_timing(
            M68k::<NullDebugProbe>::new(),
            EmulationTiming {
                cpu_clock_hz: 12_000_000,
                lcd_refresh_hz: 70,
            },
        );

        backend.write_byte(base + 0x15, 0x0a).unwrap();
        backend.write_byte(base + 0x17, 0x5a).unwrap();
        assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5a);

        let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();

        assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5b);
    }

    #[test]
    fn programmable_timer_tick_queues_auto_interrupts() {
        let base = TiMemoryMap::DEFAULT.lcd_register_base;
        let mut backend = ModelBackend::with_cpu(M68k::<NullDebugProbe>::new());

        backend.write_byte(base + 0x15, 0x0a).unwrap();
        backend.write_byte(base + 0x17, 0x00).unwrap();

        let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();
        assert_eq!(
            backend.state.interrupts.highest_pending_autovector_level(),
            5
        );
        assert_eq!(backend.state.take_autovector_interrupt(), Some(5));

        let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();

        assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x00);
        assert_eq!(backend.state.take_autovector_interrupt(), Some(5));
    }

    #[test]
    fn auto_interrupt_1_comes_from_hw_update_counter_not_programmable_timer() {
        let base = TiMemoryMap::DEFAULT.lcd_register_base;
        let mut backend = ModelBackend::with_cpu(M68k::<NullDebugProbe>::new());

        backend.write_byte(base + 0x15, 0x0a).unwrap();
        backend.write_byte(base + 0x17, 0x00).unwrap();

        let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();

        assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x00);
        assert_eq!(backend.state.take_autovector_interrupt(), Some(5));
        assert_eq!(backend.state.take_autovector_interrupt(), None);

        backend.write_byte(base + 0x15, 0x02).unwrap();
        backend.state.interrupt_state.hw_update_counter = 63;
        let _ = backend.step_cycles(732).unwrap();

        assert_eq!(backend.state.take_autovector_interrupt(), Some(1));
    }

    #[test]
    fn auto_interrupt_1_is_blocked_by_timer_master_disable() {
        let base = TiMemoryMap::DEFAULT.lcd_register_base;
        let mut backend = ModelBackend::with_cpu(M68k::<NullDebugProbe>::new());

        backend.state.interrupt_state.hw_update_counter = 63;
        backend.write_byte(base + 0x15, 0x82).unwrap();
        let _ = backend.step_cycles(732).unwrap();

        assert_eq!(backend.state.take_autovector_interrupt(), None);
    }

    #[test]
    fn timer_control_port_round_trips_full_byte() {
        let mut backend = ModelBackend::<NullDebugProbe>::new();
        let base = backend.memory_map().lcd_register_base;

        assert_eq!(backend.read_byte(base + 0x15).unwrap(), 0x00);

        backend.write_byte(base + 0x15, 0x8f).unwrap();

        assert_eq!(backend.read_byte(base + 0x15).unwrap(), 0x8f);
    }

    #[test]
    fn timer_control_bit3_gates_timer_incrementing() {
        let base = TiMemoryMap::DEFAULT.lcd_register_base;
        let mut backend = ModelBackend::with_cpu(M68k::<NullDebugProbe>::new());

        backend.write_byte(base + 0x15, 0x02).unwrap();
        backend.write_byte(base + 0x17, 0x5a).unwrap();

        let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();

        assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5a);

        backend.write_byte(base + 0x15, 0x0a).unwrap();
        let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();

        assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5b);
    }

    #[test]
    fn timer_control_bit7_blocks_timer_interrupt_delivery() {
        let base = TiMemoryMap::DEFAULT.lcd_register_base;
        let mut backend = ModelBackend::with_cpu(M68k::<NullDebugProbe>::new());

        backend.write_byte(base + 0x15, 0x8a).unwrap();
        backend.write_byte(base + 0x17, 0x00).unwrap();

        let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();

        assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x00);
        assert_eq!(
            backend.state.interrupts.highest_pending_autovector_level(),
            0
        );
        assert_eq!(backend.state.take_autovector_interrupt(), None);
    }

    #[test]
    fn timer_prescaler_bits_change_increment_rate() {
        let base = TiMemoryMap::DEFAULT.lcd_register_base;
        let mut backend = ModelBackend::with_cpu(M68k::<NullDebugProbe>::new());

        backend.write_byte(base + 0x15, 0x1a).unwrap();
        backend.write_byte(base + 0x17, 0x5a).unwrap();

        let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES * 15).unwrap();
        assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5a);

        let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();
        assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5b);
    }

    #[test]
    fn model_hw_update_period_constants_match_tiemu_reference() {
        assert_eq!(CalculatorModel::TIEMU_HW1_UPDATE_PERIOD_CYCLES, 427);
        assert_eq!(CalculatorModel::TIEMU_HW2_UPDATE_PERIOD_CYCLES, 732);
        assert_eq!(CalculatorModel::TIEMU_HW4_UPDATE_PERIOD_CYCLES, 977);

        assert_eq!(CalculatorModel::Ti92.hw_update_period_cycles(), 427);
        assert_eq!(CalculatorModel::Ti92Plus.hw_update_period_cycles(), 732);
        assert_eq!(CalculatorModel::Ti89.hw_update_period_cycles(), 732);
        assert_eq!(CalculatorModel::Ti89Ti.hw_update_period_cycles(), 732);
        assert_eq!(CalculatorModel::TiV200.hw_update_period_cycles(), 732);
    }

    #[test]
    fn timer_prescaler_modes_follow_tiemu_masks() {
        let base = TiMemoryMap::DEFAULT.lcd_register_base;
        let cases = [
            (0x0a_u8, 0_u32),
            (0x1a_u8, 15_u32),
            (0x2a_u8, 127_u32),
            (0x3a_u8, 8191_u32),
        ];

        for (timer_control, mask) in cases {
            let mut backend = ModelBackend::with_cpu(M68k::<NullDebugProbe>::new());
            backend.write_byte(base + 0x15, timer_control).unwrap();

            if mask == 0 {
                backend.write_byte(base + 0x17, 0x5a).unwrap();
                backend.state.interrupt_state.hw_update_counter = 123;
                let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();
                assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5b);
                continue;
            }

            backend.write_byte(base + 0x17, 0x5a).unwrap();
            backend.state.interrupt_state.hw_update_counter = mask - 1;
            let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();
            assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5a);

            backend.write_byte(base + 0x17, 0x5a).unwrap();
            backend.state.interrupt_state.hw_update_counter = mask;
            let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();
            assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5b);
        }
    }

    #[test]
    fn ti92_uses_hw1_timer_cadence() {
        let base = TiMemoryMap::for_model(CalculatorModel::Ti92).lcd_register_base;
        let mut backend = ModelBackend::with_model_cpu_and_timing(
            CalculatorModel::Ti92,
            M68k::<NullDebugProbe>::new(),
            EmulationTiming {
                cpu_clock_hz: 10_000_000,
                lcd_refresh_hz: 70,
            },
        );

        backend.write_byte(base + 0x15, 0x0a).unwrap();
        backend.write_byte(base + 0x17, 0x5a).unwrap();

        let _ = backend.step_cycles(426).unwrap();
        assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5a);

        let _ = backend.step_cycles(1).unwrap();
        assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5b);
    }

    #[test]
    fn timer_control_bit2_gates_auto_interrupt_3() {
        let base = TiMemoryMap::DEFAULT.lcd_register_base;
        let mut backend = ModelBackend::with_cpu(M68k::<NullDebugProbe>::new());

        backend.state.interrupt_state.hw_update_counter = 16_383;
        backend.write_byte(base + 0x15, 0x02).unwrap();
        let _ = backend.step_cycles(732).unwrap();
        assert_ne!(backend.state.take_autovector_interrupt(), Some(3));

        backend.state.interrupt_state.hw_update_counter = 16_383;
        backend.write_byte(base + 0x15, 0x06).unwrap();
        let _ = backend.step_cycles(732).unwrap();
        assert_eq!(backend.state.take_autovector_interrupt(), Some(3));
    }

    #[test]
    fn ai3_on_hw2_family_does_not_require_osc2_bit() {
        let base = TiMemoryMap::DEFAULT.lcd_register_base;
        let mut backend = ModelBackend::with_cpu(M68k::<NullDebugProbe>::new());

        backend.state.interrupt_state.hw_update_counter = 16_383;
        backend.write_byte(base + 0x15, 0x04).unwrap();
        let _ = backend.step_cycles(732).unwrap();

        assert_eq!(backend.state.take_autovector_interrupt(), Some(3));
    }

    #[test]
    fn ai3_on_ti92_hw1_still_requires_osc2_bit() {
        let base = TiMemoryMap::for_model(CalculatorModel::Ti92).lcd_register_base;
        let mut backend = ModelBackend::with_model_cpu_and_timing(
            CalculatorModel::Ti92,
            M68k::<NullDebugProbe>::new(),
            EmulationTiming {
                cpu_clock_hz: 10_000_000,
                lcd_refresh_hz: 70,
            },
        );

        backend.state.interrupt_state.hw_update_counter = 16_383;
        backend.write_byte(base + 0x15, 0x04).unwrap();
        let _ = backend.step_cycles(427).unwrap();
        assert_ne!(backend.state.take_autovector_interrupt(), Some(3));

        backend.state.interrupt_state.hw_update_counter = 16_383;
        backend.write_byte(base + 0x15, 0x06).unwrap();
        let _ = backend.step_cycles(427).unwrap();
        assert_eq!(backend.state.take_autovector_interrupt(), Some(3));
    }

    #[test]
    fn timer_control_bit0_blanks_display_when_lcd_dma_is_disabled() {
        let mut backend = ModelBackend::with_cpu_and_timing(
            M68k::<NullDebugProbe>::new(),
            EmulationTiming {
                cpu_clock_hz: 2,
                lcd_refresh_hz: 1,
            },
        );
        let base = backend.memory_map().lcd_register_base;
        let vram = backend.lcd_registers().framebuffer_address;

        backend.write_byte(base + 0x15, 0x01).unwrap();
        backend.write_byte(vram, 0b1000_0000).unwrap();
        let frame = backend.step_cycles(2).unwrap();

        assert!(frame.display_dirty);
        assert_eq!(backend.display().get_pixel(0, 0), Some(LCD_PIXEL_ON));

        backend.write_byte(base + 0x15, 0x00).unwrap();
        let frame = backend.step_cycles(2).unwrap();

        assert!(frame.display_dirty);
        assert_eq!(backend.display().get_pixel(0, 0), Some(0));
    }
}
