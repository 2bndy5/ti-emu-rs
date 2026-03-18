use crate::EmulationBackend;

use super::{EmulationTiming, ModelBackend, machine_state::LCD_PIXEL_ON};

const HW2_UPDATE_TICK_CYCLES: u64 = 732;

use crate::{
    BackendError, CalculatorModel, InputMessage, KeyMask, M68k, M68kBus, M68kCore, M68kDebugEvent,
    M68kDebugProbe, MemoryRegion, NullM68kCore, RomImage, TiMemoryMap,
};
#[cfg(feature = "debugger")]
use crate::{EmulationProbe, PROBE_EVENT_SCHEMA_VERSION, ProbeEvent, ProbeEventEnvelope};
use std::{
    env, fs,
    sync::{Arc, Mutex},
    time::SystemTime,
};

struct IdleCore;

impl M68kCore for IdleCore {
    fn reset(&mut self, _bus: &mut dyn M68kBus) -> Result<(), BackendError> {
        Ok(())
    }

    fn execute_cycles(
        &mut self,
        _bus: &mut dyn M68kBus,
        cycle_budget: u32,
    ) -> Result<u32, BackendError> {
        Ok(cycle_budget)
    }
}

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

#[cfg(feature = "debugger")]
#[derive(Default)]
struct RecordingBackendProbe {
    events: Vec<ProbeEvent>,
    envelopes: Vec<ProbeEventEnvelope>,
}

#[cfg(feature = "debugger")]
impl EmulationProbe for RecordingBackendProbe {
    fn on_event(&mut self, _model: CalculatorModel, event: &ProbeEvent) {
        self.events.push(event.clone());
    }

