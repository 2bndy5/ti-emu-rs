use std::collections::VecDeque;

use super::{
    CalculatorModel,
    interrupts::{ModelInterruptControl, ModelInterruptRegisterProfile},
    memory_map::TiMemoryMap,
    timer::ProgrammableTimer,
};
use crate::{
    BackendError, DisplayBuffer, InputMessage, KeyMask, LcdRegisters, M68kBus, MemoryRegion,
    RomImage,
    registers::{InterruptRegisters, KeyboardRegisters},
};

const TI89_BOOT_WINDOW_END: u32 = 0x0020_0000;
const TI89_BOOT_WINDOW_REMAP_OFFSET: u32 = 0x04;
const CPU_HALT_PORT_OFFSET: u32 = 0x05;
const TI89_IO1_BASE: u32 = 0x0060_0000;
const TI89_IO1_END: u32 = 0x006f_ffff;
const TI89_IO2_BASE: u32 = 0x0070_0000;
const TI89_IO2_END: u32 = 0x007f_ffff;
const TI89_FAMILY_IO_MASK: usize = 0xff;
const TIEMU_UNUSED_SPACE_BASE: u32 = 0x0080_0000;
const TIEMU_UNUSED_READ_VALUE: u8 = 0x14;
pub(super) const LCD_PIXEL_OFF: u8 = 0x00;
pub(super) const LCD_PIXEL_ON: u8 = 0xff;

/// Shared internal machine state used by calculator backends and bus adapters.
pub(super) struct MachineState {
    pub(super) model: CalculatorModel,
    pub(super) memory_map: TiMemoryMap,
    pub(super) display: DisplayBuffer,
    pub(super) rom: Vec<u8>,
    pub(super) ram: Vec<u8>,
    pub(super) ti89_boot_window_remapped_to_rom: bool,
    pub(super) lcd: crate::registers::LcdRegisters,
    pub(super) programmable_timer: ProgrammableTimer,
    pub(super) keyboard: KeyboardRegisters,
    pub(super) interrupts: InterruptRegisters,
    pub(super) pending_input: VecDeque<InputMessage>,
    pub(super) active_keys: KeyMask,
    pub(super) display_dirty: bool,
    pub(super) model_interrupt_cycle_accumulator: u64,
    pub(super) model_interrupt_control: ModelInterruptControl,
    pub(super) cpu_halted: bool,
    /// Global hardware update counter (incremented at fixed rates: HW1=427, HW2=732, HW4=977 CPU cycles)
    /// Used for timer prescaler and AI1/AI3 interrupt generation.
    pub(super) hw_update_counter: u32,
    /// Cycle accumulator for hardware updates (incremented every CPU cycle).
    /// When this reaches the hw_update period, hw_update_counter increments.
    pub(super) hw_update_cycle_accumulator: u64,
    /// Timer prescaler bits [5:4] from port 0x600015.
    /// Maps to timer_mask: 0->0, 1->15, 2->127, 3->8191
    pub(super) timer_prescaler_bits: u8,
    ti89_family_io1: [u8; 256],
    ti89_family_io2: [u8; 256],
}

impl MachineState {
    /// Creates a zeroed machine state for the provided TI-family model.
    #[must_use]
    pub fn new(
        model: CalculatorModel,
        display_width: usize,
        display_height: usize,
        row_stride_bytes: u16,
    ) -> Self {
        let memory_map = TiMemoryMap::for_model(model);

        let mut lcd = LcdRegisters::new(memory_map);
        lcd.row_stride_bytes = row_stride_bytes;

        Self {
            model,
            memory_map,
            display: DisplayBuffer::new(display_width, display_height),
            rom: vec![0; memory_map.rom_size as usize],
            ram: vec![0; memory_map.ram_size as usize],
            ti89_boot_window_remapped_to_rom: false,
            lcd,
            programmable_timer: ProgrammableTimer::new(),
            keyboard: KeyboardRegisters::new(),
            interrupts: InterruptRegisters::new(),
            pending_input: VecDeque::new(),
            active_keys: KeyMask::empty(),
            display_dirty: false,
            model_interrupt_cycle_accumulator: 0,
            model_interrupt_control: ModelInterruptControl::new(
                ModelInterruptRegisterProfile::for_model(model).is_some(),
            ),
            cpu_halted: false,
            hw_update_counter: 0,
            hw_update_cycle_accumulator: 0,
            timer_prescaler_bits: 1, // Default to mask=15 (bits[5:4]=01)
            ti89_family_io1: [0; 256],
            ti89_family_io2: [0; 256],
        }
    }

