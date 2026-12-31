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

| Model | `CalculatorModel` | Status | Starts and calculates with |
|---|---|---|---|
| TI-89 (hardware 2) | `Ti89` | Supported | TI's OS 2.09 (by hand), PedroM 0.81 and 0.83 |
| TI-89 Titanium | `Ti89Ti` | Supported | TI's OS, PedroM 0.81 |
| TI-92 (the original, with 1 MB of ROM) | `Ti92` | Supported | TI's OS of November 1995 |
| TI-92 Plus (hardware 2) | `Ti92Plus` | Supported | TI's OS 2.09, PedroM 0.81 |
| Voyage 200 | `TiV200` | Supported | TI's OS 3.10, PedroM 0.81 |
| TI-92 II | | Not supported | |
| TI-89 and TI-92 Plus with hardware 1 | | Not supported | |

"Supported" means that TI's own system was tried. "Experimental" means that no
copy of TI's system was there to try, and only the free PedroM is tested.

The CPU, flash, timers, keyboard, screen, sleep, the Titanium's clock and saved
states are there. Not there yet:

- the link port, which always seems to have no cable
- shades of gray, which programs make by switching between pictures
- protection of the flash against writes, and the limits on running programs

### Known limits

What a program or an app can notice:

- Memory and screen never make the CPU wait, so programs that depend on exact
  timing can run a little too fast.
- Two ways to switch the screen off are ignored: bit 0 of `$600015`, and bit 4 of
  `$60001D` on hardware 1.
- On the Titanium, the ports at `$700000` repeat every 32 bytes instead of 256.
- The original TI-92 looks for 256 KB of RAM at its start. Which words are missing
  then is inferred, not measured. TI's system accepts it.
- The TI-92, TI-92 Plus and Voyage 200 have more than one ENTER key.
  `KeyMask::ENTER` is one of them, and the others cannot be pressed.

`Calculator::modifier` knows the marks of TI's systems and of PedroM on all models
but the original TI-92. `Calculator::is_busy` knows TI's systems there, since PedroM
does not show that it works. TI's systems for the TI-92 Plus and Voyage 200 lock
capitals with 2nd Z, but show no mark for it.

What to know about files:

- A ROM for the original TI-92 has exactly 1 MB, with the first stack pointer and
  PC in front. Fill a smaller one of your own with `$FF`.
- A saved state includes the CPU's speed, and the keys that were down. After
  loading one, set the speed that the user wants and release those keys.
- Until version 1.0, an update can make older saved states stop loading.
- Only load states that you trust. A damaged one is refused, but one that was
  changed on purpose can hold a key down until a reset.

## Quick start

```bash
cargo add ti-emu-m68k
```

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
Titanium's clock keep their speed, and so do the clocks that `run` takes. The
speed can be 1 MHz to 1 GHz, but the computer has to keep up with it.

You need your own copy of TI's systems. Their files are not in this repository.

## Features

- `logging`: reports events through the `log` crate. It is off by default.

## Tests

`cargo test` starts PedroM on the four models that it supports and compares the
screens with `tests/screens`. After an intended change,
`UPDATE_SCREENS=1 cargo test` writes new ones. Look at them before committing.

Tests that need TI's systems are ignored:

```bash
# needs examples/TI89Titanium_OS.89u
cargo test --release --test boot -- --ignored titanium
# any system for the Voyage 200
TI_V200_ROM=path/to/file cargo test --release --test boot -- --ignored --exact ti_os_starts_on_the_voyage_200
# an upgrade file for the Voyage 200, which identifies its model
TI_V200_ROM=path/to/file.v2u cargo test --release --test boot -- --ignored --exact ti_os_upgrade_detects_the_voyage_200
# an upgrade file for the TI-92 Plus, which identifies its model
TI_92_PLUS_ROM=path/to/file.9xu cargo test --release --test boot -- --ignored --exact ti_os_starts_on_the_ti92_plus
# the marks of the wide models, with both files
TI_V200_ROM=path/to/file.v2u TI_92_PLUS_ROM=path/to/file.9xu cargo test --release --test modifier -- --ignored ti92_plus voyage_200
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
