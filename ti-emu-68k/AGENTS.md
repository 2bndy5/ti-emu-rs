<!-- markdownlint-disable MD013 -->
# Agent Tracking Log

## Constraints and guidelines

- Our primary source of truth is the [TiEmu project][ti-emu-git-mirror] (written in C/C++).
- run tests with `cargo test` to validate existing functionality.
- new functionality should be verified using new or existing tests (wherever applicable).
- code coverage can be measured with `cargo llvm-cov --json`. The JSON results are printed to stdout. This requires [cargo-llvm-cov](https://github.com/taiki-e/cargo-llvm-cov) installed.
- use `cargo clippy` to lint the project.
- use `cargo fmt` to format the project.
- add documentation comments for all publicly exposed API (structs, enums, functions, traits).
- use `cargo doc` to generate documentation for the project.
- adhere to the DRY (Don't Repeat Yourself) convention. If similar code is needed, then it should be abstracted into reusable parts.

[ti-emu-git-mirror]: https://github.com/debrouxl/tiemu

## Active tasks

## Completed

- [x] probe transport: add backend debugger controls (pause/resume, paused single-step, register/memory inspect, breakpoint/watchpoint signaling) over `EmulationProbe`.
- [x] probe schema: add stable versioned probe envelopes (`PROBE_EVENT_SCHEMA_VERSION`, `ProbeEventEnvelope`) and preserve compatibility via default `on_event_envelope` forwarding.
- [x] add a debugger probe transport layer on top of `EmulationProbe` (pause/resume, single-step, register/memory inspect, breakpoint/watchpoint events).
- [x] define a stable probe event schema and versioning rules so frontends can consume traces/debug events without tight coupling to backend internals.
- [x] ROM loader: align `.89u`/`.9xu` parsing with TiEmu-style TIFL record handling (including optional outer `License` wrapper), add malformed-container rejection coverage, and verify bundled `examples/TI89Titanium_OS.89u` extraction.
- [x] ROM loader: add TiEmu-style fake-image shaping for parsed upgrade payloads (payload mapped at `0x12000`, FLASH marker byte set) with standalone reset-vector mirroring compatibility and targeted tests.
- [x] refactor the cpu68k.rs module as an in-house M68k implementation
- [x] TI-89 Titanium: implement model-accurate memory map and register behavior beyond scaffold support.
- [x] use `thiserror` crate to derive all errors
- [x] TI-92: implement model-accurate memory map and register behavior beyond scaffold support.
- [x] TI-V200: implement model-accurate memory map and register behavior beyond scaffold support.
- [x] TI-92/TI-V200: add runtime MMIO isolation tests proving LCD alias writes (0x60001C-0x60001E) preserve keyboard row-select state and keyboard row-select writes preserve LCD alias readback.
- [x] TI-92/TI-V200: add snapshot round-trip tests proving 0x60001C/0x60001D LCD alias state is restored after cache save/load.
- [x] TI-92/TI-V200: add runtime tests proving write-only alias 0x60001E leaves 0x60001C/0x60001D LCD alias readback unchanged.
- [x] TI-92/TI-V200: add runtime LCD-alias masking tests proving 0xff writes at 0x60001C/0x60001D clamp to documented control/contrast bitfields.
- [x] TI-92/TI-V200: validate keyboard status/column write-rejection paths are side-effect free and preserve row-select state.
- [x] TI-92/TI-V200: add runtime keyboard reset-default tests proving row-select mask and status/column ports return to documented idle values after reset.
- [x] TI-92/TI-V200: add runtime keyboard-port tests proving row-select writes at 0x600018/0x600019 stay clamped to the documented 10-bit row mask.
- [x] TI-92/TI-V200: add runtime keyboard-port tests proving status (0x60001a) and column mask (0x60001b) registers are readable but reject writes as unmapped-at-write semantics.
- [x] TI-92/TI-V200: add runtime MMIO boundary tests proving 0x600021 remains the interrupt status alias while 0x600022 is unmapped.
- [x] TI-92/TI-V200: add runtime MMIO boundary tests proving 0x60001b remains the keyboard-register tail while 0x60001c transitions into LCD alias register space.
- [x] TI-92/TI-V200: add runtime MMIO boundary tests proving 0x60001f remains an unmapped LCD-side hole while 0x600020 stays a valid interrupt control register.
- [x] TI-92/TI-V200: restore compatibility for loading snapshot version 4 (without interrupt scaffold bytes) and add downgrade-coverage tests proving interrupt control defaults recover correctly.
- [x] TI-92/TI-V200: add snapshot round-trip tests proving disabled interrupt control state remains disabled after restore and blocks periodic delivery.
- [x] TI-92/TI-V200: persist scaffold interrupt control/pending scheduling state in snapshots and add model round-trip tests proving control/status bytes are restored.
- [x] TI-92/TI-V200: add runtime boundary tests proving 0x3fffff stays unmapped while 0x400000 remains ROM read-only.
- [x] TI-92/TI-V200: add runtime boundary tests proving 0x5fffff remains ROM read-only while 0x600000 transitions to writable LCD MMIO.
- [x] TI-92/TI-V200: add runtime bus-level tests proving 0x400000 ROM reads are stable, 0x400000 writes remain read-only, and 0x200000 accesses are unmapped.
- [x] TI-92/TI-V200: align shared memory-map ROM decode to the documented 0x400000-0x5fffff window and add profile tests proving 0x200000 is unmapped while 0x400000 remains ROM-backed.
- [x] TI-89 Titanium: add guard coverage proving remap control only affects the low boot window while the 0x200000 ROM window and 0x400000 ROM/RAM decode boundary remain stable.
- [x] TI-89/TI-89 Titanium: add reset and snapshot round-trip coverage tests proving boot-window remap state is restored predictably across lifecycle operations.
- [x] TI-89/TI-89 Titanium: implement the documented 0x600004 boot-window remap control for low-memory ROM/RAM aliasing, persist remap state in snapshots, and cover remap behavior with model tests.
- [x] TI-89: implement the documented 0x600004 boot-window remap control, expose ROM at 0x200000-0x3fffff, persist the remap state in snapshots, and cover low-memory alias behavior with model tests.
- [x] TI-89/TI-89 Titanium: route the documented LCD base/timing ports through 0x600010-0x600013, drop the old 0x600004-0x600009 framebuffer scaffold exposure, and cover the corrected MMIO layout with model tests.
- [x] TI-89/TI-89 Titanium: implement the documented programmable timer register at 0x600016 low byte, persist its state in snapshots, and cover reload/autovector behavior with model tests.
- [x] TI-92/TI-V200: extend model interrupt register profile with per-model periodic Hz and autovector level metadata and route schedule/level dispatch through it.
- [x] TI-92/TI-V200: define a shared model interrupt register profile and route control/status handling through explicit profile metadata.
- [x] TI-92/TI-V200: validate helper-level control writes also honor mapped bit masks and ignore unrelated control bits.
- [x] TI-92/TI-V200: constrain interrupt control/status register handling to mapped bit semantics and validate unrelated-bit masking with port-level tests.
- [x] TI-92/TI-V200: validate control-port disable writes clear pending state even without explicit ack-bit writes.
- [x] TI-92/TI-V200: align interrupt enable/disable helper APIs with mapped control-port bit semantics and verify helper/port parity in model tests.
- [x] TI-92/TI-V200: route scaffold interrupt helper APIs through mapped control-port reads/writes and verify helper/port parity in model tests.
- [x] TI-92/TI-V200: add control-write edge-case tests for disable+ack transitions and re-enable delivery behavior.
- [x] TI-92/TI-V200: add port-level tests proving pending status clears after interrupt consumption by the CPU.
- [x] TI-92/TI-V200: validate interrupt control reset defaults and status-alias no-op/ack write behavior with model tests.
- [x] TI-92/TI-V200: extend scaffold interrupt mapping to a two-byte control/status register block and cover status-alias behavior tests.
- [x] TI-92/TI-V200: bind scaffold interrupt control/status to a concrete memory-mapped port and add port-level read/write coverage tests.
- [x] TI-92/TI-V200: add scaffold interrupt control/status semantics and pending-clear coverage tests.
- [x] TI-92/TI-V200: add internal interrupt control scaffold state (enable/pending) and route periodic delivery through it.
- [x] TI-92/TI-V200: add disable-path pending-interrupt clear semantics and coverage tests for periodic scaffold control.
- [x] TI-92/TI-V200: add deterministic periodic interrupt scaffold toggling with disable/re-enable coverage tests.
- [x] TI-92/TI-V200: add interrupt scaffold enable/disable control and cover with model tests.
- [x] TI-92/TI-V200: refine periodic interrupt scaffold with model-specific autovector levels and coverage tests.
- [x] TI-92/TI-V200: tune minimal periodic interrupt scaffold with model-specific cadence and coverage tests.
- [x] TI-92/TI-V200: add minimal periodic model interrupt source scaffold and cover delivery without TI-89 latch registers.
- [x] TI-92/TI-V200: ensure write-only LCD alias 0x60001E does not produce display-dirty side effects and cover with model tests.
- [x] TI-92/TI-V200: verify write-only LCD alias 0x60001E is side-effect free for LCD register state.
- [x] TI-92/TI-V200: validate reset-time defaults and write-only behavior across LCD alias ports 0x60001C-0x60001E.
- [x] TI-92/TI-V200: treat LCD alias writes at 0x60001C/0x60001D as documented bitfield overwrites and cover with model tests.
- [x] TI-92/TI-V200: accept write-only behavior for LCD port 0x60001E and cover with model tests.
- [x] TI-92/TI-V200: gate shared autovector interrupt delivery to TI-89 only and harden unmapped interrupt register access tests.
- [x] TI-92/TI-V200: keep TI-89 synthetic interrupt latch registers unmapped and cover with model tests.
- [x] TI-92/TI-V200: implement LCD-side behavior for port 0x60001C/0x60001D aliases and cover with model tests.
- [x] TI-92/TI-V200: decode port 0x60001C as LCD-side register space in model memory maps and cover with tests.
- [x] Add TI-92/TI-V200 model memory map profile in shared core with model-sized ROM/RAM backing and coverage tests.
- [x] Add focused memory-map unit tests and boundary coverage (`src/models/memory_map_tests.rs`).
- [x] Run full test suite and fix doc tests; all tests passing locally.
- [x] TI-89: harden shared multi-model backend core against TIEmu parity expectations.
- [x] Start multi-model support by extracting model-configurable backend core and adding TI-92/TI-V200 backend scaffolds.
- [x] Serialize and restore CPU core-internal state in TI-89 snapshots for execution continuity.
- [x] Expand snapshot tests to cover in-memory round-trip and file-path round-trip.
- [x] Add customizable snapshot cache file path and disk persistence/restore flow.
- [x] Add snapshot cache core to `Ti89Backend` with binary encode/decode and in-memory caching.
- [x] Define snapshot caching roadmap for TI-89 backend and start Task 1.
- [x] Start wiring TI-89 interrupt and exception-producing devices so the r68k integration is exercised beyond straight-line execution.
- [x] Add a ROM boot smoke test that exercises a small real instruction sequence through ti89.rs.
- [x] Replace NullM68kCore with a real 68k core behind the existing integration trait.
- [x] Implement the TI-89 memory map, ROM loading, and LCD registers behind the existing backend trait.
- [x] Add a 68k execution core integration layer and drive step_cycles from real timing behavior.
- [x] Expand KeyMask from the initial control set to the full keyboard matrix used by TI-89 and later TI-92/TI-V200.
- [x] Cross-check the current TI-89 keyboard register block against TIEmu and adjust offsets/polarity if needed.
