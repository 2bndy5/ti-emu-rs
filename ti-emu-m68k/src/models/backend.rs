use std::{
    fs,
    path::{Path, PathBuf},
};

use m68k_emu::{M68k, M68kDebugger, NullDebugger};

use super::{
    interrupts::ModelInterruptControl, snapshots::SnapshotReader, timer::ProgrammableTimer,
};
use crate::{BackendError, CalculatorModel, DisplayBuffer, InputMessage, KeyMask, RomImage};

/// Result of advancing emulation by a cycle budget.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FrameExecution {
    /// Number of CPU cycles consumed by the backend.
    pub cycles_executed: u64,

    /// Indicates whether the visible display content changed.
    pub display_dirty: bool,
}

/// Trait implemented by concrete calculator backends.
pub trait EmulationBackend {
    /// Returns the calculator model that this backend emulates.
    fn model(&self) -> CalculatorModel;

    /// Resets machine state to power-on defaults.
    fn reset(&mut self) -> Result<(), BackendError>;

    /// Returns an immutable view of the current display buffer.
    fn display(&self) -> &DisplayBuffer;

    /// Returns a mutable view of the current display buffer.
    fn display_mut(&mut self) -> &mut DisplayBuffer;

    /// Queues an input message to be consumed by the backend.
    fn queue_input(&mut self, message: InputMessage) -> Result<(), BackendError>;

    /// Advances the backend by the requested cycle budget.
    fn step_cycles(&mut self, cycles: u64) -> Result<FrameExecution, BackendError>;
}

pub use super::memory_map::TiMemoryMap;
use super::{
    interrupts::ModelInterruptRegisterProfile,
    machine_state::MachineState,
    snapshots::{MODEL_SNAPSHOT_VERSION, SnapshotCache},
    timer::EmulationTiming,
};
pub use crate::registers::{InterruptRegisters, KeyboardRegisters, LcdRegisters};

/// TI-89 emulator backend implementing [`EmulationBackend`].
pub struct ModelBackend<D>
where
    D: M68kDebugger,
{
    model: CalculatorModel,
    /// The CPU core instance used by this backend.
    pub cpu: M68k<MachineState, D>,
    timing: EmulationTiming,
    cycle_accumulator: u64,
    snapshot_cache: SnapshotCache,
}
impl ModelBackend<NullDebugger> {
    /// Creates a backend with default timing and
    /// a CPU core with a default [`NullDebugger`].
    pub fn new() -> Self {
        let model = CalculatorModel::Ti89;
        let state = MachineState::new(model);
        let cpu = M68k::new(state);
        Self {
            model,
            cpu,
            timing: EmulationTiming::default(),
            cycle_accumulator: 0,
            snapshot_cache: SnapshotCache::default(),
        }
    }
}

