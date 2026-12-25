//! Tells which modifier key is active.
#![allow(clippy::unwrap_used)]

mod common;

use common::{path, pedrom, seconds};
use ti_emu_m68k::{Calculator, CalculatorModel, KeyMask, Modifier, RomImage};

const SECOND: KeyMask = KeyMask::SECOND;
const DIAMOND: KeyMask = KeyMask::DIAMOND;
const SHIFT: KeyMask = KeyMask::SHIFT;
const ALPHA: KeyMask = KeyMask::ALPHA;
const EQUALS: KeyMask = KeyMask::EQUALS;

/// What each order of keys leaves active.
const ORDERS: [(&[KeyMask], Option<Modifier>); 17] = [
    (&[], None),
    (&[SECOND], Some(Modifier::Second)),
    (&[SHIFT, SECOND], Some(Modifier::Second)),
    (&[SECOND, SECOND], None),
    (&[DIAMOND], Some(Modifier::Diamond)),
    (&[SECOND, DIAMOND], Some(Modifier::Diamond)),
    (&[DIAMOND, DIAMOND], None),
    (&[SHIFT], Some(Modifier::Shift)),
    (&[SECOND, SHIFT], Some(Modifier::Shift)),
    (&[SHIFT, SHIFT], None),
    (&[ALPHA], Some(Modifier::Alpha)),
    (&[ALPHA, ALPHA], Some(Modifier::AlphaLock)),
    (&[SECOND, ALPHA, EQUALS], Some(Modifier::AlphaLock)),
    (&[ALPHA, ALPHA, ALPHA], None),
    (&[SHIFT, ALPHA], Some(Modifier::CapitalLock)),
    (&[ALPHA, EQUALS], None),
    (&[SECOND, EQUALS], None),
];

fn check(start: &Calculator, model: CalculatorModel, rom: &RomImage) {
    let state = start.save_state();
    for (keys, expected) in ORDERS {
        let mut calc = Calculator::with_model(rom.clone(), model).unwrap();
        calc.load_state(&state).unwrap();
        for &key in keys {
            calc.press(key);
            seconds(&mut calc, 0.1);
            calc.release(key);
            seconds(&mut calc, 0.1);
        }
        seconds(&mut calc, 0.3);
        assert_eq!(calc.modifier(), expected, "{model} {keys:?}");
    }
}

#[test]
fn pedrom_shows_the_active_modifier() {
    for (model, file) in [
        (CalculatorModel::Ti89, "pedrom89.tib"),
        (CalculatorModel::Ti89Ti, "pedrom89ti.tib"),
    ] {
        let mut calc = pedrom(model);
        assert_eq!(calc.modifier(), None);
        seconds(&mut calc, 5.0);
        let rom = RomImage::from_path(path("tests/roms").join(file)).unwrap();
        check(&calc, model, &rom);
    }
}

#[test]
fn no_modifier_is_shown_when_it_is_off() {
    let mut calc = pedrom(CalculatorModel::Ti89);
    seconds(&mut calc, 5.0);
    for key in [SECOND, KeyMask::ON] {
        calc.press(key);
        seconds(&mut calc, 0.1);
        calc.release(key);
        seconds(&mut calc, 0.1);
    }
    seconds(&mut calc, 1.0);
    assert!(calc.display().pixels().iter().all(|&pixel| pixel == 0));
    assert_eq!(calc.modifier(), None);
}

/// Their status line has not been looked at yet.
#[test]
fn wide_models_show_no_modifier() {
    let mut calc = pedrom(CalculatorModel::Ti92Plus);
    seconds(&mut calc, 5.0);
    calc.press(SECOND);
    seconds(&mut calc, 0.3);
    assert_eq!(calc.modifier(), None);
}

fn check_ti(rom: RomImage, model: CalculatorModel) {
    let mut calc = Calculator::with_model(rom.clone(), model).unwrap();
    seconds(&mut calc, 40.0);
    calc.press(KeyMask::HOME);
    calc.release(KeyMask::HOME);
    seconds(&mut calc, 2.0);
    if calc.modifier() == Some(Modifier::AlphaLock) {
        // The Titanium's Apps screen turned it on.
        calc.press(ALPHA);
        calc.release(ALPHA);
        seconds(&mut calc, 1.0);
    }
    check(&calc, model, &rom);
}

#[test]
#[ignore = "needs TI's OS, which cannot be in the repository"]
fn ti_os_shows_the_active_modifier_on_the_titanium() {
    let rom = RomImage::from_path(path("../examples/TI89Titanium_OS.89u")).unwrap();
    check_ti(rom, CalculatorModel::Ti89Ti);
}

#[test]
#[ignore = "needs TI's OS, which cannot be in the repository"]
fn ti_os_shows_the_active_modifier_on_the_ti89() {
    let file = std::env::var_os("TI_89_ROM").expect("TI_89_ROM names the file");
    check_ti(RomImage::from_path(file).unwrap(), CalculatorModel::Ti89);
}