    fn ti89_family_uses_broad_io(&self) -> bool {
        matches!(self.model, CalculatorModel::Ti89 | CalculatorModel::Ti89Ti)
    }

    fn read_ti89_family_io_fallback(&self, address: u32) -> Option<u8> {
        if !self.ti89_family_uses_broad_io() {
            return None;
        }

        if (TI89_IO1_BASE..=TI89_IO1_END).contains(&address) {
            let index = (address as usize) & TI89_FAMILY_IO_MASK;
            return Some(self.ti89_family_io1[index]);
        }

        if (TI89_IO2_BASE..=TI89_IO2_END).contains(&address) {
            let index = (address as usize) & TI89_FAMILY_IO_MASK;
            return Some(self.ti89_family_io2[index]);
        }

        None
    }

    fn write_ti89_family_io_fallback(&mut self, address: u32, value: u8) -> bool {
        if !self.ti89_family_uses_broad_io() {
            return false;
        }

        if (TI89_IO1_BASE..=TI89_IO1_END).contains(&address) {
            let index = (address as usize) & TI89_FAMILY_IO_MASK;
            self.ti89_family_io1[index] = value;
            return true;
        }

        if (TI89_IO2_BASE..=TI89_IO2_END).contains(&address) {
            let index = (address as usize) & TI89_FAMILY_IO_MASK;
            self.ti89_family_io2[index] = value;
            return true;
        }

        false
    }

    const fn scaffold_interrupt_level(&self) -> Option<u8> {
        match ModelInterruptRegisterProfile::for_model(self.model) {
            Some(profile) => Some(profile.interrupt_level),
            None => None,
        }
    }

    pub(super) fn apply_pending_input(&mut self, model: CalculatorModel) {
        while let Some(message) = self.pending_input.pop_front() {
            self.active_keys.insert(message.pressed);
            self.active_keys.insert(message.held);
            self.active_keys.remove(message.released);
        }

        self.keyboard.update_from_scan(
            self.active_keys
                .difference(KeyMask::ON)
                .to_keyboard_scan(model),
            self.active_keys.contains(KeyMask::ON),
        );
    }

    fn read_model_lcd_alias(&self, offset: u32) -> Option<u8> {
        match self.model {
            CalculatorModel::Ti92 | CalculatorModel::TiV200 => self.lcd.read_ti92_alias(offset),
            CalculatorModel::Ti89 | CalculatorModel::Ti89Ti => None,
        }
    }

    fn write_model_lcd_alias(&mut self, offset: u32, value: u8) -> bool {
        match self.model {
            CalculatorModel::Ti92 | CalculatorModel::TiV200 => {
                self.lcd.write_ti92_alias(offset, value)
            }
            CalculatorModel::Ti89 | CalculatorModel::Ti89Ti => false,
        }
    }

    pub(super) fn model_interrupt_profile(&self) -> Option<ModelInterruptRegisterProfile> {
        ModelInterruptRegisterProfile::for_model(self.model)
    }

    /// Returns the hardware update period in CPU cycles based on model type.
    /// TIEmu: HW1=427, HW2=732, HW4=977
    /// We use HW2 rate for all models as an approximation.
    fn hw_update_period_cycles(&self) -> u64 {
        // This is a simplified model. Real TIEmu uses different rates for different hardware revisions.
        // For now, use HW2 rate as default.
        732
    }

    fn read_programmable_timer_port(&self, address: u32) -> Option<u8> {
        let offset = address.checked_sub(self.memory_map.lcd_register_base)?;

        // Handle prescaler read at offset 0x15
        if offset == 0x15 {
            // Return prescaler bits in their position [5:4]
            return Some((self.timer_prescaler_bits & 0x03) << 4);
        }

        self.programmable_timer.read(offset)
    }