    fn on_event_envelope(&mut self, envelope: &ProbeEventEnvelope) {
        self.envelopes.push(envelope.clone());
        self.events.push(envelope.event.clone());
    }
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
fn decodes_core_ti89_regions() {
    let map = TiMemoryMap::DEFAULT;

    assert_eq!(map.region_for(map.rom_base), MemoryRegion::Rom);
    assert_eq!(map.region_for(map.ram_base), MemoryRegion::Ram);
    assert_eq!(
        map.region_for(map.lcd_register_base),
        MemoryRegion::LcdRegisters
    );
    assert_eq!(
        map.region_for(map.keyboard_register_base),
        MemoryRegion::KeyboardRegisters
    );
    assert_eq!(
        map.region_for(map.interrupt_register_base),
        MemoryRegion::InterruptRegisters
    );
    assert_eq!(map.region_for(0x00ff_ffff), MemoryRegion::Unmapped);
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
fn tiv200_does_not_generate_scaffold_interrupts_when_port_0x15_is_disabled() {
    let mut backend = ModelBackend::with_model_cpu_and_timing(
        CalculatorModel::TiV200,
        Box::new(IdleCore),
        EmulationTiming {
            cpu_clock_hz: 12_000_000,
            lcd_refresh_hz: 70,
        },
    );

    let _ = backend.step_cycles(12_000_000).unwrap();
    assert_eq!(backend.state.take_autovector_interrupt(), None);
}

#[test]
fn tiv200_auto_interrupt_1_uses_port_0x15_gating() {
    let mut backend = ModelBackend::with_model_cpu_and_timing(
        CalculatorModel::TiV200,
        Box::new(IdleCore),
        EmulationTiming {
            cpu_clock_hz: 12_000_000,
            lcd_refresh_hz: 70,
        },
    );
    let base = TiMemoryMap::for_model(CalculatorModel::TiV200).lcd_register_base;

    backend.write_byte(base + 0x15, 0x02).unwrap();
    let _ = backend.step_cycles(732 * 64).unwrap();
    assert_eq!(backend.state.take_autovector_interrupt(), Some(1));

    backend.write_byte(base + 0x15, 0x82).unwrap();
    let _ = backend.step_cycles(732 * 64).unwrap();
    assert_eq!(backend.state.take_autovector_interrupt(), None);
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

#[cfg(feature = "debugger")]
#[test]
fn ti89_backend_probe_envelopes_use_stable_schema_and_sequence() {
    let mut backend = ModelBackend::with_cpu(Box::new(NullM68kCore));
    let captured = Arc::new(Mutex::new(RecordingBackendProbe::default()));

    struct SharedProbe {
        shared: Arc<Mutex<RecordingBackendProbe>>,
    }

    impl EmulationProbe for SharedProbe {
        fn on_event(&mut self, model: CalculatorModel, event: &ProbeEvent) {
            self.shared
                .lock()
                .expect("backend probe lock")
                .on_event(model, event);
        }

        fn on_event_envelope(&mut self, envelope: &ProbeEventEnvelope) {
            self.shared
                .lock()
                .expect("backend probe lock")
                .on_event_envelope(envelope);
        }
    }

    backend.set_probe(Box::new(SharedProbe {
        shared: Arc::clone(&captured),
    }));

    backend.step_cycles(1).unwrap();

    let probe = captured.lock().expect("backend probe lock");
    assert!(probe.envelopes.len() >= 2);
    assert_eq!(
        probe.envelopes[0].schema_version,
        PROBE_EVENT_SCHEMA_VERSION
    );
    assert_eq!(probe.envelopes[0].sequence, 0);
    assert_eq!(probe.envelopes[1].sequence, 1);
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
fn programmable_timer_port_exposes_current_value_on_low_byte() {
    let backend = ModelBackend::new();
    let base = backend.memory_map().lcd_register_base;

    assert_eq!(backend.read_byte(base + 0x16).unwrap(), 0x00);
    assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x00);
}

#[test]
fn programmable_timer_write_sets_reload_value_for_next_tick() {
    let base = TiMemoryMap::DEFAULT.lcd_register_base;
    let mut backend = ModelBackend::with_cpu_and_timing(
        Box::new(IdleCore),
        EmulationTiming {
            cpu_clock_hz: 12_000_000,
            lcd_refresh_hz: 70,
        },
    );

    backend.write_byte(base + 0x15, 0x0a).unwrap();
    backend.write_byte(base + 0x17, 0x5a).unwrap();
    assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5a);

    let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();

    assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5b);
}

#[test]
fn programmable_timer_tick_queues_auto_interrupts() {
    let base = TiMemoryMap::DEFAULT.lcd_register_base;
    let mut backend = ModelBackend::with_cpu(Box::new(IdleCore));

    backend.write_byte(base + 0x15, 0x0a).unwrap();
    backend.write_byte(base + 0x17, 0x00).unwrap();

    let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();
    assert_eq!(backend.state.interrupts.pending_autovector_level, 5);
    assert_eq!(backend.state.take_autovector_interrupt(), Some(5));

    let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();

    assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x00);
    assert_eq!(backend.state.take_autovector_interrupt(), Some(5));
}

#[test]
fn auto_interrupt_1_comes_from_hw_update_counter_not_programmable_timer() {
    let base = TiMemoryMap::DEFAULT.lcd_register_base;
    let mut backend = ModelBackend::with_cpu(Box::new(IdleCore));

    backend.write_byte(base + 0x15, 0x0a).unwrap();
    backend.write_byte(base + 0x17, 0x00).unwrap();

    let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();

    assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x00);
    assert_eq!(backend.state.take_autovector_interrupt(), Some(5));
    assert_eq!(backend.state.take_autovector_interrupt(), None);

    backend.write_byte(base + 0x15, 0x02).unwrap();
    backend.state.hw_update_counter = 63;
    let _ = backend.step_cycles(732).unwrap();

    assert_eq!(backend.state.take_autovector_interrupt(), Some(1));
}

