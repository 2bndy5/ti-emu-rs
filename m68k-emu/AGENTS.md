# Agent Tracking Log

## Constraints and guidelines

- Our primary sources of truth are [kept here in doc-ref/)](/doc-ref), which
  comprises of reference manuals (and a link in the
  [doc-ref/README](/doc-ref/README.md)).
- This crate will not use the `std` lib (`#![no_std]`) to support
  deployment in embedded-software. Use the `core` library instead.
- We don't care about regressions in the rust code until the m68k-emu crate hits
  v1.0 (true stability).
- run tests with `cargo test` to validate existing functionality.
- new functionality should be verified using new or existing tests.
  - new tests should be isolated to the module that the test is focused on.
  - code used to setup/teardown/mock for tests should not be duplicated in
    multiple modules. Duplicated code can be avoided by added it to a suitable
    module (guarded by `#[cfg(test)])`), and then importing it in other test
    modules as needed.
- code coverage can be measured with `cargo llvm-cov --json`. The JSON results
  are printed to stdout. This requires
  [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) installed.
- use `cargo clippy` to lint the project.
- use `cargo fmt` to format the project.
- add documentation comments for all publicly exposed API (structs, enums,
  functions, traits).
- use `cargo doc` to generate documentation for the project.
- adhere to the DRY (Don't Repeat Yourself) convention. If similar code is
  needed, then it should be abstracted into reusable parts.
- The snapshot versioning shall only support version 1. Any changes to snapshot
  implementation shall be considered a milestone towards snapshot version 1
  (stability). We will not be concerned with migrating from older iterations of
  snapshot implementations until this project is deployed.