    fn write_ti89_boot_window_remap_port(&mut self, address: u32, value: u8) -> bool {
        if !matches!(self.model, CalculatorModel::Ti89 | CalculatorModel::Ti89Ti) {
            return false;
        }

        let Some(offset) = address.checked_sub(self.memory_map.lcd_register_base) else {
            return false;
        };

        if offset != TI89_BOOT_WINDOW_REMAP_OFFSET {
            return false;
        }

        self.ti89_boot_window_remapped_to_rom = (value & 0x08) != 0;
        true
    }

    fn write_cpu_halt_port(&mut self, address: u32) -> bool {
        let Some(offset) = address.checked_sub(self.memory_map.lcd_register_base) else {
            return false;
        };

        if offset != CPU_HALT_PORT_OFFSET {
            return false;
        }

        // TIEmu: writing to port 0x05 halts OSC1/CPU until a wake interrupt.
        self.cpu_halted = true;
        true
    }

    pub(super) fn should_wake_halted_cpu(&self) -> bool {
        let pending = self.interrupts.pending_autovector_level;
        if (1..=6).contains(&pending) {
            return true;
        }

        if let Some(level) = self.scaffold_interrupt_level()
            && (1..=6).contains(&level)
            && self.model_interrupt_control.pending_periodic
        {
            return true;
        }

        false
    }

    pub(super) fn clear_cpu_halted(&mut self) {
        self.cpu_halted = false;
    }

    fn write_programmable_timer_port(&mut self, address: u32, value: u8) -> bool {
        let Some(offset) = address.checked_sub(self.memory_map.lcd_register_base) else {
            return false;
        };

        // Handle prescaler write at offset 0x15 (bits [5:4])
        if offset == 0x15 {
            self.timer_prescaler_bits = (value >> 4) & 0x03;
            return true;
        }

        self.programmable_timer.write(offset, value)
    }

    fn read_ti89_boot_window_byte(&self, address: u32) -> Option<u8> {
        if !matches!(self.model, CalculatorModel::Ti89 | CalculatorModel::Ti89Ti) {
            return None;
        }

        if address < TI89_BOOT_WINDOW_END {
            if self.ti89_boot_window_remapped_to_rom {
                let index = (address as usize) % self.rom.len();
                return self.rom.get(index).copied();
            }

            let index = self.resolve_ti89_family_ram_index(address)?;
            return self.ram.get(index).copied();
        }

        None
    }

    fn write_ti89_boot_window_byte(
        &mut self,
        address: u32,
        value: u8,
    ) -> Option<Result<(), BackendError>> {
        if !matches!(self.model, CalculatorModel::Ti89 | CalculatorModel::Ti89Ti) {
            return None;
        }

        if address < TI89_BOOT_WINDOW_END {
            if self.ti89_boot_window_remapped_to_rom {
                return Some(Err(BackendError::ReadOnlyRegion(address)));
            }

            let index = self.resolve_ti89_family_ram_index(address)?;
            self.write_ram_index(index, value);
            return Some(Ok(()));
        }

        None
    }

    fn resolve_ti89_family_ram_index(&self, address: u32) -> Option<usize> {
        if address > 0x001f_ffff {
            return None;
        }

        Some((address as usize) % self.ram.len())
    }

    fn resolve_ti89_family_rom_index(&self, address: u32) -> Option<usize> {
        if !(0x0020_0000..=0x005f_ffff).contains(&address) {
            return None;
        }

        Some(((address - 0x0020_0000) as usize) % self.rom.len())
    }

    fn resolve_ti89t_ram_index(&self, address: u32) -> Option<usize> {
        if address <= 0x0003_ffff
            || (0x0020_0000..=0x0023_ffff).contains(&address)
            || (0x0040_0000..=0x0043_ffff).contains(&address)
        {
            return Some((address as usize) % self.ram.len());
        }

        None
    }

