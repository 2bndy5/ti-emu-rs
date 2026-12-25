# Machine Layer Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:subagent-driven-development or superpowers:executing-plans to implement this plan task-by-task. Steps use checkbox (`- [ ]`) syntax for tracking.

**Goal:** `ti-emu-m68k` runs PedroM on four calculator models and TI's Titanium OS, behind a small `Calculator` type that Abacus can use.

**Architecture:** `Calculator` owns the `m68k-emu` CPU, which owns `Machine`, the bus. Flash, ports, timers, keyboard and screen are separate modules that do not know each other; `Machine` connects them. Machine time is the CPU's clock plus the clocks slept.

**Tech Stack:** Rust 2024, `m68k-emu` (path dependency), `bitflags`, `thiserror`, optional `log`. The example uses `eframe` 0.34.

**Spec:** `docs/superpowers/specs/2026-12-24-machine-layer-design.md`

## Global Constraints

- Work in `C:\dev\ti-emu-rs` on branch `init-impl`. No push, no merge.
- Never change anything in the submodule `ti-emu-m68k/C-ref`. Read TiEmu for behaviour; never copy or transliterate its code.
- Never commit a TI ROM. `examples/TI89Titanium_OS.89u` stays untracked.
- `.pre-commit-config.yaml` has an uncommitted change that is not ours. Commit by path, never with `git add -A`.
- No `unwrap`, `expect`, `panic!` or `unsafe` outside tests. Every public item has a doc comment.
- Nothing in the library reads the computer's clock. Only `RomImage::from_path` touches files, and it does not exist on `wasm32`.
- 12,000,000 clocks per second. One hardware tick is 732 clocks. All multi-byte values are big-endian, except the size field in a `**TIFL**` file.
- Before each commit: `cargo test -p ti-emu-m68k`, `cargo clippy -p ti-emu-m68k --all-targets --all-features -- -D warnings`, `cargo fmt`.
- Commit messages end with `Co-Authored-By: Claude Opus 5.6 <noreply@anthropic.com>`.

## Review Focus

1. **A key pressed and released within one app frame** must still reach the OS, and so must the same key twice in a row. Pinned in Task 5.
2. **A damaged or hostile saved state**, also one with a valid checksum, gives an error or keeps running. It never panics or loops for ages. Pinned in Task 9.
3. **A ROM for another model, a text file or an empty file** gives an error that says what is wrong. Pinned in Task 2.
4. **A calculator that is switched off** costs almost nothing, and still wakes on ON. Pinned in Task 6.
5. **A crashed program** (CPU halted) leaves `run` returning normally, with `run_state()` saying so. Pinned in Task 6.

## Decisions this plan adds to the design

- **Interrupt 4** is raised on each tick while bit 6 of `$60000C` is clear and bit 1 is set (link on, "transmitter empty" asked for). `$60000D` always reads `$40`. The probe needed no more.
- **`$70001D` bit 7** flips every 192 ticks. Programs wait for it to change, so a constant value would hang them.
- **Writing `$60001A` or `$60001B`** also clears pending interrupt 6 or 2, as the hardware guide says.
- **Key changes are a queue.** Each change of a key waits until 60 ms after that key's last change, and later changes wait behind it. This gives the minimum press time and keeps fast typing in order.
- **`run` makes up for overshoot.** The last instruction of a call may end late; the next call runs that much less. So many short calls equal one long call.
- The tick number is not stored. It is machine time divided by 732.
- `$700014`, the slow clock of hardware 2, is a plain port for now.

## Files

| File in `ti-emu-m68k/` | Responsibility |
|---|---|
| `src/model.rs` | `CalculatorModel` and the facts of each model |
| `src/error.rs` | `Error` |
| `src/rom.rs` | Reads ROM files, builds the flash contents, finds the start |
| `src/machine/mod.rs` | `Machine`: address decoding, bus, interrupts, sleep |
| `src/machine/flash.rs` | Flash contents and commands |
| `src/machine/ports.rs` | Port bytes and the Titanium's clock |
| `src/machine/timers.rs` | Programmable timer, timed interrupts |
| `src/machine/keyboard.rs` | Key queue and matrix |
| `src/machine/screen.rs` | Screen memory to pixels |
| `src/calculator.rs` | `Calculator`, the public type |
| `src/state.rs` | Saved states |
| `src/input.rs`, `src/display.rs` | Kept: key tables, pixel buffer |
| `tests/common/mod.rs`, `tests/boot.rs`, `tests/state.rs`, `tests/robustness.rs` | Real ROMs, end to end |
| `tests/roms/`, `tests/screens/` | PedroM, and the expected pictures as text |

Deleted: `src/models/`, `src/registers/`, `ARCHITECTURE.md` (its content moves into module docs).

