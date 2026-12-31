use crate::machine::{Machine, screen};
use crate::rom::find_start;
use crate::{CalculatorModel, DisplayBuffer, Error, KeyMask, Modifier, RomImage, status};
use m68k_emu::{CpuState, M68k, M68kDebugger, NullDebugger, Registers, RunState, StatusRegister};

/// A calculator that runs its operating system.
///
/// It runs only when told to, with [`run`](Self::run) or [`step`](Self::step),
/// and never looks at the computer's clock. The same calls always give the same
/// result.
pub struct Calculator<D: M68kDebugger = NullDebugger> {
    pub(crate) cpu: M68k<Machine, D>,
    display: DisplayBuffer,
    /// How many clocks the last runs were too long.
    pub(crate) overshoot: u64,
}

impl<D: M68kDebugger> core::fmt::Debug for Calculator<D> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("Calculator")
            .field("model", &self.model())
            .field("clock", &self.clock())
            .field("cpu", &self.cpu.state())
            .finish_non_exhaustive()
    }
}

impl Calculator {
    /// Creates the calculator that the ROM is for.
    ///
    /// # Errors
    ///
    /// [`Error::UnknownModel`] if the ROM does not say which one that is, and
    /// other errors if the ROM cannot be used.
    pub fn new(rom: RomImage) -> Result<Self, Error> {
        Self::with_debugger(rom, None, NullDebugger)
    }

    /// Creates a calculator of the given model.
    ///
    /// # Errors
    ///
    /// [`Error::WrongModel`] if the ROM is for another one, and other errors if
    /// the ROM cannot be used.
    pub fn with_model(rom: RomImage, model: CalculatorModel) -> Result<Self, Error> {
        Self::with_debugger(rom, Some(model), NullDebugger)
    }
}

impl<D: M68kDebugger> Calculator<D> {
    /// Creates a calculator with a debugger, which sees every instruction.
    ///
    /// Without a model it takes the one that the ROM is for.
    ///
    /// # Errors
    ///
    /// The same as [`new`](Calculator::new) and
    /// [`with_model`](Calculator::with_model).
    pub fn with_debugger(
        rom: RomImage,
        model: Option<CalculatorModel>,
        debugger: D,
    ) -> Result<Self, Error> {
        let model = model.or(rom.model()).ok_or(Error::UnknownModel)?;
        let flash = rom.flash(model)?;
        let start = find_start(&flash, model).ok_or(Error::DamagedRom)?;
        #[cfg(feature = "logging")]
        log::info!("{model}: starting at {:#x}", start.pc);
        Ok(Self::from_flash(
            model,
            flash,
            start.stack,
            start.pc,
            debugger,
        ))
    }

    pub(crate) fn from_flash(
        model: CalculatorModel,
        flash: Vec<u8>,
        stack: u32,
        pc: u32,
        debugger: D,
    ) -> Self {
        let mut calc = Self {
            cpu: M68k::with_debugger(Machine::new(model, flash), debugger),
            display: DisplayBuffer::new(model.display_geometry()),
            overshoot: 0,
        };
        calc.start(stack, pc);
        calc
    }

    /// Starts the CPU of a new machine.
    fn start(&mut self, stack: u32, pc: u32) {
        let mut state = CpuState::default();
        state
            .registers
            .set_status(StatusRegister::from_bits(0x2700));
        state.registers.set_ssp(stack);
        self.cpu.set_state(state);
        self.cpu.jump_to(pc);
        self.overshoot = 0;
        self.finish_run();
    }

    /// Takes the batteries out and puts them back. This helps when a program
    /// has crashed the calculator.
    ///
    /// Only the flash keeps its contents. The time starts again at 0, and no key
    /// is down. The [clock speed](Self::set_clock_speed) stays.
    ///
    /// # Errors
    ///
    /// [`Error::DamagedRom`] if there is no system in the flash any more, and
    /// then nothing has changed.
    pub fn reset(&mut self) -> Result<(), Error> {
        let flash = self.cpu.bus.flash.bytes();
        let start = find_start(flash, self.model()).ok_or(Error::DamagedRom)?;
        let speed = self.clock_speed();
        self.cpu.bus = Machine::new(self.model(), flash.to_vec());
        self.cpu.bus.set_speed(speed, 0);
        self.start(start.stack, start.pc);
        Ok(())
    }

