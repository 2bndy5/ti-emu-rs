# ti-emu-rs

This project is a workspace for emulators of TI graphing calculators.

- [ti-emu-m68k](/ti-emu-m68k) emulates the ones with a Motorola 68000. It follows the behavior of [TiEmu](http://lpg.ticalc.org/prj_tiemu).

Others may follow, such as the calculators with a Z80, which [TilEm](http://lpg.ticalc.org/prj_tilem/) emulates.

The [egui example](/examples/egui-app) shows a calculator in a window:

```bash
cargo run --release -p egui-app
```

## Scope

The crates shall be frontend-agnostic.
This is meant to improve portability and adoption.

## Releases

After each merge, [release-plz](https://release-plz.dev) opens or renews a pull request with the next versions and changelogs. Merging that one publishes the crates on [crates.io](https://crates.io/crates/ti-emu-m68k) and makes a release for each, with a tag such as `ti-emu-m68k/v0.2.0`.

## License

In keeping with the spirit of the original ti-calc projects,
all code (and any assets) in this workspace is licensed under [GPLv3](/LICENSE).
