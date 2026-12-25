//! What the tests with real systems share.
#![allow(dead_code, clippy::unwrap_used)]

use std::path::{Path, PathBuf};
use ti_emu_m68k::{Calculator, CalculatorModel, KeyMask, RomImage};

pub const CALCULATION: [KeyMask; 8] = [
    KeyMask::D1,
    KeyMask::D2,
    KeyMask::ADD,
    KeyMask::D3,
    KeyMask::D4,
    KeyMask::MUL,
    KeyMask::D5,
    KeyMask::ENTER,
];

pub fn path(relative: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join(relative)
}

pub fn pedrom(model: CalculatorModel) -> Calculator {
    let file = match model {
        CalculatorModel::Ti89 => "pedrom89.tib",
        CalculatorModel::Ti89Ti => "pedrom89ti.tib",
        CalculatorModel::Ti92Plus => "pedrom9x.tib",
        _ => "pedromv2.tib",
    };
    let rom = RomImage::from_path(path("tests/roms").join(file)).unwrap();
    Calculator::with_model(rom, model).unwrap()
}

pub fn seconds(calc: &mut Calculator, seconds: f64) {
    calc.run((seconds * 12e6) as u64);
}

/// Taps the keys at once, and gives the calculator the time to see them.
pub fn type_keys(calc: &mut Calculator, keys: &[KeyMask]) {
    for &key in keys {
        calc.press(key);
        calc.release(key);
    }
    seconds(calc, 0.15 * keys.len() as f64);
}

/// The screen as text, with `#` for a dark pixel.
pub fn picture(calc: &Calculator) -> String {
    let screen = calc.display();
    screen
        .pixels()
        .chunks(screen.geometry().width)
        .flat_map(|row| {
            row.iter()
                .map(|&pixel| if pixel == 0 { '.' } else { '#' })
                .chain(['\n'])
        })
        .collect()
}

/// Compares the screen with `tests/screens/<name>.txt`.
///
/// `UPDATE_SCREENS=1` writes the file instead. Look at it before committing.
pub fn assert_screen(calc: &Calculator, name: &str) {
    let file = path("tests/screens").join(format!("{name}.txt"));
    let actual = picture(calc);
    if std::env::var_os("UPDATE_SCREENS").is_some() {
        std::fs::write(&file, &actual).unwrap();
    }
    let expected = std::fs::read_to_string(&file).unwrap_or_default();
    assert!(
        actual == expected.replace('\r', ""),
        "the screen is not {name}:\n{actual}"
    );
}
