pub(super) const PROGRAMMABLE_TIMER_HIGH_OFFSET: u32 = 0x16;
pub(super) const PROGRAMMABLE_TIMER_LOW_OFFSET: u32 = 0x17;
pub(super) const PROGRAMMABLE_TIMER_TICK_CYCLES: u64 = 6_250;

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
            init_value: 0xb2,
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
                true
            }
            _ => false,
        }
    }

    pub(super) fn advance(&mut self, elapsed_cycles: u32) -> ProgrammableTimerEvents {
        self.cycle_accumulator = self
            .cycle_accumulator
            .saturating_add(u64::from(elapsed_cycles));

        let mut events = ProgrammableTimerEvents::default();
        while self.cycle_accumulator >= PROGRAMMABLE_TIMER_TICK_CYCLES {
            self.cycle_accumulator -= PROGRAMMABLE_TIMER_TICK_CYCLES;

            if self.current_value == 0 {
                self.current_value = self.init_value;
                events.auto_interrupt_5 = true;
            } else {
                self.current_value = self.current_value.wrapping_add(1);
            }

            if (self.current_value & 0x03) == 0 {
                events.auto_interrupt_1 = true;
            }
        }

        events
    }
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(super) struct ProgrammableTimerEvents {
    pub(super) auto_interrupt_1: bool,
    pub(super) auto_interrupt_5: bool,
}
