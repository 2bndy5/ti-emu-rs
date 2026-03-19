use std::{
    fs,
    path::{Path, PathBuf},
};

use super::{
    debugger::DebuggerTransportState, interrupts::ModelInterruptControl, snapshots::SnapshotReader,
    timer::ProgrammableTimer,
};
use crate::{
    BackendError, CalculatorModel, DisplayBuffer, InputMessage, KeyMask, M68k, M68kCore,
    M68kDebugProbe, M68kDebugRegisters, RomImage,
};

#[cfg(feature = "debugger")]
use crate::{
    EmulationProbe, PROBE_EVENT_SCHEMA_VERSION, ProbeEvent, ProbeEventEnvelope,
    WatchpointAccessKind, probe::emit_probe_log,
};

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
    snapshots::{SNAPSHOT_MAGIC, SNAPSHOT_VERSION, SnapshotCache},
    timer::EmulationTiming,
};
pub use crate::registers::{InterruptRegisters, KeyboardRegisters, LcdRegisters};

/// Selects which CPU implementation path drives emulation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CpuCoreKind {
    /// Current in-house Rust 68k implementation.
    InHouse,
    /// Future compatibility-oriented 68k implementation.
    Compat,
}

struct CpuCoreDispatch {
    in_house: Box<dyn M68kCore>,
    compat: Option<Box<dyn M68kCore>>,
    active: CpuCoreKind,
}

impl CpuCoreDispatch {
    fn new(in_house: Box<dyn M68kCore>) -> Self {
        Self {
            in_house,
            compat: None,
            active: CpuCoreKind::InHouse,
        }
    }

    fn with_dual_path(
        in_house: Box<dyn M68kCore>,
        compat: Box<dyn M68kCore>,
        active: CpuCoreKind,
    ) -> Self {
        Self {
            in_house,
            compat: Some(compat),
            active,
        }
    }

    const fn active_kind(&self) -> CpuCoreKind {
        self.active
    }

    const fn has_compat(&self) -> bool {
        self.compat.is_some()
    }

    fn set_active_kind(&mut self, kind: CpuCoreKind) -> Result<(), BackendError> {
        if matches!(kind, CpuCoreKind::Compat) && self.compat.is_none() {
            return Err(BackendError::Unsupported(
                "compat cpu core is not configured",
            ));
        }

        self.active = kind;
        Ok(())
    }

    fn active_core_mut(&mut self) -> &mut dyn M68kCore {
        match self.active {
            CpuCoreKind::InHouse => self.in_house.as_mut(),
            CpuCoreKind::Compat => match self.compat.as_deref_mut() {
                Some(core) => core,
                None => unreachable!("compat core must exist when selected"),
            },
        }
    }

    fn active_core(&self) -> &dyn M68kCore {
        match self.active {
            CpuCoreKind::InHouse => self.in_house.as_ref(),
            CpuCoreKind::Compat => match self.compat.as_deref() {
                Some(core) => core,
                None => unreachable!("compat core must exist when selected"),
            },
        }
    }
}

/// TI-89 emulator backend implementing [`EmulationBackend`].
pub struct ModelBackend {
    model: CalculatorModel,
    pub(super) state: MachineState,
    cpu_dispatch: CpuCoreDispatch,
    timing: EmulationTiming,
    cycle_accumulator: u64,
    snapshot_cache: SnapshotCache,
    #[cfg(feature = "debugger")]
    probe: Option<Box<dyn EmulationProbe>>,
    #[cfg(feature = "debugger")]
    probe_sequence: u64,
    debugger: DebuggerTransportState,
}

impl ModelBackend {
    /// Creates a backend with default timing and the built-in CPU core.
    pub fn new() -> Self {
        Self::with_model_cpu_and_timing(
            CalculatorModel::Ti89,
            Box::new(M68k::new()),
            EmulationTiming::default(),
        )
    }

    /// Creates a backend for the specified calculator model with default timing and the built-in CPU core.
    #[must_use]
    pub fn with_model(model: CalculatorModel) -> Self {
        Self::with_model_cpu_and_timing(model, Box::new(M68k::new()), EmulationTiming::default())
    }

