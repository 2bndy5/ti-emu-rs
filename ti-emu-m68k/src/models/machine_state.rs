//! Internal machine state and bus mapping for TI models.
//!
//! Minimal-reset scope note:
//! - This module is intentionally retained because ROM loading, reset vectors,
//!   hardware update cadence, and snapshot round-trips all depend on this state.
//! - Even though this file still contains broader hardware behavior (timer,
//!   keyboard IRQ wiring, flash/RTC paths), those parts are currently kept to
//!   preserve snapshot format v1 and avoid destabilizing model memory maps.
//! - Future reduction work should happen behind explicit snapshot-version
//!   planning, rather than ad-hoc field removal.

use std::{
    collections::VecDeque,
    time::{Duration, SystemTime, UNIX_EPOCH},
};

use m68k_emu::{M68kBus, M68kBusError};

use super::{
    CalculatorModel,
    interrupts::{ModelInterruptRegisterProfile, state::MachineInterruptState},
    memory_map::TiMemoryMap,
    timer::ProgrammableTimer,
};
use crate::{
    BackendError, DisplayBuffer, InputMessage, KeyMask, MemoryRegion, RomImage,
    registers::{InterruptRegisters, KeyboardRegisters, LcdRegisters},
};

const TI89_BOOT_WINDOW_END: u32 = 0x0020_0000;
const CPU_HALT_PORT_OFFSET: u32 = 0x05;
const TI89_IO1_BASE: u32 = 0x0060_0000;
const TI89_IO1_END: u32 = 0x006f_ffff;
const TI89_IO2_BASE: u32 = 0x0070_0000;
const TI89_FAMILY_IO1_MASK: usize = 0x1f;
const TI89_IO2_SIZE: u32 = 0x20;
const TI89TI_IO2_SIZE: u32 = 0x100;
const IO1_PORT_BLOCK_SIZE: usize = 0x20;
const TIEMU_HW2_LCD_START_ADDRESS: u32 = 0x0000_4c00;
const TIMER_CONTROL_MASTER_DISABLE: u8 = 0x80;
const TIMER_CONTROL_AI3_ENABLE: u8 = 0x04;
const TIMER_CONTROL_TIMER_INCREMENT_ENABLE: u8 = 0x08;
const TIMER_CONTROL_OSC2_ENABLE: u8 = 0x02;
const TIMER_CONTROL_LCD_DMA_ENABLE: u8 = 0x01;
// TiEmu C reference (hw.c): timer_masks[4] = {0, 15, 127, 8191}.
const TIEMU_TIMER_PRESCALER_MASKS: [u32; 4] = [0, 15, 127, 8191];
const FLASH_CMD_CLEAR_STATUS: u8 = 0x50;
const FLASH_CMD_PROGRAM_SETUP_CONFIRM: u8 = 0x10;
const FLASH_CMD_BLOCK_ERASE_SETUP: u8 = 0x20;
const FLASH_CMD_BLOCK_ERASE_CONFIRM: u8 = 0xd0;
const FLASH_CMD_READ_RESET: u8 = 0xff;
const FLASH_CMD_READ_ID: u8 = 0x90;
const FLASH_PROGRAM_PHASE: u8 = 0x51;
const FLASH_BLOCK_ERASE_SIZE: usize = 64 * 1024;
const FLASH_WRITE_READY_BYTES: u8 = 2;
pub(super) const LCD_PIXEL_OFF: u8 = 0x00;
pub(super) const LCD_PIXEL_ON: u8 = 0xff;

/// Shared internal machine state used by calculator backends and bus adapters.
pub struct MachineState {
    pub(super) model: CalculatorModel,
    pub(super) memory_map: TiMemoryMap,
    pub(super) display: DisplayBuffer,
    pub(super) rom: Vec<u8>,
    pub(super) ram: Vec<u8>,
    pub(super) ti89_boot_window_remapped_to_rom: bool,
    pub(super) lcd: LcdRegisters,
    pub(super) programmable_timer: ProgrammableTimer,
    pub(super) keyboard: KeyboardRegisters,
    pub(super) interrupts: InterruptRegisters,
    pub(super) pending_input: VecDeque<InputMessage>,
    pub(super) active_keys: KeyMask,
    pub(super) display_dirty: bool,
    pub(super) interrupt_state: MachineInterruptState,
    pub(super) ti89ti_io3: [u8; 256],
    pub(super) hw3_rtc_base_seconds: u32,
    pub(super) hw3_rtc_base_16ths: u8,
    pub(super) hw3_rtc_reference_unix_ms: u64,
    pub(super) hw3_rtc_reference_valid: bool,
    pub(super) flash_write_phase: u8,
    pub(super) flash_write_ready: u8,
    pub(super) flash_ret_or: u8,
    pub(super) io1_ports: [u8; IO1_PORT_BLOCK_SIZE],
    pub(super) ti89_family_io1: [u8; 256],
    pub(super) ti89_family_io2: [u8; 256],
}

