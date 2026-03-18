use crate::EmulationBackend;
use crate::cpu68k::NullM68kCore;

use super::{EmulationTiming, ModelBackend, machine_state::LCD_PIXEL_ON};

use crate::{
    BackendError, CalculatorModel, InputMessage, KeyMask, M68k, M68kBus, M68kCore, M68kDebugEvent,
    M68kDebugProbe, RomImage, TiMemoryMap,
};
use std::sync::{Arc, Mutex};

struct CountingCore {
    calls: Arc<Mutex<u32>>,
}

impl M68kCore for CountingCore {
    fn reset(&mut self, _bus: &mut dyn M68kBus) -> Result<(), BackendError> {
        Ok(())
    }

    fn execute_cycles(
        &mut self,
        _bus: &mut dyn M68kBus,
        cycle_budget: u32,
    ) -> Result<u32, BackendError> {
        let mut calls = self.calls.lock().expect("counting core calls lock");
        *calls += 1;
        Ok(cycle_budget)
    }
}

struct RamPokeCore {
    address: u32,
    value: u8,
}

struct ReadProbeCore {
    address: u32,
    value: Arc<Mutex<Option<u8>>>,
}

struct RecordingCpuProbe {
    events: Arc<Mutex<Vec<M68kDebugEvent>>>,
}

impl M68kDebugProbe for RecordingCpuProbe {
    fn on_event(&mut self, event: &M68kDebugEvent) {
        self.events.lock().expect("probe events lock").push(*event);
    }
}

impl M68kCore for RamPokeCore {
    fn reset(&mut self, _bus: &mut dyn M68kBus) -> Result<(), BackendError> {
        Ok(())
    }

    fn execute_cycles(
        &mut self,
        bus: &mut dyn M68kBus,
        cycle_budget: u32,
    ) -> Result<u32, BackendError> {
        bus.write8(self.address, self.value)?;
        Ok(cycle_budget)
    }
}

impl M68kCore for ReadProbeCore {
    fn reset(&mut self, _bus: &mut dyn M68kBus) -> Result<(), BackendError> {
        Ok(())
    }

    fn execute_cycles(
        &mut self,
        bus: &mut dyn M68kBus,
        cycle_budget: u32,
    ) -> Result<u32, BackendError> {
        let read = bus.read8(self.address)?;
        *self.value.lock().expect("read probe value lock") = Some(read);
        Ok(cycle_budget)
    }
}

fn write_be_u32(buffer: &mut [u8], offset: usize, value: u32) {
    buffer[offset] = ((value >> 24) & 0xff) as u8;
    buffer[offset + 1] = ((value >> 16) & 0xff) as u8;
    buffer[offset + 2] = ((value >> 8) & 0xff) as u8;
    buffer[offset + 3] = (value & 0xff) as u8;
}

#[test]
fn loads_rom_and_exposes_bytes_through_map() {
    let mut backend = ModelBackend::new();
    let map = backend.memory_map();

    backend
        .load_rom_image(RomImage::new(vec![0x12, 0x34, 0x56]).unwrap())
        .unwrap();

    assert_eq!(backend.read_byte(map.rom_base).unwrap(), 0x12);
    assert_eq!(backend.read_byte(map.rom_base + 1).unwrap(), 0x34);
    assert_eq!(backend.read_byte(map.rom_base + 2).unwrap(), 0x56);
}

#[test]
fn rejects_oversized_rom_images() {
    let mut backend = ModelBackend::new();
    let rom = vec![0; (2 * 1024 * 1024) + 1];

    let err = backend
        .load_rom_image(RomImage::new(rom).unwrap())
        .unwrap_err();
    assert_eq!(
        err,
        BackendError::RomTooLarge {
            provided: (2 * 1024 * 1024) + 1,
            capacity: 2 * 1024 * 1024,
        }
    );
}

#[test]
fn writes_ram_through_memory_map() {
    let mut backend = ModelBackend::new();
    let address = backend.memory_map().ram_base + 0x10;

    backend.write_byte(address, 0xaa).unwrap();

    assert_eq!(backend.read_byte(address).unwrap(), 0xaa);
}

