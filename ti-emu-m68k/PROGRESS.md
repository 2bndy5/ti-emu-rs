# Behavioral parity report & implementation progress

There are still meaningful behavioral parity gaps between ti-emu-68k/src/ and
ti-emu-68k/C-ref/tiemu/trunk/src/.

## High-impact gaps

1. ⚙️ **68k instruction coverage** (PARTIALLY ADDRESSED)
   - ✅ Added MOVEQ, broad Bcc support, arithmetic core, register unary ops,
     register MOVE forms, logical core (AND/OR/EOR + ANDI/ORI/EORI), bit ops
     immediate/dynamic register forms and immediate memory forms, ADD/SUB/CMP
     `<ea> -> Dn` forms, ADD/SUB `Dn -> <ea>` forms, AND/OR `<ea> -> Dn` and
     `Dn -> <ea>` forms, CMPA, CMPI, CMPM, MULU/MULS, DIVU/DIVS, EOR
     `Dn -> <ea>` forms, test/extend, LEA, shift/rotate register forms, and MOVE
     memory forms
   - ⏳ Still need cycle-accuracy tuning and broader instruction coverage
   - 🎯 Current estimate: ~73 critical instructions now working; need ~40-90
     more for real OS code
   - Tests: Emulator/core coverage extended for indexed EA and shift/MOVE
     execution
2. Link cable DBUS behavior is only partially mirrored on Rust side.
   - Rust has DBUS-like status bits and AI4 triggering logic in
     machine_state.rs, but no full external cable/file-transfer pipeline.
   - TiEmu has full DBUS init/reset/IO/cable mapping in dbus.c and link
     integration points in interface.c.
   - Practical impact: transfer workflows are not at parity.
3. Audio path is absent in Rust backend.
   - C reference includes full sound pipeline at audio.c and stream.c.
   - Rust src tree has no equivalent module under src.

## Medium gaps

1. Debugger capability is simpler than TiEmu.
   - Rust supports basic breakpoint/watchpoint pause flow in backend.rs and
     backend.rs.
   - TiEmu has richer breakpoint/watchpoint types and GDB integration in bkpts.c
     and gdbcall.c.
2. RTC/IO3 timing model is close but not clearly identical.
   - Rust derives running RTC from elapsed ms in machine_state.rs.
   - TiEmu uses TTIME sec+ms arithmetic in rtc_hw3.h and rtc_hw3.c.
   - Likely edge-case drift/rounding differences rather than a total mismatch.
3. Flash command handling exists but appears narrower than full TiEmu hardware
   behavior.
   - Rust command-phase handling is in machine_state.rs.
   - TiEmu has deeper low-level flash/hardware interactions spread across ti_hw
     and mem paths, including ports.c.

## Near-parity / strong areas

1. Memory-map and many MMIO semantics are heavily covered by Rust tests in
   tests.rs, tests.rs, and tests.rs.
2. Timer, keyboard interrupt behavior, halt/wake flow, and ROM/snapshot plumbing
   look comparatively strong in Rust tests and code, e.g. tests.rs, tests.rs,
   backend.rs, snapshots.rs.

## Bottom line

- If your target is backend emulation parity for running real software, the
  biggest remaining gap is still CPU completeness.
- After CPU, the next biggest behavioral deltas are DBUS/link transfer behavior
  and debugger depth.
- Audio is a clear feature-parity gap versus TiEmu trunk src.
