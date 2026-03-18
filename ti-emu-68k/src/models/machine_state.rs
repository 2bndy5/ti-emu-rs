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
const TI89_ROM_WINDOW_BASE: u32 = 0x0020_0000;
const TI89_ROM_WINDOW_END: u32 = 0x0040_0000;
const TI89_BOOT_WINDOW_REMAP_HIGH_OFFSET: u32 = 0x04;
const TI89_BOOT_WINDOW_REMAP_LOW_OFFSET: u32 = 0x05;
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
            ti89_boot_window_remapped_to_rom: matches!(
                model,
                CalculatorModel::Ti89 | CalculatorModel::Ti89Ti
            ),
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
        }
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

    fn read_programmable_timer_port(&self, address: u32) -> Option<u8> {
        let offset = address.checked_sub(self.memory_map.lcd_register_base)?;
        self.programmable_timer.read(offset)
    }

    fn write_ti89_boot_window_remap_port(&mut self, address: u32, value: u8) -> bool {
        if !matches!(self.model, CalculatorModel::Ti89 | CalculatorModel::Ti89Ti) {
            return false;
        }

        let Some(offset) = address.checked_sub(self.memory_map.lcd_register_base) else {
            return false;
        };

        match offset {
            TI89_BOOT_WINDOW_REMAP_HIGH_OFFSET => true,
            TI89_BOOT_WINDOW_REMAP_LOW_OFFSET => {
                self.ti89_boot_window_remapped_to_rom = (value & 0x08) != 0;
                true
            }
            _ => false,
        }
    }

    fn write_programmable_timer_port(&mut self, address: u32, value: u8) -> bool {
        let Some(offset) = address.checked_sub(self.memory_map.lcd_register_base) else {
            return false;
        };

        self.programmable_timer.write(offset, value)
    }

    fn read_ti89_boot_window_byte(&self, address: u32) -> Option<u8> {
        if !matches!(self.model, CalculatorModel::Ti89 | CalculatorModel::Ti89Ti) {
            return None;
        }

        if address < TI89_BOOT_WINDOW_END {
            if self.ti89_boot_window_remapped_to_rom {
                return self.rom.get(address as usize).copied();
            }

            let index = (address as usize) % self.ram.len();
            return self.ram.get(index).copied();
        }

        if self.model == CalculatorModel::Ti89
            && (TI89_ROM_WINDOW_BASE..TI89_ROM_WINDOW_END).contains(&address)
        {
            let index = (address - TI89_ROM_WINDOW_BASE) as usize;
            return self.rom.get(index).copied();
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

            let index = (address as usize) % self.ram.len();
            self.write_ram_index(index, value);
            return Some(Ok(()));
        }

        if self.model == CalculatorModel::Ti89
            && (TI89_ROM_WINDOW_BASE..TI89_ROM_WINDOW_END).contains(&address)
        {
            return Some(Err(BackendError::ReadOnlyRegion(address)));
        }

        None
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
        if let Some(value) = self.read_model_interrupt_control_port(address) {
            return Ok(value);
        }
        if let Some(value) = self.read_programmable_timer_port(address) {
            return Ok(value);
        }
        if let Some(value) = self.read_ti89_boot_window_byte(address) {
            return Ok(value);
        }

        match self.memory_map.region_for(address) {
            MemoryRegion::Rom => {
                let index = (address - self.memory_map.rom_base) as usize;
                Ok(self.rom[index])
            }
            MemoryRegion::Ram => {
                let index = (address - self.memory_map.ram_base) as usize;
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
        if self.write_model_interrupt_control_port(address, value) {
            return Ok(());
        }
        if self.write_ti89_boot_window_remap_port(address, value) {
            return Ok(());
        }
        if self.write_programmable_timer_port(address, value) {
            return Ok(());
        }
        if let Some(result) = self.write_ti89_boot_window_byte(address, value) {
            return result;
        }

        match self.memory_map.region_for(address) {
            MemoryRegion::Rom => Err(BackendError::ReadOnlyRegion(address)),
            MemoryRegion::Ram => {
                let index = (address - self.memory_map.ram_base) as usize;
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
        if self.memory_map.region_for(address) != MemoryRegion::Ram {
            return None;
        }

        let index = (address - self.memory_map.ram_base) as usize;
        self.ram.get(index).copied()
    }
}

impl M68kBus for MachineState {
    fn read8(&mut self, address: u32) -> Result<u8, BackendError> {
        self.read_byte(address)
    }

    fn write8(&mut self, address: u32, value: u8) -> Result<(), BackendError> {
        self.write_byte(address, value)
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