#[test]
fn ti89_flash_program_sequence_updates_rom_bytes() {
    let mut backend = ModelBackend::with_model(CalculatorModel::Ti89);
    let map = backend.memory_map();
    let target = map.rom_base + 0x0123;

    backend
        .load_rom_bytes(&vec![0xff; map.rom_size as usize])
        .unwrap();

    backend.write_byte(target, 0x10).unwrap();
    backend.write_byte(target, 0x10).unwrap();
    backend.write_byte(target, 0xaa).unwrap();
    backend.write_byte(target + 1, 0x55).unwrap();

    backend.write_byte(target, 0x50).unwrap();
    backend.write_byte(target, 0xff).unwrap();

    assert_eq!(backend.read_byte(target).unwrap(), 0xaa);
    assert_eq!(backend.read_byte(target + 1).unwrap(), 0x55);

    backend.write_byte(target, 0x10).unwrap();
    backend.write_byte(target, 0x10).unwrap();
    backend.write_byte(target, 0xf0).unwrap();
    backend.write_byte(target + 1, 0xff).unwrap();

    backend.write_byte(target, 0x50).unwrap();
    backend.write_byte(target, 0xff).unwrap();

    assert_eq!(backend.read_byte(target).unwrap(), 0xa0);
    assert_eq!(backend.read_byte(target + 1).unwrap(), 0x55);
}

#[test]
fn ti89ti_flash_identifier_mode_reports_expected_codes() {
    let mut backend = ModelBackend::with_model(CalculatorModel::Ti89Ti);
    let map = backend.memory_map();

    let mut rom = vec![0xff; map.rom_size as usize];
    rom[0] = 0x3c;
    backend.load_rom_bytes(&rom).unwrap();

    backend.write_byte(map.rom_base, 0x90).unwrap();

    assert_eq!(backend.read_byte(map.rom_base).unwrap(), 0xb0);
    assert_eq!(backend.read_byte(map.rom_base + 1).unwrap(), 0x00);
    assert_eq!(backend.read_byte(map.rom_base + 2).unwrap(), 0xb5);
    assert_eq!(backend.read_byte(map.rom_base + 3).unwrap(), 0x00);

    backend.write_byte(map.rom_base, 0x50).unwrap();
    backend.write_byte(map.rom_base, 0xff).unwrap();

    assert_eq!(backend.read_byte(map.rom_base).unwrap(), 0x3c);
}

#[test]
fn tiv200_flash_block_erase_clears_single_64k_block() {
    let mut backend = ModelBackend::with_model(CalculatorModel::TiV200);
    let map = backend.memory_map();
    let target = map.rom_base + 0x012345;
    let same_block = map.rom_base + 0x010000;
    let other_block = map.rom_base + 0x020000;

    backend
        .load_rom_bytes(&vec![0x00; map.rom_size as usize])
        .unwrap();

    backend.write_byte(target, 0x20).unwrap();
    backend.write_byte(target, 0xd0).unwrap();

    backend.write_byte(target, 0x50).unwrap();
    backend.write_byte(target, 0xff).unwrap();

    assert_eq!(backend.read_byte(target).unwrap(), 0xff);
    assert_eq!(backend.read_byte(same_block).unwrap(), 0xff);
    assert_eq!(backend.read_byte(other_block).unwrap(), 0x00);
}

#[test]
fn ti92_rom_writes_remain_read_only() {
    let mut backend = ModelBackend::with_model(CalculatorModel::Ti92);
    let map = backend.memory_map();

    assert_eq!(
        backend.write_byte(map.rom_base, 0x10).unwrap_err(),
        BackendError::ReadOnlyRegion(map.rom_base)
    );
}