---

### Task 1: Clear the ground

**Files:** Create `src/model.rs`, `tests/roms/*`. Modify `src/lib.rs`, `src/error.rs`, `src/input.rs`, `src/rom.rs`, `.gitignore`, `.gitattributes`, `Cargo.lock`. Delete `src/models/`, `src/registers/`, `ARCHITECTURE.md`.

**Interfaces — produces:**

```rust
#[non_exhaustive]
pub enum CalculatorModel { Ti89, Ti89Ti, Ti92Plus, TiV200 }
impl CalculatorModel {
    pub const ALL: [Self; 4];
    pub const fn display_geometry(self) -> DisplayGeometry;
    pub(crate) const fn spec(self) -> ModelSpec;
}
pub(crate) struct ModelSpec {
    pub flash_base: u32, pub flash_size: usize, pub flash_maker: u8,
    pub hardware_id: u32, pub gate_array: u32,
}
pub enum Error { /* thiserror */
    Io(String), NotARom, DamagedRom, RomTooLarge { size: usize, capacity: usize },
    UnknownModel, WrongModel { rom: CalculatorModel, chosen: CalculatorModel },
    InvalidState(&'static str),
}
```

`Ti92` leaves the enum until the TI-92 step. `BackendError` becomes `Error`. `InputMessage` and `DisplayUpdate` go; `KeyMask`, `KeyboardScan` (now `pub(crate)`) and the tables stay.

- [ ] **Step 1: Commit the approved design and this plan.** `git add docs && git commit -m "docs: design and plan of the machine layer" -- docs`
- [ ] **Step 2: Widen `.gitignore`** to `*.89u *.9xu *.v2u *.rom *.tib *.img`, with exceptions `!examples/PedroM-89.89u` and `!ti-emu-m68k/tests/roms/*.tib`. Mark `*.tib`, `*.89u`, `*.bz2` as `binary` in `.gitattributes`.
  Check: `git check-ignore examples/x.rom examples/x.v2u examples/x.9xu` prints all three.
- [ ] **Step 3: Copy the PedroM files** `pedrom89.tib`, `pedrom89ti.tib`, `pedrom9x.tib`, `pedromv2.tib`, `pedrom.txt` and `pedrom-src.tar.bz2` from `C-ref/tiemu/branches/tiemu-2/pedrom/` to `tests/roms/`. The GPL asks for the source next to the program.
  Check: `git -C ti-emu-m68k/C-ref status --short` prints nothing.
- [ ] **Step 4: Write the failing test** in `src/model.rs`:

```rust
#[test]
fn each_model_has_its_own_flash_and_screen() {
    let facts = |m: CalculatorModel| {
        let (s, g) = (m.spec(), m.display_geometry());
        (s.flash_base, s.flash_size >> 20, s.flash_maker, s.hardware_id, s.gate_array, g.width, g.height)
    };
    assert_eq!(facts(CalculatorModel::Ti89), (0x20_0000, 2, 0x89, 3, 2, 160, 100));
    assert_eq!(facts(CalculatorModel::Ti89Ti), (0x80_0000, 4, 0xB0, 9, 3, 160, 100));
    assert_eq!(facts(CalculatorModel::Ti92Plus), (0x40_0000, 2, 0x89, 1, 2, 240, 128));
    assert_eq!(facts(CalculatorModel::TiV200), (0x20_0000, 4, 0xB0, 8, 2, 240, 128));
}
```

- [ ] **Step 5: Delete the old modules, add `model.rs`**, and change `input.rs`, `rom.rs`, `error.rs` and `lib.rs` until the crate compiles. Tests in `input.rs` that use `Ti92` use `Ti92Plus`; those of `InputMessage` go.
- [ ] **Step 6: Run** `cargo test -p ti-emu-m68k`. Expected: PASS, and `git status --short` lists no file under `C-ref`.
- [ ] **Step 7: Commit** `refactor!: remove the machine code that never ran a ROM`, including `Cargo.lock`.

---

### Task 2: ROM files

**Files:** Modify `src/rom.rs`. Test in the same file.

**Interfaces — produces:**

```rust
impl RomImage {
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error>;
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, Error>;
    pub fn model(&self) -> Option<CalculatorModel>;
    pub(crate) fn flash(&self, model: CalculatorModel) -> Result<Vec<u8>, Error>;
}
pub(crate) struct Start { pub stack: u32, pub pc: u32 }
pub(crate) fn find_start(flash: &[u8]) -> Option<Start>;
```

Rules:

