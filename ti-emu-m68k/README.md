# ti-emu-m68k

This project is a frontend-agnostic emulator backend for Motorola 68000-based TI
graphing calculators.

The crate is designed as a reusable core that can be embedded into a desktop,
web, terminal, or game-engine frontend without changing emulator internals.

## Project goals

- Keep emulator logic independent of rendering and UI frameworks.
- Keep display output as a buffer with one byte per pixel.
- Track [TiEmu] behavior as the primary compatibility reference.
- Never read the computer's clock, so that the same calls always give the same
  result.

## Current status

These systems start and calculate:

| Model | `CalculatorModel` | Tested with |
|---|---|---|
| TI-89 (hardware 2) | `Ti89` | PedroM 0.81 and 0.83 |
| TI-89 Titanium | `Ti89Ti` | PedroM 0.81, TI's OS |
| TI-92 Plus (hardware 2) | `Ti92Plus` | PedroM 0.81 |
| Voyage 200 | `TiV200` | PedroM 0.81 |
| TI-92 (the original, with 1 MB of ROM) | `Ti92` | TI's OS of November 1995 |

The CPU, flash, timers, keyboard, screen, sleep, the Titanium's clock and saved
states are there. Not there yet:

- the TI-92 II, and the TI-89 and TI-92 Plus with hardware 1
- the link port, which always seems to have no cable
- shades of gray, which programs make by switching between pictures
- protection of the flash against writes, and the limits on running programs

## Quick start

```rust
use ti_emu_m68k::{Calculator, CalculatorModel, KeyMask, RomImage};

fn main() -> Result<(), ti_emu_m68k::Error> {
    // PedroM is free software. An upgrade file from TI also works, and says
    // itself which model it is for: `Calculator::new(rom)`.
    let rom = RomImage::from_path("tests/roms/pedrom89.tib")?;
    let mut calculator = Calculator::with_model(rom, CalculatorModel::Ti89)?;

    // An app runs a little in each frame, such as a 60th of a second.
    let second = calculator.model().clocks_per_second();
    calculator.run(5 * second);
    calculator.press(KeyMask::D7);
    calculator.release(KeyMask::D7);
    calculator.run(second);

    let screen = calculator.display();
    for row in screen.pixels().chunks(screen.geometry().width).take(30) {
        let row: String = row.iter().map(|&p| if p == 0 { ' ' } else { '#' }).collect();
        println!("{row}");
    }
    Ok(())
}
```

`RomImage::from_bytes` reads a ROM that is already in memory, which is the only
way in a browser. `Calculator::save_state` and `load_state` keep a calculator
between two sessions.

`Calculator::set_clock_speed` makes the CPU faster or slower than the real one,
for example for a system of your own that computes a lot. Timers, keys and the
Titanium's clock keep their speed, and so do the clocks that `run` takes.

You need your own copy of TI's systems. Their files are not in this repository.

## Features

- `logging`: reports events through the `log` crate. It is off by default.

## Tests

`cargo test` starts PedroM on the four models that it supports and compares the screens with
`tests/screens`. After an intended change, `UPDATE_SCREENS=1 cargo test` writes
new ones. Look at them before committing.

Tests that need TI's systems are ignored:

```bash
# needs examples/TI89Titanium_OS.89u
cargo test --release --test boot -- --ignored titanium
# any system for the Voyage 200
TI_V200_ROM=path/to/file cargo test --release --test boot -- --ignored voyage
# a dump of the original TI-92
TI_92_ROM=path/to/file cargo test --release --test boot -- --ignored original_ti92
```

## License

This project is licensed under GPLv3 or later.
The license was chosen to keep with the spirit of the [TiEmu] C/C++ project,
which was licensed under GPLv2.
Note, no code was copied from the TiEmu project, thus the difference in license.

PedroM in `tests/roms` is by Patrick Pelissier and licensed under GPLv2 or later.
Its source is next to it.

[TiEmu]: http://lpg.ticalc.org/prj_tiemu/index.html