#[test]
fn ti89_backend_can_install_and_clear_cpu_debug_probe() {
    let mut backend = ModelBackend::with_cpu(Box::new(M68k::new()));
    let captured = Arc::new(Mutex::new(Vec::<M68kDebugEvent>::new()));
    let code_base = backend.memory_map().rom_base + 0x100;

    backend
        .set_cpu_debug_probe(Box::new(RecordingCpuProbe {
            events: Arc::clone(&captured),
        }))
        .unwrap();

    let mut rom = vec![0_u8; 0x200];
    write_be_u32(&mut rom, 0x00, backend.memory_map().ram_base + 0x1000);
    write_be_u32(&mut rom, 0x04, code_base);
    rom[0x100] = 0x4e;
    rom[0x101] = 0x71;
    rom[0x102] = 0x4e;
    rom[0x103] = 0x71;

    backend.load_rom_bytes(&rom).unwrap();
    backend.reset().unwrap();
    backend.step_cycles(4).unwrap();

    let events = captured.lock().expect("probe events lock").clone();
    assert_eq!(events.len(), 2);
    assert_eq!(
        events[0],
        M68kDebugEvent::InstructionStart {
            pc: code_base,
            opcode: 0x4e71,
        }
    );
    assert_eq!(
        events[1],
        M68kDebugEvent::InstructionEnd {
            start_pc: code_base,
            end_pc: code_base + 2,
            opcode: 0x4e71,
            cycles: 4,
        }
    );

    backend.clear_cpu_debug_probe().unwrap();
    backend.step_cycles(4).unwrap();

    let events_after_clear = captured.lock().expect("probe events lock").clone();
    assert_eq!(events_after_clear.len(), 2);
}

#[test]
fn ti89_backend_debugger_pause_and_single_step_control_execution() {
    let mut backend = ModelBackend::with_cpu(Box::new(NullM68kCore));

    backend.debugger_pause();
    assert!(backend.debugger_is_paused());

    let paused_frame = backend.step_cycles(10).unwrap();
    assert_eq!(paused_frame.cycles_executed, 0);

    backend.debugger_single_step(1);
    let single_step_frame = backend.step_cycles(10).unwrap();
    assert_eq!(single_step_frame.cycles_executed, 1);
    assert!(backend.debugger_is_paused());

    backend.debugger_resume();
    assert!(!backend.debugger_is_paused());
}

#[test]
fn ti89_backend_breakpoint_and_watchpoint_hits_pause_execution() {
    let mut backend = ModelBackend::with_cpu(Box::new(M68k::new()));
    let code_base = backend.memory_map().rom_base + 0x100;
    let target = backend.memory_map().ram_base + 0x20;
    let mut rom = vec![0_u8; 0x200];
    write_be_u32(&mut rom, 0x00, backend.memory_map().ram_base + 0x1000);
    write_be_u32(&mut rom, 0x04, code_base);
    // NOP ; MOVE.B #$AA,target ; NOP
    rom[0x100] = 0x4e;
    rom[0x101] = 0x71;
    rom[0x102] = 0x13;
    rom[0x103] = 0xfc;
    rom[0x104] = 0x00;
    rom[0x105] = 0xaa;
    write_be_u32(&mut rom, 0x106, target);
    rom[0x10a] = 0x4e;
    rom[0x10b] = 0x71;

    backend.load_rom_bytes(&rom).unwrap();
    backend.reset().unwrap();

    backend.debugger_add_breakpoint(code_base + 2);
    backend.step_cycles(4).unwrap();
    assert!(backend.debugger_is_paused());

    backend.debugger_resume();
    backend.debugger_add_watchpoint(backend.memory_map().ram_base + 0x20);
    backend.step_cycles(12).unwrap();
    assert!(backend.debugger_is_paused());
    assert_eq!(
        backend
            .read_byte(backend.memory_map().ram_base + 0x20)
            .unwrap(),
        0xaa
    );
}

#[test]
fn lcd_base_register_writes_change_framebuffer_pointer() {
    let mut backend = ModelBackend::new();
    let base = backend.memory_map().lcd_register_base;

    backend.write_byte(base + 0x10, 0x00).unwrap();
    backend.write_byte(base + 0x11, 0x24).unwrap();

    assert_eq!(backend.lcd_registers().framebuffer_address, 0x0000_0120);
    assert_eq!(backend.read_byte(base + 0x10).unwrap(), 0x00);
    assert_eq!(backend.read_byte(base + 0x11).unwrap(), 0x24);
}

