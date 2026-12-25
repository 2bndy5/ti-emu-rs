//! Starts real operating systems and calculates with them.
#![allow(clippy::unwrap_used)]

mod common;

use common::{CALCULATION, assert_screen, checksum, path, pedrom, picture, seconds, type_keys};
use ti_emu_m68k::m68k_emu::RunState;
use ti_emu_m68k::{Calculator, CalculatorModel, KeyMask, RomImage};

fn calculates(mut calc: Calculator, name: &str) {
    // PedroM checks the flash first, which takes 3.3 s if it has 4 MB.
    seconds(&mut calc, 5.0);
    assert_screen(&calc, &format!("{name}-boot"));
    type_keys(&mut calc, &CALCULATION);
    seconds(&mut calc, 1.0);
    assert_screen(&calc, &format!("{name}-182"));
}

#[test]
fn pedrom_calculates_on_the_ti89() {
    calculates(pedrom(CalculatorModel::Ti89), "pedrom-ti89");
}

#[test]
fn pedrom_calculates_on_the_titanium() {
    calculates(pedrom(CalculatorModel::Ti89Ti), "pedrom-titanium");
}

#[test]
fn pedrom_calculates_on_the_ti92_plus() {
    calculates(pedrom(CalculatorModel::Ti92Plus), "pedrom-ti92-plus");
}

#[test]
fn pedrom_calculates_on_the_voyage_200() {
    calculates(pedrom(CalculatorModel::TiV200), "pedrom-voyage-200");
}

#[test]
fn the_newer_pedrom_calculates_too() {
    let rom = RomImage::from_path(path("../examples/PedroM-89.89u")).unwrap();
    calculates(Calculator::new(rom).unwrap(), "pedrom-0.83");
}

/// TI's screens are not ours to publish, so only this is stored.
const TITANIUM_182: u64 = 0xEA5F_3F0C_6407_74DE;

#[test]
#[ignore = "needs TI's OS, which cannot be in the repository"]
fn ti_os_calculates_on_the_titanium() {
    let rom = RomImage::from_path(path("../examples/TI89Titanium_OS.89u")).unwrap();
    let mut calc = Calculator::new(rom).unwrap();
    seconds(&mut calc, 40.0);
    type_keys(&mut calc, &[KeyMask::HOME]);
    seconds(&mut calc, 2.0);
    type_keys(&mut calc, &CALCULATION);
    seconds(&mut calc, 2.0);

    let screen = picture(&calc);
    let file = path("../target/ti-os-titanium.txt");
    std::fs::write(&file, &screen).unwrap();
    assert_eq!(
        checksum(screen.as_bytes()),
        TITANIUM_182,
        "see {}",
        file.display()
    );
}

#[test]
#[ignore = "needs TI's OS, which cannot be in the repository"]
fn ti_os_starts_on_the_voyage_200() {
    let file = std::env::var_os("TI_V200_ROM").expect("TI_V200_ROM names the file");
    let rom = RomImage::from_path(file).unwrap();
    let mut calc = Calculator::with_model(rom, CalculatorModel::TiV200).unwrap();
    seconds(&mut calc, 40.0);
    assert_ne!(calc.run_state(), RunState::Halted);
    assert!(picture(&calc).matches('#').count() > 500);
}

#[test]
fn fast_typing_loses_no_key() {
    let mut calc = pedrom(CalculatorModel::Ti89);
    seconds(&mut calc, 5.0);
    let start = calc.save_state();
    // PedroM can sleep for 52 ms between two looks at the keys, so whether it
    // sees a short press depends on when that comes.
    for delay in 0..14 {
        calc.load_state(&start).unwrap();
        seconds(&mut calc, f64::from(delay) * 0.007);
        type_keys(&mut calc, &CALCULATION);
        seconds(&mut calc, 1.0);
        let screen = picture(&calc);
        let result = include_str!("screens/pedrom-ti89-182.txt").lines();
        // The cursor below the result blinks.
        for (line, expected) in screen.lines().zip(result).take(30) {
            assert_eq!(line, expected, "after {delay} times 7 ms");
        }
    }
}

#[test]
fn pedrom_starts_again_after_a_reset() {
    let mut calc = pedrom(CalculatorModel::Ti89);
    seconds(&mut calc, 3.0);
    type_keys(&mut calc, &CALCULATION);
    calc.reset().unwrap();
    seconds(&mut calc, 5.0);
    assert_screen(&calc, "pedrom-ti89-boot");
}

#[test]
#[ignore = "needs TI's OS, which cannot be in the repository"]
fn the_time_set_when_ti_os_first_sleeps_stays_on_the_titanium() {
    let rom = RomImage::from_path(path("../examples/TI89Titanium_OS.89u")).unwrap();
    let mut calc = Calculator::new(rom).unwrap();
    while !calc.is_asleep() {
        seconds(&mut calc, 0.01);
    }
    println!("first asleep after {} clocks", calc.clock());
    calc.set_time(941_000_000);
    seconds(&mut calc, 40.0);
    let time = [0x71_0046, 0x71_0047, 0x71_0048, 0x71_0049].map(|port| calc.peek(port));
    assert_eq!(u32::from_be_bytes(time), 941_000_040);
}
