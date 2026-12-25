# ti-emu-rs

This project is a workspace that has ports the various ti-calc projects.

- the [TiEmu](http://lpg.ticalc.org/prj_tiemu) project is ported to [ti-emu-m68k](/ti-emu-m68k).

Other projects may also be ported in the future, like [TiLP](http://lpg.ticalc.org/prj_tilp/index.html) and the [TilEm](http://lpg.ticalc.org/prj_tilem/).

The [egui example](/examples/egui-app) shows it in a window:

```bash
cargo run --release -p egui-app
```

## Scope

The rust ports shall be frontend-agnostic.
This is meant to improve portability and adoption.

## License

In keeping the spirit of the original ti-calc projects,
all code (and any assets) in this workspace is licensed under [GPLv3](/LICENSE).