#[test]
fn ti89_default_low_memory_is_ram_and_rom_window_is_exposed() {
    let mut backend = ModelBackend::new();

    backend
        .load_rom_image(RomImage::new(vec![0x12, 0x34, 0x56]).unwrap())
        .unwrap();

    assert_eq!(backend.read_byte(0x0000_0000).unwrap(), 0x00);
    assert_eq!(backend.read_byte(0x0000_0001).unwrap(), 0x00);
    assert_eq!(backend.read_byte(0x0020_0000).unwrap(), 0x12);
    assert_eq!(backend.read_byte(0x0020_0001).unwrap(), 0x34);
    assert_eq!(backend.read_byte(0x0040_0000).unwrap(), 0x12);
}

#[test]
fn ti89_boot_window_remap_port_switches_low_memory_between_rom_and_ram() {
    let mut backend = ModelBackend::new();
    let io = backend.memory_map().lcd_register_base;
    let ram_alias = 0x0000_0055;
    let mirrored_ram_alias = 0x0010_0055;

    backend
        .load_rom_image(RomImage::new(vec![0xaa; 0x100]).unwrap())
        .unwrap();
    backend.write_byte(mirrored_ram_alias, 0x11).unwrap();

    assert_eq!(backend.read_byte(ram_alias).unwrap(), 0x11);

    backend.write_byte(io + 0x04, 0x08).unwrap();
    assert_eq!(backend.read_byte(ram_alias).unwrap(), 0xaa);
    backend.write_byte(ram_alias, 0x22).unwrap();
    // Flash writes require setup/confirm command flow; direct writes are ignored.
    assert_eq!(backend.read_byte(ram_alias).unwrap(), 0xaa);

    backend.write_byte(io + 0x04, 0x00).unwrap();
    assert_eq!(backend.read_byte(ram_alias).unwrap(), 0x11);

    backend.write_byte(ram_alias, 0x22).unwrap();
    assert_eq!(backend.read_byte(mirrored_ram_alias).unwrap(), 0x22);
}

#[test]
fn ti89ti_boot_window_remap_port_switches_low_memory_between_rom_and_ram() {
    let mut backend = ModelBackend::with_model(CalculatorModel::Ti89Ti);
    let io = backend.memory_map().lcd_register_base;
    let ram_alias = 0x0000_0055;
    let mirrored_ram_alias = 0x0010_0055;

    backend
        .load_rom_image(RomImage::new(vec![0xbb; 0x100]).unwrap())
        .unwrap();
    backend.write_byte(mirrored_ram_alias, 0x33).unwrap();

    assert_eq!(backend.read_byte(ram_alias).unwrap(), 0x33);

    backend.write_byte(io + 0x04, 0x08).unwrap();
    assert_eq!(backend.read_byte(ram_alias).unwrap(), 0xbb);
    backend.write_byte(ram_alias, 0x44).unwrap();
    assert_eq!(backend.read_byte(ram_alias).unwrap(), 0xbb);

    backend.write_byte(io + 0x04, 0x00).unwrap();
    assert_eq!(backend.read_byte(ram_alias).unwrap(), 0x33);
}

#[test]
fn ti89ti_io3_window_is_distinct_from_io2_fallback_bank() {
    let mut backend = ModelBackend::with_model(CalculatorModel::Ti89Ti);

    backend.write_byte(0x0070_0000, 0x34).unwrap();
    backend.write_byte(0x0071_0000, 0x12).unwrap();

    assert_eq!(backend.read_byte(0x0070_0000).unwrap(), 0x34);
    assert_eq!(backend.read_byte(0x0071_0000).unwrap(), 0x12);
}

#[test]
fn ti89ti_hw3_rtc_reload_copies_load_registers_to_counting_registers() {
    let mut backend = ModelBackend::with_model(CalculatorModel::Ti89Ti);

    backend.write_byte(0x0071_0040, 0x01).unwrap();
    backend.write_byte(0x0071_0041, 0x02).unwrap();
    backend.write_byte(0x0071_0042, 0x03).unwrap();
    backend.write_byte(0x0071_0043, 0x04).unwrap();
    backend.write_byte(0x0071_0044, 0x1f).unwrap();
    backend.write_byte(0x0071_005f, 0x01).unwrap();

    assert_eq!(backend.read_byte(0x0071_0044).unwrap(), 0x0f);
    assert_eq!(backend.read_byte(0x0071_0045).unwrap() & 0x0f, 0x0f);
    assert_eq!(backend.read_byte(0x0071_0046).unwrap(), 0x01);
    assert_eq!(backend.read_byte(0x0071_0047).unwrap(), 0x02);
    assert_eq!(backend.read_byte(0x0071_0048).unwrap(), 0x03);
    assert_eq!(backend.read_byte(0x0071_0049).unwrap(), 0x04);
    assert_eq!(backend.read_byte(0x0071_005f).unwrap(), 0x81);
}

