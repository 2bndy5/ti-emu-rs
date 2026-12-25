//! The calculator around the CPU: its memory, and the bus that leads to it.

pub(crate) mod flash;
pub(crate) mod keyboard;
pub(crate) mod ports;
pub(crate) mod screen;
pub(crate) mod timers;

use crate::state::{LAST_CLOCK, Reader, Saved, ensure};
use crate::{CalculatorModel, Error};
use flash::Flash;
use keyboard::Keyboard;
use m68k_emu::{Access, Acknowledge, BusFault, Lanes, M68kBus, Reply, Wait};
use ports::{NOTHING, Ports};
use timers::Timers;

/// Memory below this address can be protected.
const PROTECTED_END: u32 = 0x120;
/// The ports of the first block that have an effect outside of [`Ports`].
const ROW_MASK: usize = 0x18;
const ON_KEY: usize = 0x1A;
const COLUMNS: usize = 0x1B;
const SLEEP: usize = 0x05;

/// How fast the CPU runs, and since when.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Speed {
    pub clocks_per_second: u64,
    /// The CPU's clock when this speed was chosen.
    pub since: u64,
    /// The machine time then, without the clocks slept.
    pub time: u64,
}

impl Speed {
    /// Below, one instruction could take a millisecond. Above, time would hardly
    /// go on.
    const LIMITS: core::ops::RangeInclusive<u64> = 1_000_000..=1_000_000_000;

    const fn new(clocks_per_second: u64) -> Self {
        Self {
            clocks_per_second,
            since: 0,
            time: 0,
        }
    }
}

/// Everything in the calculator but the CPU.
///
/// Machine time is in clocks of the real calculator, whatever the speed of the
/// CPU is. [`Machine::time`] gives it. Devices change only at ticks, so the
/// result does not depend on how a run is divided.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Machine {
    pub model: CalculatorModel,
    pub ram: Vec<u8>,
    pub flash: Flash,
    pub ports: Ports,
    pub timers: Timers,
    pub keyboard: Keyboard,
    /// The interrupts that wait, bit n for level n.
    pub pending: u8,
    /// Whether the CPU waits for an interrupt that wakes it.
    pub asleep: bool,
    /// The machine time slept, which the CPU does not count.
    pub slept: u64,
    pub speed: Speed,
    /// Whether that is the speed of the real calculator, for a quick answer.
    has_real_speed: bool,
    /// The machine time up to which the devices have run. While the CPU runs, it
    /// can be behind by less than a tick.
    pub now: u64,
    /// The CPU's clock at the next tick, or 0 if that is to be worked out. The
    /// CPU uses the bus all the time, and this is quicker to check than the time.
    due: u64,
}

/// What an address leads to, and where in it.
enum Place {
    Ram(usize),
    Flash(usize),
    Ports1(usize),
    Ports2(usize),
    Ports3(usize),
    Nothing,
}

impl Machine {
    /// `flash` has the size that the model's flash has.
    pub fn new(model: CalculatorModel, flash: Vec<u8>) -> Self {
        Self {
            model,
            ram: vec![0; model.spec().ram_size],
            flash: Flash::new(flash, model.spec().flash_maker),
            ports: Ports::new(),
            timers: Timers::default(),
            keyboard: Keyboard::new(model),
            pending: 0,
            asleep: false,
            slept: 0,
            speed: Speed::new(model.clocks_per_second()),
            has_real_speed: true,
            now: 0,
            due: 0,
        }
    }

    /// The machine time at this clock of the CPU.
    #[inline]
    pub fn time(&self, cpu_clock: u64) -> u64 {
        let speed = self.speed;
        let clocks = cpu_clock.saturating_sub(speed.since);
        let passed = if self.has_real_speed {
            clocks
        } else {
            self.scale(clocks)
        };
        speed.time.saturating_add(passed).saturating_add(self.slept)
    }

    /// The machine time that these clocks of the CPU take.
    fn scale(&self, clocks: u64) -> u64 {
        let clocks_per_second = self.speed.clocks_per_second;
        let real = self.model.clocks_per_second();
        if let Some(product) = clocks.checked_mul(real) {
            product / clocks_per_second
        } else {
            let passed = u128::from(clocks) * u128::from(real) / u128::from(clocks_per_second);
            u64::try_from(passed).unwrap_or(u64::MAX)
        }
    }

    /// The first clock of the CPU at which it is this machine time or later.
    fn cpu_clock_at(&self, time: u64) -> u64 {
        let left = time.saturating_sub(self.speed.time.saturating_add(self.slept));
        let clocks = (u128::from(left) * u128::from(self.speed.clocks_per_second))
            .div_ceil(self.model.clocks_per_second().into());
        let clocks = u64::try_from(clocks).unwrap_or(u64::MAX);
        self.speed.since.saturating_add(clocks)
    }

