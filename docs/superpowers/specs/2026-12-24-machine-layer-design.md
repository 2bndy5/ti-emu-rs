# Machine layer design

Date: 2026-12-24. Status: approved on 2026-12-24.

## Intent

`ti-emu-rs` should run real TI calculator operating systems well enough to be
the engine of the TI-89 mode in Abacus (`abacus-project`), where the real GUI
will live. The egui example here stays a small tool for testing and debugging.
Today the project does not compile against the current `m68k-emu`, and its
machine code has never run a ROM correctly. This design
replaces the code between the CPU and the GUI: memory, flash, ports, timers,
keyboard and screen.

### Goals

- The TI-89 (hardware 2), TI-89 Titanium (hardware 3), TI-92 Plus (hardware 2)
  and Voyage 200 (hardware 2) boot, show their screen and accept typing.
- The egui example runs at real speed, shows the screen and takes keys.
- Abacus can use the library as it is, on the desktop and in the browser.
- Every claim above is checked by an automated test that boots a real ROM.
- A run is repeatable: the same ROM and the same keys at the same clocks give
  the same result. Nothing in the library reads the computer's clock.

### Non-goals for this step

- The original TI-92 and hardware 1 models. They have a different screen
  controller and timer rate. They come next, see the roadmap.
- Link cable, sound, grayscale and breakpoints. The machine leaves room for
  them, and each gets its own step.
- The TI-89 mode itself. It is designed and built in `abacus-project`.
- Flash and RAM execution protection. The two systems tested do not need it.
- `no_std`. That remains a rule of `m68k-emu` only.

### What would make this a failure

- Another large file that decides everything by model.
- Behaviour that is guessed, or checked only by tests of its own registers.
- Code copied from TiEmu. The README promises that none is.

## Evidence

A throwaway machine of about 200 lines on the new core did the following on
2026-12-24. It is not part of either repo and will not be reused as code.

| ROM | Model | Result |
|---|---|---|
| PedroM 0.83 | TI-89 | boots, `12+34*5` gives 182 |
| PedroM 0.81 | TI-89, Titanium, TI-92 Plus, Voyage 200 | boots to its prompt |
| TI's Titanium OS | Titanium | installs, opens its Apps screen, `12+34*5` gives 182 on Home |

It ran 60 to 220 times faster than the real calculator.
Typing has not been tried on the TI-92 Plus or the Voyage 200.

## Approaches

1. **Rebuild the machine layer** (chosen by Brendan on 2026-12-24). New small
   modules around the new bus. It drops working-looking code and some API.
2. **Patch the current code.** It keeps the API and all five models, but the
   faults run through code that never worked.

## Structure

One `Calculator` owns the CPU. The CPU owns the `Machine`, which is the bus.
Each part of the hardware is one module that knows nothing about the others.

```text
ti-emu-m68k/src/
  calculator.rs      Calculator: load, run, keys, screen, save and restore
  model.rs           CalculatorModel and one table row of facts per model
  machine/mod.rs     Machine: address decoding and the M68kBus implementation
  machine/flash.rs   flash contents and its command state machine
  machine/ports.rs   the port bytes and the clock of hardware 3
  machine/timers.rs  the hardware tick and the interrupts it raises
  machine/keyboard.rs  the key matrix, minimum press time, ON key
  machine/screen.rs  turns screen memory into pixels
  state.rs           saved states, version 1
  rom.rs input.rs display.rs error.rs   kept, changed as described below
```

`models/` and `registers/` are deleted, about 3,000 lines with their tests.
`ARCHITECTURE.md` and the README are updated to match.

### Public API

```rust
let rom = RomImage::from_path("PedroM-89.89u")?;
let mut calc = Calculator::new(rom)?;       // the model comes from the ROM
calc.press(KeyMask::ENTER);
calc.release(KeyMask::ENTER);
calc.run(200_000);                          // clocks; returns clocks run
let screen: &DisplayBuffer = calc.display();
let saved: Vec<u8> = calc.save_state();
calc.load_state(&saved)?;
```

For debugging: `step()`, `registers()`, `peek(address) -> u8` (no side effects),
`is_asleep()`, and `Calculator::with_debugger(rom, debugger)`.
For the calculator's clock: `set_time(seconds_since_1997)`.

`run` cannot fail. A program that crashes the calculator leaves the CPU halted,
which `registers()` and a `run_state()` getter show. The `EmulationBackend`
trait goes: it has one implementation.

### What Abacus needs

- **The browser.** Everything but `RomImage::from_path` builds for
  `wasm32-unknown-unknown`. `RomImage::from_bytes` takes the same files, for a
  ROM that the user picks or drops. Nothing else touches files, threads or time.
- **Small steps.** `run` returns after the clocks asked for, so the app chooses
  how long it works per frame. `Calculator` is `Send`, so it can also run in a
  thread.
- **No crashes.** Whatever the ROM file, the saved state or the keys hold, the
  library returns an error or goes on. `unwrap`, `expect`, `panic!` and `unsafe`
  are not used outside tests, as in Abacus.
- **No UI library.** The crate does not depend on egui, so the versions used
  here and there may differ.