#[test]
fn ti89ti_hw3_rtc_disable_clears_load_seconds_registers() {
    let mut backend = ModelBackend::with_model(CalculatorModel::Ti89Ti);

    backend.write_byte(0x0071_0040, 0xaa).unwrap();
    backend.write_byte(0x0071_0041, 0xbb).unwrap();
    backend.write_byte(0x0071_0042, 0xcc).unwrap();
    backend.write_byte(0x0071_0043, 0xdd).unwrap();
    backend.write_byte(0x0071_005f, 0x00).unwrap();

    assert_eq!(backend.read_byte(0x0071_0040).unwrap(), 0x00);
    assert_eq!(backend.read_byte(0x0071_0041).unwrap(), 0x00);
    assert_eq!(backend.read_byte(0x0071_0042).unwrap(), 0x00);
    assert_eq!(backend.read_byte(0x0071_0043).unwrap(), 0x00);
    assert_eq!(backend.read_byte(0x0071_005f).unwrap(), 0x80);
}

#[test]
fn machine_bus_masks_addresses_to_24_bits() {
    let mut backend = ModelBackend::new();
    backend.write_byte(0x0000_0020, 0x5a).unwrap();

    assert_eq!(backend.read_byte(0x2700_0020).unwrap(), 0x5a);

    backend.write_byte(0xab00_0021, 0x6b).unwrap();
    assert_eq!(backend.read_byte(0x0000_0021).unwrap(), 0x6b);
}

#[test]
fn m68k_bus_reads_high_unmapped_space_as_tiemu_filler() {
    let observed = Arc::new(Mutex::new(None));
    let mut backend = ModelBackend::with_cpu(Box::new(ReadProbeCore {
        address: 0x00c0_0004,
        value: Arc::clone(&observed),
    }));

    let frame = backend.step_cycles(8).unwrap();
    assert_eq!(frame.cycles_executed, 8);
    assert_eq!(
        *observed.lock().expect("read probe observed lock"),
        Some(0x14)
    );
}

#[test]
fn ti89_family_io_window_accepts_high_mapped_offsets() {
    let mut backend = ModelBackend::new();

    backend.write_byte(0x006f_fffc, 0xa5).unwrap();
    assert_eq!(backend.read_byte(0x006f_fffc).unwrap(), 0xa5);
}

#[test]
fn port_0x05_halts_cpu_until_wake_interrupt() {
    let calls = Arc::new(Mutex::new(0_u32));
    let mut backend = ModelBackend::with_cpu(Box::new(CountingCore {
        calls: Arc::clone(&calls),
    }));
    let io = backend.memory_map().lcd_register_base;

    let _ = backend.step_cycles(8).unwrap();
    assert_eq!(*calls.lock().expect("counting core calls lock"), 1);

    // Port 0x05 now matches TIEmu behavior: halt CPU.
    backend.write_byte(io + 0x05, 0x00).unwrap();
    let _ = backend.step_cycles(8).unwrap();
    assert_eq!(*calls.lock().expect("counting core calls lock"), 1);

    // Any wake-level interrupt (1..=6) should resume execution.
    backend.state.requeue_autovector_interrupt(1);
    let _ = backend.step_cycles(8).unwrap();
    assert_eq!(*calls.lock().expect("counting core calls lock"), 2);
}