#[test]
fn auto_interrupt_1_is_blocked_by_timer_master_disable() {
    let base = TiMemoryMap::DEFAULT.lcd_register_base;
    let mut backend = ModelBackend::with_cpu(Box::new(IdleCore));

    backend.state.hw_update_counter = 63;
    backend.write_byte(base + 0x15, 0x82).unwrap();
    let _ = backend.step_cycles(732).unwrap();

    assert_eq!(backend.state.take_autovector_interrupt(), None);
}

#[test]
fn timer_control_port_round_trips_full_byte() {
    let mut backend = ModelBackend::new();
    let base = backend.memory_map().lcd_register_base;

    assert_eq!(backend.read_byte(base + 0x15).unwrap(), 0x00);

    backend.write_byte(base + 0x15, 0x8f).unwrap();

    assert_eq!(backend.read_byte(base + 0x15).unwrap(), 0x8f);
}

#[test]
fn timer_control_bit3_gates_timer_incrementing() {
    let base = TiMemoryMap::DEFAULT.lcd_register_base;
    let mut backend = ModelBackend::with_cpu(Box::new(IdleCore));

    backend.write_byte(base + 0x15, 0x02).unwrap();
    backend.write_byte(base + 0x17, 0x5a).unwrap();

    let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();

    assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5a);

    backend.write_byte(base + 0x15, 0x0a).unwrap();
    let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();

    assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5b);
}

#[test]
fn timer_control_bit7_blocks_timer_interrupt_delivery() {
    let base = TiMemoryMap::DEFAULT.lcd_register_base;
    let mut backend = ModelBackend::with_cpu(Box::new(IdleCore));

    backend.write_byte(base + 0x15, 0x8a).unwrap();
    backend.write_byte(base + 0x17, 0x00).unwrap();

    let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();

    assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x00);
    assert_eq!(backend.state.interrupts.pending_autovector_level, 0);
    assert_eq!(backend.state.take_autovector_interrupt(), None);
}

#[test]
fn timer_prescaler_bits_change_increment_rate() {
    let base = TiMemoryMap::DEFAULT.lcd_register_base;
    let mut backend = ModelBackend::with_cpu(Box::new(IdleCore));

    backend.write_byte(base + 0x15, 0x1a).unwrap();
    backend.write_byte(base + 0x17, 0x5a).unwrap();

    let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES * 15).unwrap();
    assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5a);

    let _ = backend.step_cycles(HW2_UPDATE_TICK_CYCLES).unwrap();
    assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5b);
}

#[test]
fn ti92_uses_hw1_timer_cadence() {
    let base = TiMemoryMap::for_model(CalculatorModel::Ti92).lcd_register_base;
    let mut backend = ModelBackend::with_model_cpu_and_timing(
        CalculatorModel::Ti92,
        Box::new(IdleCore),
        EmulationTiming {
            cpu_clock_hz: 10_000_000,
            lcd_refresh_hz: 70,
        },
    );

    backend.write_byte(base + 0x15, 0x0a).unwrap();
    backend.write_byte(base + 0x17, 0x5a).unwrap();

    let _ = backend.step_cycles(426).unwrap();
    assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5a);

    let _ = backend.step_cycles(1).unwrap();
    assert_eq!(backend.read_byte(base + 0x17).unwrap(), 0x5b);
}

#[test]
fn timer_control_bit2_gates_auto_interrupt_3() {
    let base = TiMemoryMap::DEFAULT.lcd_register_base;
    let mut backend = ModelBackend::with_cpu(Box::new(IdleCore));

    backend.state.hw_update_counter = 16_383;
    backend.write_byte(base + 0x15, 0x02).unwrap();
    let _ = backend.step_cycles(732).unwrap();
    assert_ne!(backend.state.take_autovector_interrupt(), Some(3));

    backend.state.hw_update_counter = 16_383;
    backend.write_byte(base + 0x15, 0x06).unwrap();
    let _ = backend.step_cycles(732).unwrap();
    assert_eq!(backend.state.take_autovector_interrupt(), Some(3));
}