impl MachineState {
    /// Creates a zeroed machine state for the provided TI-family model.
    #[must_use]
    pub fn new(model: CalculatorModel) -> Self {
        let memory_map = TiMemoryMap::for_model(model);
        let model_spec = model.spec();

        let mut lcd = LcdRegisters::new(memory_map);
        lcd.row_stride_bytes = (model_spec.display_width.saturating_add(7) / 8) as u16;
        if !matches!(model, CalculatorModel::Ti92) {
            lcd.framebuffer_address = memory_map.ram_base + TIEMU_HW2_LCD_START_ADDRESS;
        }

        Self {
            model,
            memory_map,
            display: DisplayBuffer::new(model_spec.display_width, model_spec.display_height),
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
            interrupt_state: MachineInterruptState::new(
                ModelInterruptRegisterProfile::for_model(model).is_some(),
            ),
            ti89ti_io3: [0; 256],
            hw3_rtc_base_seconds: 0,
            hw3_rtc_base_16ths: 0,
            hw3_rtc_reference_unix_ms: 0,
            hw3_rtc_reference_valid: false,
            flash_write_phase: FLASH_CMD_CLEAR_STATUS,
            flash_write_ready: 0,
            flash_ret_or: 0,
            io1_ports: {
                let mut ports = [0; IO1_PORT_BLOCK_SIZE];
                // TiEmu initializes DBUS status with TX empty bit set.
                ports[0x0d] = 0x40;
                ports
            },
            ti89_family_io1: [0; 256],
            ti89_family_io2: [0; 256],
        }
    }

    const fn io1_port_bit_set(&self, offset: usize, bit: u8) -> bool {
        (self.io1_ports[offset] & (1_u8 << bit)) != 0
    }

    const fn low_memory_write_protection_enabled(&self) -> bool {
        // TiEmu: IO1 port 0x01 bit 2 enables vector-table write protection signaling.
        // In the current register map, port 0x01 shares storage with LCD contrast.
        (self.lcd.contrast & 0x04) != 0
    }

    fn should_signal_vector_write_protection(&self, address: u32) -> bool {
        address < 0x0000_0120 && self.low_memory_write_protection_enabled()
    }

    fn read_io1_port(&self, address: u32) -> Option<u8> {
        let offset = address.checked_sub(self.memory_map.lcd_register_base)? as usize;
        if offset >= IO1_PORT_BLOCK_SIZE {
            return None;
        }

        Some(self.io1_ports[offset])
    }

    fn write_io1_port(&mut self, address: u32, value: u8) -> bool {
        let Some(offset) = address.checked_sub(self.memory_map.lcd_register_base) else {
            return false;
        };
        if (offset as usize) >= IO1_PORT_BLOCK_SIZE {
            return false;
        }

        let index = offset as usize;
        match index {
            0x0c => {
                self.io1_ports[index] = value;
                // TiEmu: when link disable and direct-access are set, reset DBUS status.
                if self.io1_port_bit_set(0x0c, 6) && self.io1_port_bit_set(0x0c, 5) {
                    self.io1_ports[0x0d] = 0x40;
                }
            }
            0x0f => {
                self.io1_ports[index] = value;
                // Writing TX buffer makes it non-empty (clear STX-empty flag).
                self.io1_ports[0x0d] &= !(1_u8 << 6);
            }
            _ => {
                self.io1_ports[index] = value;
            }
        }

        true
    }

    const fn keyboard_interrupts_supported(&self) -> bool {
        true
    }

    const fn titanium_io3_supported(&self) -> bool {
        matches!(self.model, CalculatorModel::Ti89Ti)
    }