    /// Which calculator this is.
    #[must_use]
    pub const fn model(&self) -> CalculatorModel {
        self.cpu.bus.model
    }

    /// Runs for a time in clocks of the real calculator. A second has
    /// [`clocks_per_second`](CalculatorModel::clocks_per_second).
    ///
    /// Returns how many it ran. The last instruction can end a little late, and
    /// the next call makes up for that. A calculator that sleeps also uses up
    /// its time, but takes the computer much less work.
    pub fn run(&mut self, clocks: u64) -> u64 {
        let start = self.clock();
        let end = start.saturating_add(clocks.saturating_sub(self.overshoot));
        self.overshoot = self.overshoot.saturating_sub(clocks);
        while self.clock() < end {
            self.advance_to(end);
        }
        self.overshoot += self.clock() - end;
        self.finish_run();
        self.clock() - start
    }

    /// Runs one instruction, or sleeps for a moment. Returns the clocks this
    /// took, which can be 0 if the CPU is [faster](Self::set_clock_speed) than the
    /// real one.
    pub fn step(&mut self) -> u64 {
        let start = self.clock();
        self.advance_to(start + self.model().spec().tick);
        self.finish_run();
        self.clock() - start
    }

    /// Runs one instruction, or sleeps until `end` at most.
    fn advance_to(&mut self, end: u64) {
        if self.cpu.bus.asleep {
            let clock = self.clock();
            self.cpu.bus.advance(clock);
            self.cpu.bus.sleep_until(end);
        } else {
            self.cpu.step();
        }
    }

    /// Brings the devices up to the CPU's time, and draws the screen.
    fn finish_run(&mut self) {
        let clock = self.clock();
        self.cpu.bus.advance(clock);
        self.draw();
    }

    /// Draws the screen again.
    pub(crate) fn draw(&mut self) {
        let machine = &self.cpu.bus;
        screen::draw(
            &machine.ram,
            &machine.ports,
            machine.model,
            &mut self.display,
        );
    }

    /// The screen at the end of the last run or step. A pixel is 0 or, where it
    /// is dark, 255.
    #[must_use]
    pub const fn display(&self) -> &DisplayBuffer {
        &self.display
    }

    /// Which modifier key is active, as the system shows it on its status line.
    ///
    /// A system can turn one on by itself, so counting key presses would not do.
    /// `None` also if the mark is not known, which goes for games, for systems
    /// other than TI's and PedroM, and for the original TI-92. On the TI-92 Plus
    /// and Voyage 200, TI's systems show no mark while 2nd Z locks capitals.
    #[must_use]
    pub fn modifier(&self) -> Option<Modifier> {
        status::modifier(&self.display)
    }

    /// Whether TI's system shows on its status line that it works, and so does
    /// not take more than one key.
    ///
    /// `false` also if that is not known, as for [`modifier`](Self::modifier).
    /// PedroM never shows it.
    #[must_use]
    pub fn is_busy(&self) -> bool {
        status::is_busy(&self.display)
    }

    /// Presses keys. They stay down until [`release`](Self::release).
    ///
    /// Keys wait until the calculator has seen the ones before, about 16 in a
    /// second. Returns `false`, and presses nothing, if 500 or more of them
    /// wait. Then run the calculator and try again.
    pub fn press(&mut self, keys: KeyMask) -> bool {
        self.cpu.bus.keyboard.press(keys)
    }

    /// Releases keys.
    ///
    /// The calculator sees each key down for 60 ms or more of its time, even if
    /// it is released sooner.
    pub fn release(&mut self, keys: KeyMask) {
        self.cpu.bus.keyboard.release(keys);
    }