    fn resolve_ti89t_rom_index(&self, address: u32) -> Option<usize> {
        if !(0x0080_0000..=0x00bf_ffff).contains(&address) {
            return None;
        }

        Some((address - 0x0080_0000) as usize)
    }

    fn resolve_ram_index(&self, address: u32) -> Option<usize> {
        match self.model {
            CalculatorModel::Ti89 | CalculatorModel::Ti92 | CalculatorModel::TiV200 => {
                self.resolve_ti89_family_ram_index(address)
            }
            CalculatorModel::Ti89Ti => self.resolve_ti89t_ram_index(address),
        }
    }

    fn resolve_rom_index(&self, address: u32) -> Option<usize> {
        match self.model {
            CalculatorModel::Ti89 | CalculatorModel::Ti92 | CalculatorModel::TiV200 => {
                self.resolve_ti89_family_rom_index(address)
            }
            CalculatorModel::Ti89Ti => self.resolve_ti89t_rom_index(address),
        }
    }

    fn write_ram_index(&mut self, index: usize, value: u8) {
        self.ram[index] = value;
        if self.ram_index_in_framebuffer(index) {
            self.display_dirty = true;
        }
    }

    fn ram_index_in_framebuffer(&self, index: usize) -> bool {
        let start = self
            .lcd
            .framebuffer_address
            .saturating_sub(self.memory_map.ram_base) as usize;
        let end = start.saturating_add(self.framebuffer_len_bytes());
        index >= start && index < end
    }

    fn queue_autovector_interrupt(&mut self, level: u8) {
        self.interrupts.pending_autovector_level =
            self.interrupts.pending_autovector_level.max(level & 0x07);
    }

    fn read_model_interrupt_control_port(&self, address: u32) -> Option<u8> {
        let profile = self.model_interrupt_profile()?;
        let offset = address.checked_sub(self.memory_map.interrupt_register_base)?;

        match offset {
            _ if offset == profile.control_offset => Some(self.model_interrupt_control.status()),
            _ if offset == profile.status_offset => {
                Some(self.model_interrupt_control.status() & profile.pending_mask)
            }
            _ => None,
        }
    }

    fn write_model_interrupt_control_port(&mut self, address: u32, value: u8) -> bool {
        let Some(profile) = self.model_interrupt_profile() else {
            return false;
        };
        let Some(offset) = address.checked_sub(self.memory_map.interrupt_register_base) else {
            return false;
        };

        if offset == profile.control_offset {
            self.model_interrupt_control.write_control(value);
            self.model_interrupt_cycle_accumulator = 0;
            if !self.model_interrupt_control.periodic_enabled() {
                self.interrupts.pending_autovector_level = 0;
            }
            return true;
        }

        if offset == profile.status_offset {
            if (value & profile.pending_mask) != 0 {
                self.model_interrupt_control.clear_periodic_pending();
            }
            return true;
        }

        false
    }

    pub(super) fn schedule_model_interrupts(&mut self, elapsed_cycles: u32, cpu_clock_hz: u32) {
        // Update hardware counter for AI1/AI3 interrupt generation
        // This mimics TIEmu's hw_update() mechanism
        self.hw_update_cycle_accumulator = self
            .hw_update_cycle_accumulator
            .saturating_add(u64::from(elapsed_cycles));

        let hw_update_period = self.hw_update_period_cycles();

        while self.hw_update_cycle_accumulator >= hw_update_period {
            self.hw_update_cycle_accumulator -= hw_update_period;
            self.hw_update_counter = self.hw_update_counter.wrapping_add(1);

            // AI1: Fire every 64 hw_update() calls (~1024 Hz)
            // Note: TIEmu's AI1 is independent of the programmable timer
            if (self.hw_update_counter & 63) == 0 {
                self.queue_autovector_interrupt(1);
            }

            // AI3: Fire every 16384 hw_update() calls (~1 Hz)
            if (self.hw_update_counter & 16383) == 0 {
                self.queue_autovector_interrupt(3);
            }
        }

        // Keep old timer mechanism intact for AI5 and legacy AI1 behavior
        let timer_events = self.programmable_timer.advance(elapsed_cycles);
        if timer_events.auto_interrupt_5 {
            self.queue_autovector_interrupt(5);
        }
        if timer_events.auto_interrupt_1 {
            self.queue_autovector_interrupt(1);
        }

        if !self.model_interrupt_control.periodic_enabled() {
            return;
        }

        let Some(profile) = ModelInterruptRegisterProfile::for_model(self.model) else {
            return;
        };

        // TI-92/TI-V200 scaffold: deliver a low-rate periodic IRQ source.
        let period_cycles = u64::from((cpu_clock_hz / profile.periodic_hz).max(1));
        self.model_interrupt_cycle_accumulator = self
            .model_interrupt_cycle_accumulator
            .saturating_add(u64::from(elapsed_cycles));

        if self.model_interrupt_cycle_accumulator >= period_cycles {
            self.model_interrupt_cycle_accumulator %= period_cycles;
            self.model_interrupt_control.mark_periodic_pending();
        }
    }