- `**TIFL**` file: read records one after the other. Skip a record named `License` (any case); when its payload itself starts with `**TIFL**`, continue inside it. The first other record is the upgrade. Record: device byte at `$30`, little-endian size at `$4A`, data at `$4E`.
- Without that tag: exactly 2 or 4 MB is a full dump. Anything smaller with a start marker in its first 512 bytes is an upgrade (`.tib`). Otherwise `NotARom`.
- An upgrade goes to offset `$12000` of a flash filled with `$FF`. Byte `$65` is `$F0`. The hardware block follows: long at `$104` = flash base + `$108`; at `$108` the word 24, then the longs hardware ID, gate array − 1, 1, 1, 1, gate array.
- A full dump is used as it is.
- `from_bytes` also calls `find_start` on what it read: without a start, a `**TIFL**` file is `DamagedRom` and anything else `NotARom`.
- `find_start` searches from `$12000` for `80 7F`, any four bytes, `CC CC CC CC`; SSP and PC follow.
- `model()`: PC `$8xxxxx` is `Ti89Ti`, `$4xxxxx` is `Ti92Plus`. For `$2xxxxx`: device `$98` is `Ti89`, `$88` is `TiV200`; a dump goes by its hardware ID (3 or 8); a `.tib` gives `None`.
- `flash(model)`: `WrongModel` if `model()` is another model, or if the PC lies outside that model's flash. For the second case `rom` is the model that the PC fits. `RomTooLarge` if it does not fit.

- [ ] **Step 1: Write the failing tests.**

```rust
#[test] fn finds_the_model_of_every_test_rom()
// PedroM-89.89u → Some(Ti89); pedrom89ti.tib → Some(Ti89Ti); pedrom9x.tib → Some(Ti92Plus);
// pedrom89.tib and pedromv2.tib → None

#[test] fn an_upgrade_becomes_a_flash_with_a_hardware_block()
// pedrom89ti.tib as Ti89Ti: len 4 MB; [0x104..0x108] = 00 80 01 08; [0x108..0x10E] = 00 18 00 00 00 09;
// bytes from 0x12000 equal the file; the last byte is 0xFF;
// find_start = Start { stack: 0x4C00, pc: 0x81_2188 }

#[test] fn a_license_record_is_skipped_before_or_around_the_system()

#[test] fn a_full_dump_keeps_its_bytes_and_names_its_model()
// the Ti89 flash made from PedroM-89.89u, given to from_bytes again → Some(Ti89), equal bytes

#[test] fn the_wrong_model_is_refused()
// pedrom9x.tib with flash(Ti89) → WrongModel { rom: Ti92Plus, chosen: Ti89 }

#[test] fn files_that_are_no_rom_are_refused()
// b"" and b"hello" → NotARom; a TIFL file cut in half → DamagedRom;
// 5 MB of zeros → RomTooLarge { size: 5 << 20, capacity: 4 << 20 }
```

- [ ] **Step 2: Run** `cargo test -p ti-emu-m68k rom`. Expected: FAIL, `from_bytes` not found.
- [ ] **Step 3: Implement.** Remove the copy of the vectors to address 0 and the guessing of plausible vectors. Adapt the kept tests.
- [ ] **Step 4: Run** the same command. Expected: PASS.
- [ ] **Step 5: Commit** `feat: read ROM files for all four models`.

---

### Task 3: Flash

**Files:** Create `src/machine/mod.rs` (only `mod flash;`), `src/machine/flash.rs`.

**Interfaces — produces:**

```rust
pub(crate) struct Flash { /* bytes, maker, phase, bytes left to program, status shown */ }
impl Flash {
    pub fn new(bytes: Vec<u8>, maker: u8) -> Self;
    pub fn byte(&self, offset: usize) -> u8;
    pub fn word(&self, offset: usize) -> u16;      // offset is even
    pub fn write(&mut self, offset: usize, value: u8);
}
```

Offsets wrap at the flash size, which is a power of two. `$FF` returns to reading from every state except while bytes are being programmed. A command that does not fit the state is ignored.

- [ ] **Step 1: Write the failing tests.** A helper `words(&mut Flash, offset, &[u16])` writes each word as two bytes.

```rust
#[test] fn programming_only_clears_bits()
// [0x1010], then word 0x0FF0 over 0xFF00, then 0xFFFF → word == 0x0F00
#[test] fn an_erase_fills_one_64_kb_block()
// block 1 of zeros: [0xFFFF, 0x5050, 0x2020, 0xD0D0], then [0x5050, 0xFFFF]
// → 0x1_0000..0x2_0000 all 0xFF, 0x0_FFFF and 0x2_0000 still 0
#[test] fn after_an_erase_or_program_it_says_done_until_read_mode()
// zeros elsewhere: after 0xD0D0 word(0) & 0x80 != 0; after [0x5050, 0xFFFF] word(0) == 0
#[test] fn identify_gives_maker_and_device()
// maker 0xB0, [0x9090]: word(0) == 0x00B0, word(2) == 0x00B5, byte(0) == 0xB0, byte(1) == 0,
// byte(2) == 0xB5, word(4) == 0xFFFF; after [0xFFFF] word(0) is data again
#[test] fn offsets_wrap()
```