    /// Creates a backend with a caller-provided CPU core and default timing.
    #[must_use]
    pub fn with_cpu(cpu: Box<dyn M68kCore>) -> Self {
        Self::with_model_cpu_and_timing(CalculatorModel::Ti89, cpu, EmulationTiming::default())
    }

    /// Creates a backend with default CPU and caller-provided timing.
    #[must_use]
    pub fn with_timing(timing: EmulationTiming) -> Self {
        Self::with_model_cpu_and_timing(CalculatorModel::Ti89, Box::new(M68k::new()), timing)
    }

    /// Creates a backend with caller-provided CPU and timing.
    #[must_use]
    pub fn with_cpu_and_timing(cpu: Box<dyn M68kCore>, timing: EmulationTiming) -> Self {
        Self::with_model_cpu_and_timing(CalculatorModel::Ti89, cpu, timing)
    }

    /// Creates a backend with both in-house and compat CPU paths, selecting
    /// the requested active implementation.
    #[must_use]
    pub fn with_model_dual_cpu_and_timing(
        model: CalculatorModel,
        in_house_cpu: Box<dyn M68kCore>,
        compat_cpu: Box<dyn M68kCore>,
        active_cpu: CpuCoreKind,
        timing: EmulationTiming,
    ) -> Self {
        let spec = model.spec();
        let row_stride_bytes = (spec.display_width.saturating_add(7) / 8) as u16;
        Self {
            model,
            state: MachineState::new(
                model,
                spec.display_width,
                spec.display_height,
                row_stride_bytes,
            ),
            cpu_dispatch: CpuCoreDispatch::with_dual_path(in_house_cpu, compat_cpu, active_cpu),
            timing,
            cycle_accumulator: 0,
            snapshot_cache: SnapshotCache::default(),
            #[cfg(feature = "debugger")]
            probe: None,
            #[cfg(feature = "debugger")]
            probe_sequence: 0,
            debugger: DebuggerTransportState::default(),
        }
    }

    /// Creates a backend for any supported calculator model with a caller-provided CPU and timing.
    pub fn with_model_cpu_and_timing(
        model: CalculatorModel,
        cpu: Box<dyn M68kCore>,
        timing: EmulationTiming,
    ) -> Self {
        let spec = model.spec();
        let row_stride_bytes = (spec.display_width.saturating_add(7) / 8) as u16;
        Self {
            model,
            state: MachineState::new(
                model,
                spec.display_width,
                spec.display_height,
                row_stride_bytes,
            ),
            cpu_dispatch: CpuCoreDispatch::new(cpu),
            timing,
            cycle_accumulator: 0,
            snapshot_cache: SnapshotCache::default(),
            #[cfg(feature = "debugger")]
            probe: None,
            #[cfg(feature = "debugger")]
            probe_sequence: 0,
            debugger: DebuggerTransportState::default(),
        }
    }

    /// Installs a debugger-style probe receiving backend execution events.
    #[cfg(feature = "debugger")]
    pub fn set_probe(&mut self, probe: Box<dyn EmulationProbe>) {
        self.probe = Some(probe);
    }

    /// Removes the currently configured probe.
    #[cfg(feature = "debugger")]
    pub fn clear_probe(&mut self) {
        self.probe = None;
    }

    /// Installs an optional low-level CPU debugger probe.
    pub fn set_cpu_debug_probe(
        &mut self,
        probe: Box<dyn M68kDebugProbe>,
    ) -> Result<(), BackendError> {
        self.cpu_dispatch
            .active_core_mut()
            .set_debug_probe(Some(probe))
    }

    /// Removes the currently configured low-level CPU debugger probe.
    pub fn clear_cpu_debug_probe(&mut self) -> Result<(), BackendError> {
        self.cpu_dispatch.active_core_mut().set_debug_probe(None)
    }

    /// Returns which CPU implementation path is currently active.
    #[must_use]
    pub fn active_cpu_core(&self) -> CpuCoreKind {
        self.cpu_dispatch.active_kind()
    }

