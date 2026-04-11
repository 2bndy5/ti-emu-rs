# Architecture Overview

This document describes the current Rust source layout under `src/`.

## Source Tree

```text
src/
  lib.rs
  display.rs
  error.rs
  input.rs
  rom.rs
  models/
    backend.rs
    interrupts.rs
    machine_state.rs
    mod.rs
    memory_map.rs
    snapshots.rs
    tests.rs
    timer.rs
  registers/
    mod.rs
    lcd.rs
    keyboard.rs
    interrupt.rs
```

## Module Responsibilities

- `lib.rs`
  - Crate entry point.
  - Declares top-level modules and re-exports the public API.

- `error.rs`
  - Backend-wide error taxonomy.
  - Defines `BackendError` variants used across CPU, model, ROM, and snapshot
    paths.

- `display.rs`
  - Byte-per-pixel display transport types and helpers.

- `input.rs`
  - Input message transport and key bitflag handling.
  - Keyboard scan projection per calculator model.

- `rom.rs`
  - ROM image loading and validation helpers.

- `models/mod.rs`
  - Calculator model taxonomy (`CalculatorModel`, `ModelSpec`).
  - Central model namespace and backend/timing/register re-exports.

- `models/backend.rs`
  - Primary multi-model backend implementation (`ModelBackend`) and
    `EmulationBackend` trait.
  - Integrates CPU core execution, debugger controls, display/input flow, and
    snapshot persistence.

- `models/machine_state.rs`
  - Shared machine bus/state for TI-family models.
  - Implements mapped memory/register behavior, boot-window handling, input
    application, and display dirtiness tracking.

- `models/memory_map.rs`
  - TI-family memory-map profiles and address-region decoding.
  - Defines `TiMemoryMap` and `MemoryRegion`.

- `models/interrupts.rs`
  - Model-specific interrupt control scaffolding and register profile
    definitions.

- `models/timer.rs`
  - Emulation timing configuration (`EmulationTiming`).
  - Programmable timer logic and timer-generated interrupt event synthesis.

- `models/snapshots.rs`
  - Snapshot constants, cache container, and binary snapshot reader utilities.

- `models/tests.rs`
  - Integration and regression tests for backend behavior across supported
    models and debug/snapshot paths.

- `registers/`
  - Shared register block implementations used by model backends:
    - `lcd.rs`
    - `keyboard.rs`
    - `interrupt.rs`

## Design Notes

- Model backends are now flattened into shared modules under `models/` rather
  than per-model subdirectories.
- One `ModelBackend` implementation is parameterized by `CalculatorModel` and
  `ModelSpec`.
- Register blocks are grouped under `registers/` and shared across models.
- Public API remains exposed from crate root via `lib.rs` re-exports.