- [ ] **Step 2: Run** `cargo test -p ti-emu-m68k flash`. Expected: FAIL, `Flash` not found.
- [ ] **Step 3: Implement** with an enum `Phase { Read, ProgramSetup, EraseSetup, Identify }`.
- [ ] **Step 4: Run** again. Expected: PASS.
- [ ] **Step 5: Commit** `feat: emulate the flash chip`.

---

### Task 4: Ports and timers

**Files:** Create `src/machine/ports.rs`, `src/machine/timers.rs`.

**Interfaces — produces:**

```rust
pub(crate) const TICK: u64 = 732;
pub(crate) const CLOCKS_PER_SECOND: u64 = 12_000_000;

pub(crate) struct Ports { pub io1: [u8; 32], pub io2: [u8; 32], pub io3: [u8; 256], pub screen_on: bool, /* clock */ }
impl Ports {
    pub fn new() -> Self;                              // all 0, but io2[0x1D] = 2 and screen_on
    pub fn read1(&self, port: usize) -> u8;            // timer, keyboard and ON are Machine's
    pub fn write1(&mut self, port: usize, value: u8);
    pub fn read2(&self, port: usize) -> u8;
    pub fn write2(&mut self, port: usize, value: u8);
    pub fn read3(&self, port: usize, now: u64) -> u8;
    pub fn write3(&mut self, port: usize, value: u8, now: u64);
    pub fn set_time(&mut self, seconds_since_1997: u32, now: u64);
    pub fn row_bytes(&self) -> usize;                  // (64 - io1[0x12] % 64) * 2
    pub fn interrupts_allowed(&self) -> bool;          // not (io2[0x1F] bit 2 set and bit 1 clear)
}

pub(crate) struct Timers { pub counter: u8 }
impl Timers {
    /// Returns the interrupts raised, bit n for level n.
    pub fn tick(&mut self, number: u64, ports: &mut Ports, model: CalculatorModel) -> u8;
}
```

`read1`: `$00` has bit 2 set (battery is fine), `$0D` is `$40`, ports `$06-$0B`, `$10-$13`, `$1E`, `$1F` read `$14`. The Titanium's clock: `$710045` counts sixteenths, `$710046-$710049` seconds. Writing `$71005F` with bit 0 clear stops it at 0; with bit 0 set and bit 1 clear it loads `$710040-$710044`. The control reads back with bit 7 set.

- [ ] **Step 1: Write the failing tests.**

```rust
#[test] fn fixed_ports_read_their_fixed_values()
#[test] fn the_screen_goes_off_and_on_by_either_port()
// write1(0x1C, 0x3C) → off; write2(0x1D, 2) → on; write2(0x1D, 0) → off; write1(0x1C, 0x21) → on
#[test] fn a_row_has_30_bytes_as_the_systems_set_it()          // write1(0x12, 0x31) → 30
#[test] fn the_titanium_clock_counts_machine_time()
// set_time(1000, 0): at 2.5 s, 0x46..=0x49 = 00 00 03 EA and 0x45 = 8
#[test] fn the_titanium_clock_loads_a_new_time()

// counts over ticks 1..=16_384
#[test] fn timed_interrupts_have_their_rates()
// io1[0x15] = 0x1B (timer on, step 16), reload 0xCC: level 1 comes 256 times,
// level 5 comes every (0x100 - 0xCC + 1) * 16 = 848 ticks once running, level 3 never;
// with bit 2 also set level 3 comes once
#[test] fn the_master_switch_and_the_stopped_oscillator_silence_them()
// bit 7 set → none; bit 1 clear → none, except level 3 on hardware 2; interrupts_allowed false → none
#[test] fn the_frame_bit_flips_every_192_ticks()
```

- [ ] **Step 2: Run** `cargo test -p ti-emu-m68k machine`. Expected: FAIL, `Ports` not found.
- [ ] **Step 3: Implement.** The counter at 0 becomes the reload value on the next step, otherwise it goes up by one; level 5 comes when it arrives at 0. Steps are 1, 16, 128 or 8,192 ticks.
- [ ] **Step 4: Run** again. Expected: PASS.
- [ ] **Step 5: Commit** `feat: add ports, timers and the Titanium clock`.

---

### Task 5: Keyboard

**Files:** Modify `src/input.rs`. Create `src/machine/keyboard.rs`.

**Interfaces — consumes** `KeyMask::to_keyboard_scan(self, model) -> KeyboardScan`, `KeyboardScan::rows()`. **Produces:**