#[test]
fn stepping_projects_monochrome_vram_into_display_buffer() {
    let mut backend = ModelBackend::with_cpu_and_timing(
        Box::new(NullM68kCore),
        EmulationTiming {
            cpu_clock_hz: 2,
            lcd_refresh_hz: 1,
        },
    );
    let io = backend.memory_map().lcd_register_base;
    let vram = backend.memory_map().ram_base;

    backend.write_byte(io + 0x15, 0x01).unwrap();
    backend.write_byte(vram, 0b1000_0000).unwrap();
    let frame = backend.step_cycles(2).unwrap();

    assert!(frame.display_dirty);
    assert_eq!(backend.display().get_pixel(0, 0), Some(LCD_PIXEL_ON));
    assert_eq!(backend.display().get_pixel(1, 0), Some(0));
}

#[test]
fn step_cycles_runs_configured_cpu_core() {
    let vram = TiMemoryMap::DEFAULT.ram_base;
    let mut backend = ModelBackend::with_cpu_and_timing(
        Box::new(RamPokeCore {
            address: vram,
            value: 0x80,
        }),
        EmulationTiming {
            cpu_clock_hz: 2,
            lcd_refresh_hz: 1,
        },
    );
    let io = backend.memory_map().lcd_register_base;

    backend.write_byte(io + 0x15, 0x01).unwrap();

    let frame = backend.step_cycles(2).unwrap();

    assert_eq!(frame.cycles_executed, 2);
    assert!(frame.display_dirty);
    assert_eq!(backend.display().get_pixel(0, 0), Some(LCD_PIXEL_ON));
}

#[test]
fn rom_boot_smoke_test_executes_real_instruction_sequence() {
    let mut backend = ModelBackend::new();
    let code_base = backend.memory_map().rom_base + 0x100;
    let mut rom = vec![0_u8; 0x200];
    let target = backend.memory_map().ram_base + 0x10;

    write_be_u32(&mut rom, 0x00, backend.memory_map().ram_base + 0x1000);
    write_be_u32(&mut rom, 0x04, code_base);

    // CLR.B $0040_0010 ; BRA.S -2
    rom[0x100] = 0x42;
    rom[0x101] = 0x39;
    write_be_u32(&mut rom, 0x102, target);
    rom[0x106] = 0x60;
    rom[0x107] = 0xfe;

    backend.load_rom_bytes(&rom).unwrap();
    backend.reset().unwrap();
    backend.write_byte(target, 0xaa).unwrap();

    let frame = backend.step_cycles(32).unwrap();

    assert!(frame.cycles_executed > 0);
    assert_eq!(backend.read_byte(target).unwrap(), 0x00);
}

#[test]
fn queued_input_updates_keyboard_matrix_on_step() {
    let mut backend = ModelBackend::with_cpu(Box::new(NullM68kCore));
    let base = backend.memory_map().keyboard_register_base;

    backend
        .queue_input(InputMessage::press(
            KeyMask::F1 | KeyMask::ENTER | KeyMask::ON,
        ))
        .unwrap();
    backend.step_cycles(1).unwrap();
    backend.write_byte(base, 0x03).unwrap();
    backend.write_byte(base + 1, 0xdd).unwrap();

    assert_eq!(backend.read_byte(base).unwrap(), 0x03);
    assert_eq!(backend.read_byte(base + 1).unwrap(), 0xdd);
    assert_eq!(backend.read_byte(base + 2).unwrap(), 0x14);
    assert_eq!(backend.read_byte(base + 3).unwrap(), 0x7e);
}

#[test]
fn ti89_typed_mmio_decode_wins_over_broad_io_fallback() {
    let mut backend = ModelBackend::new();
    let lcd_base = backend.memory_map().lcd_register_base;
    let keyboard_base = backend.memory_map().keyboard_register_base;

    backend.write_byte(lcd_base + 0x10, 0x00).unwrap();
    backend.write_byte(lcd_base + 0x11, 0x24).unwrap();
    backend.write_byte(keyboard_base, 0x03).unwrap();
    backend.write_byte(keyboard_base + 1, 0xdd).unwrap();

    assert_eq!(backend.read_byte(lcd_base + 0x10).unwrap(), 0x00);
    assert_eq!(backend.read_byte(lcd_base + 0x11).unwrap(), 0x24);
    assert_eq!(backend.read_byte(keyboard_base).unwrap(), 0x03);
    assert_eq!(backend.read_byte(keyboard_base + 1).unwrap(), 0xdd);

    backend.write_byte(0x006f_fffc, 0xa5).unwrap();
    assert_eq!(backend.read_byte(0x006f_fffc).unwrap(), 0xa5);
}