    /// Sets the clock of the Titanium, in seconds since the start of 1997.
    ///
    /// The other models have none. TI's system sets the clock to 0 when it
    /// starts, so call this when the calculator [sleeps](Self::is_asleep) for the
    /// first time.
    pub fn set_time(&mut self, seconds_since_1997: u32) {
        let now = self.clock();
        self.cpu.bus.ports.set_time(seconds_since_1997, now);
    }

    /// The calculator's time since it was switched on, in the clocks that
    /// [`run`](Self::run) takes.
    #[must_use]
    pub fn clock(&self) -> u64 {
        self.cpu.bus.time(self.cpu.state().clock)
    }

    /// Makes the CPU faster or slower than the real one, from now on.
    ///
    /// Nothing else changes its speed: timers, keys and the Titanium's clock go
    /// on as before. So call [`run`](Self::run) with the same clocks as before,
    /// and a faster CPU gets more done in them. This helps programs that compute
    /// a lot.
    ///
    /// The speed can be 1 MHz to 1 GHz, and one outside of that becomes the
    /// nearest. The computer needs more time for a faster CPU, unless the
    /// calculator sleeps.
    ///
    /// ```
    /// # use ti_emu_m68k::Calculator;
    /// fn ten_times_as_fast(calculator: &mut Calculator) {
    ///     calculator.set_clock_speed(10 * calculator.model().clocks_per_second());
    /// }
    /// ```
    pub fn set_clock_speed(&mut self, clocks_per_second: u64) {
        let clock = self.cpu.state().clock;
        self.cpu.bus.set_speed(clocks_per_second, clock);
    }

    /// The speed of the CPU, in clocks per second.
    #[must_use]
    pub const fn clock_speed(&self) -> u64 {
        self.cpu.bus.speed.clocks_per_second
    }

    /// The registers of the CPU.
    #[must_use]
    pub fn registers(&self) -> Registers {
        self.cpu.state().registers
    }

    /// What the CPU is doing. It halts when a program crashes badly.
    #[must_use]
    pub fn run_state(&self) -> RunState {
        self.cpu.state().run_state
    }

    /// Whether the calculator waits for a key or a timer, or is switched off.
    #[must_use]
    pub const fn is_asleep(&self) -> bool {
        self.cpu.bus.asleep
    }

