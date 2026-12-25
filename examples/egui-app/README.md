# egui_app

Local example showing how to embed `ti-emu-m68k` in a simple `egui` application.

Run with:

```bash
cargo run --release -p egui-app
```

This starts PedroM on a TI-89. To start something else, name a file, and the
model if the file does not say it: `ti89`, `titanium`, `ti92`, `ti92plus` or
`v200`.

```bash
cargo run --release -p egui-app -- path/to/system.89u
cargo run --release -p egui-app -- ti-emu-m68k/tests/roms/pedromv2.tib v200
```

The CPU speed slider makes the calculator compute up to 10 times as fast as the
real one. Its timers and clock keep their speed.

The Titanium's clock is set to UTC, not to your local time.

## Keys

Click the buttons, or type. Characters go to the key with the same label, and:

| Computer | Calculator |
|---|---|
| Enter, Escape, Backspace, arrows, Home, F1-F8 | the same key |
| Delete | CLEAR |
| End | ON |
| Page Up, Page Down, Insert | 2nd, diamond, alpha |
| F9, F10 | APPS, MODE |
| `~` or `_` | (-) |

## Debugger

- Pause, resume, and step by one instruction
- Reset, which keeps only the flash, as taking out the batteries does
- CPU registers
- Memory (up to 256 bytes)

Note: this example depends on the local `ti-emu-m68k` crate via a relative path
and is not intended for publishing on crates.io.
