//! The memory-mapped ports, apart from those of the timer and the keyboard.

use crate::state::{LAST_CLOCK, Reader, Saved};
use crate::{CalculatorModel, Error};

/// What a port or address reads that holds nothing.
pub(crate) const NOTHING: u8 = 0x14;

/// The port that switches the screen's row signal, which can blank it.
const ROW_SIGNAL: usize = 0x1C;
/// The port of the second block that switches the screen.
const SCREEN: usize = 0x1D;
/// The Titanium's clock: a time to load, the time now, and its control.
const LOAD: usize = 0x40;
const TIME_16THS: usize = 0x45;
const TIME: usize = 0x46;
const CLOCK_CONTROL: usize = 0x5F;
const CLOCKS_PER_SECOND: u64 = CalculatorModel::Ti89Ti.clocks_per_second();

/// The port bytes and the Titanium's clock.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Ports {
    /// `$600000`, on every model.
    pub io1: [u8; 32],
    /// `$700000`, on all models but the original TI-92.
    pub io2: [u8; 32],
    /// `$710000`, on the Titanium.
    pub io3: [u8; 256],
    /// Whether the screen shows anything.
    pub screen_on: bool,
    clock: Clock,
}

/// Counts sixteenths of a second.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Clock {
    runs: bool,
    /// The time when it was set, and the machine time then.
    set_to: u64,
    set_at: u64,
}

impl Clock {
    fn sixteenths(self, now: u64) -> u64 {
        if !self.runs {
            return self.set_to;
        }
        let clocks = now.saturating_sub(self.set_at);
        self.set_to + clocks / (CLOCKS_PER_SECOND / 16)
    }
}

impl Ports {
    pub fn new() -> Self {
        let mut io2 = [0; 32];
        io2[SCREEN] = 2;
        Self {
            io1: [0; 32],
            io2,
            io3: [0; 256],
            screen_on: true,
            clock: Clock {
                runs: true,
                set_to: 0,
                set_at: 0,
            },
        }
    }

    pub fn read1(&self, port: usize) -> u8 {
        let value = self.io1[port % 32];
        match port % 32 {
            // The batteries are fine.
            0x00 => value | 4,
            // The link: nothing arrived, and there is room to send.
            0x0D => 0x40,
            0x06..=0x0B | 0x10..=0x13 | 0x1E | 0x1F => NOTHING,
            _ => value,
        }
    }

    pub fn write1(&mut self, port: usize, value: u8) {
        self.io1[port % 32] = value;
        if port % 32 == ROW_SIGNAL {
            self.screen_on = value & 0x3C != 0x3C;
        }
    }

    pub fn read2(&self, port: usize) -> u8 {
        self.io2[port % 32]
    }

    pub fn write2(&mut self, port: usize, value: u8) {
        self.io2[port % 32] = value;
        if port % 32 == SCREEN {
            self.screen_on = value & 2 != 0;
        }
    }

    pub fn read3(&self, port: usize, now: u64) -> u8 {
        let time = self.clock.sixteenths(now);
        match port % 256 {
            TIME_16THS => (time % 16) as u8,
            port @ TIME..=0x49 => ((time / 16) as u32).to_be_bytes()[port - TIME],
            port => self.io3[port],
        }
    }

    pub fn write3(&mut self, port: usize, value: u8, now: u64) {
        let port = port % 256;
        self.io3[port] = value;
        if port != CLOCK_CONTROL {
            return;
        }
        self.io3[port] = value & 3 | 0x80;
        if value & 1 == 0 {
            self.io3[LOAD..LOAD + 4].fill(0);
            self.clock = Clock {
                runs: false,
                set_to: 0,
                set_at: now,
            };
        } else if value & 2 == 0 {
            let load = &self.io3[LOAD..LOAD + 5];
            let seconds = u32::from_be_bytes([load[0], load[1], load[2], load[3]]);
            let set_to = u64::from(seconds) * 16 + u64::from(load[4] % 16);
            self.start_clock(set_to, now);
        } else {
            self.start_clock(self.clock.sixteenths(now), now);
        }
    }

    /// Sets the Titanium's clock.
    pub fn set_time(&mut self, seconds_since_1997: u32, now: u64) {
        self.start_clock(u64::from(seconds_since_1997) * 16, now);
    }

    fn start_clock(&mut self, set_to: u64, now: u64) {
        self.clock = Clock {
            runs: true,
            set_to,
            set_at: now,
        };
    }

    /// The distance between two rows in screen memory.
    pub fn row_bytes(&self) -> usize {
        (64 - usize::from(self.io1[0x12] % 64)) * 2
    }