    /// Changes the CPU's speed from this clock of the CPU on.
    pub fn set_speed(&mut self, clocks_per_second: u64, cpu_clock: u64) {
        let limits = Speed::LIMITS;
        let clocks_per_second = clocks_per_second.clamp(*limits.start(), *limits.end());
        // A change drops the part of a clock that has passed. Without this, time
        // would stop if an app chose the same speed before every instruction.
        if clocks_per_second == self.speed.clocks_per_second {
            return;
        }
        self.due = 0;
        self.speed = Speed {
            clocks_per_second,
            since: cpu_clock,
            time: self.time(cpu_clock) - self.slept,
        };
        self.has_real_speed = self.speed.clocks_per_second == self.model.clocks_per_second();
    }

    fn place(&self, address: u32) -> Place {
        let address = address & 0xFF_FFFF;
        let offset = address as usize;
        let ram_size = self.model.spec().ram_size;
        let gate_array = self.model.spec().gate_array;
        match address {
            0x60_0000..=0x6F_FFFF => return Place::Ports1(offset % 32),
            0x70_0000..=0x70_FFFF if gate_array > 1 => return Place::Ports2(offset % 32),
            0x71_0000..=0x71_FFFF if gate_array == 3 => return Place::Ports3(offset % 256),
            _ => {}
        }
        let (has_ram, has_flash) = match gate_array {
            1 => (
                address < 0x20_0000 && !self.is_missing(address),
                (0x40_0000..0x60_0000).contains(&address),
            ),
            3 => (
                address < 0x60_0000 && offset % 0x20_0000 < ram_size,
                (0x80_0000..0xC0_0000).contains(&address),
            ),
            _ => (
                address < 0x20_0000,
                (0x20_0000..0x60_0000).contains(&address),
            ),
        };
        if has_ram {
            Place::Ram(offset % ram_size)
        } else if has_flash {
            // A smaller flash is there twice.
            let base = self.model.spec().flash_base;
            Place::Flash(address.wrapping_sub(base) as usize)
        } else {
            Place::Nothing
        }
    }

    /// Whether hardware 1 expects RAM here that the calculator does not have.
    ///
    /// While bit 0 of `$600001` is clear, it takes every second word from another
    /// 128 KB. A system finds out in this way how much there is.
    fn is_missing(&self, address: u32) -> bool {
        let is_interleaved = self.ports.io1[1] & 1 == 0;
        is_interleaved && self.model.spec().ram_size == 0x2_0000 && address & 2 != 0
    }

    /// Reads a byte without any effect on the machine.
    pub fn byte(&self, address: u32) -> u8 {
        match self.place(address) {
            Place::Ram(offset) => self.ram[offset],
            Place::Flash(offset) => self.flash.byte(offset),
            Place::Ports1(port) => self.port1(port),
            Place::Ports2(port) => self.ports.read2(port),
            Place::Ports3(port) => self.ports.read3(port, self.now),
            Place::Nothing => NOTHING,
        }
    }

    /// Reads the word at an even address without any effect on the machine.
    pub fn word(&self, address: u32) -> u16 {
        match self.place(address) {
            Place::Flash(offset) => self.flash.word(offset),
            _ => u16::from_be_bytes([self.byte(address), self.byte(address + 1)]),
        }
    }

    fn port1(&self, port: usize) -> u8 {
        let io = &self.ports.io1;
        match port {
            timers::COUNTER => self.timers.counter,
            ON_KEY => io[ON_KEY] & !2 | u8::from(!self.keyboard.on_is_down()) << 1,
            COLUMNS => {
                let hidden_rows = u16::from_be_bytes([io[ROW_MASK], io[ROW_MASK + 1]]);
                self.keyboard.columns(hidden_rows)
            }
            _ => self.ports.read1(port),
        }
    }

    pub fn write(&mut self, address: u32, value: u8) {
        if address & 0xFF_FFFF < PROTECTED_END && self.ports.io1[1] & 4 != 0 {
            #[cfg(feature = "logging")]
            log::debug!("a write to protected memory at {address:#x}");
            self.pending |= 1 << 7;
            return;
        }
        match self.place(address) {
            Place::Ram(offset) => self.ram[offset] = value,
            Place::Flash(offset) => self.flash.write(offset, value),
            Place::Ports1(port) => {
                self.ports.write1(port, value);
                match port {
                    SLEEP => self.asleep = true,
                    timers::COUNTER => self.timers.counter = value,
                    ON_KEY => self.pending &= !(1 << 6),
                    COLUMNS => self.pending &= !(1 << 2),
                    _ => {}
                }
            }
            Place::Ports2(port) => self.ports.write2(port, value),
            Place::Ports3(port) => self.ports.write3(port, value, self.now),
            Place::Nothing => {}
        }
    }