    /// Loads a validated ROM image into machine state ROM storage.
    pub fn load_rom_image(&mut self, image: RomImage) -> Result<(), BackendError> {
        if image.len() > self.rom.len() {
            return Err(BackendError::RomTooLarge {
                provided: image.len(),
                capacity: self.rom.len(),
            });
        }

        self.rom.fill(0);
        self.rom[..image.len()].copy_from_slice(image.bytes());
        Ok(())
    }

    /// Loads ROM bytes after validating size constraints.
    pub fn load_rom_bytes(&mut self, bytes: &[u8]) -> Result<(), BackendError> {
        self.load_rom_image(RomImage::new(bytes.to_vec())?)
    }

    /// Reads one memory byte through mapped TI-89 regions.
    pub fn read_byte(&self, address: u32) -> Result<u8, BackendError> {
        let address = address & 0x00ff_ffff;

        if let Some(value) = self.read_model_interrupt_control_port(address) {
            return Ok(value);
        }
        if let Some(value) = self.read_programmable_timer_port(address) {
            return Ok(value);
        }
        if let Some(value) = self.read_ti89_boot_window_byte(address) {
            return Ok(value);
        }
        if let Some(value) = self.read_ti89_family_io_fallback(address) {
            return Ok(value);
        }

        match self.memory_map.region_for(address) {
            MemoryRegion::Rom => {
                let index = self
                    .resolve_rom_index(address)
                    .ok_or(BackendError::AddressOutOfRange(address))?;
                Ok(self.rom[index])
            }
            MemoryRegion::Ram => {
                let index = self
                    .resolve_ram_index(address)
                    .ok_or(BackendError::AddressOutOfRange(address))?;
                Ok(self.ram[index])
            }
            MemoryRegion::LcdRegisters => {
                let offset = address - self.memory_map.lcd_register_base;
                self.lcd
                    .read(offset, self.memory_map)
                    .or_else(|| self.read_model_lcd_alias(offset))
                    .ok_or(BackendError::AddressOutOfRange(address))
            }
            MemoryRegion::KeyboardRegisters => {
                let offset = address - self.memory_map.keyboard_register_base;
                self.keyboard
                    .read(offset)
                    .ok_or(BackendError::AddressOutOfRange(address))
            }
            MemoryRegion::InterruptRegisters => {
                let offset = address - self.memory_map.interrupt_register_base;
                self.interrupts
                    .read(offset)
                    .ok_or(BackendError::AddressOutOfRange(address))
            }
            MemoryRegion::Unmapped => Err(BackendError::AddressOutOfRange(address)),
        }
    }