```rust
pub(crate) const KEY_CLOCKS: u64 = 720_000;            // 60 ms
pub(crate) struct Keyboard { /* model, keys down, queue, time of each key's last change */ }
impl Keyboard {
    pub fn new(model: CalculatorModel) -> Self;
    pub fn press(&mut self, keys: KeyMask);
    pub fn release(&mut self, keys: KeyMask);
    /// Applies the changes that are due. Returns interrupts: bit 2 for a key, bit 6 for ON.
    pub fn advance(&mut self, now: u64) -> u8;
    pub fn columns(&self, row_mask: u16) -> u8;        // a 0 bit is a pressed key; a 1 in the mask hides its row
    pub fn on_is_down(&self) -> bool;
    pub fn is_idle(&self) -> bool;                     // nothing is queued
}
```

A press of a key whose last queued state is already "down" is ignored, and likewise a release. With 64 or more changes queued, new presses are ignored; releases never are, so no key can stick.

New keys in `KeyMask`: `F6`, `F7`, `F8`, `SIN`, `COS`, `TAN`, `LN`, `THETA`, `HAND`, at bits 81 to 89. In the larger table the key at row 0, column 4 becomes `HAND`.

- [ ] **Step 1: Write the failing tests.** The table test covers every cell of the matrix in section 6.3 of `doc-ref/TI HW guide.pdf`, for both layouts.

```rust
#[test] fn the_tables_match_the_hardware_guide()
// for each named key: rows() of that key alone == 1 << bit in its row. ENTER of the larger models has rows 6 and 9.
#[test] fn a_tap_within_one_frame_stays_down_for_60_ms()
// press, release, advance(0) → down, returns 1 << 2; advance(719_999) → down; advance(720_000) → up, returns 0
#[test] fn the_same_key_twice_gives_two_presses()
// press, release, press, release at 0: advance to 0, 720_000, 1_440_000, 2_160_000 → down, up, down, up
#[test] fn holding_a_key_does_not_repeat_it()                  // two presses, one interrupt
#[test] fn hidden_rows_read_as_released()
// ENTER on Ti89: columns(!(1 << 1)) == 0xFE, columns(0xFFFF) == 0xFF
#[test] fn on_is_not_in_the_matrix()                           // returns 1 << 6, columns(0) == 0xFF
#[test] fn a_flood_of_keys_leaves_none_stuck()
// 1,000 press and release pairs of ten keys; advance until is_idle() → columns(0) == 0xFF
```

- [ ] **Step 2: Run** `cargo test -p ti-emu-m68k key`. Expected: FAIL, `Keyboard` not found.
- [ ] **Step 3: Implement** with a `VecDeque<(u8 /* bit of the key */, bool)>` and one time per bit.
- [ ] **Step 4: Run** again. Expected: PASS.
- [ ] **Step 5: Commit** `feat: add the keyboard with a minimum press time`.

---

### Task 6: Machine and Calculator

**Files:** Modify `src/machine/mod.rs`, `src/lib.rs`. Create `src/calculator.rs`.

**Interfaces — consumes** Tasks 1 to 5, and from `m68k_emu`: `M68k::with_debugger`, `step`, `state`, `set_state`, `jump_to`, `bus`, `M68kBus`, `Access`, `Lanes`, `RunState`. **Produces:**

```rust
pub(crate) struct Machine {
    pub ram: Vec<u8>, pub flash: Flash, pub ports: Ports, pub timers: Timers, pub keyboard: Keyboard,
    pub model: CalculatorModel, pub pending: u8, pub asleep: bool, pub slept: u64, pub now: u64,
}
impl Machine {
    pub fn new(model: CalculatorModel, flash: Vec<u8>) -> Self;
    pub fn byte(&self, address: u32) -> u8;             // no side effects
    pub fn word(&self, address: u32) -> u16;
    pub fn write(&mut self, address: u32, value: u8);
    pub fn advance(&mut self, now: u64);                // runs every tick up to `now`
    pub fn sleep_until(&mut self, end: u64);            // stops early when something wakes the CPU
}

pub struct Calculator<D: M68kDebugger = NullDebugger> { /* cpu, display, clocks run too many */ }
impl Calculator { pub fn new(rom: RomImage) -> Result<Self, Error>;
                  pub fn with_model(rom: RomImage, model: CalculatorModel) -> Result<Self, Error>; }
impl<D: M68kDebugger> Calculator<D> {
    pub fn with_debugger(rom: RomImage, model: Option<CalculatorModel>, debugger: D) -> Result<Self, Error>;
    pub fn model(&self) -> CalculatorModel;
    pub fn run(&mut self, clocks: u64) -> u64;
    pub fn step(&mut self) -> u64;
    pub fn press(&mut self, keys: KeyMask);
    pub fn release(&mut self, keys: KeyMask);
    pub fn set_time(&mut self, seconds_since_1997: u32);
    pub fn clock(&self) -> u64;                         // machine time
    pub fn registers(&self) -> Registers;
    pub fn run_state(&self) -> RunState;
    pub fn is_asleep(&self) -> bool;
    pub fn peek(&self, address: u32) -> u8;
}
```