#[test]
fn timer_control_bit0_blanks_display_when_lcd_dma_is_disabled() {
    let mut backend = ModelBackend::with_cpu_and_timing(
        Box::new(NullM68kCore),
        EmulationTiming {
            cpu_clock_hz: 2,
            lcd_refresh_hz: 1,
        },
    );
    let base = backend.memory_map().lcd_register_base;
    let vram = backend.memory_map().ram_base;

    backend.write_byte(base + 0x15, 0x01).unwrap();
    backend.write_byte(vram, 0b1000_0000).unwrap();
    let frame = backend.step_cycles(2).unwrap();

    assert!(frame.display_dirty);
    assert_eq!(backend.display().get_pixel(0, 0), Some(LCD_PIXEL_ON));

    backend.write_byte(base + 0x15, 0x00).unwrap();
    let frame = backend.step_cycles(2).unwrap();

    assert!(frame.display_dirty);
    assert_eq!(backend.display().get_pixel(0, 0), Some(0));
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
fn interrupt_register_raises_autovector_and_runs_handler() {
    let mut backend = ModelBackend::new();
    let map = backend.memory_map();
    let code_base = map.rom_base + 0x100;
    let irq1_handler = map.rom_base + 0x120;
    let mut rom = vec![0_u8; 0x300];
    let target = map.ram_base + 0x20;

    write_be_u32(&mut rom, 0x00, map.ram_base + 0x2000);
    write_be_u32(&mut rom, 0x04, code_base);

    // MOVE.W #$2000, SR ; BRA.S -2
    rom[0x100] = 0x46;
    rom[0x101] = 0xfc;
    rom[0x102] = 0x20;
    rom[0x103] = 0x00;
    rom[0x104] = 0x60;
    rom[0x105] = 0xfe;

    // IRQ1 handler: CLR.B target ; RTE
    rom[0x120] = 0x42;
    rom[0x121] = 0x39;
    write_be_u32(&mut rom, 0x122, target);
    rom[0x126] = 0x4e;
    rom[0x127] = 0x73;

    backend.load_rom_bytes(&rom).unwrap();
    backend.reset().unwrap();
    backend.write_byte(target, 0xaa).unwrap();
    backend
        .write_byte(0x64, ((irq1_handler >> 24) & 0xff) as u8)
        .unwrap();
    backend
        .write_byte(0x65, ((irq1_handler >> 16) & 0xff) as u8)
        .unwrap();
    backend
        .write_byte(0x66, ((irq1_handler >> 8) & 0xff) as u8)
        .unwrap();
    backend
        .write_byte(0x67, (irq1_handler & 0xff) as u8)
        .unwrap();

    backend.write_byte(map.interrupt_register_base, 1).unwrap();
    let frame = backend.step_cycles(128).unwrap();

    assert!(frame.cycles_executed > 0);
    assert_eq!(backend.read_byte(target).unwrap(), 0x00);
    assert_eq!(
        backend.read_byte(map.interrupt_register_base).unwrap(),
        0x00
    );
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
    let mut backend = ModelBackend::with_cpu(Box::new(IdleCore));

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
    let mut backend = ModelBackend::with_cpu(Box::new(IdleCore));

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
    let mut backend = ModelBackend::with_cpu(Box::new(IdleCore));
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

#[test]
fn snapshot_cache_round_trip_restores_state_from_memory() {
    let mut backend = ModelBackend::with_cpu(Box::new(NullM68kCore));
    let map = backend.memory_map();
    let ram_addr = map.ram_base + 0x55;
    let remap_port = map.lcd_register_base + 0x04;

    backend.set_timing(EmulationTiming {
        cpu_clock_hz: 9_000_000,
        lcd_refresh_hz: 50,
    });
    backend.write_byte(ram_addr, 0xab).unwrap();
    backend.write_byte(remap_port, 0x00).unwrap();
    backend
        .queue_input(InputMessage::press(KeyMask::F1 | KeyMask::ON))
        .unwrap();
    backend.step_cycles(1).unwrap();
    backend.write_byte(map.interrupt_register_base, 1).unwrap();

    let snapshot_size = backend.write_snapshot_cache().unwrap();
    assert!(snapshot_size > 0);

    backend.write_byte(ram_addr, 0x11).unwrap();
    backend.write_byte(map.interrupt_register_base, 0).unwrap();
    backend.write_byte(remap_port, 0x08).unwrap();
    backend.set_timing(EmulationTiming::default());

    backend.load_snapshot_cache().unwrap();

    assert_eq!(backend.read_byte(ram_addr).unwrap(), 0xab);
    assert_eq!(backend.read_byte(0x55).unwrap(), 0xab);
    assert_eq!(
        backend.read_byte(map.interrupt_register_base).unwrap(),
        0x01
    );
    assert_eq!(backend.timing().cpu_clock_hz, 9_000_000);
    assert_eq!(backend.timing().lcd_refresh_hz, 50);
}

#[test]
fn snapshot_cache_round_trip_restores_in_house_cpu_execution_position() {
    let mut backend = ModelBackend::with_cpu(Box::new(M68k::new()));
    let code_base = backend.memory_map().rom_base + 0x100;
    let mut rom = vec![0_u8; 0x200];
    let target_a = backend.memory_map().ram_base + 0x10;
    let target_b = backend.memory_map().ram_base + 0x11;

    write_be_u32(&mut rom, 0x00, backend.memory_map().ram_base + 0x1000);
    write_be_u32(&mut rom, 0x04, code_base);

    // MOVE.B #$AA, target_a
    rom[0x100] = 0x13;
    rom[0x101] = 0xfc;
    rom[0x102] = 0x00;
    rom[0x103] = 0xaa;
    write_be_u32(&mut rom, 0x104, target_a);

    // MOVE.B #$55, target_b
    rom[0x108] = 0x13;
    rom[0x109] = 0xfc;
    rom[0x10a] = 0x00;
    rom[0x10b] = 0x55;
    write_be_u32(&mut rom, 0x10c, target_b);

    // BRA.S -2 (stay in place after the second write)
    rom[0x110] = 0x60;
    rom[0x111] = 0xfe;

    backend.load_rom_bytes(&rom).unwrap();
    backend.reset().unwrap();

    // in-house MOVE.B #imm,(abs.l) currently accounts for 12 cycles.
    backend.step_cycles(12).unwrap();
    assert_eq!(backend.read_byte(target_a).unwrap(), 0xaa);
    assert_eq!(backend.read_byte(target_b).unwrap(), 0x00);

    backend.write_snapshot_cache().unwrap();

    backend.step_cycles(12).unwrap();
    assert_eq!(backend.read_byte(target_b).unwrap(), 0x55);

    backend.write_byte(target_b, 0x00).unwrap();
    backend.load_snapshot_cache().unwrap();

    assert_eq!(backend.read_byte(target_a).unwrap(), 0xaa);
    assert_eq!(backend.read_byte(target_b).unwrap(), 0x00);

    backend.step_cycles(12).unwrap();
    assert_eq!(backend.read_byte(target_b).unwrap(), 0x55);
}

#[test]
fn snapshot_cache_round_trip_restores_state_from_custom_path() {
    let unique = SystemTime::now()
        .duration_since(SystemTime::UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let path = env::temp_dir().join(format!("ti89-snapshot-{unique}.bin"));

    let mut writer = ModelBackend::new();
    let map = writer.memory_map();
    let ram_addr = map.ram_base + 0x66;
    writer.set_snapshot_cache_path(path.clone());
    writer.write_byte(ram_addr, 0xcd).unwrap();
    writer.write_snapshot_cache().unwrap();

    let mut reader = ModelBackend::new();
    reader.set_snapshot_cache_path(path.clone());
    reader.load_snapshot_cache().unwrap();

    assert_eq!(reader.read_byte(ram_addr).unwrap(), 0xcd);

    let _ = fs::remove_file(path);
}
