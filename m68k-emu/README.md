# m68k emulation

This is library-first emulation of a Motorola MC680x0 CPU, commonly referred to
as "m68k".

## Goals

- Accuracy. Should be compliant with all Motorola MC680x0 models.
- Save and load (binary) snapshots of the m68k state.
- Independent of peripherals

## Usage

This crate's intended use is to be incorporated into emulator backends.

## Historic usage

This chip was used for a lot of notoriously historic devices.

- Personal Computers (GUI Pioneers):
  - **Apple Macintosh**: The original 1984 Macintosh, Mac Plus, and early
    PowerPC-transition models (Mac II, Quadra) utilized 68000 through 68040
    chips.
  - **Commodore Amiga**: Known for advanced multimedia, the Amiga 500, 1000, and
    2000 were built on the 68000.
  - **Atari ST**: A major competitor to the Amiga and Mac in music and creative
    production, featuring the 68000.
  - **Sinclair QL**: A unique early personal computer, which used the 68008
    variant.
  - **Sharp X68000**: A powerful Japanese computer aimed at gaming and creative
    work.
- Gaming Consoles and Arcade:
  - **Sega Genesis/Mega Drive**: The main processor of this massive 16-bit
    console was the 68000.
  - **Sega CD/Mega CD**: Used the 68000 as a secondary processor to enhance the
    console.
  - **Neo Geo**: Popular in arcades and high-end home systems.
  - **Capcom System I (CPS-1)**: Arcade hardware that powered games like Street
    Fighter II.
- Workstations and Specialized Computers:
  - **Sun Microsystems (Sun-1/2/3)**: Early Unix workstations that helped build
    the internet and tech industry.
  - **NeXT Computer**: Steve Jobs’ post-Apple workstation for higher education,
    using the 68030/68040.
  - **Apple Lisa**: Apple's first, expensive attempt at a GUI computer.
  - **Silicon Graphics IRIS**: Early workstations used for high-end 3D graphics.
- Embedded and Portable Devices:
  - **Palm Pilot (and Handspring Visor)**: Early PDA devices using the low-power
    68k "Dragonball" series.
  - **Texas Instruments Calculators**: The TI-89 and TI-92 used 68000
    processors.
