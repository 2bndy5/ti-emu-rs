//! Starts real operating systems and calculates with them.
#![allow(clippy::unwrap_used)]

mod common;

use common::{
    CALCULATION, assert_screen, checksum, path, pedrom, picture, seconds, ti92_rom, type_keys,
};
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

/// Compares the screen with a checksum, and writes it to `target/<name>.txt`.
fn assert_checksum(calc: &Calculator, name: &str, expected: u64) {
    let screen = picture(calc);
    let file = path("../target").join(format!("{name}.txt"));
    std::fs::write(&file, &screen).unwrap();
    let actual = checksum(screen.as_bytes());
    assert_eq!(actual, expected, "{actual:#X}, see {}", file.display());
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

    assert_checksum(&calc, "ti-os-titanium", TITANIUM_182);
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
#[ignore = "needs TI's OS, which cannot be in the repository"]
fn ti_os_upgrade_detects_the_voyage_200() {
    let file = std::env::var_os("TI_V200_UPGRADE_ROM")
        .expect("TI_V200_UPGRADE_ROM names the upgrade file");
    let rom = RomImage::from_path(file).unwrap();
    let mut calc = Calculator::new(rom).unwrap();
    assert_eq!(calc.model(), CalculatorModel::TiV200);
    seconds(&mut calc, 40.0);
    assert_ne!(calc.run_state(), RunState::Halted);
    assert!(picture(&calc).matches('#').count() > 500);
}

#[test]
#[ignore = "needs TI's OS, which cannot be in the repository"]
fn ti_os_starts_on_the_ti92_plus() {
    let file = std::env::var_os("TI_92_PLUS_ROM").expect("TI_92_PLUS_ROM names the file");
    let rom = RomImage::from_path(file).unwrap();
    let mut calc = Calculator::new(rom).unwrap();
    assert_eq!(calc.model(), CalculatorModel::Ti92Plus);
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
    calc.set_time(941_000_000);
    seconds(&mut calc, 40.0);
    let time = [0x71_0046, 0x71_0047, 0x71_0048, 0x71_0049].map(|port| calc.peek(port));
    assert_eq!(u32::from_be_bytes(time), 941_000_040);
}

const TI92_182: u64 = 0x7211_4F29_5ADB_8C0A;

#[test]
#[ignore = "needs TI's OS, which cannot be in the repository"]
fn ti_os_calculates_on_the_original_ti92() {
    let file = std::env::var_os("TI_92_ROM").expect("TI_92_ROM names the file");
    let mut calc = Calculator::new(RomImage::from_path(file).unwrap()).unwrap();
    seconds(&mut calc, 5.0);
    type_keys(&mut calc, &CALCULATION);
    seconds(&mut calc, 2.0);
    assert_checksum(&calc, "ti-os-ti92", TI92_182);

    let dark = |calc: &Calculator| picture(calc).matches('#').count();
    let is_off = |calc: &Calculator| calc.is_asleep() && dark(calc) == 0;
    let waited = (1..=400).find(|_| {
        seconds(&mut calc, 1.0);
        is_off(&calc)
    });
    // The hardware guide says 300 to 360 s.
    assert!(matches!(waited, Some(300..=360)), "{waited:?}");
    type_keys(&mut calc, &[KeyMask::ON]);
    seconds(&mut calc, 2.0);
    assert!(dark(&calc) > 500);
}

#[test]
fn a_ti92_system_finds_128_kb_also_after_a_reset() {
    // The check that TI's system makes at its start.
    let code = [
        0x13FC, 0x0000, 0x0060, 0x0001, // move.b #0,$600001
        0x31FC, 0x56A9, 0x5346, // move.w #$56A9,$5346
        0x0C78, 0x56A9, 0x5346, // cmpi.w #$56A9,$5346
        0x6708, // beq over the next instruction
        0x13FC, 0x0001, 0x0060, 0x0001, // move.b #1,$600001
        0x31FC, 0x0001, 0x5000, // move.w #1,$5000
        0x60FE, // an endless loop
    ];
    let rom = RomImage::from_bytes(&ti92_rom(&code)).unwrap();
    let mut calc = Calculator::new(rom).unwrap();
    for _ in 0..2 {
        assert_eq!(calc.peek(0x5001), 0);
        calc.run(10_000);
        assert_eq!((calc.peek(0x60_0001), calc.peek(0x5001)), (1, 1));
        calc.reset().unwrap();
    }
}
