# TI-Emu-68k Compatibility Patch Plan

This plan prioritizes behavioral parity with the C reference core in
`C-ref/tiemu/trunk/src/core`, ordered by emulator correctness impact.

## Phase 0: Baseline and Safety Net

- [ ] Add compatibility regression tests for currently known mismatches.
- [ ] Introduce model-specific fixtures (TI-89, TI-89 Titanium, TI-92, V200)
      for memory map, interrupt timing, and keyboard scan behavior.
- [ ] Add deterministic hardware-tick tests for AI1/AI3/AI5 cadence under
      varying port `0x15` control bits.

Acceptance criteria:

- Tests fail against known mismatches before code changes.
- Tests are grouped by subsystem: CPU, memory map, I/O, timer/interrupt.

## Phase 1: CPU Core Parity (Boot-Critical)

Goal: close the biggest behavioral gap first.

- [ ] Replace or augment the in-house CPU subset with a fuller 68k
      implementation path (preferred), while keeping current debug hooks.
- [ ] If full replacement is staged, add a dual-core abstraction:
      `InHouse` for tests, `Compat` for real emulation.
- [ ] Ensure exception entry, privilege checks, address errors, and interrupt
      masking semantics match reference behavior.

Acceptance criteria:

- ROM boot code no longer trips on unsupported opcodes.
- Traceable parity on common instruction sequences and exception vectors.

## Phase 2: Interrupt Model and Delivery Semantics

Goal: match pending interrupt behavior and service order.

- [ ] Change interrupt pending storage from "single max level" to bitmask of
      pending levels (1..7), preserving multiple concurrent IRQs.
- [ ] Preserve priority selection (highest pending first) and correct masking
      by SR interrupt mask.
- [ ] Align STOP/halt wake semantics to reference behavior for allowed levels
      (`ON`/AI6 and configured AI5..AI1 mask behavior).

Acceptance criteria:

- Multiple pending IRQ levels are retained and serviced in priority order.
- STOP wake behavior matches port `0x05` and interrupt mask interactions.

## Phase 3: Hardware Update Scheduling and Timing

Goal: improve instruction-to-hardware timing fidelity.

- [ ] Move from chunk-pre-scheduling to cycle/instruction-coupled hardware
      updates (or a faithful equivalent accumulator model).
- [ ] Keep HW1/HW2/HW4 update period constants and prescaler behavior aligned
      with reference.
- [ ] Fix AI3 gating edge case (`osc2_enabled || HW2` behavior).

Acceptance criteria:

- AI1/AI3/AI5 trigger points match expected tick boundaries.
- Timing-sensitive ROM routines no longer diverge due to batching artifacts.

## Phase 4: Memory and I/O Address Decoding Fidelity

Goal: ensure mapped/unmapped and ghosting behavior match per model.

- [ ] Rework TI-89 family broad I/O fallback to match model-specific IO1/IO2/IO3
      size and ghosting/non-ghosting rules.
- [ ] Normalize unmapped read/write behavior across full 24-bit space to match
      reference return values (`0x14` patterns) and write-ignore behavior.
- [ ] Revisit TI-89 boot-window remap handling at port `0x04` against actual
      reference behavior and hardware docs.

Acceptance criteria:

- Address decode tests pass for boundary and mirror regions on all models.
- Unmapped accesses produce reference-consistent values and side effects.

## Phase 5: Model-Specific Semantics (TI-92/TI-92+ and V200)

Goal: remove model conflation and fix ROM/flash semantics.

- [ ] Split TI-92 and TI-92+ behavior explicitly (memory map and ROM write
      semantics differ in reference).
- [ ] Ensure TI-92 EPROM/ROM write behavior follows intended compatibility mode.
- [ ] Validate V200 and TI-89 Titanium flash ID/write-state-machine details.

Acceptance criteria:

- TI-92 and TI-92+ tests run with distinct expected behavior.
- Flash and ROM write behavior matches each model family contract.

## Phase 6: Missing Peripheral Interrupt Sources

Goal: add missing IRQ producers affecting OS behavior.

- [ ] Implement link/DBUS Auto-Int 4 generation path with correct enable/status
      bit gating.
- [ ] Implement protected-memory violation Auto-Int 7 path (writes below
      `0x000120` with protection bit set).

Acceptance criteria:

- AI4 and AI7 trigger under the same control/status conditions as reference.
- Existing interrupt tests remain green.

## Phase 7: LCD and Keyboard Hardware Fidelity

Goal: align visible behavior and user input matrix semantics.

- [ ] Align HW2+ LCD default framebuffer/snoop initialization (`lcd_adr`)
      behavior with reference startup values.
- [ ] Verify TI-92/V200 keyboard matrix layout mapping against reference row/col
      tables and adjust `input.rs` mapping as needed.
- [ ] Re-validate ON key and key-edge interrupt semantics after matrix changes.

Acceptance criteria:

- Keyboard matrix tests for TI-89 and TI-92/V200 match expected row/column bits.
- Initial LCD behavior at reset matches model expectations.

## Phase 8: ROM Loading and Reset-Vector Compatibility

Goal: keep current usability while matching core boot behavior.

- [ ] Reconcile TIFL fake-ROM shaping with reference vector-table discovery and
      startup assumptions.
- [ ] Ensure reset SSP/PC resolution strategy is compatible across packaged ROM,
      upgrade payload, and model variants.

Acceptance criteria:

- All supported ROM input formats boot consistently.
- No regressions in existing `.89u`/`.9xu` loading workflows.

## Implementation Order (Recommended)

1. Phase 0 + CPU smoke tests
2. Phase 1 (CPU parity)
3. Phase 2 + Phase 3 (interrupt and timing)
4. Phase 4 + Phase 5 (memory map and model semantics)
5. Phase 6 + Phase 7 (peripherals)
6. Phase 8 (ROM loader compatibility polish)

## Suggested Milestone Branches

- `compat/cpu-core`
- `compat/irq-timing`
- `compat/memory-io-decode`
- `compat/model-split-ti92`
- `compat/peripheral-irq-lcd-kbd`

## Notes

- Keep each phase behind passing regression tests before moving forward.
- Avoid broad refactors across multiple phases in one PR.
- Prioritize correctness over micro-optimizations until parity is reached.