Rules:

- Decode with the design's model table; addresses have 24 bits. RAM ghosts below `$200000` on three models; the Titanium has its three windows. `$600000-$6FFFFF` is `io1` modulo 32. Unmapped: read `$14`, write nothing.
- A word read of flash uses `Flash::word`. A bus byte read puts the byte in its half; a word is two bytes elsewhere.
- Reads from the CPU first call `advance(access.clock + slept)`. So do writes and `interrupt_level`.
- `interrupt_level` is the highest pending level. `acknowledge_interrupt` clears it and answers `Autovector`.
- A write to `$600005` sets `asleep`. It wakes when `pending & (value << 1 | 0x40) != 0`. Level 7 also wakes.
- A new calculator has SR `$2700`, SSP and PC from `find_start`, and starts with `jump_to`.
- `run`: end = `clock() + clocks − too many`. While before the end: `sleep_until(end)` if asleep, else `cpu.step()`.
- `with_model` without a known model succeeds if the ROM fits; `new` gives `UnknownModel`.

- [ ] **Step 1: Write the failing tests.** Helper: `fn program(model, words: &[u16]) -> Calculator` puts code at RAM `$1000`, stack `$4C00`, all vectors to an endless loop at `$0F00`, and starts there.

```rust
#[test] fn every_model_sees_its_memory()
// Ti89: write 0x1000 reads back at 0x4_1000; flash at 0x20_0000 also at 0x40_0000; 0x80_0000 reads 0x14
// Ti89Ti: RAM at 0x20_0000 and 0x40_0000; 0x4_0000 reads 0x14; flash at 0x80_0000; 0xC0_0000 reads 0x14
// Ti92Plus: flash at 0x40_0000 and 0x20_0000. TiV200: 0x40_0000 is flash offset 0x20_0000
// ports: 0x60_0012 written reads 0x14; 0x60_0035 is port 0x15; 0x71_0000 is 0x14 except on Ti89Ti
#[test] fn low_memory_can_be_protected()
// io1[1] = 4: write 0x11F → unchanged, pending bit 7; write 0x120 → changed
#[test] fn sleep_lasts_until_an_enabled_interrupt()
// 13FC 0002 0060 0005 (sleep, wake on keys), 5280 (addq.l #1,d0), 60FE
// run(12_000_000) → D0 == 0, is_asleep(); press ENTER, run(20_000) → D0 == 1, awake
#[test] fn sleep_ignores_an_interrupt_that_is_not_enabled()     // timer on, only bit 1 enabled: still asleep
#[test] fn a_switched_off_calculator_wakes_on_on()
// 13FC 0000 0060 0005 5280 60FE; run ten minutes in one call; press ON, run(20_000) → D0 == 1. Under 2 s of real time in debug.
#[test] fn many_short_runs_equal_one_long_run()
// a loop that sleeps and counts timer wake-ups: 10_000 × run(1_234) == run(12_340_000): registers, RAM, clock
#[test] fn a_crashed_program_halts_quietly()
// SSP odd and an illegal instruction → run(1_000_000) returns at least 999_000 and less than 1_001_000; run_state() == Halted
#[test] fn interrupts_reach_their_handlers()                    // SR 0x2000, level 1 handler counts in D1: > 0
#[test] fn peek_changes_nothing()
```

- [ ] **Step 2: Run** `cargo test -p ti-emu-m68k`. Expected: FAIL, `Machine` not found.
- [ ] **Step 3: Implement.** Both the CPU loop and the sleep loop go tick by tick; nothing is skipped.
- [ ] **Step 4: Run** again. Expected: PASS.
- [ ] **Step 5: Commit** `feat: connect CPU, memory and devices in Calculator`.

---

### Task 7: Screen, and real systems

**Files:** Create `src/machine/screen.rs`, `tests/common/mod.rs`, `tests/boot.rs`, `tests/screens/*.txt`. Modify `src/calculator.rs`, `src/display.rs`.

**Interfaces — produces:**

