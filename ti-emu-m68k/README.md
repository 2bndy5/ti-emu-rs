# ti-emu-m68k

This project is a frontend-agnostic emulator backend for Motorola 68000-based TI
graphing calculators.

The crate is designed as a reusable core that can be embedded into a desktop,
web, terminal, or game-engine frontend without changing emulator internals.

## Project goals

- Keep emulator logic independent of rendering and UI frameworks.
- Keep display output as a byte-per-pixel transport buffer.
- Keep input transport as a message with bitflags.
- Track [TiEmu] behavior as the primary compatibility reference.
- Grow model support through shared, testable backend infrastructure.

## Current status

The core architecture is in place and actively validated with unit tests.

Implemented high-level pieces:

- Shared backend trait abstractions.
- In-house 68k core with address-error exception handling.
- ROM image helpers with TI Flash container auto-detection.
- Cycle-driven stepping and frame-refresh scheduling.
- Keyboard matrix scanning via queued input messages.
- Complete memory-map decoding and register coverage for all models.
- MMIO register blocks (LCD, keyboard, interrupt) with full read/write semantics.
- Snapshot persistence (version 1) with round-trip state recovery.
- Modularized architecture: separate model backends (TI-89, TI-89 Ti, TI-92, TI-V200).
- Refactored cpu68k into traits layer with emulator submodule.

## Features

This crate uses optional Cargo features for extra capabilities.
No features are enabled by default.

- `logging`: enables backend logging messages via the `log` crate.
- `debugger`: enables debugger probe APIs and related event transport types.

Example usage:

```bash
cargo add ti-emu-68k --features logging,debugger
```

## Supported models

The shared backend supports these calculator models through `CalculatorModel`:

| Model | Status |
|---|---|
| TI-89 | Most complete implementation baseline |
| TI-89 Titanium | Supported through the shared TI-family backend |
| TI-92 | Supported through the shared TI-family backend |
| TI-V200 | Supported through the shared TI-family backend |

## Public API highlights

Common exports include:

- CalculatorModel and ModelSpec.
- BackendError, EmulationBackend, and FrameExecution.
- DisplayBuffer and related display structs.
- InputMessage, KeyMask, and KeyboardScan.
- ModelBackend.
- RomImage helper type.

ROM-loading convenience options:

- RomImage::new(bytes)
- RomImage::from_path(path)
- ModelBackend::load_rom_image(image)
- ModelBackend::load_rom_bytes(bytes)
- ModelBackend::load_rom_from_path(path)

## Quick start

```rust,no_run
use ti_emu_m68k::{
    EmulationBackend, InputMessage, KeyMask, M68kDebugProbe, M68kError,
    ModelBackend,
};

#[derive(Default)]
struct NullProbe;
impl M68kDebugProbe for NullProbe {}

fn drive_one_tick(backend: &mut dyn EmulationBackend) {
    backend
        .queue_input(InputMessage::press(KeyMask::ENTER))
        .expect("input accepted");
    let _frame = backend.step_cycles(1000).expect("step succeeds");
}

let mut backend = ModelBackend::<NullProbe>::new();

backend
    .load_rom_from_path("roms/ti89.rom")
    .expect("rom loads");

drive_one_tick(&mut backend);
```

## License

This project is licensed under GPLv3 or later.
The license was chosen to keep with the spirit of the [TiEmu] C/C++ project,
which was licensed under GPLv2.
Note, no code was copied from the TiEmu project, thus the difference in license.

[TiEmu]: http://lpg.ticalc.org/prj_tiemu/index.html
