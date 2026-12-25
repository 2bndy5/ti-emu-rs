//! Saves and restores all of a calculator.
//!
//! A saved state is a tag, a version, the model, the CPU, the devices and a
//! checksum. Its parts have fixed sizes, apart from the keys that wait.

use crate::machine::Machine;
use crate::{Calculator, CalculatorModel, Error};
use m68k_emu::{CpuState, M68kDebugger, SNAPSHOT_LENGTH};

const TAG: &[u8; 8] = b"TIEMU68K";
const VERSION: u8 = 1;
/// The length of the checksum.
const CHECKSUM: usize = 8;
/// No time is later than this, so that adding to one never overflows.
pub(crate) const LAST_CLOCK: u64 = 1 << 60;

const DAMAGED: Error = Error::InvalidState("it is damaged");

/// A part of the calculator that can be saved.
pub(crate) trait Saved {
    fn save(&self, out: &mut Vec<u8>);

    /// Replaces the contents. After an error they are of no use.
    fn load(&mut self, from: &mut Reader<'_>) -> Result<(), Error>;
}

/// Takes values from the front of a saved state.
pub(crate) struct Reader<'a> {
    rest: &'a [u8],
}

impl<'a> Reader<'a> {
    pub fn new(rest: &'a [u8]) -> Self {
        Self { rest }
    }

    pub fn bytes(&mut self, count: usize) -> Result<&'a [u8], Error> {
        let (bytes, rest) = self.rest.split_at_checked(count).ok_or(DAMAGED)?;
        self.rest = rest;
        Ok(bytes)
    }

    pub fn array<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        self.bytes(N)?.try_into().map_err(|_| DAMAGED)
    }

    pub fn u8(&mut self) -> Result<u8, Error> {
        let [value] = self.array()?;
        Ok(value)
    }

    pub fn bool(&mut self) -> Result<bool, Error> {
        match self.u8()? {
            0 => Ok(false),
            1 => Ok(true),
            _ => Err(DAMAGED),
        }
    }

    pub fn u16(&mut self) -> Result<u16, Error> {
        Ok(u16::from_be_bytes(self.array()?))
    }

    /// A number that is not above `limit`.
    pub fn u64(&mut self, limit: u64) -> Result<u64, Error> {
        let value = u64::from_be_bytes(self.array()?);
        ensure(value <= limit)?;
        Ok(value)
    }
}

/// Refuses the state unless the condition holds.
pub(crate) fn ensure(is_valid: bool) -> Result<(), Error> {
    if is_valid { Ok(()) } else { Err(DAMAGED) }
}

/// FNV-1a.
fn checksum(bytes: &[u8]) -> [u8; CHECKSUM] {
    bytes
        .iter()
        .fold(0xCBF2_9CE4_8422_2325_u64, |hash, &byte| {
            (hash ^ u64::from(byte)).wrapping_mul(0x100_0000_01B3)
        })
        .to_be_bytes()
}

const fn model_number(model: CalculatorModel) -> u8 {
    match model {
        CalculatorModel::Ti89 => 0,
        CalculatorModel::Ti89Ti => 1,
        CalculatorModel::Ti92Plus => 2,
        CalculatorModel::TiV200 => 3,
        CalculatorModel::Ti92 => 4,
    }
}

impl<D: M68kDebugger> Calculator<D> {
    /// Saves everything: CPU, memory, flash, devices and waiting keys.
    ///
    /// The result contains the calculator's operating system. Do not share it
    /// if you may not share that.
    #[must_use]
    pub fn save_state(&self) -> Vec<u8> {
        let mut out = TAG.to_vec();
        out.extend([VERSION, model_number(self.model())]);
        out.extend(self.cpu.state().to_bytes());
        out.extend(self.overshoot.to_be_bytes());
        self.cpu.bus.save(&mut out);
        out.extend(checksum(&out));
        out
    }