- **Licence.** Both projects are GPL version 3 or later.

Abacus is on crates.io, which refuses packages that depend on a local folder.
Before a release with this mode, `m68k-emu` and `ti-emu-m68k` must be published
there too, and `m68k-emu` needs a licence first. That does not hold up this step.

## Hardware behaviour

TiEmu and the hardware guide in `doc-ref/` are the references. TiEmu is read for
what it does, never copied.

### Models

| | TI-89 | Titanium | TI-92 Plus | Voyage 200 |
|---|---|---|---|---|
| Flash | 2 MB at `$200000` | 4 MB at `$800000` | 2 MB at `$400000` | 4 MB at `$200000` |
| Flash also seen at | `$400000` | - | `$200000` | - |
| RAM (256 KB) | repeats to `$1FFFFF` | `$000000`, `$200000`, `$400000` | as TI-89 | as TI-89 |
| Hardware ID | 3 | 9 | 1 | 8 |
| Gate array | 2 | 3 | 2 | 2 |
| Screen | 160 x 100 | 160 x 100 | 240 x 128 | 240 x 128 |
| Flash maker code | `$89` | `$B0` | `$89` | `$B0` |

The reset PC in the ROM and the model table identify the model:
`$8xxxxx` is a Titanium, `$4xxxxx` a TI-92 Plus. TI-89 and Voyage 200 both use
`$2xxxxx`. A `**TIFL**` container settles it with its device byte (offset `$30`:
`$98` for a TI-89, `$88` for the larger models), and a full dump with its
hardware ID. A raw `.tib` file has neither, so `Calculator::new` returns an error
that says so, and `Calculator::with_model(rom, model)` takes the model by hand.

All four run at 12 MHz with a hardware tick every 732 clocks, as in TiEmu.

### Memory

- Unmapped addresses read `$14` and ignore writes. Nothing raises a bus error.
- Accesses have no wait states. The hardware guide says the TI-89 needs none.
- Writing below `$000120` while bit 2 of `$600001` is set is dropped and raises
  interrupt 7.
- Ports: `$600000` repeats every 32 bytes to `$6FFFFF`; `$700000` (32 bytes, 256
  on the Titanium); `$710000` (256 bytes, Titanium only).

### ROM image

- The loader accepts `**TIFL**` containers, raw `.tib` files and full dumps.
  An upgrade goes at offset `$12000` of an otherwise erased (`$FF`) flash.
- The hardware block goes at `$108`, with its address at `$104`, because
  a real calculator has one and programs may read it. PedroM (TI-89) and TI's
  Titanium OS boot to the same screen without it. A full dump keeps its own.
- The start values for SSP and PC come after the marker `80 7F ???????? CC CC
  CC CC`, searched from `$12000`. The CPU starts there with `jump_to`.
  Vectors are no longer copied to address 0.

### Flash

Commands are taken one byte at a time, so the word `$1010` is a whole command:
`$10 $10` program the next two bytes, `$20 $D0` erase 64 KB, `$50` clear status,
`$90` identify, `$FF` read. Programming can only clear bits. After an erase or a
program, reads return all ones (which says "done") until `$FF`.

**Identify must work.** Without it, TI's OS takes a 4 MB chip for a larger one
and waits forever while erasing past its end. A word read at offset 0 returns
the maker code in the low byte and `$00B5` at offset 2. A byte read at offset 0
returns the maker code itself.

### Interrupts and timers

A raised interrupt stays pending until the CPU acknowledges it. All use
autovectors.

| Level | Source |
|---|---|
| 1 | every 64 ticks |
| 2 | a key goes down |
| 3 | every 16,384 ticks, if bit 2 of `$600015` is set |
| 4 | every tick, if bit 6 of `$60000C` is clear and bit 1 is set (the link can send) |
| 5 | the programmable timer `$600017` overflows |
| 6 | ON goes down |
| 7 | a protected write to low memory |

Levels 1, 3 and 5 need bit 1 of `$600015` set and bit 7 clear. (TiEmu lets level
3 run on hardware 2 with bit 1 clear; follow it.) Levels 1, 2, 3 and 5 are also
off while `$70001F` has bit 2 set and bit 1 clear.

The programmable timer runs while bit 3 of `$600015` is set. Bits 5-4 make it
advance every 1, 16, 128 or 8,192 ticks. It counts up to 0, raises level 5 there,
and on the next advance starts again from the value last written to `$600017`.

Bit 7 of `$70001D` flips every 192 ticks. Programs wait for it to change.
`$60000D` always reads `$40`. Writing `$60001A` or `$60001B` also clears a
pending interrupt 6 or 2.

### Sleep

Writing `$600005` stops the CPU clock until ON is pressed or an interrupt that
the written value enables is pending. The timers keep running.

`Calculator::run` steps the CPU. When a step wrote `$600005`, it stops stepping
and advances only the machine, one tick at a time, until something wakes the CPU
or the requested clocks are used up. Sleep therefore spans calls, and a
calculator that is switched off costs almost nothing and still wakes on ON.

Machine time is the CPU's clock plus the clocks slept. `m68k-emu` does not have
to change.