    /// Returns whether a compat CPU path is configured.
    #[must_use]
    pub fn has_compat_cpu_core(&self) -> bool {
        self.cpu_dispatch.has_compat()
    }

    /// Selects the active CPU implementation path.
    pub fn set_active_cpu_core(&mut self, core: CpuCoreKind) -> Result<(), BackendError> {
        self.cpu_dispatch.set_active_kind(core)
    }

    #[cfg(feature = "debugger")]
    fn emit_probe_event(&mut self, event: ProbeEvent) {
        emit_probe_log(self.model, &event);
        if let Some(probe) = self.probe.as_mut() {
            let envelope = ProbeEventEnvelope {
                schema_version: PROBE_EVENT_SCHEMA_VERSION,
                sequence: self.probe_sequence,
                model: self.model,
                event,
            };
            self.probe_sequence = self.probe_sequence.saturating_add(1);
            probe.on_event_envelope(&envelope);
        }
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

    /// Pauses debugger transport execution.
    pub fn debugger_pause(&mut self) {
        if self.debugger.paused {
            return;
        }

        self.debugger.paused = true;
        #[cfg(feature = "debugger")]
        self.emit_probe_event(ProbeEvent::DebuggerPaused);
    }

    /// Resumes debugger transport execution.
    pub fn debugger_resume(&mut self) {
        if !self.debugger.paused {
            return;
        }

        self.debugger.paused = false;
        self.debugger.pending_single_step_budget = None;
        #[cfg(feature = "debugger")]
        self.emit_probe_event(ProbeEvent::DebuggerResumed);
    }

    /// Returns whether debugger transport is currently paused.
    #[must_use]
    pub fn debugger_is_paused(&self) -> bool {
        self.debugger.paused
    }

    /// Requests one paused single-step with a bounded cycle budget.
    pub fn debugger_single_step(&mut self, cycle_budget: u64) {
        let budget = cycle_budget.max(1);
        self.debugger.paused = true;
        self.debugger.pending_single_step_budget = Some(budget);
        #[cfg(feature = "debugger")]
        self.emit_probe_event(ProbeEvent::DebuggerSingleStepRequested {
            cycle_budget: budget,
        });
    }

    /// Adds a program-counter breakpoint.
    pub fn debugger_add_breakpoint(&mut self, pc: u32) {
        if self.debugger.breakpoints.contains(&pc) {
            return;
        }

        self.debugger.breakpoints.push(pc);
    }

    /// Removes a program-counter breakpoint.
    pub fn debugger_remove_breakpoint(&mut self, pc: u32) {
        self.debugger.breakpoints.retain(|&value| value != pc);
    }

    /// Adds a memory watchpoint address.
    pub fn debugger_add_watchpoint(&mut self, address: u32) {
        if self.debugger.watchpoints.contains(&address) {
            return;
        }

        self.debugger.watchpoints.push(address);
    }

    /// Removes a memory watchpoint address.
    pub fn debugger_remove_watchpoint(&mut self, address: u32) {
        self.debugger.watchpoints.retain(|&value| value != address);
    }

    /// Returns a debugger snapshot of CPU registers.
    pub fn debugger_inspect_registers(&mut self) -> Result<M68kDebugRegisters, BackendError> {
        let registers = self.cpu_dispatch.active_core().debug_registers()?;
        #[cfg(feature = "debugger")]
        self.emit_probe_event(ProbeEvent::DebuggerRegisterInspect);
        Ok(registers)
    }

    /// Returns a debugger snapshot of memory for the requested range.
    pub fn debugger_inspect_memory(
        &mut self,
        address: u32,
        length: u32,
    ) -> Result<Vec<u8>, BackendError> {
        let mut bytes = Vec::with_capacity(length as usize);
        for offset in 0..length {
            bytes.push(self.state.read_byte(address.wrapping_add(offset))?);
        }

        #[cfg(feature = "debugger")]
        self.emit_probe_event(ProbeEvent::DebuggerMemoryInspect { address, length });
        Ok(bytes)
    }

    /// Deprecated shim retained for compatibility. Interrupt delivery is now
    /// driven by shared `hw_update` logic and port `0x15` gating.
    pub fn set_model_interrupts_enabled(&mut self, enabled: bool) {
        let _ = enabled;
    }

    /// Returns `None`; model-specific scaffold interrupt levels are no longer used.
    #[must_use]
    pub fn model_interrupt_level(&self) -> Option<u8> {
        None
    }

    /// Returns `false`; scaffold interrupt control has been retired.
    #[must_use]
    pub fn model_interrupts_enabled(&self) -> bool {
        false
    }

    /// Returns an error; scaffold interrupt control has been retired.
    pub fn model_interrupt_control_value(&self) -> Result<u8, BackendError> {
        Err(BackendError::Unsupported(
            "model interrupt scaffold control has been retired",
        ))
    }

    /// Returns an error; scaffold interrupt control has been retired.
    pub fn write_model_interrupt_control(&mut self, value: u8) -> Result<(), BackendError> {
        let _ = value;
        Err(BackendError::Unsupported(
            "model interrupt scaffold control has been retired",
        ))
    }

    fn next_hw_update_window_cycles(&self) -> u64 {
        let period = self.model.hw_update_period_cycles().max(1);
        let offset = self.state.hw_update_cycle_accumulator % period;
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

            if self.state.cpu_halted {
                self.state
                    .schedule_model_interrupts(chunk, self.timing.cpu_clock_hz);

                let interrupt_mask = self
                    .cpu_dispatch
                    .active_core()
                    .debug_registers()
                    .ok()
                    .map(|registers| ((registers.sr >> 8) & 0x07) as u8);

                if self.state.should_wake_halted_cpu(interrupt_mask) {
                    self.state.clear_cpu_halted();
                }

                let consumed_u64 = u64::from(chunk).min(remaining);
                executed = executed.saturating_add(consumed_u64);
                remaining -= consumed_u64;
                continue;
            }

            let consumed = self
                .cpu_dispatch
                .active_core_mut()
                .execute_cycles(&mut self.state, chunk)?;
            if consumed == 0 {
                return Err(BackendError::CpuExecutionStalled);
            }

            let consumed_u64 = u64::from(consumed).min(remaining);
            self.state
                .schedule_model_interrupts(consumed_u64 as u32, self.timing.cpu_clock_hz);
            executed = executed.saturating_add(consumed_u64);
            remaining -= consumed_u64;
        }

        Ok(executed)
    }