    /// Continues from a state that a calculator of the same model saved.
    ///
    /// The [clock speed](Self::set_clock_speed) and the keys that are down become
    /// those of the state.
    ///
    /// # Errors
    ///
    /// [`Error::InvalidState`], and then nothing has changed.
    pub fn load_state(&mut self, bytes: &[u8]) -> Result<(), Error> {
        let model = self.model();
        let body = bytes
            .strip_prefix(TAG)
            .ok_or(Error::InvalidState("it is not a saved state"))?;
        if body.first() != Some(&VERSION) {
            return Err(Error::InvalidState("it is from another version"));
        }
        let (contents, sum) = bytes
            .split_at_checked(bytes.len() - CHECKSUM)
            .ok_or(DAMAGED)?;
        ensure(checksum(contents) == sum)?;

        let mut reader = Reader::new(contents.get(TAG.len() + 1..).ok_or(DAMAGED)?);
        if reader.u8()? != model_number(model) {
            return Err(Error::InvalidState("it is from another model"));
        }
        let cpu = CpuState::from_bytes(&reader.array::<SNAPSHOT_LENGTH>()?).map_err(|_| DAMAGED)?;
        ensure(cpu.clock <= LAST_CLOCK)?;
        // No instruction takes longer than a millisecond.
        let overshoot = reader.u64(model.clocks_per_second() / 1_000)?;
        let mut machine = Machine::new(model, vec![0; model.spec().flash_size]);
        machine.load(&mut reader)?;
        ensure(reader.rest.is_empty())?;

        ensure(machine.speed.since <= cpu.clock)?;
        machine.now = machine.time(cpu.clock);
        ensure(machine.now <= 2 * LAST_CLOCK)?;
        self.cpu.set_state(cpu);
        self.cpu.bus = machine;
        self.overshoot = overshoot;
        self.draw();
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::{CHECKSUM, checksum};
    use crate::{Calculator, CalculatorModel, Error, KeyMask, RomImage};

    fn calculator() -> Calculator {
        let rom = include_bytes!("../tests/roms/pedrom89ti.tib");
        let mut calc = Calculator::new(RomImage::from_bytes(rom).unwrap()).unwrap();
        calc.run(1_000);
        calc
    }

    #[test]
    fn a_saved_state_keeps_every_part() {
        let mut calc = calculator();
        calc.run(3_000_000);
        calc.press(KeyMask::ENTER | KeyMask::ON);
        calc.release(KeyMask::ENTER);
        calc.run(1_000);
        calc.set_time(1_000_000);
        let machine = &mut calc.cpu.bus;
        machine.write(0x3_FFFF, 0x5A);
        machine.write(0x60_0014, 0x77);
        machine.write(0x60_0017, 0x42);
        machine.write(0x70_0017, 0x03);
        machine.write(0x71_0050, 0x99);
        machine.write(0x60_001C, 0x3C);
        for value in [0xFF, 0x50, 0x10, 0x10, 0x12] {
            machine.write(0xBF_0000, value);
        }
        machine.pending = 0b10_1010;
        machine.asleep = true;
        machine.slept = 12_345;
        machine.now += 12_345;
        calc.overshoot = 17;

        let mut restored = calculator();
        restored.load_state(&calc.save_state()).unwrap();
        assert!(restored.cpu.bus == calc.cpu.bus);
        assert_eq!(restored.cpu.state(), calc.cpu.state());
        assert_eq!(restored.overshoot, 17);
        assert_eq!(restored.model(), CalculatorModel::Ti89Ti);
    }

    #[test]
    fn a_state_with_impossible_values_is_refused() {
        let refused = |change: fn(&mut Calculator)| {
            let mut calc = calculator();
            change(&mut calc);
            let result = calculator().load_state(&calc.save_state());
            assert_eq!(result, Err(Error::InvalidState("it is damaged")));
        };
        refused(|calc| calc.cpu.bus.slept = 1 << 61);
        refused(|calc| calc.cpu.bus.speed.clocks_per_second = 0);
        refused(|calc| calc.cpu.bus.speed.since = 1 << 50);
        refused(|calc| calc.cpu.bus.speed.time = 1 << 61);
        refused(|calc| calc.overshoot = 1 << 20);
        refused(|calc| {
            let mut state = calc.cpu.state();
            state.clock = 1 << 61;
            calc.cpu.set_state(state);
        });
    }

    #[test]
    fn the_longest_queue_of_keys_is_kept() {
        let mut calc = calculator();
        for _ in 0..511 {
            calc.press(KeyMask::ENTER);
            calc.release(KeyMask::ENTER);
        }
        calc.press(KeyMask::ESC);
        calc.press(KeyMask::all());
        calc.release(KeyMask::all());
        let mut restored = calculator();
        restored.load_state(&calc.save_state()).unwrap();
        assert!(restored.cpu.bus == calc.cpu.bus);
    }

    #[test]
    fn bytes_after_the_end_are_refused() {
        let mut bytes = calculator().save_state();
        bytes.truncate(bytes.len() - CHECKSUM);
        bytes.push(0);
        let sum = checksum(&bytes);
        bytes.extend_from_slice(&sum);
        assert!(calculator().load_state(&bytes).is_err());
    }

    #[test]
    fn a_state_keeps_the_speed() {
        let mut calc = calculator();
        calc.set_clock_speed(50_000_000);
        calc.run(100_000);
        let state = calc.save_state();
        let mut restored = calculator();
        restored.load_state(&state).unwrap();
        assert_eq!(restored.clock_speed(), 50_000_000);
        assert_eq!(restored.clock(), calc.clock());
        assert!(restored.save_state() == state);
    }

    #[test]
    fn the_ti92_keeps_its_own_states() {
        let new = |model: CalculatorModel| {
            let rom = vec![0xFF; model.spec().flash_size];
            Calculator::from_flash(model, rom, 0x4C00, 0x1000, m68k_emu::NullDebugger)
        };
        let mut ti92 = new(CalculatorModel::Ti92);
        ti92.run(100_000);
        ti92.cpu.bus.write(0x60_0001, 1);
        ti92.cpu.bus.write(0x1_FFFF, 0x5A);
        let state = ti92.save_state();

        let mut restored = new(CalculatorModel::Ti92);
        restored.load_state(&state).unwrap();
        assert_eq!(restored.peek(0x1_FFFF), 0x5A);
        assert!(restored.save_state() == state);

        let other = Err(Error::InvalidState("it is from another model"));
        let mut plus = new(CalculatorModel::Ti92Plus);
        assert_eq!(plus.load_state(&state), other);
        assert_eq!(restored.load_state(&plus.save_state()), other);
        assert!(restored.save_state() == state);
    }
}
