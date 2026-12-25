<!-- markdownlint-disable MD013 -->
# Instructions for agents

## Constraints and guidelines

- Our primary source of truth is the [TiEmu project](https://github.com/2bndy5/tiemu) (written in C).
  It is under the GPL, version 2, so learn from it but do not copy code.
- The hardware is described in [doc-ref/](doc-ref).
- We don't care about regressions in the rust code until
  the ti-emu-m68k crate hits v1.0 (true stability).
- run tests with `cargo test` to validate existing functionality.
- never commit a ROM from TI. PedroM is free software and may be used in tests.
- new functionality should be verified using new or existing tests.
  - new tests should be isolated to the module that the test is focused on.
    Tests that run a real operating system are in `tests/`.
  - code used to setup/teardown/mock for tests should not be duplicated in multiple modules.
    Duplicated code can be avoided by adding it to a suitable module (guarded by `#[cfg(test)]`),
    and then importing it in other test modules as needed.
- code coverage can be measured with `cargo llvm-cov --json`. The JSON results are printed to stdout. This requires [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) installed.
- use `cargo clippy` to lint the project.
- use `cargo fmt` to format the project.
- add documentation comments for all publicly exposed API (structs, enums, functions, traits).
- use `cargo doc` to generate documentation for the project.
- adhere to the DRY (Don't Repeat Yourself) convention. If similar code is needed, then it should be abstracted into reusable parts.
- write commits and pull request titles as [Conventional Commits](https://www.conventionalcommits.org).
  A pull request is squashed into one commit that has its title, and the changelog is made from it.
- do not edit `CHANGELOG.md` or the version by hand, since `release-plz` does.
- to try changes of a local `m68k-emu` that are not published yet, add
  `--config 'patch.crates-io.m68k-emu.path="../m68k-emu"'` to a cargo command. Do not commit the changed `Cargo.lock`.
- The snapshot versioning shall only support version 1.
  Any changes to snapshot implementation shall be considered a
  milestone towards snapshot version 1 (stability).
  We will not be concerned with migrating from older iterations of
  snapshot implementations until the ti-emu-m68k crate hits v1.0.