```rust
pub(crate) fn draw(ram: &[u8], ports: &Ports, buffer: &mut DisplayBuffer);
impl<D: M68kDebugger> Calculator<D> { pub fn display(&self) -> &DisplayBuffer; }   // drawn at the end of run and step

// tests/common/mod.rs
pub fn pedrom(model: CalculatorModel) -> Calculator;
pub fn seconds(calc: &mut Calculator, seconds: f64);
pub fn type_keys(calc: &mut Calculator, keys: &[KeyMask]);   // press and release all, then run 0.15 s per key
pub fn assert_screen(calc: &Calculator, name: &str);         // rows of '.' and '#'; UPDATE_SCREENS=1 writes the file
```

The picture starts at `$4C00 + $1000 * (io2[$17] & 3)`. Bits outside RAM count as off. On is 255.

- [ ] **Step 1: Write the failing unit tests** in `screen.rs`.

```rust
#[test] fn bits_become_pixels_row_by_row()
// row_bytes 30, ram[0x4C00] = 0x80, ram[0x4C00 + 30] = 0x01 → pixels (0, 0) and (7, 1) are 255, all others 0
#[test] fn the_picture_can_start_in_another_page()     // io2[0x17] = 1 → 0x5C00
#[test] fn a_screen_that_is_off_is_blank()
```

- [ ] **Step 2: Run** `cargo test -p ti-emu-m68k screen`. Expected: FAIL. **Implement** `draw` and `display`. Run again. Expected: PASS.
- [ ] **Step 3: Write the boot tests** in `tests/boot.rs`, one per model so that they run in parallel.

```rust
#[test] fn pedrom_calculates_on_the_ti89()        // and _titanium, _ti92_plus, _voyage_200
// pedrom(model); 3 s; assert_screen("pedrom-<model>-boot");
// type 1 2 + 3 4 * 5 ENTER; 1 s; assert_screen("pedrom-<model>-182")
#[test] fn the_newer_pedrom_calculates_too()      // examples/PedroM-89.89u through Calculator::new

#[test] #[ignore = "needs TI's OS, which cannot be in the repository"]
fn ti_os_calculates_on_the_titanium()
// examples/TI89Titanium_OS.89u; 40 s; HOME; then the same keys; the FNV-1a checksum of the pixels
// equals a constant. On a mismatch it writes the picture to the target folder and prints the path.
#[test] #[ignore = "needs TI's OS, which cannot be in the repository"]
fn ti_os_starts_on_the_voyage_200()
// the file named by the variable TI_V200_ROM; 40 s; more than 500 pixels on; not Halted
```

- [ ] **Step 4: Run** `cargo test -p ti-emu-m68k --test boot`. Expected: FAIL, the pictures do not exist.
- [ ] **Step 5: Write the pictures** with `UPDATE_SCREENS=1`, then **look at every one**: the version line, the prompt, `12+34*5` and `182`. A wrong picture is a bug to debug, never a new expectation. If keys are lost, find out why before changing `KEY_CLOCKS`.
- [ ] **Step 6: Run** the boot tests, and `cargo test -p ti-emu-m68k --release --test boot -- --ignored titanium`. Expected: PASS. The Voyage 200 test waits for its ROM; say so if it was not run.
- [ ] **Step 7: Commit** `feat: show the screen and boot four calculators`.

---

### Task 8: Saved states

**Files:** Create `src/state.rs`, `tests/state.rs`. Modify each module of `src/machine/`, `src/calculator.rs`.

**Interfaces — produces:**

```rust
pub(crate) trait Saved { fn save(&self, out: &mut Vec<u8>); fn load(&mut self, from: &mut Reader<'_>) -> Result<(), Error>; }
pub(crate) struct Reader<'a> { /* rest of the bytes */ }
impl Reader<'_> { pub fn bytes(&mut self, count: usize) -> Result<&[u8], Error>; pub fn u8(..); pub fn u32(..); pub fn u64(..); pub fn u128(..); pub fn bool(..); }
impl<D: M68kDebugger> Calculator<D> {
    pub fn save_state(&self) -> Vec<u8>;
    pub fn load_state(&mut self, bytes: &[u8]) -> Result<(), Error>;
}
```

Layout: tag `TIEMU68K`, version byte 1, model byte (0 to 3 in the order of the enum), `CpuState::to_bytes`, clocks run too many, `Machine` and its modules, then the FNV-1a 64 checksum of all before it. `load_state` builds a new machine and replaces the old one only when everything was read. It refuses: a wrong tag, version, model or checksum, leftover bytes, booleans above 1, unknown phases, more than 200 queued key changes, and a machine time above 2^60.

- [ ] **Step 1: Write the failing tests** in `tests/state.rs`.

```rust
#[test] fn continuing_from_a_saved_state_changes_nothing()
// PedroM, type "12+3", save halfway through a key press; A goes on; B = a new calculator + load_state;
// both type "4*5", ENTER, 1 s → save_state() of A and B are equal, and the screen shows 182
#[test] fn a_refused_state_changes_nothing()
// cut short, one byte flipped, made on another model, version 2 → InvalidState, and save_state() is as before
```

