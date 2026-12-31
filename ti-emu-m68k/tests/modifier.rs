//! Tells which modifier key is active.
#![allow(clippy::unwrap_used)]

mod common;

use common::{path, pedrom, seconds};
use ti_emu_m68k::{Calculator, CalculatorModel, KeyMask, Modifier, RomImage};

const SECOND: KeyMask = KeyMask::SECOND;
const DIAMOND: KeyMask = KeyMask::DIAMOND;
const SHIFT: KeyMask = KeyMask::SHIFT;
const ALPHA: KeyMask = KeyMask::ALPHA;
const HAND: KeyMask = KeyMask::HAND;
const EQUALS: KeyMask = KeyMask::EQUALS;

/// Keys, and what they leave active.
type Order = (&'static [KeyMask], Option<Modifier>);

/// What each order of keys leaves active.
const ORDERS: [Order; 17] = [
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

/// The same for the wide models, which have no alpha.
const WIDE_ORDERS: [Order; 8] = [
    (&[], None),
    (&[SECOND], Some(Modifier::Second)),
    (&[SECOND, SECOND], None),
    (&[DIAMOND], Some(Modifier::Diamond)),
    (&[SHIFT], Some(Modifier::Shift)),
    (&[SHIFT, SHIFT], None),
    (&[HAND, SECOND], Some(Modifier::Second)),
    (&[SHIFT, KeyMask::Q], None),
];

/// PedroM takes the hand for alpha.
const PEDROM_HAND: [Order; 2] = [(&[HAND], Some(Modifier::Alpha)), (&[HAND, HAND], None)];

const TI_HAND: [Order; 5] = [
    (&[HAND], Some(Modifier::Hand)),
    (&[SECOND, HAND], Some(Modifier::Hand)),
    (&[SHIFT, HAND], Some(Modifier::Hand)),
    (&[DIAMOND, HAND], Some(Modifier::Hand)),
    (&[HAND, HAND], None),
];

fn check(start: &Calculator, rom: &RomImage, orders: &[Order]) {
    let model = start.model();
    let state = start.save_state();
    for &(keys, expected) in orders {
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
        check(&calc, &rom, &ORDERS);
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

#[test]
fn pedrom_shows_the_active_modifier_on_wide_models() {
    for (model, file) in [
        (CalculatorModel::Ti92Plus, "pedrom9x.tib"),
        (CalculatorModel::TiV200, "pedromv2.tib"),
    ] {
        let mut calc = pedrom(model);
        seconds(&mut calc, 5.0);
        let rom = RomImage::from_path(path("tests/roms").join(file)).unwrap();
        check(&calc, &rom, &WIDE_ORDERS);
        check(&calc, &rom, &PEDROM_HAND);
    }
}

#[test]
fn pedrom_never_shows_that_it_works() {
    let mut calc = pedrom(CalculatorModel::Ti89);
    assert!(!calc.is_busy());
    seconds(&mut calc, 5.0);
    assert!(!calc.is_busy());
}

/// Lets it count for a while.
fn check_busy(calc: &mut Calculator) {
    let keys = [
        KeyMask::CLEAR,
        KeyMask::D9,
        KeyMask::D9,
        KeyMask::D9,
        KeyMask::D9,
        KeyMask::POWER,
        KeyMask::D9,
        KeyMask::D9,
        KeyMask::D9,
        KeyMask::ENTER,
    ];
    for key in keys {
        calc.press(key);
        seconds(calc, 0.1);
        calc.release(key);
        seconds(calc, 0.1);
        if key != KeyMask::ENTER {
            seconds(calc, 0.3);
            assert!(!calc.is_busy());
        }
    }
    let mut was_busy = false;
    for _ in 0..300 {
        was_busy |= calc.is_busy();
        seconds(calc, 0.1);
    }
    assert!(was_busy && !calc.is_busy());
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
    check(&calc, &rom, &ORDERS);
    check_busy(&mut calc);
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

fn check_wide_ti(variable: &str, model: CalculatorModel) {
    let file = std::env::var_os(variable).expect("the variable names the file");
    let rom = RomImage::from_path(file).unwrap();
    let mut calc = Calculator::with_model(rom.clone(), model).unwrap();
    seconds(&mut calc, 45.0);
    // To the home screen.
    for key in [KeyMask::ESC, DIAMOND, KeyMask::Q] {
        calc.press(key);
        seconds(&mut calc, 0.1);
        calc.release(key);
        seconds(&mut calc, 0.1);
    }
    seconds(&mut calc, 3.0);
    check(&calc, &rom, &WIDE_ORDERS);
    check(&calc, &rom, &TI_HAND);
    check_busy(&mut calc);
}

#[test]
#[ignore = "needs TI's OS, which cannot be in the repository"]
fn ti_os_shows_the_active_modifier_on_the_ti92_plus() {
    check_wide_ti("TI_92_PLUS_ROM", CalculatorModel::Ti92Plus);
}

#[test]
#[ignore = "needs TI's OS, which cannot be in the repository"]
fn ti_os_shows_the_active_modifier_on_the_voyage_200() {
    check_wide_ti("TI_V200_ROM", CalculatorModel::TiV200);
}