impl<D> ModelBackend<D>
where
    D: M68kDebugger,
{
    /// Builds a backend with a given [`M68kDebugger`] implementation for the CPU core.
    pub fn new_with_debugger(debugger: D) -> Self {
        let model = CalculatorModel::Ti89;
        let state = MachineState::new(model);
        let cpu = M68k::with_debugger(state, debugger);
        Self {
            model,
            cpu,
            timing: EmulationTiming::default(),
            cycle_accumulator: 0,
            snapshot_cache: SnapshotCache::default(),
        }
    }

    /// Creates a backend for the specified calculator model with
    /// default timing and a CPU core with a default [`NullDebugger`].
    pub fn with_model(self, model: CalculatorModel) -> Self {
        let state = MachineState::new(model);
        let cpu = M68k::with_debugger(state, self.cpu.debugger);
        Self { model, cpu, ..self }
    }

    /// Creates a backend for any supported calculator model with a caller-provided CPU and timing.
    pub fn with_timing(self, timing: EmulationTiming) -> Self {
        Self { timing, ..self }
    }

    /// Returns currently configured emulation timing.
    #[must_use]
    pub const fn timing(&self) -> EmulationTiming {
        self.timing
    }

    /// Replaces the backend timing configuration.
    pub fn set_timing(&mut self, timing: EmulationTiming) {
        self.timing = timing;
    }

    fn next_hw_update_window_cycles(&self) -> u64 {
        let period = self.model.hw_update_period_cycles().max(1);
        let offset = self.cpu.bus.interrupt_state.hw_update_cycle_accumulator % period;
        let until_next = if offset == 0 { period } else { period - offset };
        until_next.max(1)
    }

    fn run_cpu_budget(&mut self, cycles: u64) -> Result<u64, BackendError> {
        let mut remaining = cycles;
        let mut executed = 0_u64;

        while remaining > 0 {
            let window = self.next_hw_update_window_cycles();
            let chunk_u64 = remaining.min(window).min(i32::MAX as u64);
            let chunk = chunk_u64 as u32;

            if self.cpu.bus.interrupt_state.cpu_halted {
                self.cpu
                    .bus
                    .schedule_model_interrupts(chunk, self.timing.cpu_clock_hz);

                let interrupt_mask = self.cpu.registers.status().sys().interrupt_mask();

                if self.cpu.bus.should_wake_halted_cpu(interrupt_mask) {
                    self.cpu.bus.clear_cpu_halted();
                }

                let consumed_u64 = u64::from(chunk).min(remaining);
                executed = executed.saturating_add(consumed_u64);
                remaining -= consumed_u64;
                continue;
            }

            let consumed = self.cpu.step()?;
            if consumed == 0 {
                return Err(BackendError::CpuExecutionStalled);
            }

            let consumed_u64 = u64::from(consumed).min(remaining);
            self.cpu
                .bus
                .schedule_model_interrupts(consumed_u64 as u32, self.timing.cpu_clock_hz);
            executed = executed.saturating_add(consumed_u64);
            remaining -= consumed_u64;
        }

        Ok(executed)
    }

    fn refresh_display_on_frame_tick(&mut self) -> bool {
        let frame_cycles = self.timing.cycles_per_lcd_frame();
        if frame_cycles == 0 {
            return false;
        }

        let mut dirty = false;
        while self.cycle_accumulator >= frame_cycles {
            self.cycle_accumulator -= frame_cycles;
            if self.cpu.bus.display_dirty {
                self.cpu.bus.refresh_display_from_vram();
                self.cpu.bus.display_dirty = false;
                dirty = true;
            }
        }

        dirty
    }

    /// Returns the TI-89 memory map used by this backend.
    #[must_use]
    pub const fn memory_map(&self) -> TiMemoryMap {
        self.cpu.bus.memory_map
    }

    /// Returns a snapshot of LCD register state.
    #[must_use]
    pub const fn lcd_registers(&self) -> LcdRegisters {
        self.cpu.bus.lcd
    }

    /// Returns a snapshot of keyboard register state.
    #[must_use]
    pub const fn keyboard_registers(&self) -> KeyboardRegisters {
        self.cpu.bus.keyboard
    }

    /// Loads a validated ROM image into emulated ROM memory.
    pub fn load_rom_image(&mut self, image: RomImage) -> Result<(), BackendError> {
        self.cpu.bus.load_rom_image(image)
    }

    /// Loads ROM bytes after size validation.
    pub fn load_rom_bytes(&mut self, bytes: &[u8]) -> Result<(), BackendError> {
        self.cpu.bus.load_rom_bytes(bytes)
    }

    /// Reads a ROM image from `path` and loads it into emulated ROM memory.
    pub fn load_rom_from_path(&mut self, path: impl AsRef<Path>) -> Result<(), BackendError> {
        self.cpu.bus.load_rom_image(RomImage::from_path(path)?)
    }

    /// Reads one byte through TI-89 memory mapping.
    pub fn read_byte(&self, address: u32) -> Result<u8, BackendError> {
        Ok(self.cpu.bus.read_byte(address)?)
    }

    /// Writes one byte through TI-89 memory mapping.
    pub fn write_byte(&mut self, address: u32, value: u8) -> Result<(), BackendError> {
        Ok(self.cpu.bus.write_byte(address, value)?)
    }

    /// Sets the on-disk path used for snapshot persistence.
    pub fn set_snapshot_cache_path<P>(&mut self, path: P)
    where
        P: Into<PathBuf>,
    {
        self.snapshot_cache.path = Some(path.into());
    }

    /// Clears the configured on-disk snapshot cache path.
    pub fn clear_snapshot_cache_path(&mut self) {
        self.snapshot_cache.path = None;
    }

    /// Returns the configured snapshot cache file path, if set.
    #[must_use]
    pub fn snapshot_cache_path(&self) -> Option<&Path> {
        self.snapshot_cache.path.as_deref()
    }

    /// Captures a binary snapshot into memory and optionally persists it to disk.
    ///
    /// The snapshot contains TI-89 machine state plus CPU-internal state when
    /// provided by the configured core implementation.
    pub fn write_snapshot_cache(&mut self) -> Result<usize, BackendError> {
        let bytes = self.encode_snapshot()?;

        if let Some(path) = self.snapshot_cache.path.as_deref() {
            if let Some(parent) = path.parent()
                && !parent.as_os_str().is_empty()
            {
                fs::create_dir_all(parent)
                    .map_err(|err| BackendError::IoFailure(err.to_string()))?;
            }

            fs::write(path, &bytes).map_err(|err| BackendError::IoFailure(err.to_string()))?;
        }

        let len = bytes.len();
        self.snapshot_cache.bytes = Some(bytes);
        Ok(len)
    }

    /// Restores machine state from the in-memory cache, or from the configured
    /// on-disk snapshot path when memory cache is empty.
    pub fn load_snapshot_cache(&mut self) -> Result<(), BackendError> {
        let bytes = if let Some(bytes) = self.snapshot_cache.bytes.clone() {
            bytes
        } else if let Some(path) = self.snapshot_cache.path.as_deref() {
            let bytes = fs::read(path).map_err(|err| BackendError::IoFailure(err.to_string()))?;
            self.snapshot_cache.bytes = Some(bytes.clone());
            bytes
        } else {
            return Err(BackendError::SnapshotUnavailable);
        };

        self.apply_snapshot_bytes(&bytes)
    }

    fn encode_snapshot(&self) -> Result<Vec<u8>, BackendError> {
        let mut bytes = Vec::with_capacity(self.cpu.bus.rom.len() + self.cpu.bus.ram.len() + 256);
        let cpu_state = self.cpu.registers.save();

        bytes.extend_from_slice(self.model.snapshot_magic());
        bytes.extend_from_slice(&MODEL_SNAPSHOT_VERSION.to_be_bytes());

        bytes.extend_from_slice(&self.timing.cpu_clock_hz.to_be_bytes());
        bytes.extend_from_slice(&self.timing.lcd_refresh_hz.to_be_bytes());
        bytes.extend_from_slice(&self.cycle_accumulator.to_be_bytes());
        bytes.extend_from_slice(&(cpu_state.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&cpu_state);

        bytes.push(self.cpu.bus.lcd.control);
        bytes.push(self.cpu.bus.lcd.contrast);
        bytes.push(self.cpu.bus.lcd.timing_high);
        bytes.push(self.cpu.bus.lcd.scanline_count);
        bytes.extend_from_slice(&self.cpu.bus.lcd.framebuffer_address.to_be_bytes());
        bytes.extend_from_slice(&self.cpu.bus.lcd.row_stride_bytes.to_be_bytes());
        bytes.push(self.cpu.bus.programmable_timer.init_value);
        bytes.push(self.cpu.bus.programmable_timer.current_value);
        bytes.extend_from_slice(
            &self
                .cpu
                .bus
                .programmable_timer
                .cycle_accumulator
                .to_be_bytes(),
        );

        bytes.extend_from_slice(&self.cpu.bus.keyboard.row_select_mask.to_be_bytes());
        bytes.extend_from_slice(&self.cpu.bus.keyboard.pressed_columns_by_row);
        bytes.push(u8::from(self.cpu.bus.keyboard.on_key_pressed));

        bytes.push(self.cpu.bus.interrupts.highest_pending_autovector_level());
        bytes.extend_from_slice(&self.cpu.bus.active_keys.bits().to_be_bytes());
        bytes.push(u8::from(self.cpu.bus.display_dirty));
        bytes.push(u8::from(self.cpu.bus.ti89_boot_window_remapped_to_rom));
        bytes.push(u8::from(self.cpu.bus.interrupt_state.cpu_halted));
        bytes.push(self.cpu.bus.interrupt_state.model_interrupt_control.control);
        bytes.push(u8::from(
            self.cpu
                .bus
                .interrupt_state
                .model_interrupt_control
                .pending_periodic,
        ));
        bytes.extend_from_slice(
            &self
                .cpu
                .bus
                .interrupt_state
                .model_interrupt_cycle_accumulator
                .to_be_bytes(),
        );

        // Hardware update counters and timer control register.
        bytes.extend_from_slice(&self.cpu.bus.interrupt_state.hw_update_counter.to_be_bytes());
        bytes.extend_from_slice(
            &self
                .cpu
                .bus
                .interrupt_state
                .hw_update_cycle_accumulator
                .to_be_bytes(),
        );
        bytes.push(self.cpu.bus.interrupt_state.timer_control);
        bytes.push(u8::from(self.cpu.bus.interrupt_state.keyboard_ai2_pending));
        bytes.push(u8::from(self.cpu.bus.interrupt_state.keyboard_ai6_pending));
        bytes.push(u8::from(
            self.cpu
                .bus
                .interrupt_state
                .keyboard_non_on_pressed_last_scan,
        ));
        bytes.push(u8::from(
            self.cpu.bus.interrupt_state.keyboard_on_pressed_last_scan,
        ));
        bytes.extend_from_slice(&self.cpu.bus.hw3_rtc_base_seconds.to_be_bytes());
        bytes.push(self.cpu.bus.hw3_rtc_base_16ths);
        bytes.extend_from_slice(&self.cpu.bus.hw3_rtc_reference_unix_ms.to_be_bytes());
        bytes.push(u8::from(self.cpu.bus.hw3_rtc_reference_valid));
        bytes.push(self.cpu.bus.flash_write_phase);
        bytes.push(self.cpu.bus.flash_write_ready);
        bytes.push(self.cpu.bus.flash_ret_or);
        bytes.extend_from_slice(&self.cpu.bus.io1_ports);
        bytes.extend_from_slice(&self.cpu.bus.ti89_family_io1);
        bytes.extend_from_slice(&self.cpu.bus.ti89_family_io2);
        bytes.extend_from_slice(&self.cpu.bus.ti89ti_io3);

        bytes.extend_from_slice(&(self.cpu.bus.rom.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&self.cpu.bus.rom);

        bytes.extend_from_slice(&(self.cpu.bus.ram.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&self.cpu.bus.ram);

        let display = self.cpu.bus.display.pixels();
        bytes.extend_from_slice(&(display.len() as u32).to_be_bytes());
        bytes.extend_from_slice(display);

        bytes.extend_from_slice(&(self.cpu.bus.pending_input.len() as u32).to_be_bytes());
        for message in &self.cpu.bus.pending_input {
            bytes.extend_from_slice(&message.pressed.bits().to_be_bytes());
            bytes.extend_from_slice(&message.released.bits().to_be_bytes());
            bytes.extend_from_slice(&message.held.bits().to_be_bytes());
            bytes.extend_from_slice(&message.sequence.to_be_bytes());
        }

        Ok(bytes)
    }

    fn apply_snapshot_bytes(&mut self, bytes: &[u8]) -> Result<(), BackendError> {
        let mut reader = SnapshotReader::new(bytes);

        let expected_magic = self.model.snapshot_magic();
        let magic = reader.read_exact(expected_magic.len())?;
        if magic != expected_magic {
            return Err(BackendError::SnapshotFormat("snapshot magic mismatch"));
        }

        let version = reader.read_u16()?;
        if version != MODEL_SNAPSHOT_VERSION {
            return Err(BackendError::SnapshotFormat("snapshot version mismatch"));
        }

        self.timing = EmulationTiming {
            cpu_clock_hz: reader.read_u32()?,
            lcd_refresh_hz: reader.read_u32()?,
        };
        self.cycle_accumulator = reader.read_u64()?;
        let cpu_state_len = reader.read_u32()? as usize;
        let mut cpu_state_bytes = [0u8; m68k_emu::state::SNAPSHOT_LENGTH];
        if cpu_state_len > cpu_state_bytes.len() {
            return Err(BackendError::SnapshotFormat(
                "snapshot CPU state length mismatch",
            ));
        }
        cpu_state_bytes[..cpu_state_len].copy_from_slice(reader.read_exact(cpu_state_len)?);

        self.cpu.bus.lcd.control = reader.read_u8()?;
        self.cpu.bus.lcd.contrast = reader.read_u8()?;
        self.cpu.bus.lcd.timing_high = reader.read_u8()?;
        self.cpu.bus.lcd.scanline_count = reader.read_u8()?;
        self.cpu.bus.lcd.framebuffer_address = reader.read_u32()?;
        self.cpu.bus.lcd.row_stride_bytes = reader.read_u16()?;
        self.cpu.bus.programmable_timer.init_value = reader.read_u8()?;
        self.cpu.bus.programmable_timer.current_value = reader.read_u8()?;
        self.cpu.bus.programmable_timer.cycle_accumulator = reader.read_u64()?;

        self.cpu.bus.keyboard.row_select_mask = reader.read_u16()?;
        self.cpu
            .bus
            .keyboard
            .pressed_columns_by_row
            .copy_from_slice(reader.read_exact(10)?);
        self.cpu.bus.keyboard.on_key_pressed = reader.read_u8()? != 0;

        let serialized_pending_interrupts = reader.read_u8()?;
        self.cpu.bus.interrupts.pending_autovector_mask = if version >= 2 {
            serialized_pending_interrupts & 0xfe
        } else {
            let level = serialized_pending_interrupts & 0x07;
            if level == 0 { 0 } else { 1_u8 << level }
        };
        self.cpu.bus.active_keys = KeyMask::from_bits_retain(reader.read_u128()?);
        self.cpu.bus.display_dirty = reader.read_u8()? != 0;
        self.cpu.bus.ti89_boot_window_remapped_to_rom = reader.read_u8()? != 0;
        self.cpu.bus.interrupt_state.cpu_halted = reader.read_u8()? != 0;
        self.cpu.bus.interrupt_state.model_interrupt_control.control =
            reader.read_u8()? & ModelInterruptControl::PERIODIC_ENABLE_MASK;
        self.cpu
            .bus
            .interrupt_state
            .model_interrupt_control
            .pending_periodic = reader.read_u8()? != 0;
        self.cpu
            .bus
            .interrupt_state
            .model_interrupt_cycle_accumulator = reader.read_u64()?;

        if !self
            .cpu
            .bus
            .interrupt_state
            .model_interrupt_control
            .periodic_enabled()
        {
            self.cpu
                .bus
                .interrupt_state
                .model_interrupt_control
                .pending_periodic = false;
            self.cpu
                .bus
                .interrupt_state
                .model_interrupt_cycle_accumulator = 0;
        }

        // Hardware update counters and timer control register.
        self.cpu.bus.interrupt_state.hw_update_counter = reader.read_u32()?;
        self.cpu.bus.interrupt_state.hw_update_cycle_accumulator = reader.read_u64()?;
        self.cpu.bus.interrupt_state.timer_control = reader.read_u8()?;
        self.cpu.bus.interrupt_state.keyboard_ai2_pending = reader.read_u8()? != 0;
        self.cpu.bus.interrupt_state.keyboard_ai6_pending = reader.read_u8()? != 0;
        self.cpu
            .bus
            .interrupt_state
            .keyboard_non_on_pressed_last_scan = reader.read_u8()? != 0;
        self.cpu.bus.interrupt_state.keyboard_on_pressed_last_scan = reader.read_u8()? != 0;
        self.cpu.bus.hw3_rtc_base_seconds = reader.read_u32()?;
        self.cpu.bus.hw3_rtc_base_16ths = reader.read_u8()? & 0x0f;
        self.cpu.bus.hw3_rtc_reference_unix_ms = reader.read_u64()?;
        self.cpu.bus.hw3_rtc_reference_valid = reader.read_u8()? != 0;
        self.cpu.bus.flash_write_phase = reader.read_u8()?;
        self.cpu.bus.flash_write_ready = reader.read_u8()?;
        self.cpu.bus.flash_ret_or = reader.read_u8()?;

        let mut len = self.cpu.bus.io1_ports.len();
        self.cpu
            .bus
            .io1_ports
            .copy_from_slice(reader.read_exact(len)?);
        len = self.cpu.bus.ti89_family_io1.len();
        self.cpu
            .bus
            .ti89_family_io1
            .copy_from_slice(reader.read_exact(len)?);
        len = self.cpu.bus.ti89_family_io2.len();
        self.cpu
            .bus
            .ti89_family_io2
            .copy_from_slice(reader.read_exact(len)?);
        len = self.cpu.bus.ti89ti_io3.len();
        self.cpu
            .bus
            .ti89ti_io3
            .copy_from_slice(reader.read_exact(len)?);

        let rom_len = reader.read_u32()? as usize;
        if rom_len != self.cpu.bus.rom.len() {
            return Err(BackendError::SnapshotFormat("snapshot ROM length mismatch"));
        }
        self.cpu
            .bus
            .rom
            .copy_from_slice(reader.read_exact(rom_len)?);

        let ram_len = reader.read_u32()? as usize;
        if ram_len != self.cpu.bus.ram.len() {
            return Err(BackendError::SnapshotFormat("snapshot RAM length mismatch"));
        }
        self.cpu
            .bus
            .ram
            .copy_from_slice(reader.read_exact(ram_len)?);

        let display_len = reader.read_u32()? as usize;
        if display_len != self.cpu.bus.display.len() {
            return Err(BackendError::SnapshotFormat(
                "snapshot display length mismatch",
            ));
        }
        self.cpu
            .bus
            .display
            .pixels_mut()
            .copy_from_slice(reader.read_exact(display_len)?);

        let pending_len = reader.read_u32()? as usize;
        self.cpu.bus.pending_input.clear();
        for _ in 0..pending_len {
            let pressed = KeyMask::from_bits_retain(reader.read_u128()?);
            let released = KeyMask::from_bits_retain(reader.read_u128()?);
            let held = KeyMask::from_bits_retain(reader.read_u128()?);
            let sequence = reader.read_u64()?;
            self.cpu
                .bus
                .pending_input
                .push_back(InputMessage::new(pressed, released, held, sequence));
        }

        self.cpu.registers.load(cpu_state_bytes);

        reader.finish()
    }
}

impl Default for ModelBackend<NullDebugger> {
    fn default() -> Self {
        Self::new()
    }
}

impl<D> EmulationBackend for ModelBackend<D>
where
    D: M68kDebugger,
{
    fn model(&self) -> CalculatorModel {
        self.model
    }

    fn reset(&mut self) -> Result<(), BackendError> {
        self.cpu.bus.ram.fill(0);
        self.cpu.bus.display.clear(0);
        self.cpu.bus.pending_input.clear();
        self.cpu.bus.lcd = LcdRegisters::new(self.cpu.bus.memory_map);
        let stride = (self.cpu.bus.display.geometry().width.saturating_add(7) / 8) as u16;
        self.cpu.bus.lcd.row_stride_bytes = stride;
        if !matches!(self.model, CalculatorModel::Ti92) {
            self.cpu.bus.lcd.framebuffer_address = self.cpu.bus.memory_map.ram_base + 0x0000_4c00;
        }
        self.cpu.bus.programmable_timer = ProgrammableTimer::new();
        self.cpu.bus.keyboard = KeyboardRegisters::new();
        self.cpu.bus.interrupts = InterruptRegisters::new();
        self.cpu.bus.active_keys = KeyMask::empty();
        self.cpu.bus.display_dirty = false;
        let reset_vector_overlay_enabled = true;
        self.cpu.bus.ti89_boot_window_remapped_to_rom = reset_vector_overlay_enabled;
        self.cpu
            .bus
            .interrupt_state
            .model_interrupt_cycle_accumulator = 0;
        self.cpu.bus.interrupt_state.model_interrupt_control = ModelInterruptControl::new(
            ModelInterruptRegisterProfile::for_model(self.model).is_some(),
        );
        self.cpu.bus.interrupt_state.cpu_halted = false;
        self.cpu.bus.interrupt_state.hw_update_counter = 0;
        self.cpu.bus.interrupt_state.hw_update_cycle_accumulator = 0;
        self.cpu.bus.interrupt_state.timer_control = 0;
        self.cpu.bus.interrupt_state.keyboard_ai2_pending = false;
        self.cpu.bus.interrupt_state.keyboard_ai6_pending = false;
        self.cpu
            .bus
            .interrupt_state
            .keyboard_non_on_pressed_last_scan = false;
        self.cpu.bus.interrupt_state.keyboard_on_pressed_last_scan = false;
        self.cpu.bus.ti89ti_io3 = [0; 256];
        self.cpu.bus.hw3_rtc_base_seconds = 0;
        self.cpu.bus.hw3_rtc_base_16ths = 0;
        self.cpu.bus.hw3_rtc_reference_unix_ms = 0;
        self.cpu.bus.hw3_rtc_reference_valid = false;
        self.cpu.bus.flash_write_phase = 0x50;
        self.cpu.bus.flash_write_ready = 0;
        self.cpu.bus.flash_ret_or = 0;
        self.cpu.bus.io1_ports = [0; 0x20];
        self.cpu.bus.io1_ports[0x0d] = 0x40;
        self.cycle_accumulator = 0;
        self.cpu.reset()?;
        if reset_vector_overlay_enabled {
            self.cpu.bus.ti89_boot_window_remapped_to_rom = false;
        }
        Ok(())
    }

    fn display(&self) -> &DisplayBuffer {
        &self.cpu.bus.display
    }

    fn display_mut(&mut self) -> &mut DisplayBuffer {
        &mut self.cpu.bus.display
    }

    fn queue_input(&mut self, message: InputMessage) -> Result<(), BackendError> {
        self.cpu.bus.pending_input.push_back(message);
        Ok(())
    }

    fn step_cycles(&mut self, cycles: u64) -> Result<FrameExecution, BackendError> {
        self.cpu.bus.apply_pending_input(self.model);
        let executed = self.run_cpu_budget(cycles)?;
        self.cycle_accumulator = self.cycle_accumulator.saturating_add(executed);
        let dirty = self.refresh_display_on_frame_tick();

        Ok(FrameExecution {
            cycles_executed: executed,
            display_dirty: dirty,
        })
    }
}
