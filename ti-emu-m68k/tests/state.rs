//! Saves and restores calculators that run real systems.
#![allow(clippy::unwrap_used)]

mod common;

use common::{CALCULATION, assert_screen, pedrom, seconds, type_keys};
use ti_emu_m68k::{CalculatorModel, Error};

#[test]
fn continuing_from_a_saved_state_changes_nothing() {
    let model = CalculatorModel::Ti89;
    let mut original = pedrom(model);
    seconds(&mut original, 5.0);
    type_keys(&mut original, &CALCULATION[..3]);
    // Save while 3 is down, and its release and 4 wait.
    for key in &CALCULATION[3..5] {
        original.press(*key);
        original.release(*key);
    }
    seconds(&mut original, 0.02);

    let mut restored = pedrom(model);
    restored.load_state(&original.save_state()).unwrap();
    assert!(restored.display() == original.display());
    for calc in [&mut original, &mut restored] {
        type_keys(calc, &CALCULATION[5..]);
        seconds(calc, 1.0);
        assert_screen(calc, "pedrom-ti89-restored-182");
    }
    assert!(original.save_state() == restored.save_state());
}

#[test]
fn a_refused_state_changes_nothing() {
    let mut calc = pedrom(CalculatorModel::Ti89);
    seconds(&mut calc, 0.1);
    let other = pedrom(CalculatorModel::Ti89Ti).save_state();
    let before = calc.save_state();

    let mut refuse = |bytes: &[u8], reason| {
        assert_eq!(calc.load_state(bytes), Err(Error::InvalidState(reason)));
        assert!(calc.save_state() == before);
    };
    refuse(b"", "it is not a saved state");
    refuse(
        b"some other file of enough bytes",
        "it is not a saved state",
    );
    refuse(&other, "it is from another model");
    refuse(&before[..before.len() - 1], "it is damaged");
    refuse(&before[..12], "it is damaged");

    let changed = |at: usize| {
        let mut bytes = before.clone();
        bytes[at] ^= 1;
        bytes
    };
    refuse(&changed(0), "it is not a saved state");
    refuse(&changed(8), "it is from another version");
    refuse(&changed(before.len() / 2), "it is damaged");
    refuse(&changed(before.len() - 1), "it is damaged");
}
