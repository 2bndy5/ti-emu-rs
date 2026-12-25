# Original TI-92 design

Date: 2026-12-24. Status: approved on 2026-12-24.

It extends the [machine layer design](2026-12-24-machine-layer-design.md), whose
rules hold here too unless this document says otherwise.

## Intent

Brendan wants the TI-92 family emulated and has a dump of the original TI-92
(`ti92_14.rom`, 1 MB, TI's system of 17 November 1995). It should run like the
other models, in the library, the example and later in Abacus.

### Goals

- `Calculator::new` accepts the dump. The system starts, takes typing and
  calculates. The example runs it at real speed.
- ENTER works with TI's systems on every large model, see [Keyboard](#keyboard).
- The differences are facts in the table of models, not checks for one model all
  over the code.

- The user can choose the CPU's clock speed on every model, so that a custom ROM
  can compute more in the same time. (Added by Brendan on 2026-12-24.)

### Non-goals

- The TI-92 II: 2 MB of ROM and 256 KB of RAM. There is no dump to test with. It
  still gets `Error::UnsupportedCalculator`.
- A TI-92 whose ROM is at `$200000`. The dump is for `$400000`. It gets the same
  error.
- Exact speed. The screen hardware takes about 10% of the memory time, and
  `$600003` sets wait states. Both are ignored, so calculations run somewhat
  faster than on the real one.
- The TI-89 and TI-92 Plus with hardware 1. This work makes them easier.

### What would make this a failure

- The ROM, or anything made from it, in the repository.
- A change in how the four present models behave, apart from the ENTER key.

## Evidence

A throwaway copy of the crate ran the dump on 2026-12-24. Its code is not reused.

| Question | Result |
|---|---|
| Does it start? | Yes, to the Home screen, in under 2 seconds |
| Does it calculate? | `12+34*5` gives 182, `factor(x^2-1,x)` gives `(x-1)*(x+1)` |
| How much memory is free? | 69,918 bytes with 128 KB of RAM |
| Does typing get lost? | No, in 50 runs with different timing |
| When does it switch itself off? | After 319 s. The hardware guide says 300 to 360 s |
| Interrupt 5 | About 18 a second, as the guide says |

## Approaches

1. **Extend the table of facts per model** (chosen by Brendan on 2026-12-24). The
   modules read what differs. It touches many files a little.
2. **A second machine for hardware 1.** It leaves the present code alone, but
   repeats most of it.
3. **Check for the TI-92 where it differs.** It is the shortest change now, and
   the way back to code that decides everything by model.

## Hardware behaviour

| | Original TI-92 |
|---|---|
| ROM | 1 MB at `$400000`, repeated at `$500000`. Writes do nothing |
| RAM | 128 KB, see below |
| CPU | 10 MHz |
| Hardware tick | every 427 clocks |
| Screen | 240 x 128 |
| Ports | `$600000`, repeated every 32 bytes to `$6FFFFF` |
| All else | reads `$14`, and writes do nothing. That includes `$200000` and `$700000` |

### RAM

Bit 0 of `$600001` chooses how RAM is addressed. It is clear at the start.

- **Clear: 256 KB.** Half of that is missing in this model. Words at addresses
  with bit 1 set read `$14`, and writes to them do nothing.
- **Set: 128 KB**, repeated to `$1FFFFF`.

The system needs this. It clears the bit and writes `$56A9` to `$5346`. If that
does not read back, it sets the bit, and later takes the end of its memory from
it. With 128 KB that merely repeats, it finds 256 KB and crashes. With nothing
above 128 KB, it starts, but the first calculation never ends.

Which words are missing is an inference from this test and from the guide's word
"interleaved". TiEmu does not help, as it always gives this model 256 KB.

### Screen

The picture starts at 8 times the word in `$600010`. The system sets `$0888`, so
`$4440`. The address is taken within the RAM, and starts again at 0 after its
end. All else is as on hardware 2, including `$60001C`, which blanks it.

### Timers and interrupts

They count ticks as on the other models. `$70001F` does not exist, so it never
forbids an interrupt. Interrupt 3 stops with the oscillator, as on hardware 3.

### Start

The dump starts with the first stack pointer and PC, as a 68000 expects. There is
no start marker to search for. A 1 MB file is this model if the stack pointer is
in RAM and the PC is an even address in `$400000` to `$5FFFFF`.

### Keyboard

The matrix is the one of the TI-92 Plus. That keyboard has two ENTER keys, and
the present table presses both for `KeyMask::ENTER`. PedroM accepts this. TI's
TI-92 system ignores it, so TI's systems for the TI-92 Plus and Voyage 200
probably do too. ENTER becomes the key at row 9, bit 1 only, on all three.

A key stays down for 60 ms on every model, counted in its own clocks.

### Clock speed

Only the CPU gets faster or slower. The timers, the keyboard, the Titanium's
clock and the screen keep their real rates, as on the real calculators, where
they have an oscillator of their own. So a program gets more done between two
interrupts, and the calculator still switches itself off after the same time.

All time outside of the CPU stays in clocks of the real calculator: `run`,
`clock` and `clocks_per_second`. An app keeps calling `run` as before, and a
faster CPU executes more instructions in it. At the real speed nothing changes.

The speed is part of a saved state, since the continuation depends on it.
`reset` keeps it. Speeds are limited to 1 MHz to 1 GHz, so that no instruction
takes as long as a millisecond, and time never stops. How fast the computer can
go is the app's concern.

## Public API

- `Calculator::set_clock_speed(clocks_per_second: u64)` and
  `Calculator::clock_speed() -> u64`. It starts at the model's real speed.
- `CalculatorModel::Ti92`, shown as `TI-92`, and part of `ALL`.
- `CalculatorModel::clocks_per_second() -> u64`: 10,000,000 for the TI-92 and
  12,000,000 for the others. `run` counts clocks, so apps need it to keep time.
- `Error::UnsupportedCalculator` stays, for the TI-83 Plus and the TI-92 II.
- `reset`, `save_state` and `load_state` work as on the other models. Saved
  states keep version 1. States saved before the clock speed was added do not load,
  which `AGENTS.md` allows before a release.

## Tests

- Small made-up programs and ROMs cover each difference in the ordinary tests.
  There is no free system for this model, so the ordinary tests start none.
- An ignored test runs the real dump, whose path is in `TI_92_ROM`. It types the
  calculation, compares a checksum of the screen, waits for the calculator to
  switch itself off and turns it on again.
- PedroM's stored pictures for the other models must not change.

## Left to the builder

Names of private items, and how a ROM is told from a flash chip in the code.
