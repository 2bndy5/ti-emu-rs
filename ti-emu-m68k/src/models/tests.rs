use super::ModelBackend;
use crate::{CalculatorModel, EmulationBackend, RomImage};

const ALL_MODELS: [CalculatorModel; 5] = [
    CalculatorModel::Ti89,
    CalculatorModel::Ti89Ti,
    CalculatorModel::Ti92,
    CalculatorModel::Ti92Plus,
    CalculatorModel::TiV200,
];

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
        .load_rom_image(
            RomImage::new(vec![0xde, 0xad, 0xbe, 0xef]).expect("valid minimal ROM bytes"),
        )
        .expect("load minimal ROM image");

    assert_eq!(
        backend.read_byte(map.rom_base).expect("read ROM byte 0"),
        0xde
    );
    assert_eq!(
        backend
            .read_byte(map.rom_base + 1)
            .expect("read ROM byte 1"),
        0xad
    );
    assert_eq!(
        backend
            .read_byte(map.rom_base + 2)
            .expect("read ROM byte 2"),
        0xbe
    );
    assert_eq!(
        backend
            .read_byte(map.rom_base + 3)
            .expect("read ROM byte 3"),
        0xef
    );
}

#[test]
fn reset_loads_ssp_and_pc_from_rom_vectors() {
    let mut backend = ModelBackend::new().with_model(CalculatorModel::Ti89);
    let map = backend.memory_map();

    let mut rom = vec![0xff; map.rom_size as usize];
    let expected_ssp = map.ram_base + 0x0000_1000;
    let expected_pc = map.rom_base + 0x0000_0200;
    write_be_u32(&mut rom, 0x00, expected_ssp);
    write_be_u32(&mut rom, 0x04, expected_pc);

    backend.load_rom_bytes(&rom).expect("load ROM vectors");
    backend.reset().expect("reset from ROM vectors");

    assert_eq!(backend.cpu.registers.ssp(), expected_ssp);
    assert_eq!(backend.cpu.registers.pc(), expected_pc);
}

#[test]
fn snapshot_cache_round_trip_restores_ram_byte() {
    let mut backend = ModelBackend::new();
    let map = backend.memory_map();
    let ram_addr = map.ram_base + 0x55;

    backend
        .write_byte(ram_addr, 0xab)
        .expect("write RAM before snapshot");
    backend
        .write_snapshot_cache()
        .expect("write snapshot cache bytes");

    backend
        .write_byte(ram_addr, 0x00)
        .expect("mutate RAM after snapshot write");
    assert_eq!(backend.read_byte(ram_addr).expect("read mutated RAM"), 0x00);

    backend
        .load_snapshot_cache()
        .expect("reload snapshot cache bytes");
    assert_eq!(
        backend.read_byte(ram_addr).expect("read restored RAM"),
        0xab
    );
}

#[test]
fn snapshot_round_trip_restores_cpu_and_mapped_state_for_all_models() {
    for model in ALL_MODELS {
        let mut backend = ModelBackend::new().with_model(model);
        let map = backend.memory_map();

        let expected_ssp = map.ram_base + 0x0000_1000;
        let expected_pc = map.rom_base + 0x0000_0200;
        let mut rom = vec![0xff; map.rom_size as usize];
        write_be_u32(&mut rom, 0x00, expected_ssp);
        write_be_u32(&mut rom, 0x04, expected_pc);
        backend
            .load_rom_bytes(&rom)
            .expect("load model ROM vectors");
        backend.reset().expect("reset model CPU state");

        let ram_addr = map.ram_base + 0x33;
        let lcd_control_addr = map.lcd_register_base;
        backend
            .write_byte(ram_addr, 0x5a)
            .expect("write model RAM before snapshot");
        backend
            .write_byte(lcd_control_addr, 0x12)
            .expect("write model LCD register before snapshot");
        backend
            .write_snapshot_cache()
            .expect("write model snapshot cache");

        let mut mutated_rom = vec![0xff; map.rom_size as usize];
        write_be_u32(&mut mutated_rom, 0x00, map.ram_base + 0x0000_2222);
        write_be_u32(&mut mutated_rom, 0x04, map.rom_base + 0x0000_0300);
        backend
            .load_rom_bytes(&mutated_rom)
            .expect("load mutated ROM vectors");
        backend.reset().expect("reset from mutated vectors");

        backend
            .write_byte(ram_addr, 0x00)
            .expect("clear model RAM before restore");
        backend
            .write_byte(lcd_control_addr, 0x00)
            .expect("clear model LCD register before restore");

        backend
            .load_snapshot_cache()
            .expect("reload model snapshot cache");

        assert_eq!(backend.cpu.registers.ssp(), expected_ssp);
        assert_eq!(backend.cpu.registers.pc(), expected_pc);
        assert_eq!(
            backend
                .read_byte(ram_addr)
                .expect("read restored model RAM"),
            0x5a
        );
        assert_eq!(
            backend
                .read_byte(lcd_control_addr)
                .expect("read restored model LCD"),
            0x12
        );
    }
}