    /// Runs the ticks that are due at this clock of the CPU.
    fn catch_up(&mut self, cpu_clock: u64) {
        if cpu_clock >= self.due {
            self.advance(self.time(cpu_clock));
            self.due = self.cpu_clock_at(self.next_tick());
        }
    }

    /// Brings the devices to the time of this access, as far as it can tell.
    fn prepare(&mut self, access: Access) {
        self.catch_up(access.clock);
        if access.address >> 16 & 0xFF == 0x71 {
            // The Titanium's clock shows more than the ticks.
            self.advance(self.time(access.clock));
        }
    }

    /// Runs the devices up to a machine time.
    pub fn advance(&mut self, now: u64) {
        self.due = 0;
        while self.next_tick() <= now {
            self.now = self.next_tick();
            self.tick();
        }
        self.now = self.now.max(now);
    }

    fn next_tick(&self) -> u64 {
        let tick = self.model.spec().tick;
        (self.now / tick + 1) * tick
    }

    fn tick(&mut self) {
        let number = self.now / self.model.spec().tick;
        self.pending |= self.timers.tick(number, &mut self.ports, self.model);
        let mut keys = self.keyboard.advance(self.now);
        if !self.ports.interrupts_allowed() {
            keys &= !(1 << 2);
        }
        self.pending |= keys;
    }

    /// Sleeps from now until `end`, or until an interrupt wakes the CPU.
    pub fn sleep_until(&mut self, end: u64) {
        loop {
            // Bit n enables level n + 1. ON and a protected write always wake.
            let enabled = self.ports.io1[SLEEP] << 1 | 0xC0;
            if self.pending & enabled != 0 {
                self.asleep = false;
                return;
            }
            if self.now >= end {
                return;
            }
            let start = self.now;
            self.advance(end.min(self.next_tick()));
            self.slept += self.now - start;
        }
    }
}

impl Saved for Machine {
    fn save(&self, out: &mut Vec<u8>) {
        out.extend(&self.ram);
        self.flash.save(out);
        self.ports.save(out);
        self.keyboard.save(out);
        out.extend([self.timers.counter, self.pending, self.asleep.into()]);
        // `now` is not saved, since it follows from the CPU's clock and these.
        let speed = self.speed;
        for value in [self.slept, speed.clocks_per_second, speed.since, speed.time] {
            out.extend(value.to_be_bytes());
        }
    }

    fn load(&mut self, from: &mut Reader<'_>) -> Result<(), Error> {
        self.ram = from.bytes(self.model.spec().ram_size)?.to_vec();
        self.flash.load(from)?;
        self.ports.load(from)?;
        self.keyboard.load(from)?;
        self.timers.counter = from.u8()?;
        self.pending = from.u8()?;
        self.asleep = from.bool()?;
        self.slept = from.u64(LAST_CLOCK)?;
        self.speed = Speed {
            clocks_per_second: from.u64(*Speed::LIMITS.end())?,
            since: from.u64(LAST_CLOCK)?,
            time: from.u64(LAST_CLOCK)?,
        };
        ensure(Speed::LIMITS.contains(&self.speed.clocks_per_second))?;
        self.has_real_speed = self.speed.clocks_per_second == self.model.clocks_per_second();
        Ok(())
    }
}

impl M68kBus for Machine {
    fn read(&mut self, access: Access) -> Result<Reply, BusFault> {
        self.prepare(access);
        let address = access.address;
        let data = match access.lanes {
            Lanes::Word => self.word(address),
            Lanes::Upper => u16::from(self.byte(address)) << 8,
            Lanes::Lower => self.byte(address + 1).into(),
        };
        Ok(Reply { data, wait: 0 })
    }

    fn write(&mut self, access: Access, data: u16) -> Result<Wait, BusFault> {
        self.prepare(access);
        let [upper, lower] = data.to_be_bytes();
        if access.lanes != Lanes::Lower {
            self.write(access.address, upper);
        }
        if access.lanes != Lanes::Upper {
            self.write(access.address + 1, lower);
        }
        Ok(Wait(0))
    }

    fn interrupt_level(&mut self, clock: u64) -> u8 {
        self.catch_up(clock);
        self.pending.checked_ilog2().unwrap_or(0) as u8
    }

    fn acknowledge_interrupt(&mut self, level: u8, _clock: u64) -> (Acknowledge, Wait) {
        self.pending &= !(1 << (level & 7));
        (Acknowledge::Autovector, Wait(0))
    }
}