    fn sample_watchpoints(&self) -> Vec<(u32, Option<u8>)> {
        let mut values = Vec::with_capacity(self.debugger.watchpoints.len());
        for &address in &self.debugger.watchpoints {
            values.push((address, self.state.read_byte(address).ok()));
        }
        values
    }

    fn emit_watchpoint_hits(&mut self, before: &[(u32, Option<u8>)]) -> bool {
        let mut any_hit = false;
        for &(address, before_value) in before {
            let after_value = self.state.read_byte(address).ok();
            if before_value != after_value {
                any_hit = true;
                #[cfg(feature = "debugger")]
                self.emit_probe_event(ProbeEvent::WatchpointHit {
                    address,
                    access: WatchpointAccessKind::Write,
                    before: before_value,
                    after: after_value,
                });
            }
        }
        any_hit
    }

    fn refresh_display_on_frame_tick(&mut self) -> bool {
        let frame_cycles = self.timing.cycles_per_lcd_frame();
        if frame_cycles == 0 {
            return false;
        }

        let mut dirty = false;
        while self.cycle_accumulator >= frame_cycles {
            self.cycle_accumulator -= frame_cycles;
            if self.state.display_dirty {
                self.state.refresh_display_from_vram();
                self.state.display_dirty = false;
                dirty = true;
            }
        }

        dirty
    }

    /// Returns the TI-89 memory map used by this backend.
    #[must_use]
    pub const fn memory_map(&self) -> TiMemoryMap {
        self.state.memory_map
    }

    /// Returns a snapshot of LCD register state.
    #[must_use]
    pub const fn lcd_registers(&self) -> LcdRegisters {
        self.state.lcd
    }

