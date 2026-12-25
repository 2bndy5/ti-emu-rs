//! Nothing that a file or a program contains makes the emulator panic.
//!
//! A panic fails these tests by itself, so most have no assertion about
//! results.
#![allow(clippy::unwrap_used)]

mod common;

use common::{Random, checksum, pedrom, seconds, ti92_rom, type_keys};
use ti_emu_m68k::m68k_emu::SNAPSHOT_LENGTH;
use ti_emu_m68k::{Calculator, CalculatorModel, KeyMask, RomImage};

const PEDROM: &[u8] = include_bytes!("../../examples/PedroM-89.89u");
const PEDROM_RAW: &[u8] = include_bytes!("roms/pedrom89.tib");

#[test]
fn random_rom_files_never_panic() {
    let mut random = Random(1);
    let mut accepted = 0;
    for number in 0..200 {
        let mut file = if number % 4 == 0 {
            let mut bytes = vec![0; random.below(5_000)];
            random.fill(&mut bytes);
            bytes
        } else {
            PEDROM.to_vec()
        };
        // Most of the damage goes to the headers.
        for _ in 0..random.below(8) {
            let limit = if number % 2 == 0 { 0x200 } else { file.len() };
            if let Some(byte) = file.get_mut(random.below(limit.max(1))) {
                *byte = random.next() as u8;
            }
        }
        if number % 5 == 0 {
            file.truncate(random.below(file.len() + 1));
        }
        if let Ok(rom) = RomImage::from_bytes(&file) {
            for model in CalculatorModel::ALL {
                accepted += u32::from(Calculator::with_model(rom.clone(), model).is_ok());
            }
        }
    }
    assert!(accepted > 20, "{accepted}");
}

#[test]
fn random_programs_never_panic() {
    /// Where the system starts, as its header says.
    const START: usize = 0x188;
    let mut random = Random(2);
    for number in 0..300 {
        let model = [
            CalculatorModel::Ti89,
            CalculatorModel::TiV200,
            CalculatorModel::Ti92,
        ][number % 3];
        let system = if model == CalculatorModel::Ti92 {
            let code: Vec<_> = (0..1_000).map(|_| random.next() as u16).collect();
            ti92_rom(&code)
        } else {
            let mut system = PEDROM_RAW.to_vec();
            random.fill(&mut system[START..]);
            system
        };
        let rom = RomImage::from_bytes(&system).unwrap();
        let mut calc = Calculator::with_model(rom, model).unwrap();
        let mut end = 0;
        for _ in 0..4 {
            calc.set_clock_speed(random.next() >> random.below(64));
            // The same work for the CPU at every speed.
            let time = 50_000 * model.clocks_per_second() / calc.clock_speed();
            let key = KeyMask::from_bits_truncate(1 << random.below(90));
            calc.press(key);
            calc.run(time);
            end += time;
            assert!(calc.clock() >= end);
            calc.release(key);
        }
    }
}

#[test]
fn random_states_with_a_valid_checksum_never_panic() {
    const HEADER: usize = 10;
    const RAM: usize = 0x4_0000;
    const FLASH: usize = 0x20_0000;
    let mut calc = pedrom(CalculatorModel::Ti89);
    seconds(&mut calc, 5.0);
    type_keys(&mut calc, &[KeyMask::D1]);
    calc.press(KeyMask::D2 | KeyMask::D3);
    calc.release(KeyMask::D2);
    let state = calc.save_state();
    let ram = HEADER + SNAPSHOT_LENGTH + 8;
    let devices = ram + RAM + FLASH;

    let mut random = Random(3);
    let mut accepted = 0;
    for _ in 0..100 {
        let mut bytes = state.clone();
        for _ in 0..=random.below(20) {
            let at = match random.below(4) {
                0 => HEADER + random.below(SNAPSHOT_LENGTH + 8),
                1 => ram + random.below(RAM),
                _ => devices + random.below(state.len() - 8 - devices),
            };
            bytes[at] = random.next() as u8;
        }
        let end = bytes.len() - 8;
        let sum = checksum(&bytes[..end]);
        bytes[end..].copy_from_slice(&sum.to_be_bytes());
        if calc.load_state(&bytes).is_ok() {
            accepted += 1;
            assert!(calc.run(200_000) > 199_000);
        }
    }
    assert!(accepted > 10, "{accepted}");
}

#[test]
fn a_calculator_can_move_to_another_thread() {
    fn is_send<T: Send>() {}
    is_send::<Calculator>();
}