    /// Whether timers and keys can interrupt the CPU at all.
    pub fn interrupts_allowed(&self) -> bool {
        self.io2[0x1F] & 6 != 4
    }
}

impl Saved for Ports {
    fn save(&self, out: &mut Vec<u8>) {
        out.extend(self.io1);
        out.extend(self.io2);
        out.extend(self.io3);
        out.extend([self.screen_on, self.clock.runs].map(u8::from));
        out.extend(self.clock.set_to.to_be_bytes());
        out.extend(self.clock.set_at.to_be_bytes());
    }

    fn load(&mut self, from: &mut Reader<'_>) -> Result<(), Error> {
        self.io1 = from.array()?;
        self.io2 = from.array()?;
        self.io3 = from.array()?;
        self.screen_on = from.bool()?;
        self.clock = Clock {
            runs: from.bool()?,
            set_to: from.u64(LAST_CLOCK)?,
            set_at: from.u64(LAST_CLOCK)?,
        };
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{CLOCKS_PER_SECOND, Ports};

    fn clock(ports: &Ports, now: u64) -> (u32, u8) {
        let seconds = [0x46, 0x47, 0x48, 0x49].map(|port| ports.read3(port, now));
        (u32::from_be_bytes(seconds), ports.read3(0x45, now))
    }

    #[test]
    fn fixed_ports_read_their_fixed_values() {
        let mut ports = Ports::new();
        for port in 0..32 {
            ports.write1(port, 0xA1);
        }
        assert_eq!(ports.read1(0x00), 0xA5);
        assert_eq!(ports.read1(0x01), 0xA1);
        assert_eq!(ports.read1(0x0D), 0x40);
        for port in [6, 7, 8, 9, 0xA, 0xB, 0x10, 0x11, 0x12, 0x13, 0x1E, 0x1F] {
            assert_eq!(ports.read1(port), 0x14, "{port:#x}");
        }
        ports.write2(0x1F, 6);
        assert_eq!(ports.read2(0x1F), 6);
    }

    #[test]
    fn the_screen_goes_off_and_on_by_either_port() {
        let mut ports = Ports::new();
        assert!(ports.screen_on);
        ports.write1(0x1C, 0x3C);
        assert!(!ports.screen_on);
        ports.write2(0x1D, 2);
        assert!(ports.screen_on);
        ports.write2(0x1D, 0);
        assert!(!ports.screen_on);
        ports.write1(0x1C, 0x21);
        assert!(ports.screen_on);
    }

    #[test]
    fn a_row_has_30_bytes_as_the_systems_set_it() {
        let mut ports = Ports::new();
        ports.write1(0x12, 0x31);
        assert_eq!(ports.row_bytes(), 30);
        ports.write1(0x12, 0xF1);
        assert_eq!(ports.row_bytes(), 30);
    }

    #[test]
    fn only_one_setting_forbids_interrupts() {
        let allowed = |value| {
            let mut ports = Ports::new();
            ports.write2(0x1F, value);
            ports.interrupts_allowed()
        };
        assert_eq!([0, 2, 4, 6].map(allowed), [true, true, false, true]);
    }

    #[test]
    fn the_titanium_clock_counts_machine_time() {
        let mut ports = Ports::new();
        assert_eq!(clock(&ports, CLOCKS_PER_SECOND), (1, 0));
        ports.set_time(1_000, CLOCKS_PER_SECOND);
        assert_eq!(clock(&ports, CLOCKS_PER_SECOND * 7 / 2), (1_002, 8));
        ports.set_time(u32::MAX, 0);
        assert_eq!(clock(&ports, CLOCKS_PER_SECOND), (0, 0));
    }

    #[test]
    fn the_titanium_clock_loads_a_new_time() {
        let mut ports = Ports::new();
        let now = 5 * CLOCKS_PER_SECOND;
        for (port, value) in [(0x40, 0), (0x41, 0), (0x42, 1), (0x43, 2), (0x44, 0x34)] {
            ports.write3(port, value, now);
        }
        assert_eq!(clock(&ports, now), (5, 0));
        ports.write3(0x5F, 1, now);
        assert_eq!(clock(&ports, now), (0x102, 4));
        assert_eq!(ports.read3(0x5F, now), 0x81);
        ports.write3(0x5F, 3, now + CLOCKS_PER_SECOND);
        assert_eq!(clock(&ports, now + CLOCKS_PER_SECOND), (0x103, 4));

        ports.write3(0x5F, 0, now);
        assert_eq!(clock(&ports, now + CLOCKS_PER_SECOND), (0, 0));
        assert_eq!(ports.read3(0x43, now), 0);
    }
}