    /// Returns a snapshot of keyboard register state.
    #[must_use]
    pub const fn keyboard_registers(&self) -> KeyboardRegisters {
        self.state.keyboard
    }

    /// Loads a validated ROM image into emulated ROM memory.
    pub fn load_rom_image(&mut self, image: RomImage) -> Result<(), BackendError> {
        self.state.load_rom_image(image)
    }

    /// Loads ROM bytes after size validation.
    pub fn load_rom_bytes(&mut self, bytes: &[u8]) -> Result<(), BackendError> {
        self.state.load_rom_bytes(bytes)
    }

    /// Reads a ROM image from `path` and loads it into emulated ROM memory.
    pub fn load_rom_from_path(&mut self, path: impl AsRef<Path>) -> Result<(), BackendError> {
        self.state.load_rom_image(RomImage::from_path(path)?)
    }

    /// Reads one byte through TI-89 memory mapping.
    pub fn read_byte(&self, address: u32) -> Result<u8, BackendError> {
        self.state.read_byte(address)
    }

    /// Writes one byte through TI-89 memory mapping.
    pub fn write_byte(&mut self, address: u32, value: u8) -> Result<(), BackendError> {
        self.state.write_byte(address, value)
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
        let mut bytes = Vec::with_capacity(self.state.rom.len() + self.state.ram.len() + 256);
        let cpu_state = self.cpu_dispatch.active_core().save_state()?;

        bytes.extend_from_slice(&SNAPSHOT_MAGIC);
        bytes.extend_from_slice(&SNAPSHOT_VERSION.to_be_bytes());

        bytes.extend_from_slice(&self.timing.cpu_clock_hz.to_be_bytes());
        bytes.extend_from_slice(&self.timing.lcd_refresh_hz.to_be_bytes());
        bytes.extend_from_slice(&self.cycle_accumulator.to_be_bytes());
        bytes.extend_from_slice(&(cpu_state.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&cpu_state);

        bytes.push(self.state.lcd.control);
        bytes.push(self.state.lcd.contrast);
        bytes.push(self.state.lcd.timing_high);
        bytes.push(self.state.lcd.scanline_count);
        bytes.extend_from_slice(&self.state.lcd.framebuffer_address.to_be_bytes());
        bytes.extend_from_slice(&self.state.lcd.row_stride_bytes.to_be_bytes());
        bytes.push(self.state.programmable_timer.init_value);
        bytes.push(self.state.programmable_timer.current_value);
        bytes.extend_from_slice(
            &self
                .state
                .programmable_timer
                .cycle_accumulator
                .to_be_bytes(),
        );

        bytes.extend_from_slice(&self.state.keyboard.row_select_mask.to_be_bytes());
        bytes.extend_from_slice(&self.state.keyboard.pressed_columns_by_row);
        bytes.push(u8::from(self.state.keyboard.on_key_pressed));

        bytes.push(self.state.interrupts.pending_autovector_mask);
        bytes.extend_from_slice(&self.state.active_keys.bits().to_be_bytes());
        bytes.push(u8::from(self.state.display_dirty));
        bytes.push(u8::from(self.state.ti89_boot_window_remapped_to_rom));
        bytes.push(u8::from(self.state.cpu_halted));
        bytes.push(self.state.model_interrupt_control.control);
        bytes.push(u8::from(
            self.state.model_interrupt_control.pending_periodic,
        ));
        bytes.extend_from_slice(&self.state.model_interrupt_cycle_accumulator.to_be_bytes());

        // Hardware update counters and timer control register.
        bytes.extend_from_slice(&self.state.hw_update_counter.to_be_bytes());
        bytes.extend_from_slice(&self.state.hw_update_cycle_accumulator.to_be_bytes());
        bytes.push(self.state.timer_control);
        bytes.push(u8::from(self.state.keyboard_ai2_pending));
        bytes.push(u8::from(self.state.keyboard_ai6_pending));
        bytes.push(u8::from(self.state.keyboard_non_on_pressed_last_scan));
        bytes.push(u8::from(self.state.keyboard_on_pressed_last_scan));
        bytes.extend_from_slice(&self.state.ti89ti_io3);
        bytes.extend_from_slice(&self.state.hw3_rtc_base_seconds.to_be_bytes());
        bytes.push(self.state.hw3_rtc_base_16ths);
        bytes.extend_from_slice(&self.state.hw3_rtc_reference_unix_ms.to_be_bytes());
        bytes.push(u8::from(self.state.hw3_rtc_reference_valid));
        bytes.push(self.state.flash_write_phase);
        bytes.push(self.state.flash_write_ready);
        bytes.push(self.state.flash_ret_or);

        bytes.extend_from_slice(&(self.state.rom.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&self.state.rom);

        bytes.extend_from_slice(&(self.state.ram.len() as u32).to_be_bytes());
        bytes.extend_from_slice(&self.state.ram);

        let display = self.state.display.pixels();
        bytes.extend_from_slice(&(display.len() as u32).to_be_bytes());
        bytes.extend_from_slice(display);

        bytes.extend_from_slice(&(self.state.pending_input.len() as u32).to_be_bytes());
        for message in &self.state.pending_input {
            bytes.extend_from_slice(&message.pressed.bits().to_be_bytes());
            bytes.extend_from_slice(&message.released.bits().to_be_bytes());
            bytes.extend_from_slice(&message.held.bits().to_be_bytes());
            bytes.extend_from_slice(&message.sequence.to_be_bytes());
        }

        Ok(bytes)
    }

    fn apply_snapshot_bytes(&mut self, bytes: &[u8]) -> Result<(), BackendError> {
        let mut reader = SnapshotReader::new(bytes);
        let magic = reader.read_exact(4)?;
        if magic != SNAPSHOT_MAGIC {
            return Err(BackendError::SnapshotFormat("snapshot magic mismatch"));
        }

        let version = reader.read_u16()?;
        if version != 1 && version != SNAPSHOT_VERSION {
            return Err(BackendError::SnapshotFormat("snapshot version mismatch"));
        }

        self.timing = EmulationTiming {
            cpu_clock_hz: reader.read_u32()?,
            lcd_refresh_hz: reader.read_u32()?,
        };
        self.cycle_accumulator = reader.read_u64()?;
        let cpu_state_len = reader.read_u32()? as usize;
        let cpu_state_bytes = reader.read_exact(cpu_state_len)?.to_vec();

        self.state.lcd.control = reader.read_u8()?;
        self.state.lcd.contrast = reader.read_u8()?;
        self.state.lcd.timing_high = reader.read_u8()?;
        self.state.lcd.scanline_count = reader.read_u8()?;
        self.state.lcd.framebuffer_address = reader.read_u32()?;
        self.state.lcd.row_stride_bytes = reader.read_u16()?;
        self.state.programmable_timer.init_value = reader.read_u8()?;
        self.state.programmable_timer.current_value = reader.read_u8()?;
        self.state.programmable_timer.cycle_accumulator = reader.read_u64()?;

        self.state.keyboard.row_select_mask = reader.read_u16()?;
        self.state
            .keyboard
            .pressed_columns_by_row
            .copy_from_slice(reader.read_exact(10)?);
        self.state.keyboard.on_key_pressed = reader.read_u8()? != 0;

        let serialized_pending_interrupts = reader.read_u8()?;
        self.state.interrupts.pending_autovector_mask = if version >= 2 {
            serialized_pending_interrupts & 0xfe
        } else {
            let level = serialized_pending_interrupts & 0x07;
            if level == 0 { 0 } else { 1_u8 << level }
        };
        self.state.active_keys = KeyMask::from_bits_retain(reader.read_u128()?);
        self.state.display_dirty = reader.read_u8()? != 0;
        self.state.ti89_boot_window_remapped_to_rom = reader.read_u8()? != 0;
        self.state.cpu_halted = reader.read_u8()? != 0;
        self.state.model_interrupt_control.control =
            reader.read_u8()? & ModelInterruptControl::PERIODIC_ENABLE_MASK;
        self.state.model_interrupt_control.pending_periodic = reader.read_u8()? != 0;
        self.state.model_interrupt_cycle_accumulator = reader.read_u64()?;

        if !self.state.model_interrupt_control.periodic_enabled() {
            self.state.model_interrupt_control.pending_periodic = false;
            self.state.model_interrupt_cycle_accumulator = 0;
        }

        // Hardware update counters and timer control register.
        self.state.hw_update_counter = reader.read_u32()?;
        self.state.hw_update_cycle_accumulator = reader.read_u64()?;
        self.state.timer_control = reader.read_u8()?;
        self.state.keyboard_ai2_pending = reader.read_u8()? != 0;
        self.state.keyboard_ai6_pending = reader.read_u8()? != 0;
        self.state.keyboard_non_on_pressed_last_scan = reader.read_u8()? != 0;
        self.state.keyboard_on_pressed_last_scan = reader.read_u8()? != 0;
        self.state
            .ti89ti_io3
            .copy_from_slice(reader.read_exact(256)?);
        self.state.hw3_rtc_base_seconds = reader.read_u32()?;
        self.state.hw3_rtc_base_16ths = reader.read_u8()? & 0x0f;
        self.state.hw3_rtc_reference_unix_ms = reader.read_u64()?;
        self.state.hw3_rtc_reference_valid = reader.read_u8()? != 0;
        self.state.flash_write_phase = reader.read_u8()?;
        self.state.flash_write_ready = reader.read_u8()?;
        self.state.flash_ret_or = reader.read_u8()?;

        let rom_len = reader.read_u32()? as usize;
        if rom_len != self.state.rom.len() {
            return Err(BackendError::SnapshotFormat("snapshot ROM length mismatch"));
        }
        self.state.rom.copy_from_slice(reader.read_exact(rom_len)?);

        let ram_len = reader.read_u32()? as usize;
        if ram_len != self.state.ram.len() {
            return Err(BackendError::SnapshotFormat("snapshot RAM length mismatch"));
        }
        self.state.ram.copy_from_slice(reader.read_exact(ram_len)?);

        let display_len = reader.read_u32()? as usize;
        if display_len != self.state.display.len() {
            return Err(BackendError::SnapshotFormat(
                "snapshot display length mismatch",
            ));
        }
        self.state
            .display
            .pixels_mut()
            .copy_from_slice(reader.read_exact(display_len)?);

        let pending_len = reader.read_u32()? as usize;
        self.state.pending_input.clear();
        for _ in 0..pending_len {
            let pressed = KeyMask::from_bits_retain(reader.read_u128()?);
            let released = KeyMask::from_bits_retain(reader.read_u128()?);
            let held = KeyMask::from_bits_retain(reader.read_u128()?);
            let sequence = reader.read_u64()?;
            self.state
                .pending_input
                .push_back(InputMessage::new(pressed, released, held, sequence));
        }

        self.cpu_dispatch
            .active_core_mut()
            .load_state(&cpu_state_bytes)?;

        reader.finish()
    }
}

impl Default for ModelBackend {
    fn default() -> Self {
        Self::new()
    }
}

impl EmulationBackend for ModelBackend {
    fn model(&self) -> CalculatorModel {
        self.model
    }

    fn reset(&mut self) -> Result<(), BackendError> {
        self.state.ram.fill(0);
        self.state.display.clear(0);
        self.state.pending_input.clear();
        self.state.lcd = LcdRegisters::new(self.state.memory_map);
        let stride = (self.state.display.geometry().width.saturating_add(7) / 8) as u16;
        self.state.lcd.row_stride_bytes = stride;
        if !matches!(self.model, CalculatorModel::Ti92) {
            self.state.lcd.framebuffer_address = self.state.memory_map.ram_base + 0x0000_4c00;
        }
        self.state.programmable_timer = ProgrammableTimer::new();
        self.state.keyboard = KeyboardRegisters::new();
        self.state.interrupts = InterruptRegisters::new();
        self.state.active_keys = KeyMask::empty();
        self.state.display_dirty = false;
        let reset_vector_overlay_enabled = true;
        self.state.ti89_boot_window_remapped_to_rom = reset_vector_overlay_enabled;
        self.state.model_interrupt_cycle_accumulator = 0;
        self.state.model_interrupt_control = ModelInterruptControl::new(
            ModelInterruptRegisterProfile::for_model(self.model).is_some(),
        );
        self.state.cpu_halted = false;
        self.state.hw_update_counter = 0;
        self.state.hw_update_cycle_accumulator = 0;
        self.state.timer_control = 0;
        self.state.keyboard_ai2_pending = false;
        self.state.keyboard_ai6_pending = false;
        self.state.keyboard_non_on_pressed_last_scan = false;
        self.state.keyboard_on_pressed_last_scan = false;
        self.state.ti89ti_io3 = [0; 256];
        self.state.hw3_rtc_base_seconds = 0;
        self.state.hw3_rtc_base_16ths = 0;
        self.state.hw3_rtc_reference_unix_ms = 0;
        self.state.hw3_rtc_reference_valid = false;
        self.state.flash_write_phase = 0x50;
        self.state.flash_write_ready = 0;
        self.state.flash_ret_or = 0;
        self.state.io1_ports = [0; 0x20];
        self.state.io1_ports[0x0d] = 0x40;
        self.cycle_accumulator = 0;
        self.debugger.paused = false;
        self.debugger.pending_single_step_budget = None;
        self.cpu_dispatch.active_core_mut().reset(&mut self.state)?;
        if reset_vector_overlay_enabled {
            self.state.ti89_boot_window_remapped_to_rom = false;
        }
        Ok(())
    }

    fn display(&self) -> &DisplayBuffer {
        &self.state.display
    }

    fn display_mut(&mut self) -> &mut DisplayBuffer {
        &mut self.state.display
    }

    fn queue_input(&mut self, message: InputMessage) -> Result<(), BackendError> {
        self.state.pending_input.push_back(message);
        Ok(())
    }

    fn step_cycles(&mut self, cycles: u64) -> Result<FrameExecution, BackendError> {
        let requested_cycles = if self.debugger.paused {
            match self.debugger.pending_single_step_budget.take() {
                Some(budget) => budget,
                None => {
                    return Ok(FrameExecution {
                        cycles_executed: 0,
                        display_dirty: false,
                    });
                }
            }
        } else {
            cycles
        };

        let watch_before = if self.debugger.watchpoints.is_empty() {
            Vec::new()
        } else {
            self.sample_watchpoints()
        };

        #[cfg(feature = "debugger")]
        self.emit_probe_event(ProbeEvent::BeforeCpuStep {
            cycle_budget: requested_cycles,
        });

        self.state.apply_pending_input(self.model);
        let executed = match self.run_cpu_budget(requested_cycles) {
            Ok(executed) => executed,
            Err(error) => {
                #[cfg(feature = "debugger")]
                let event = match &error {
                    BackendError::CpuFault(_) => ProbeEvent::CpuFault {
                        error: error.clone(),
                    },
                    _ => ProbeEvent::BackendError {
                        error: error.clone(),
                    },
                };
                #[cfg(feature = "debugger")]
                self.emit_probe_event(event);
                return Err(error);
            }
        };
        self.cycle_accumulator = self.cycle_accumulator.saturating_add(executed);
        let dirty = self.refresh_display_on_frame_tick();

        let watchpoint_hit = if watch_before.is_empty() {
            false
        } else {
            self.emit_watchpoint_hits(&watch_before)
        };

        let breakpoint_hit = match self.cpu_dispatch.active_core().debug_registers() {
            Ok(registers) => self.debugger.breakpoints.contains(&registers.pc),
            Err(_) => false,
        };

        if breakpoint_hit || watchpoint_hit {
            self.debugger.paused = true;
        }

        #[cfg(feature = "debugger")]
        self.emit_probe_event(ProbeEvent::AfterCpuStep {
            cycle_budget: requested_cycles,
            cycles_executed: executed,
            display_dirty: dirty,
        });

        Ok(FrameExecution {
            cycles_executed: executed,
            display_dirty: dirty,
        })
    }
}
