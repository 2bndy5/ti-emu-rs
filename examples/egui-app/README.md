egui_app
======

Local example showing how to embed `ti-emu-68k` in a simple `egui` application.

Run with:

```bash
cargo run -p egui-app
```

Debugger controls in-app:

- Pause/Resume execution
- Single-step by 1,000 cycles
- Add/remove breakpoints by PC address
- Add/remove watchpoints by memory address
- Inspect CPU registers
- Inspect memory ranges (up to 256 bytes per request)

Note: this example depends on the local `ti-emu-68k` crate via a relative path
and is not intended for publishing on crates.io.