    fn hw3_rtc_now_unix_ms() -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap_or(Duration::ZERO)
            .as_millis() as u64
    }

    fn hw3_rtc_reload_from_load_registers(&mut self) {
        self.ti89ti_io3[0x45] = self.ti89ti_io3[0x44] & 0x0f;
        self.ti89ti_io3[0x46] = self.ti89ti_io3[0x40];
        self.ti89ti_io3[0x47] = self.ti89ti_io3[0x41];
        self.ti89ti_io3[0x48] = self.ti89ti_io3[0x42];
        self.ti89ti_io3[0x49] = self.ti89ti_io3[0x43];
        self.hw3_rtc_base_seconds = u32::from_be_bytes([
            self.ti89ti_io3[0x40],
            self.ti89ti_io3[0x41],
            self.ti89ti_io3[0x42],
            self.ti89ti_io3[0x43],
        ]);
        self.hw3_rtc_base_16ths = self.ti89ti_io3[0x44] & 0x0f;
        self.hw3_rtc_reference_unix_ms = Self::hw3_rtc_now_unix_ms();
        self.hw3_rtc_reference_valid = true;
    }

    fn current_hw3_rtc_counting_bytes(&self) -> [u8; 5] {
        if !self.titanium_io3_supported() || (self.ti89ti_io3[0x5f] & 0x01) == 0 {
            return [
                self.ti89ti_io3[0x45],
                self.ti89ti_io3[0x46],
                self.ti89ti_io3[0x47],
                self.ti89ti_io3[0x48],
                self.ti89ti_io3[0x49],
            ];
        }
        if !self.hw3_rtc_reference_valid {
            return [
                self.ti89ti_io3[0x44] & 0x0f,
                self.ti89ti_io3[0x40],
                self.ti89ti_io3[0x41],
                self.ti89ti_io3[0x42],
                self.ti89ti_io3[0x43],
            ];
        }

        let elapsed_ms = Self::hw3_rtc_now_unix_ms().saturating_sub(self.hw3_rtc_reference_unix_ms);
        let total_16ths =
            u64::from(self.hw3_rtc_base_16ths) + (elapsed_ms.saturating_mul(16) / 1000);
        let seconds = u64::from(self.hw3_rtc_base_seconds) + (total_16ths / 16);
        let seconds_bytes = (seconds as u32).to_be_bytes();

        [
            (total_16ths % 16) as u8,
            seconds_bytes[0],
            seconds_bytes[1],
            seconds_bytes[2],
            seconds_bytes[3],
        ]
    }

    fn read_ti89ti_io3_register(&self, address: u32) -> Option<u8> {
        if !self.titanium_io3_supported() {
            return None;
        }

        let offset = address.checked_sub(self.memory_map.io3_register_base)? as usize;
        if offset >= self.ti89ti_io3.len() {
            return None;
        }

        if matches!(offset, 0x45..=0x49) {
            return Some(self.current_hw3_rtc_counting_bytes()[offset - 0x45]);
        }

        Some(self.ti89ti_io3[offset])
    }

    fn write_ti89ti_io3_register(&mut self, address: u32, value: u8) -> bool {
        if !self.titanium_io3_supported() {
            return false;
        }

        let Some(offset) = address.checked_sub(self.memory_map.io3_register_base) else {
            return false;
        };
        if offset >= self.ti89ti_io3.len() as u32 {
            return false;
        }

        match offset {
            0x44 => {
                self.ti89ti_io3[0x44] = value & 0x0f;
                true
            }
            0x45..=0x49 => true,
            0x5f => {
                let control = (value & 0x03) | 0x80;
                self.ti89ti_io3[0x5f] = control;
                if (control & 0x01) == 0 {
                    self.ti89ti_io3[0x40] = 0;
                    self.ti89ti_io3[0x41] = 0;
                    self.ti89ti_io3[0x42] = 0;
                    self.ti89ti_io3[0x43] = 0;
                    self.ti89ti_io3[0x45] = 0;
                    self.ti89ti_io3[0x46] = 0;
                    self.ti89ti_io3[0x47] = 0;
                    self.ti89ti_io3[0x48] = 0;
                    self.ti89ti_io3[0x49] = 0;
                    self.hw3_rtc_base_seconds = 0;
                    self.hw3_rtc_base_16ths = 0;
                    self.hw3_rtc_reference_unix_ms = 0;
                    self.hw3_rtc_reference_valid = false;
                } else if (control & 0x02) == 0 {
                    self.hw3_rtc_reload_from_load_registers();
                }
                true
            }
            _ => {
                self.ti89ti_io3[offset as usize] = value;
                true
            }
        }
    }

    const fn timer_interrupts_master_disabled(&self) -> bool {
        (self.interrupt_state.timer_control & TIMER_CONTROL_MASTER_DISABLE) != 0
    }

    const fn ai3_enabled(&self) -> bool {
        (self.interrupt_state.timer_control & TIMER_CONTROL_AI3_ENABLE) != 0
    }

    const fn timer_increment_enabled(&self) -> bool {
        (self.interrupt_state.timer_control & TIMER_CONTROL_TIMER_INCREMENT_ENABLE) != 0
    }

    const fn timer_prescaler_bits(&self) -> u8 {
        (self.interrupt_state.timer_control >> 4) & 0x03
    }

    const fn timer_prescaler_mask(&self) -> u32 {
        TIEMU_TIMER_PRESCALER_MASKS[self.timer_prescaler_bits() as usize]
    }

    const fn osc2_enabled(&self) -> bool {
        (self.interrupt_state.timer_control & TIMER_CONTROL_OSC2_ENABLE) != 0
    }

    const fn lcd_dma_enabled(&self) -> bool {
        (self.interrupt_state.timer_control & TIMER_CONTROL_LCD_DMA_ENABLE) != 0
    }

    fn ti89_family_uses_broad_io(&self) -> bool {
        matches!(self.model, CalculatorModel::Ti89 | CalculatorModel::Ti89Ti)
    }

    const fn flash_supported(&self) -> bool {
        matches!(
            self.model,
            CalculatorModel::Ti89
                | CalculatorModel::Ti89Ti
                | CalculatorModel::Ti92Plus
                | CalculatorModel::TiV200
        )
    }

    const fn flash_manufacturer_code(&self) -> u8 {
        if matches!(
            self.model,
            CalculatorModel::Ti89Ti | CalculatorModel::TiV200
        ) {
            0xb0
        } else {
            0x89
        }
    }

    fn read_flash_rom_index(&self, rom_index: usize) -> u8 {
        if self.flash_write_phase == FLASH_CMD_READ_ID {
            return match rom_index & 0xffff {
                0 => self.flash_manufacturer_code(),
                1 => 0x00,
                2 => 0xb5,
                3 => 0x00,
                _ => 0xff,
            };
        }

        self.rom[rom_index] | self.flash_ret_or
    }

    fn write_flash_rom_index(&mut self, rom_index: usize, value: u8) {
        if self.flash_write_ready > 0 {
            self.rom[rom_index] &= value;
            self.flash_write_ready -= 1;
            self.flash_ret_or = 0xff;
            return;
        }

        match value {
            FLASH_CMD_CLEAR_STATUS => {
                self.flash_write_phase = FLASH_CMD_CLEAR_STATUS;
            }
            FLASH_CMD_PROGRAM_SETUP_CONFIRM => {
                if self.flash_write_phase == FLASH_CMD_CLEAR_STATUS {
                    self.flash_write_phase = FLASH_PROGRAM_PHASE;
                } else if self.flash_write_phase == FLASH_PROGRAM_PHASE {
                    self.flash_write_ready = FLASH_WRITE_READY_BYTES;
                    self.flash_write_phase = FLASH_CMD_CLEAR_STATUS;
                }
            }
            FLASH_CMD_BLOCK_ERASE_SETUP => {
                if self.flash_write_phase == FLASH_CMD_CLEAR_STATUS {
                    self.flash_write_phase = FLASH_CMD_BLOCK_ERASE_SETUP;
                }
            }
            FLASH_CMD_BLOCK_ERASE_CONFIRM => {
                if self.flash_write_phase == FLASH_CMD_BLOCK_ERASE_SETUP {
                    self.flash_write_phase = FLASH_CMD_BLOCK_ERASE_CONFIRM;
                    self.flash_ret_or = 0xff;

                    let block_start = rom_index & !(FLASH_BLOCK_ERASE_SIZE - 1);
                    let block_end = block_start
                        .saturating_add(FLASH_BLOCK_ERASE_SIZE)
                        .min(self.rom.len());
                    self.rom[block_start..block_end].fill(0xff);
                }
            }
            FLASH_CMD_READ_RESET => {
                if self.flash_write_phase == FLASH_CMD_CLEAR_STATUS
                    || self.flash_write_phase == FLASH_CMD_READ_ID
                {
                    self.flash_write_ready = 0;
                    self.flash_ret_or = 0;
                    self.flash_write_phase = FLASH_CMD_CLEAR_STATUS;
                }
            }
            FLASH_CMD_READ_ID => {
                self.flash_write_phase = FLASH_CMD_READ_ID;
            }
            _ => {}
        }
    }

    fn read_ti89_family_io_fallback(&self, address: u32) -> Option<u8> {
        if !self.ti89_family_uses_broad_io() {
            return None;
        }

        // TiEmu mem89/mem89tm: IO1 is ghosted across 0x600000-0x6fffff with 32-byte aliasing.
        if (TI89_IO1_BASE..=TI89_IO1_END).contains(&address) {
            let index = (address as usize) & TI89_FAMILY_IO1_MASK;
            return Some(self.ti89_family_io1[index]);
        }

        // TiEmu: IO2 is non-ghosted and model-sized.
        let io2_size = match self.model {
            CalculatorModel::Ti89 => TI89_IO2_SIZE,
            CalculatorModel::Ti89Ti => TI89TI_IO2_SIZE,
            CalculatorModel::Ti92 | CalculatorModel::Ti92Plus | CalculatorModel::TiV200 => 0,
        };
        if (TI89_IO2_BASE..TI89_IO2_BASE.saturating_add(io2_size)).contains(&address) {
            let index = (address - TI89_IO2_BASE) as usize;
            return Some(self.ti89_family_io2[index]);
        }

        None
    }

    fn write_ti89_family_io_fallback(&mut self, address: u32, value: u8) -> bool {
        if !self.ti89_family_uses_broad_io() {
            return false;
        }

        // TiEmu mem89/mem89tm: IO1 is ghosted across 0x600000-0x6fffff with 32-byte aliasing.
        if (TI89_IO1_BASE..=TI89_IO1_END).contains(&address) {
            let index = (address as usize) & TI89_FAMILY_IO1_MASK;
            self.ti89_family_io1[index] = value;
            return true;
        }

        // TiEmu: IO2 is non-ghosted and model-sized.
        let io2_size = match self.model {
            CalculatorModel::Ti89 => TI89_IO2_SIZE,
            CalculatorModel::Ti89Ti => TI89TI_IO2_SIZE,
            CalculatorModel::Ti92 | CalculatorModel::Ti92Plus | CalculatorModel::TiV200 => 0,
        };
        if (TI89_IO2_BASE..TI89_IO2_BASE.saturating_add(io2_size)).contains(&address) {
            let index = (address - TI89_IO2_BASE) as usize;
            self.ti89_family_io2[index] = value;
            return true;
        }

        false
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
            CalculatorModel::Ti92 | CalculatorModel::Ti92Plus | CalculatorModel::TiV200 => {
                self.lcd.read_ti92_alias(offset)
            }
            CalculatorModel::Ti89 | CalculatorModel::Ti89Ti => None,
        }
    }

    fn write_model_lcd_alias(&mut self, offset: u32, value: u8) -> bool {
        match self.model {
            CalculatorModel::Ti92 | CalculatorModel::Ti92Plus | CalculatorModel::TiV200 => {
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
    fn hw_update_period_cycles(&self) -> u64 {
        self.model.hw_update_period_cycles()
    }

    const fn hw2_family_ai3_gate(&self) -> bool {
        matches!(
            self.model,
            CalculatorModel::Ti89
                | CalculatorModel::Ti89Ti
                | CalculatorModel::Ti92Plus
                | CalculatorModel::TiV200
        )
    }

    fn read_programmable_timer_port(&self, address: u32) -> Option<u8> {
        let offset = address.checked_sub(self.memory_map.lcd_register_base)?;

        if offset == 0x15 {
            return Some(self.interrupt_state.timer_control);
        }

        self.programmable_timer.read(offset)
    }

    fn write_cpu_halt_port(&mut self, address: u32) -> bool {
        let Some(offset) = address.checked_sub(self.memory_map.lcd_register_base) else {
            return false;
        };

        if offset != CPU_HALT_PORT_OFFSET {
            return false;
        }

        // TIEmu: writing to port 0x05 halts OSC1/CPU until a wake interrupt.
        self.interrupt_state.cpu_halted = true;
        true
    }

    pub(super) fn should_wake_halted_cpu(&self, cpu_interrupt_mask: u8) -> bool {
        // ON/AI6 should always wake a halted CPU regardless of SR mask.
        if self.interrupt_state.keyboard_ai6_pending {
            return true;
        }

        // Non-ON keyboard IRQ is AI2 and follows normal interrupt mask semantics.
        if self.interrupt_state.keyboard_ai2_pending || self.interrupt_state.keyboard_ai6_pending {
            return 2 > cpu_interrupt_mask;
        }

        let pending = self.interrupts.highest_pending_autovector_level();
        if pending == 0 {
            return false;
        }

        // AI1..AI5 wake only when not masked; retain legacy wake behavior for
        // cores that do not expose SR mask by treating mask as 0.
        if pending <= 5 {
            return pending > cpu_interrupt_mask;
        }

        // Level 6 from register-backed sources follows normal IRQ mask behavior.
        pending > cpu_interrupt_mask
    }

    pub(super) fn clear_cpu_halted(&mut self) {
        self.interrupt_state.cpu_halted = false;
    }

    fn current_non_on_key_pressed(&self) -> bool {
        self.keyboard
            .pressed_columns_by_row
            .iter()
            .any(|&row| row != 0)
    }

    fn poll_keyboard_interrupts(&mut self) {
        if !self.keyboard_interrupts_supported() {
            return;
        }

        let non_on_pressed = self.current_non_on_key_pressed();
        let on_pressed = self.keyboard.on_key_pressed;

        if non_on_pressed && !self.interrupt_state.keyboard_non_on_pressed_last_scan {
            self.interrupt_state.keyboard_ai2_pending = true;
        }
        if on_pressed && !self.interrupt_state.keyboard_on_pressed_last_scan {
            self.interrupt_state.keyboard_ai6_pending = true;
        }

        self.interrupt_state.keyboard_non_on_pressed_last_scan = non_on_pressed;
        self.interrupt_state.keyboard_on_pressed_last_scan = on_pressed;
    }

    fn acknowledge_keyboard_interrupt(&mut self, offset: u32) -> bool {
        if !self.keyboard_interrupts_supported() {
            return false;
        }

        match offset {
            0x02 => {
                self.interrupt_state.keyboard_ai6_pending = false;
                true
            }
            0x03 => {
                self.interrupt_state.keyboard_ai2_pending = false;
                true
            }
            _ => false,
        }
    }

    fn write_programmable_timer_port(&mut self, address: u32, value: u8) -> bool {
        let Some(offset) = address.checked_sub(self.memory_map.lcd_register_base) else {
            return false;
        };

        if offset == 0x15 {
            let previous_lcd_dma_enabled = self.lcd_dma_enabled();
            self.interrupt_state.timer_control = value;
            if previous_lcd_dma_enabled != self.lcd_dma_enabled() {
                self.display_dirty = true;
            }
            return true;
        }

        self.programmable_timer.write(offset, value)
    }

    fn read_ti89_boot_window_byte(&self, address: u32) -> Option<u8> {
        if address >= TI89_BOOT_WINDOW_END {
            return None;
        }

        if self.ti89_boot_window_remapped_to_rom {
            let index = (address as usize) % self.rom.len();
            return Some(self.read_flash_rom_index(index));
        }

        match self.model {
            CalculatorModel::Ti89 | CalculatorModel::Ti89Ti => {
                let index = self.resolve_ti89_family_ram_index(address)?;
                self.ram.get(index).copied()
            }
            CalculatorModel::Ti92 | CalculatorModel::Ti92Plus | CalculatorModel::TiV200 => {
                let index = self.resolve_ram_index(address)?;
                self.ram.get(index).copied()
            }
        }
    }

    fn write_ti89_boot_window_byte(
        &mut self,
        address: u32,
        value: u8,
    ) -> Option<Result<(), M68kBusError>> {
        if address >= TI89_BOOT_WINDOW_END {
            return None;
        }

        if self.ti89_boot_window_remapped_to_rom {
            if matches!(self.model, CalculatorModel::Ti92) {
                let index = (address as usize) % self.rom.len();
                self.rom[index] = value;
                return Some(Ok(()));
            }

            if !self.flash_supported() {
                return Some(Err(M68kBusError::ReadOnlyRegion(address)));
            }

            let index = (address as usize) % self.rom.len();
            self.write_flash_rom_index(index, value);
            return Some(Ok(()));
        }

        match self.model {
            CalculatorModel::Ti89 | CalculatorModel::Ti89Ti => {
                let index = self.resolve_ti89_family_ram_index(address)?;
                self.write_ram_index(index, value);
                Some(Ok(()))
            }
            CalculatorModel::Ti92 | CalculatorModel::Ti92Plus | CalculatorModel::TiV200 => {
                let index = self.resolve_ram_index(address)?;
                self.write_ram_index(index, value);
                Some(Ok(()))
            }
        }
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
            CalculatorModel::Ti89 | CalculatorModel::Ti92Plus | CalculatorModel::TiV200 => {
                self.resolve_ti89_family_ram_index(address)
            }
            CalculatorModel::Ti92 => self
                .memory_map
                .region_for(address)
                .eq(&MemoryRegion::Ram)
                .then_some((address as usize) % self.ram.len()),
            CalculatorModel::Ti89Ti => self.resolve_ti89t_ram_index(address),
        }
    }

    fn resolve_rom_index(&self, address: u32) -> Option<usize> {
        match self.model {
            CalculatorModel::Ti89 | CalculatorModel::Ti92Plus | CalculatorModel::TiV200 => {
                self.resolve_ti89_family_rom_index(address)
            }
            CalculatorModel::Ti92 => {
                if !(self.memory_map.rom_base..self.memory_map.rom_base + self.memory_map.rom_size)
                    .contains(&address)
                {
                    return None;
                }

                Some((address - self.memory_map.rom_base) as usize)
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
        self.interrupts.queue_pending_autovector_level(level);
    }

    fn read_model_interrupt_control_port(&self, address: u32) -> Option<u8> {
        let profile = self.model_interrupt_profile()?;
        let offset = address.checked_sub(self.memory_map.interrupt_register_base)?;

        match offset {
            _ if offset == profile.control_offset => {
                Some(self.interrupt_state.model_interrupt_control.status())
            }
            _ if offset == profile.status_offset => {
                Some(self.interrupt_state.model_interrupt_control.status() & profile.pending_mask)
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
            self.interrupt_state
                .model_interrupt_control
                .write_control(value);
            self.interrupt_state.model_interrupt_cycle_accumulator = 0;
            if !self
                .interrupt_state
                .model_interrupt_control
                .periodic_enabled()
            {
                self.interrupts.clear_pending_autovector_levels();
            }
            return true;
        }

        if offset == profile.status_offset {
            if (value & profile.pending_mask) != 0 {
                self.interrupt_state
                    .model_interrupt_control
                    .clear_periodic_pending();
            }
            return true;
        }

        false
    }

    pub(super) fn schedule_model_interrupts(&mut self, elapsed_cycles: u32, _cpu_clock_hz: u32) {
        let osc2_enabled = self.osc2_enabled();
        let ai3_enabled = self.ai3_enabled();
        let timer_increment_enabled = self.timer_increment_enabled();
        let timer_interrupts_master_disabled = self.timer_interrupts_master_disabled();
        let timer_prescaler_mask = self.timer_prescaler_mask();

        // Update hardware counter for AI1/AI3 interrupt generation
        // This mimics TIEmu's hw_update() mechanism
        self.interrupt_state.hw_update_cycle_accumulator = self
            .interrupt_state
            .hw_update_cycle_accumulator
            .saturating_add(u64::from(elapsed_cycles));

        let hw_update_period = self.hw_update_period_cycles();

        while self.interrupt_state.hw_update_cycle_accumulator >= hw_update_period {
            self.interrupt_state.hw_update_cycle_accumulator -= hw_update_period;
            self.interrupt_state.hw_update_counter =
                self.interrupt_state.hw_update_counter.wrapping_add(1);

            if osc2_enabled
                && !timer_interrupts_master_disabled
                && (self.interrupt_state.hw_update_counter & 63) == 0
            {
                self.queue_autovector_interrupt(1);
            }

            if (osc2_enabled || self.hw2_family_ai3_gate())
                && ai3_enabled
                && !timer_interrupts_master_disabled
                && (self.interrupt_state.hw_update_counter & 16383) == 0
            {
                self.queue_autovector_interrupt(3);
            }

            if osc2_enabled
                && timer_increment_enabled
                && (self.interrupt_state.hw_update_counter & timer_prescaler_mask) == 0
            {
                let timer_events = self.programmable_timer.advance_hardware_tick();
                if timer_events.auto_interrupt_5 && !timer_interrupts_master_disabled {
                    self.queue_autovector_interrupt(5);
                }
            }

            if (self.interrupt_state.hw_update_counter & 127) == 0 {
                self.poll_keyboard_interrupts();
            }

            // TiEmu AI4: DBUS-triggered interrupt based on IO1 0x0c enable bits
            // and IO1 0x0d status bits when link is enabled.
            let link_disabled = self.io1_port_bit_set(0x0c, 6);
            if !link_disabled {
                let ai4_error = self.io1_port_bit_set(0x0c, 3) && self.io1_port_bit_set(0x0d, 7);
                let ai4_activity = self.io1_port_bit_set(0x0c, 2) && self.io1_port_bit_set(0x0d, 3);
                let ai4_tx_empty = self.io1_port_bit_set(0x0c, 1) && self.io1_port_bit_set(0x0d, 6);
                let ai4_rx_full = self.io1_port_bit_set(0x0c, 0) && self.io1_port_bit_set(0x0d, 5);
                if ai4_error || ai4_activity || ai4_tx_empty || ai4_rx_full {
                    self.queue_autovector_interrupt(4);
                }
            }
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
    pub fn read_byte(&self, address: u32) -> Result<u8, M68kBusError> {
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

        match self.memory_map.region_for(address) {
            MemoryRegion::Rom => {
                let index = self
                    .resolve_rom_index(address)
                    .ok_or(M68kBusError::AddressOutOfRange(address))?;
                Ok(self.read_flash_rom_index(index))
            }
            MemoryRegion::Ram => {
                let index = self
                    .resolve_ram_index(address)
                    .ok_or(M68kBusError::AddressOutOfRange(address))?;
                Ok(self.ram[index])
            }
            MemoryRegion::LcdRegisters => {
                let offset = address - self.memory_map.lcd_register_base;
                self.lcd
                    .read(offset, self.memory_map)
                    .or_else(|| self.read_model_lcd_alias(offset))
                    .or_else(|| self.read_io1_port(address))
                    .or_else(|| self.read_ti89_family_io_fallback(address))
                    .ok_or(M68kBusError::AddressOutOfRange(address))
            }
            MemoryRegion::KeyboardRegisters => {
                let offset = address - self.memory_map.keyboard_register_base;
                self.keyboard
                    .read(offset)
                    .or_else(|| self.read_ti89_family_io_fallback(address))
                    .ok_or(M68kBusError::AddressOutOfRange(address))
            }
            MemoryRegion::InterruptRegisters => {
                let offset = address - self.memory_map.interrupt_register_base;
                self.interrupts
                    .read(offset)
                    .or_else(|| self.read_ti89_family_io_fallback(address))
                    .ok_or(M68kBusError::AddressOutOfRange(address))
            }
            MemoryRegion::Io3Registers => self
                .read_ti89ti_io3_register(address)
                .ok_or(M68kBusError::AddressOutOfRange(address)),
            MemoryRegion::Unmapped => self
                .read_ti89_family_io_fallback(address)
                .ok_or(M68kBusError::AddressOutOfRange(address)),
        }
    }

    /// Writes one memory byte through mapped TI-89 regions.
    pub fn write_byte(&mut self, address: u32, value: u8) -> Result<(), M68kBusError> {
        let address = address & 0x00ff_ffff;

        if self.should_signal_vector_write_protection(address) {
            self.queue_autovector_interrupt(7);
        }

        if self.write_model_interrupt_control_port(address, value) {
            return Ok(());
        }
        if self.write_cpu_halt_port(address) {
            return Ok(());
        }
        if self.write_programmable_timer_port(address, value) {
            return Ok(());
        }
        if let Some(result) = self.write_ti89_boot_window_byte(address, value) {
            return result;
        }

        match self.memory_map.region_for(address) {
            MemoryRegion::Rom => {
                if !self.flash_supported() && !matches!(self.model, CalculatorModel::Ti92) {
                    return Err(M68kBusError::ReadOnlyRegion(address));
                }

                let index = self
                    .resolve_rom_index(address)
                    .ok_or(M68kBusError::AddressOutOfRange(address))?;
                if matches!(self.model, CalculatorModel::Ti92) {
                    self.rom[index] = value;
                } else {
                    self.write_flash_rom_index(index, value);
                }
                Ok(())
            }
            MemoryRegion::Ram => {
                let index = self
                    .resolve_ram_index(address)
                    .ok_or(M68kBusError::AddressOutOfRange(address))?;
                self.write_ram_index(index, value);

                Ok(())
            }
            MemoryRegion::LcdRegisters => {
                let offset = address - self.memory_map.lcd_register_base;
                let previous_lcd = self.lcd;
                if !self.lcd.write(offset, value, self.memory_map)
                    && !self.write_model_lcd_alias(offset, value)
                    && !self.write_io1_port(address, value)
                    && !self.write_ti89_family_io_fallback(address, value)
                {
                    return Err(M68kBusError::AddressOutOfRange(address));
                }

                if self.lcd != previous_lcd {
                    self.display_dirty = true;
                }
                Ok(())
            }
            MemoryRegion::KeyboardRegisters => {
                let offset = address - self.memory_map.keyboard_register_base;
                if !self.keyboard.write(offset, value)
                    && !self.acknowledge_keyboard_interrupt(offset)
                    && !self.write_ti89_family_io_fallback(address, value)
                {
                    return Err(M68kBusError::AddressOutOfRange(address));
                }

                Ok(())
            }
            MemoryRegion::InterruptRegisters => {
                let offset = address - self.memory_map.interrupt_register_base;
                if !self.interrupts.write(offset, value)
                    && !self.write_ti89_family_io_fallback(address, value)
                {
                    return Err(M68kBusError::AddressOutOfRange(address));
                }

                Ok(())
            }
            MemoryRegion::Io3Registers => {
                if self.write_ti89ti_io3_register(address, value) {
                    Ok(())
                } else {
                    Err(M68kBusError::AddressOutOfRange(address))
                }
            }
            MemoryRegion::Unmapped => {
                if self.write_ti89_family_io_fallback(address, value) {
                    Ok(())
                } else {
                    Err(M68kBusError::AddressOutOfRange(address))
                }
            }
        }
    }

    fn framebuffer_len_bytes(&self) -> usize {
        usize::from(self.lcd.row_stride_bytes) * self.display.geometry().height
    }

    pub(super) fn refresh_display_from_vram(&mut self) {
        if !self.lcd_dma_enabled() {
            self.display.clear(LCD_PIXEL_OFF);
            return;
        }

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
    fn read_8(&self, addr: u32) -> Result<u8, M68kBusError> {
        self.read_byte(addr)
    }

    fn read_16(&self, addr: u32) -> Result<u16, M68kBusError> {
        let mut result = 0u16;
        for i in 0..2 {
            let byte = self.read_8(addr.wrapping_add(i))?;
            result = (result << 8) | (byte as u16);
        }
        Ok(result)
    }

    fn read_32(&self, addr: u32) -> Result<u32, M68kBusError> {
        let mut result = 0u32;
        for i in 0..4 {
            let byte = self.read_8(addr.wrapping_add(i))?;
            result = (result << 8) | (byte as u32);
        }
        Ok(result)
    }

    fn write_8(&mut self, addr: u32, value: u8) -> Result<(), M68kBusError> {
        self.write_byte(addr, value)
    }

    fn write_16(&mut self, addr: u32, value: u16) -> Result<(), M68kBusError> {
        let [b0, b1] = value.to_be_bytes();
        for (i, &b) in [b0, b1].iter().enumerate() {
            let address = addr.wrapping_add(i as u32);
            self.write_byte(address, b)
                .map_err(|_e| M68kBusError::WriteError(address))?;
        }
        Ok(())
    }

    fn write_32(&mut self, addr: u32, value: u32) -> Result<(), M68kBusError> {
        let [b0, b1, b2, b3] = value.to_be_bytes();
        for (i, &b) in [b0, b1, b2, b3].iter().enumerate() {
            let address = addr.wrapping_add(i as u32);
            self.write_byte(address, b)
                .map_err(|_e| M68kBusError::WriteError(address))?;
        }
        Ok(())
    }
}