    /// Reads a byte of memory without any effect on the calculator.
    #[must_use]
    pub fn peek(&self, address: u32) -> u8 {
        self.cpu.bus.byte(address)
    }
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]

    use super::Calculator;
    use crate::CalculatorModel::{self, Ti89, Ti89Ti, Ti92, Ti92Plus, TiV200};
    use crate::{Error, KeyMask, RomImage};
    use m68k_emu::{RunState, StatusRegister};

    const SECOND: u64 = Ti89.clocks_per_second();
    const CODE: u32 = 0x1000;
    /// An endless loop, where every exception leads.
    const LOOP: u32 = 0x0F00;

    fn poke(calc: &mut Calculator, address: u32, words: &[u16]) {
        for (address, word) in (address..).step_by(2).zip(words) {
            let [high, low] = word.to_be_bytes();
            calc.cpu.bus.write(address, high);
            calc.cpu.bus.write(address + 1, low);
        }
    }

    /// A calculator that starts with this code in RAM.
    fn program(model: CalculatorModel, code: &[u16]) -> Calculator {
        let flash = vec![0xFF; model.spec().flash_size];
        let mut calc = Calculator::from_flash(model, flash, 0x4C00, CODE, m68k_emu::NullDebugger);
        // All of the TI-92's RAM is there only with this.
        poke(&mut calc, 0x60_0000, &[u16::from(model == Ti92)]);
        for vector in 2..64 {
            poke(&mut calc, vector * 4, &[0, LOOP as u16]);
        }
        poke(&mut calc, LOOP, &[0x60FE]);
        poke(&mut calc, CODE, code);
        calc.cpu.jump_to(CODE);
        calc
    }

    fn data(calc: &Calculator, register: usize) -> u32 {
        calc.registers().data(register).unwrap()
    }

    /// Sleeps until one of these interrupts, then counts in D0 and stops.
    fn sleeper(wakes_on: u16) -> [u16; 6] {
        [0x13FC, wakes_on, 0x0060, 0x0005, 0x5280, 0x60FE]
    }

    #[test]
    fn every_model_sees_its_memory() {
        for (model, ram, flash, nothing) in [
            (
                Ti89,
                &[0x4_1000, 0x1C_1000][..],
                &[0x20_0000, 0x40_0000][..],
                &[0x80_0000][..],
            ),
            (
                Ti89Ti,
                &[0x20_1000, 0x40_1000],
                &[0x80_0000],
                &[0x4_1000, 0x24_0000, 0xC0_0000],
            ),
            (Ti92Plus, &[0x4_1000], &[0x20_0000, 0x40_0000], &[0x80_0000]),
            (TiV200, &[0x4_1000], &[0x20_0000], &[0x60_0010, 0x80_0000]),
            (
                Ti92,
                &[0x2_1000, 0x1E_1000],
                &[0x40_0000, 0x50_0000],
                &[0x20_0000, 0x80_0000],
            ),
        ] {
            let mut calc = program(model, &[0xABCD]);
            for &address in ram {
                assert_eq!(calc.cpu.bus.word(address), 0xABCD, "{model} {address:#x}");
            }
            let mut bytes = vec![0xFF; model.spec().flash_size];
            bytes[..2].copy_from_slice(&[0x12, 0x34]);
            calc.cpu.bus.flash = crate::machine::flash::Flash::new(bytes, Some(0));
            for &address in flash {
                assert_eq!(calc.cpu.bus.word(address), 0x1234, "{model} {address:#x}");
            }
            for &address in nothing {
                poke(&mut calc, address, &[0]);
                assert_eq!(calc.peek(address), 0x14, "{model} {address:#x}");
            }
        }
    }

    #[test]
    fn the_large_flash_of_the_voyage_200_does_not_repeat() {
        let calc = program(TiV200, &[]);
        let mut bytes = vec![0; 4 << 20];
        bytes[2 << 20] = 0x77;
        let mut machine = calc.cpu.bus.clone();
        machine.flash = crate::machine::flash::Flash::new(bytes, Some(0));
        assert_eq!(machine.byte(0x40_0000), 0x77);
    }

    #[test]
    fn ports_repeat_and_belong_to_models() {
        for model in CalculatorModel::ALL {
            let mut calc = program(model, &[]);
            poke(&mut calc, 0x60_0034, &[0x001B]);
            poke(&mut calc, 0x70_0002, &[0x5566]);
            poke(&mut calc, 0x71_0002, &[0x7788]);
            assert_eq!(calc.peek(0x60_0015), 0x1B);
            let expected = if model == Ti92 { 0x14 } else { 0x66 };
            assert_eq!(calc.peek(0x70_0003), expected);
            let expected = if model == Ti89Ti { 0x88 } else { 0x14 };
            assert_eq!(calc.peek(0x71_0003), expected);
        }
    }

    #[test]
    fn low_memory_can_be_protected() {
        let mut calc = program(Ti89, &[]);
        poke(&mut calc, 0x60_0000, &[0x0004]);
        poke(&mut calc, 0x11E, &[0xAAAA, 0xBBBB]);
        assert_eq!(calc.cpu.bus.word(0x11E), 0);
        assert_eq!(calc.cpu.bus.word(0x120), 0xBBBB);
        assert_eq!(calc.cpu.bus.pending, 1 << 7);
    }

    #[test]
    fn sleep_lasts_until_an_enabled_interrupt() {
        let mut calc = program(Ti89, &sleeper(1 << 1));
        calc.run(SECOND);
        assert_eq!((data(&calc, 0), calc.is_asleep()), (0, true));
        assert!(calc.clock() >= SECOND);
        calc.press(KeyMask::ENTER);
        calc.run(20_000);
        assert_eq!((data(&calc, 0), calc.is_asleep()), (1, false));
        assert_eq!(calc.peek(0x60_001B), 0xFE);
    }

    #[test]
    fn sleep_ignores_an_interrupt_that_is_not_enabled() {
        let mut calc = program(Ti89, &sleeper(1 << 1));
        poke(&mut calc, 0x60_0014, &[0x001B]);
        calc.run(SECOND);
        assert!(calc.is_asleep());

        let mut calc = program(Ti89, &sleeper(1 << 0));
        poke(&mut calc, 0x60_0014, &[0x001B]);
        calc.run(SECOND);
        assert!(!calc.is_asleep());
    }

    #[test]
    fn a_switched_off_calculator_wakes_on_on() {
        let start = std::time::Instant::now();
        let mut calc = program(Ti89, &sleeper(0));
        calc.run(600 * SECOND);
        calc.press(KeyMask::ENTER);
        calc.release(KeyMask::ENTER);
        calc.run(SECOND);
        assert!(calc.is_asleep());
        calc.press(KeyMask::ON);
        calc.run(20_000);
        assert_eq!(data(&calc, 0), 1);
        assert_eq!(calc.peek(0x60_001A) & 2, 0);
        assert!(start.elapsed().as_secs() < 10, "{:?}", start.elapsed());
    }

    #[test]
    fn many_short_runs_equal_one_long_run() {
        // Counts in D0 how often the timer wakes it, and reads the timer into RAM.
        let code = [
            0x46FC, 0x2000, // move #$2000,sr
            0x13FC, 0x0011, 0x0060, 0x0005, // move.b #$11,$600005
            0x5280, // addq.l #1,d0
            0x13F9, 0x0060, 0x0017, 0x0000, 0x2000, // move.b $600017,$2000
            0x60EA, // bra to the second instruction
        ];
        let start = || {
            let mut calc = program(Ti89, &code);
            poke(&mut calc, 0x0F00, &[0x5281, 0x4E73]); // addq.l #1,d1; rte
            poke(&mut calc, 0x60_0014, &[0x001B, 0x00CC]);
            calc
        };
        let (mut long, mut short) = (start(), start());
        long.run(12_340_000);
        for _ in 0..10_000 {
            short.run(1_234);
        }
        assert!(data(&long, 0) > 250);
        assert!(data(&long, 1) > 250);
        assert_eq!(long.clock(), short.clock());
        assert_eq!(long.cpu.state(), short.cpu.state());
        assert!(long.cpu.bus == short.cpu.bus);
    }

    #[test]
    fn a_crashed_program_halts_quietly() {
        // An odd stack pointer, then an illegal instruction.
        let mut calc = program(Ti89, &[0x2E7C, 0x0000, 0x4001, 0x4AFC]);
        let clocks = calc.run(1_000_000);
        assert!((1_000_000..1_001_000).contains(&clocks));
        assert_eq!(calc.run_state(), RunState::Halted);
    }

    #[test]
    fn interrupts_reach_their_handlers() {
        let mut calc = program(Ti89, &[0x46FC, 0x2000, 0x60FE]);
        poke(&mut calc, LOOP, &[0x5281, 0x4E73]);
        poke(&mut calc, 0x60_0014, &[0x0003]);
        calc.run(SECOND);
        assert_eq!(data(&calc, 1), 256);
    }

    #[test]
    fn peek_changes_nothing() {
        let calc = program(Ti89, &[0x60FE]);
        let before = calc.cpu.bus.clone();
        for address in (0..0x100_0000).step_by(251) {
            let _ = calc.peek(address);
        }
        assert!(calc.cpu.bus == before);
    }

    #[test]
    fn step_runs_one_instruction() {
        let mut calc = program(Ti89, &[0x5280, 0x5280]);
        assert_eq!(calc.step(), 8);
        assert_eq!((data(&calc, 0), calc.registers().pc()), (1, CODE + 2));
    }

    #[test]
    fn a_new_calculator_starts_in_its_system() {
        let rom = |bytes: &[u8]| RomImage::from_bytes(bytes).unwrap();
        let v200 = include_bytes!("../tests/roms/pedromv2.tib");
        let titanium = include_bytes!("../tests/roms/pedrom89ti.tib");

        assert_eq!(Calculator::new(rom(v200)).err(), Some(Error::UnknownModel));
        let calc = Calculator::with_model(rom(v200), TiV200).unwrap();
        assert_eq!(calc.model(), TiV200);

        let calc = Calculator::new(rom(titanium)).unwrap();
        let registers = calc.registers();
        assert_eq!((registers.pc(), registers.ssp()), (0x81_2188, 0x4C00));
        assert_eq!(registers.status(), StatusRegister::from_bits(0x2700));
        assert_eq!(calc.run_state(), RunState::Running);
    }

    #[test]
    fn a_reset_revives_a_crashed_calculator_and_keeps_its_flash() {
        let rom = include_bytes!("../tests/roms/pedrom89.tib");
        let mut calc = Calculator::with_model(RomImage::from_bytes(rom).unwrap(), Ti89).unwrap();
        poke(&mut calc, 0x3F_0000, &[0xFFFF]);
        for word in [0x5050, 0x1010, 0x1234, 0x2020] {
            poke(&mut calc, 0x3F_0000, &[word]);
        }
        poke(&mut calc, 0x2000, &[0xABCD]);
        calc.press(KeyMask::ENTER);
        let mut state = calc.cpu.state();
        state.run_state = RunState::Halted;
        calc.cpu.set_state(state);
        calc.run(1_000);

        calc.reset().unwrap();
        assert_eq!(calc.run_state(), RunState::Running);
        assert_eq!((calc.registers().pc(), calc.peek(0x2000)), (0x21_2188, 0));
        assert_eq!(calc.peek(0x3F_0000), 0x12);
        assert_eq!(calc.peek(0x60_001B), 0xFF);
        calc.run(1_000_000);
        assert_eq!(calc.run_state(), RunState::Running);
    }

    #[test]
    fn a_reset_without_a_system_changes_nothing() {
        let mut calc = program(Ti89, &[0x60FE]);
        assert_eq!(calc.reset(), Err(Error::DamagedRom));
        assert_eq!(calc.registers().pc(), CODE);
    }

    #[test]
    fn the_ti92_misses_half_of_256_kb() {
        let mut calc = program(Ti92, &[]);
        poke(&mut calc, 0x5344, &[0x1111, 0x2222]);
        assert_eq!(calc.cpu.bus.word(0x2_5346), 0x2222);
        assert_eq!(calc.cpu.bus.word(0x1E_5346), 0x2222);

        poke(&mut calc, 0x60_0000, &[0x0000]);
        poke(&mut calc, 0x5344, &[0x3333, 0x56A9]);
        assert_eq!(calc.cpu.bus.word(0x5344), 0x3333);
        assert_eq!(calc.cpu.bus.word(0x5346), 0x1414);

        poke(&mut calc, 0x60_0000, &[0x0001]);
        assert_eq!(calc.cpu.bus.word(0x5346), 0x2222);
    }

    #[test]
    fn the_ti92_has_a_rom_that_nothing_changes() {
        let mut calc = program(Ti92, &[]);
        for words in [[0x5050, 0x1010, 0x1234], [0x2020, 0xD0D0, 0x9090]] {
            for word in words {
                poke(&mut calc, 0x40_0000, &[word]);
            }
            assert_eq!(calc.cpu.bus.word(0x40_0000), 0xFFFF);
            assert_eq!(calc.cpu.bus.word(0x50_0002), 0xFFFF);
        }
        for address in [0x20_0000, 0x3F_FFFE, 0x70_001E, 0x71_0046, 0x80_0000] {
            poke(&mut calc, address, &[0x0404]);
            assert_eq!(calc.cpu.bus.word(address), 0x1414, "{address:#x}");
        }
    }

    #[test]
    fn the_ti92_ticks_at_its_own_rate() {
        // Interrupt 1 comes every 64 ticks. Its handler counts in D0.
        let mut calc = program(Ti92, &[0x46FC, 0x2000, 0x60FE]);
        poke(&mut calc, 25 * 4, &[0x0000, 0x0E00]);
        poke(&mut calc, 0x0E00, &[0x5280, 0x4E73]);
        poke(&mut calc, 0x60_0014, &[0x0002]);
        calc.run(10_000_000);
        let expected = 10_000_000 / (427 * 64);
        assert!((expected - 1..=expected + 1).contains(&data(&calc, 0)));
    }

    /// Counts in D0 all the time, and in D1 the interrupts at level 1.
    fn counter() -> Calculator {
        let mut calc = program(Ti89, &[0x46FC, 0x2000, 0x5280, 0x60FC]);
        poke(&mut calc, LOOP, &[0x5281, 0x4E73]);
        poke(&mut calc, 0x60_0014, &[0x0002]);
        calc
    }

    #[test]
    fn a_faster_cpu_does_more_in_the_same_time() {
        let counts = |speed| {
            let mut calc = counter();
            calc.set_clock_speed(speed);
            calc.run(SECOND / 4);
            assert!((SECOND / 4..SECOND / 4 + 1_000).contains(&calc.clock()));
            (f64::from(data(&calc, 0)), data(&calc, 1))
        };
        let (real, interrupts) = counts(SECOND);
        assert_eq!(interrupts, 64);
        for (speed, factor) in [(10 * SECOND, 10.0), (1_000_000, 1.0 / 12.0)] {
            let (count, interrupts) = counts(speed);
            assert!((count / real / factor - 1.0).abs() < 0.02, "{count} {real}");
            assert!((63..=65).contains(&interrupts), "{interrupts}");
        }
    }

    #[test]
    fn the_speed_can_change_at_any_time() {
        let mut calc = counter();
        for number in 0..50 {
            calc.run(777);
            let before = calc.clock();
            calc.set_clock_speed([1_000_000, 7_654_321, SECOND, 400_000_000][number % 4]);
            assert_eq!(calc.clock(), before);
            calc.step();
            assert!(calc.clock() >= before);
        }
        assert!((50 * 777..50 * 777 + 10_000).contains(&calc.clock()));
    }

    #[test]
    fn choosing_the_same_speed_again_changes_nothing() {
        let (mut once, mut often) = (counter(), counter());
        for calc in [&mut once, &mut often] {
            calc.set_clock_speed(1_000_000_000);
        }
        for _ in 0..2_000 {
            once.step();
            often.set_clock_speed(1_000_000_000);
            often.step();
        }
        assert!(once.clock() > 100);
        assert_eq!(often.clock(), once.clock());
    }

    #[test]
    fn the_way_a_run_is_divided_does_not_matter_at_any_speed() {
        for speed in [7_654_321, 100_000_000] {
            let (mut long, mut short) = (counter(), counter());
            long.set_clock_speed(speed);
            short.set_clock_speed(speed);
            long.run(1_000_000);
            for _ in 0..1_000 {
                short.run(1_000);
            }
            assert_eq!(long.clock(), short.clock());
            assert_eq!(long.cpu.state(), short.cpu.state());
            assert!(long.cpu.bus == short.cpu.bus);
        }
    }

    #[test]
    fn the_speed_has_limits_and_starts_at_the_real_one() {
        for model in CalculatorModel::ALL {
            let mut calc = program(model, &[0x60FE]);
            assert_eq!(calc.clock_speed(), model.clocks_per_second());
            calc.set_clock_speed(0);
            assert_eq!(calc.clock_speed(), 1_000_000);
            calc.set_clock_speed(u64::MAX);
            assert_eq!(calc.clock_speed(), 1_000_000_000);
            assert!(calc.run(1_000) >= 1_000);
        }
    }

    #[test]
    fn a_reset_keeps_the_speed() {
        let rom = include_bytes!("../tests/roms/pedrom89.tib");
        let mut calc = Calculator::with_model(RomImage::from_bytes(rom).unwrap(), Ti89).unwrap();
        calc.set_clock_speed(2 * SECOND);
        calc.run(1_000);
        calc.reset().unwrap();
        assert_eq!(calc.clock_speed(), 2 * SECOND);
        assert!(calc.clock() < 10);
    }
}