And in `src/state.rs`, where the machine can be reached:

```rust
#[test] fn a_saved_state_keeps_every_part()
// change RAM, flash, each port block, the timer, a held key and the time; load into a new calculator;
// peek and the machine's fields are equal
```

- [ ] **Step 2: Run** `cargo test -p ti-emu-m68k state`. Expected: FAIL, `save_state` not found.
- [ ] **Step 3: Implement.** The doc comment of `save_state` says that the result contains the user's system and must not be shared.
- [ ] **Step 4: Run** again. Expected: PASS.
- [ ] **Step 5: Commit** `feat: save and restore a calculator`.

---

### Task 9: Robustness and the browser

**Files:** Create `tests/robustness.rs`. Modify what it finds.

- [ ] **Step 1: Write the tests.** Random numbers come from a small seeded generator in `tests/common`, so failures repeat. Each test finishes within 10 s in a debug build.

```rust
#[test] fn random_rom_files_never_panic()
// 200 inputs: random bytes, and PedroM-89.89u with random bytes changed or cut off; from_bytes, then Calculator::new
#[test] fn random_programs_never_panic()
// 200 calculators whose flash after the start is random; run(200_000) each, with random keys
#[test] fn random_states_with_a_valid_checksum_never_panic()
// 100 saved states with up to 20 changed bytes outside the flash and a corrected checksum:
// load_state; if accepted, run(200_000)
#[test] fn a_calculator_can_move_to_another_thread()    // fn is_send<T: Send>() {}; is_send::<Calculator>()
```

- [ ] **Step 2: Run** `cargo test -p ti-emu-m68k --test robustness`. Fix what fails, each with its own small test in the module at fault.
- [ ] **Step 3: Build for the browser:** `cargo build -p ti-emu-m68k --target wasm32-unknown-unknown`. Expected: no errors or warnings.
- [ ] **Step 4: Commit** `test: try random ROMs, programs and saved states`.

---

### Task 10: The example and the documents

**Files:** Modify `examples/egui-app/src/{main,app,debugger}.rs`, `examples/egui-app/README.md`, `README.md`, `ti-emu-m68k/README.md`, `ti-emu-m68k/AGENTS.md`, `cspell.config.yml`. Create `examples/egui-app/src/keys.rs`.

**Interfaces — produces:**

```rust
pub fn clocks_for(elapsed: std::time::Duration) -> u64;            // 12 MHz, at most 1_200_000
pub fn calculator_key(key: egui::Key) -> Option<KeyMask>;
```

- [ ] **Step 1: Write the failing tests** in `keys.rs` and `main.rs`.

```rust
#[test] fn a_frame_runs_real_time_but_never_a_burst()
// 16 ms → 192_000; 0 → 0; 5 s → 1_200_000
#[test] fn the_computer_keyboard_types_a_calculation()
// Num1 → D1, Plus → ADD, Enter → ENTER, Escape → ESC, Backspace → BACKSPACE, ArrowUp → UP, F1 → F1, X → X
```

- [ ] **Step 2: Run** `cargo test -p egui-app`. Expected: FAIL. Implement. Run again. Expected: PASS.
- [ ] **Step 3: Change the window.** ROM path from the first argument, else `examples/PedroM-89.89u` relative to `CARGO_MANIFEST_DIR`; an optional second argument names the model. Dark pixels `#1C2420` on `#C4CFA1`, `TextureOptions::NEAREST`. Pause, step one instruction, registers and memory dump work; the breakpoint and watchpoint boxes and the commented-out code go. A plain grid shows a button for every key of the model. `*`, `(`, `)` and `+` come from egui's text events, because their keys differ between keyboards. ON is the `End` key.
- [ ] **Step 4: Try it for real.** `cargo run --release -p egui-app`: the prompt appears, `12+34*5` and Enter give 182, by keyboard and by mouse. Take a screenshot. Repeat with TI's Titanium OS. If the window cannot be driven, say that this step is not done.
- [ ] **Step 5: Update the documents.** The README's status, models, quick start and features tell what works now; its example is compiled as a doc test. The rule in `AGENTS.md` about `NullM68kCore` goes. The design's interrupt table gets level 4 and the frame bit.
- [ ] **Step 6: Run everything:** `cargo test --workspace`, `cargo clippy --workspace --all-targets --all-features -- -D warnings`, `cargo fmt --check`, `cargo doc -p ti-emu-m68k --no-deps`, the wasm build, and the ignored Titanium test. Expected: no failures or warnings.
- [ ] **Step 7: Commit** `feat: run calculators at real speed in the example`.