    /// Writes one memory byte through mapped TI-89 regions.
    pub fn write_byte(&mut self, address: u32, value: u8) -> Result<(), BackendError> {
        let address = address & 0x00ff_ffff;

        if self.write_model_interrupt_control_port(address, value) {
            return Ok(());
        }
        if self.write_cpu_halt_port(address) {
            return Ok(());
        }
        if self.write_ti89_boot_window_remap_port(address, value) {
            return Ok(());
        }
        if self.write_programmable_timer_port(address, value) {
            return Ok(());
        }
        if self.write_ti89_family_io_fallback(address, value) {
            return Ok(());
        }
        if let Some(result) = self.write_ti89_boot_window_byte(address, value) {
            return result;
        }

        match self.memory_map.region_for(address) {
            MemoryRegion::Rom => Err(BackendError::ReadOnlyRegion(address)),
            MemoryRegion::Ram => {
                let index = self
                    .resolve_ram_index(address)
                    .ok_or(BackendError::AddressOutOfRange(address))?;
                self.write_ram_index(index, value);

                Ok(())
            }
            MemoryRegion::LcdRegisters => {
                let offset = address - self.memory_map.lcd_register_base;
                let previous_lcd = self.lcd;
                if !self.lcd.write(offset, value, self.memory_map)
                    && !self.write_model_lcd_alias(offset, value)
                {
                    return Err(BackendError::AddressOutOfRange(address));
                }

                if self.lcd != previous_lcd {
                    self.display_dirty = true;
                }
                Ok(())
            }
            MemoryRegion::KeyboardRegisters => {
                let offset = address - self.memory_map.keyboard_register_base;
                if !self.keyboard.write(offset, value) {
                    return Err(BackendError::AddressOutOfRange(address));
                }

                Ok(())
            }
            MemoryRegion::InterruptRegisters => {
                let offset = address - self.memory_map.interrupt_register_base;
                if !self.interrupts.write(offset, value) {
                    return Err(BackendError::AddressOutOfRange(address));
                }

                Ok(())
            }
            MemoryRegion::Unmapped => Err(BackendError::AddressOutOfRange(address)),
        }
    }

    fn framebuffer_len_bytes(&self) -> usize {
        usize::from(self.lcd.row_stride_bytes) * self.display.geometry().height
    }

    pub(super) fn refresh_display_from_vram(&mut self) {
        let width = self.display.geometry().width;
        let height = self.display.geometry().height;
        let bytes_per_row = usize::from(self.lcd.row_stride_bytes);

        for y in 0..height {
            for x in 0..width {
                let byte_index = y * bytes_per_row + (x / 8);
                let bit_index = 7 - (x % 8);
                let address = self
                    .lcd
                    .framebuffer_address
                    .saturating_add(byte_index as u32);
                let value = self
                    .read_ram_byte(address)
                    .map(|byte| {
                        if (byte >> bit_index) & 1 == 1 {
                            LCD_PIXEL_ON
                        } else {
                            LCD_PIXEL_OFF
                        }
                    })
                    .unwrap_or(LCD_PIXEL_OFF);
                let _ = self.display.set_pixel(x, y, value);
            }
        }
    }

    fn read_ram_byte(&self, address: u32) -> Option<u8> {
        let index = self.resolve_ram_index(address)?;
        self.ram.get(index).copied()
    }
}

impl M68kBus for MachineState {
    fn read8(&mut self, address: u32) -> Result<u8, BackendError> {
        match self.read_byte(address) {
            Ok(value) => Ok(value),
            Err(BackendError::AddressOutOfRange(addr)) if addr >= TIEMU_UNUSED_SPACE_BASE => {
                Ok(TIEMU_UNUSED_READ_VALUE)
            }
            Err(error) => Err(error),
        }
    }

    fn write8(&mut self, address: u32, value: u8) -> Result<(), BackendError> {
        match self.write_byte(address, value) {
            Ok(()) => Ok(()),
            Err(BackendError::AddressOutOfRange(addr)) if addr >= TIEMU_UNUSED_SPACE_BASE => {
                Ok(())
            }
            Err(error) => Err(error),
        }
    }

    fn take_autovector_interrupt(&mut self) -> Option<u8> {
        if let Some(level) = self.scaffold_interrupt_level()
            && self.model_interrupt_control.take_periodic_pending()
        {
            return Some(level);
        }

        self.interrupts.take_pending_autovector_interrupt()
    }

    fn requeue_autovector_interrupt(&mut self, level: u8) {
        if self.scaffold_interrupt_level() == Some(level & 0x07) {
            self.model_interrupt_control.mark_periodic_pending();
            return;
        }

        self.queue_autovector_interrupt(level);
    }
}