#[test]
fn keyboard_row_selection_filters_selected_state() {
    let mut backend = ModelBackend::with_cpu(Box::new(NullM68kCore));
    let base = backend.memory_map().keyboard_register_base;

    backend
        .queue_input(InputMessage::press(KeyMask::F1 | KeyMask::ENTER))
        .unwrap();
    backend.step_cycles(1).unwrap();
    backend.write_byte(base, 0x03).unwrap();
    backend.write_byte(base + 1, 0xdf).unwrap();

    assert_eq!(backend.read_byte(base + 3).unwrap(), 0x7f);
}

#[test]
fn keyboard_column_mask_defaults_high_when_all_rows_masked() {
    let mut backend = ModelBackend::with_cpu(Box::new(NullM68kCore));
    let base = backend.memory_map().keyboard_register_base;

    backend
        .queue_input(InputMessage::press(KeyMask::F1))
        .unwrap();
    backend.step_cycles(1).unwrap();

    assert_eq!(backend.read_byte(base + 3).unwrap(), 0xff);
}

#[test]
fn ti89_keyboard_first_press_queues_ai2_once_until_all_keys_release() {
    let mut backend = ModelBackend::with_cpu(Box::new(NullM68kCore));

    backend
        .queue_input(InputMessage::press(KeyMask::F1))
        .unwrap();
    let _ = backend.step_cycles(732 * 128).unwrap();
    assert_eq!(backend.state.take_autovector_interrupt(), Some(2));

    let _ = backend.step_cycles(732 * 128).unwrap();
    assert_eq!(backend.state.take_autovector_interrupt(), None);

    backend
        .queue_input(InputMessage::release(KeyMask::F1))
        .unwrap();
    let _ = backend.step_cycles(732 * 128).unwrap();
    assert_eq!(backend.state.take_autovector_interrupt(), None);

    backend
        .queue_input(InputMessage::press(KeyMask::ENTER))
        .unwrap();
    let _ = backend.step_cycles(732 * 128).unwrap();
    assert_eq!(backend.state.take_autovector_interrupt(), Some(2));
}

#[test]
fn ti89_on_key_press_queues_ai6_once_until_release() {
    let mut backend = ModelBackend::with_cpu(Box::new(NullM68kCore));

    backend
        .queue_input(InputMessage::press(KeyMask::ON))
        .unwrap();
    let _ = backend.step_cycles(732 * 128).unwrap();
    assert_eq!(backend.state.take_autovector_interrupt(), Some(6));

    let _ = backend.step_cycles(732 * 128).unwrap();
    assert_eq!(backend.state.take_autovector_interrupt(), None);

    backend
        .queue_input(InputMessage::release(KeyMask::ON))
        .unwrap();
    let _ = backend.step_cycles(732 * 128).unwrap();
    backend
        .queue_input(InputMessage::press(KeyMask::ON))
        .unwrap();
    let _ = backend.step_cycles(732 * 128).unwrap();
    assert_eq!(backend.state.take_autovector_interrupt(), Some(6));
}

#[test]
fn ti89_keyboard_acknowledge_writes_clear_pending_ai2_and_ai6() {
    let mut backend = ModelBackend::with_cpu(Box::new(NullM68kCore));
    let base = backend.memory_map().keyboard_register_base;

    backend.write_byte(base, 0x03).unwrap();
    backend.write_byte(base + 1, 0xdd).unwrap();
    backend
        .queue_input(InputMessage::press(KeyMask::F1 | KeyMask::ON))
        .unwrap();
    let _ = backend.step_cycles(732 * 128).unwrap();

    backend.write_byte(base + 2, 0xff).unwrap();
    backend.write_byte(base + 3, 0xff).unwrap();

    assert_eq!(backend.read_byte(base).unwrap(), 0x03);
    assert_eq!(backend.read_byte(base + 1).unwrap(), 0xdd);
    assert_eq!(backend.state.take_autovector_interrupt(), None);
}