### Keyboard

`press` and `release` take effect at once, but a key stays down for at least
60 ms of calculator time. Otherwise a click shorter than one GUI frame is lost.
(50 ms was too short: PedroM looks at the keys only every 52 ms while it waits.)
The key tables in `input.rs` stay. The TI-89 table already matches TiEmu's. The
larger one gets a test against the hardware guide's matrix, and the missing TI-92 Plus and Voyage 200 keys (F6 to F8, hand, theta) are added.

### Screen

The picture starts at `$4C00`. A row is `(64 - port $600012) * 2` bytes, so 30
for the systems tested. A set bit is a dark pixel. `DisplayBuffer` holds one byte
per pixel, 0 for off and 255 for on; the GUI chooses the colours. The screen is
blank after `$60001C` is written with bits 5-2 all set, or `$70001D` with bit 1
clear. The last write to either port decides, as in TiEmu.

The hardware shows a private copy of `$4C00-$5BFF`, or of another 4 KB range
chosen by `$700017`. The first version reads RAM in the chosen range. The copy
matters for grayscale and comes with it.

### Titanium clock

It counts from the value given to `set_time`, in calculator time. The default is
0, which TI's OS shows as 1 January 1997, midnight.

### Saved states

`save_state` holds a tag, version 1, the model, the CPU (through `CpuState`),
RAM, flash and the state of every module. `load_state` changes nothing if the
data is damaged or for another model. A saved state contains the user's OS, so
its documentation says not to share it. The file, and when to write it, is the
GUI's business.

## The egui example

- Runs the clocks that match the real time since the last frame, at most
  100 ms, so a pause does not cause a burst.
- Draws dark pixels on a light background, without smoothing.
- Maps the computer's keyboard to calculator keys.
- Takes the ROM path as an argument, and by default loads PedroM, which is in
  the repo, instead of TI's OS, which is not.
- Keeps registers, memory dump, pause and step. The breakpoint and watchpoint
  boxes do nothing today and are removed until breakpoints exist.
- Adds on-screen buttons only as a plain grid. The designed GUI is in Abacus.

## Tests

- Each module: its own rules, written before the code.
- `tests/boot.rs`: PedroM boots on all four models, and the screen matches a
  stored picture. It then types `12+34*5` and compares again.
- The same test for TI's Titanium OS, and for Brendan's Voyage 200 backup when it
  is available. They are marked `#[ignore]`, because these ROMs must not be
  committed. They store only a checksum of the screen.
- `.gitignore` covers only `.89u` files today. It is widened first, so that a
  Voyage 200 or TI-92 backup cannot be committed by accident.
- The library builds for `wasm32-unknown-unknown`.
- Damaged ROM files and saved states give errors, tried with random changes.
- Saving in the middle of typing, restoring and continuing gives the same end
  state as never stopping.
- Sleep across several `run` calls equals one long call.

The three missing PedroM ROMs are copied from the TiEmu submodule into
`ti-emu-m68k/tests/roms/` with PedroM's licence note. PedroM is GPL version 2 or
later, which fits this GPLv3 repo. The submodule itself is not touched.

## Order of work

1. Memory, flash, ports, timers, sleep and ROM loading: PedroM boots on a TI-89.
2. Keyboard and screen: the calculation test passes.
3. The other three models, then TI's Titanium OS.
4. Saved states.
5. The egui example, and removal of the old code and documents.

The old modules are deleted at the start, because they do not compile.

## Roadmap after this step

Each of these gets its own design.

1. **The original TI-92**, tested with Brendan's ROM backup. It has
   [its own design](2026-12-24-original-ti92-design.md). It adds hardware 1:
   the timer tick of 427 clocks, the screen address in `$600010`, ROM instead of
   flash, and 128 KB of RAM.
2. **TI-89 mode in Abacus**, then link cable, grayscale, sound and breakpoints as
   needed.
3. **A custom calculator ROM**, once the emulator is verified. Rust is the first
   choice of language. Evidence from 2026-12-24, with unmodified Rust 1.100.1 and
   its `m68k-unknown-none-elf` target set to the 68000:
   - `core` builds, and a small `12+34*5` evaluator runs on `m68k-emu`.
   - Without optimisation it gives 182. At every optimised level it gives 12: a
     move placed between a comparison and its branch overwrites the flags. It
     looks like LLVM issue 152816.
   - `abacus-cas` is the wanted maths engine. It compiles for the 68000 without
     changes, to about 1.7 MB unoptimised or 0.9 MB for size. It does not work
     yet: unoptimised it calls every input an error, optimised it crashes at
     once. The unoptimised code also uses `MULU.L`, which the 68000 lacks.
   - Not tried: a real linker, a working heap in 256 KB of RAM, 32-bit
     multiply and divide, and the GCC backend for Rust, which may avoid the bug.

Before `ti-emu-m68k` is published:

- Leave the large `C-ref` submodule out of the package, with `exclude` in
  `Cargo.toml`.
- Publish `m68k-emu` first. Its README lists what that needs.

## Left to the builder

Names of private items, how the module states are encoded, and the number of
commits.
