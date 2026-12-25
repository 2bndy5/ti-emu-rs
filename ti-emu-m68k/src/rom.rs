//! Reads ROM files and turns them into the contents of a calculator's flash.

use crate::{CalculatorModel, Error};

/// The first bytes of each record in an upgrade file from TI.
const TAG: &[u8; 8] = b"**TIFL**";
/// Where a record has the length of its name. The name follows.
const NAME: usize = 0x10;
/// Where a record has the kind of calculator.
const DEVICE: usize = 0x30;
/// Where a record has the kind of its data.
const DATA_TYPE: usize = 0x31;
/// Where a record has the size of its data. Unlike all else, it is little-endian.
const SIZE: usize = 0x4A;
/// Where a record's data starts.
const DATA: usize = 0x4E;

/// Where the system is in the flash. The boot code and certificates are below.
const SYSTEM: usize = 0x1_2000;
/// Where a system that is not in a TI file has its start marker, at the latest.
const RAW_MARKER_END: usize = 0x200;
const LARGEST_FLASH: usize = 4 << 20;

/// A calculator's operating system, read from a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RomImage {
    contents: Contents,
    model: Option<CalculatorModel>,
    /// The model that the start address fits. The TI-89 and Voyage 200 share one.
    fits: CalculatorModel,
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum Contents {
    /// The system alone, as in an upgrade.
    System(Vec<u8>),
    /// All of a calculator's flash.
    Dump(Vec<u8>),
}

/// Where the CPU starts.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Start {
    pub stack: u32,
    pub pc: u32,
}

impl RomImage {
    /// Reads a ROM: an upgrade from TI (`.89u`, `.9xu`, `.v2u`), a bare system
    /// (`.tib`) or a full dump.
    ///
    /// # Errors
    ///
    /// An error that says what else the file is, or what is wrong with it.
    pub fn from_bytes(bytes: &[u8]) -> Result<Self, Error> {
        if bytes.starts_with(TAG) {
            let record = system_record(bytes).ok_or(Error::DamagedRom)?;
            let fits = start_of(record.data)
                .and_then(|start| model_at(start.pc))
                .ok_or_else(|| record.error())?;
            let model = match (fits, record.device) {
                (CalculatorModel::Ti89, 0x98) => Some(fits),
                (CalculatorModel::Ti89, 0x88) => Some(CalculatorModel::TiV200),
                (CalculatorModel::Ti89, _) => None,
                _ => Some(fits),
            };
            let contents = Contents::System(record.data.to_vec());
            return Ok(Self {
                contents,
                model,
                fits,
            });
        }
        if bytes.len() > LARGEST_FLASH && find_start(bytes, CalculatorModel::Ti89).is_some() {
            return Err(Error::RomTooLarge {
                size: bytes.len(),
                capacity: LARGEST_FLASH,
            });
        }
        let is_dump = matches!(bytes.len(), 0x20_0000 | 0x40_0000);
        let start = if is_dump {
            find_start(bytes, CalculatorModel::Ti89)
        } else {
            start_of(&bytes[..bytes.len().min(RAW_MARKER_END)])
        };
        let Some(fits) = start.and_then(|start| model_at(start.pc)) else {
            if is_dump && model_of_dump(bytes).is_some() {
                return Err(Error::DamagedRom);
            }
            return Self::from_ti92_dump(bytes);
        };
        if !is_dump && is_cut(bytes) {
            return Err(Error::DamagedRom);
        }
        let model = match fits {
            // The Voyage 200 has its flash at the same address.
            CalculatorModel::Ti89 if is_dump => model_of_dump(bytes)
                .filter(|model| model.spec().flash_base == fits.spec().flash_base),
            CalculatorModel::Ti89 => None,
            _ => Some(fits),
        };
        let contents = if is_dump {
            Contents::Dump(bytes.to_vec())
        } else {
            Contents::System(bytes.to_vec())
        };
        Ok(Self {
            contents,
            model,
            fits,
        })
    }

    /// Reads a dump of an original TI-92. Others than the first version, or with
    /// the ROM at another address, are recognised but cannot be emulated.
    fn from_ti92_dump(bytes: &[u8]) -> Result<Self, Error> {
        let model = CalculatorModel::Ti92;
        let spec = model.spec();
        let is_size = matches!(bytes.len(), 0x10_0000 | 0x20_0000);
        let start = ti92_start(bytes)
            .filter(|_| is_size)
            .ok_or(Error::NotARom)?;
        if bytes.len() != spec.flash_size || start.pc < spec.flash_base {
            return Err(Error::UnsupportedCalculator);
        }
        Ok(Self {
            contents: Contents::Dump(bytes.to_vec()),
            model: Some(model),
            fits: model,
        })
    }

    /// Reads a ROM from a file, see [`from_bytes`](Self::from_bytes).
    ///
    /// # Errors
    ///
    /// Also [`Error::Io`], if the file cannot be read.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn from_path(path: impl AsRef<std::path::Path>) -> Result<Self, Error> {
        let bytes = std::fs::read(path).map_err(|error| Error::Io(error.to_string()))?;
        Self::from_bytes(&bytes)
    }

    /// The calculator that the ROM is for, if the file says so.
    ///
    /// A bare system for the TI-89 looks like one for the Voyage 200.
    #[must_use]
    pub const fn model(&self) -> Option<CalculatorModel> {
        self.model
    }

    /// The contents of the model's flash with this system in it.
    pub(crate) fn flash(&self, chosen: CalculatorModel) -> Result<Vec<u8>, Error> {
        let known = self.model.unwrap_or(match chosen {
            CalculatorModel::TiV200 if self.fits == CalculatorModel::Ti89 => chosen,
            _ => self.fits,
        });
        if known != chosen {
            return Err(Error::WrongModel { rom: known, chosen });
        }
        let spec = chosen.spec();
        let (offset, bytes) = match &self.contents {
            Contents::System(bytes) => (SYSTEM, bytes),
            Contents::Dump(bytes) => (0, bytes),
        };
        let capacity = spec.flash_size - offset;
        if bytes.len() > capacity {
            return Err(Error::RomTooLarge {
                size: bytes.len(),
                capacity,
            });
        }
        let mut flash = vec![0xFF; spec.flash_size];
        flash[offset..offset + bytes.len()].copy_from_slice(bytes);
        if offset != 0 {
            write_hardware_block(&mut flash, chosen);
        }
        Ok(flash)
    }
}

/// Writes what a calculator's boot code says about its hardware.
fn write_hardware_block(flash: &mut [u8], model: CalculatorModel) {
    const BLOCK: u32 = 0x108;
    const LENGTH: u16 = 24;
    let spec = model.spec();
    // The boot code of a calculator with flash has this byte.
    flash[0x65] = 0xF0;
    flash[0x104..0x108].copy_from_slice(&(spec.flash_base + BLOCK).to_be_bytes());
    flash[0x108..0x10A].copy_from_slice(&LENGTH.to_be_bytes());
    // The model, its revision, three parts of the boot version, the gate array.
    let longs = [
        spec.hardware_id,
        spec.gate_array - 1,
        1,
        1,
        1,
        spec.gate_array,
    ];
    for (slot, long) in flash[0x10A..0x122].as_chunks_mut().0.iter_mut().zip(longs) {
        *slot = long.to_be_bytes();
    }
}

struct Record<'a> {
    name: &'a [u8],
    device: u8,
    data_type: u8,
    data: &'a [u8],
}

impl Record<'_> {
    /// Why there is no system in it.
    fn error(&self) -> Error {
        const SYSTEM_DATA: u8 = 0x23;
        match (self.device, self.data_type) {
            (0x88 | 0x98, SYSTEM_DATA) => Error::DamagedRom,
            (0x88 | 0x98, _) => Error::NotASystem,
            _ => Error::UnsupportedCalculator,
        }
    }
}

/// The record with the system. A license may come before it or enclose it.
fn system_record(mut bytes: &[u8]) -> Option<Record<'_>> {
    loop {
        let record = record(bytes)?;
        if !record.name.eq_ignore_ascii_case(b"license") {
            return Some(record);
        }
        bytes = if record.data.starts_with(TAG) {
            record.data
        } else {
            &bytes[DATA + record.data.len()..]
        };
    }
}

fn record(bytes: &[u8]) -> Option<Record<'_>> {
    let header = bytes.get(..DATA)?;
    if !header.starts_with(TAG) {
        return None;
    }
    let name = header.get(NAME + 1..)?.get(..header[NAME].into())?;
    let size = u32::from_le_bytes(header[SIZE..DATA].try_into().ok()?);
    Some(Record {
        name,
        device: header[DEVICE],
        data_type: header[DATA_TYPE],
        data: bytes[DATA..].get(..usize::try_from(size).ok()?)?,
    })
}

/// Finds where the CPU starts, given all of the flash or ROM.
pub(crate) fn find_start(flash: &[u8], model: CalculatorModel) -> Option<Start> {
    match model {
        CalculatorModel::Ti92 => ti92_start(flash),
        _ => start_of(flash.get(SYSTEM..)?),
    }
}

/// The start of a TI-92 without flash. Its ROM begins with the first stack
/// pointer and PC, as a 68000 expects.
fn ti92_start(rom: &[u8]) -> Option<Start> {
    let start = Start {
        stack: long(rom, 0)?,
        pc: long(rom, 4)?,
    };
    let is_in_ram = (1..=0x4_0000).contains(&start.stack);
    let is_in_rom = (0x20_0000..0x60_0000).contains(&start.pc) && start.pc.is_multiple_of(2);
    (is_in_ram && is_in_rom).then_some(start)
}

/// Finds the start in a system: a field `807F` of four `CC` bytes, and then the
/// first stack pointer and PC.
fn start_of(system: &[u8]) -> Option<Start> {
    let found = system.windows(18).find(|bytes| {
        bytes[0] == 0x80 && bytes[1] == 0x7F && bytes[6..10] == [0xCC, 0xCC, 0xCC, 0xCC]
    })?;
    Some(Start {
        stack: long(found, 10)?,
        pc: long(found, 14)?,
    })
}

/// Whether a system is shorter than its first field, `800F`, says.
fn is_cut(system: &[u8]) -> bool {
    const HEADER: usize = 6;
    system.starts_with(&[0x80, 0x0F])
        && long(system, 2).is_some_and(|size| system.len() - HEADER < size as usize)
}

fn long(bytes: &[u8], at: usize) -> Option<u32> {
    let bytes = bytes.get(at..)?.get(..4)?;
    Some(u32::from_be_bytes(bytes.try_into().ok()?))
}

/// The model whose flash starts where this address is.
fn model_at(pc: u32) -> Option<CalculatorModel> {
    match pc >> 20 {
        0x2 | 0x3 => Some(CalculatorModel::Ti89),
        0x4 | 0x5 => Some(CalculatorModel::Ti92Plus),
        0x8..=0xB => Some(CalculatorModel::Ti89Ti),
        _ => None,
    }
}

/// The model that the hardware block of a dump names.
fn model_of_dump(flash: &[u8]) -> Option<CalculatorModel> {
    let address = long(flash, 0x104)?;
    CalculatorModel::ALL.into_iter().find(|model| {
        let spec = model.spec();
        let id = address
            .checked_sub(spec.flash_base)
            .and_then(|block| long(flash, block as usize + 2));
        // A ROM has no such block.
        spec.flash_maker.is_some() && id == Some(spec.hardware_id)
    })
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used, clippy::panic)]

    use super::*;

    const PEDROM_89: &[u8] = include_bytes!("../../examples/PedroM-89.89u");
    const PEDROM_89_RAW: &[u8] = include_bytes!("../tests/roms/pedrom89.tib");
    const PEDROM_TITANIUM: &[u8] = include_bytes!("../tests/roms/pedrom89ti.tib");
    const PEDROM_92_PLUS: &[u8] = include_bytes!("../tests/roms/pedrom9x.tib");
    const PEDROM_V200: &[u8] = include_bytes!("../tests/roms/pedromv2.tib");

    #[test]
    fn a_bare_system_that_was_cut_is_damaged() {
        for length in [0x100, 0x200, 50_000, 97_455] {
            let cut = RomImage::from_bytes(&PEDROM_89_RAW[..length]);
            assert_eq!(cut, Err(Error::DamagedRom), "{length}");
        }
        // Only the signature is missing, which nobody checks here.
        assert!(RomImage::from_bytes(&PEDROM_89_RAW[..97_456]).is_ok());
    }

    fn record(name: &str, device: u8, data: &[u8]) -> Vec<u8> {
        let mut record = vec![0; DATA];
        record[..TAG.len()].copy_from_slice(TAG);
        record[NAME] = name.len() as u8;
        record[NAME + 1..NAME + 1 + name.len()].copy_from_slice(name.as_bytes());
        record[DEVICE] = device;
        record[DATA_TYPE] = 0x23;
        record[SIZE..DATA].copy_from_slice(&(data.len() as u32).to_le_bytes());
        record.extend_from_slice(data);
        record
    }

    #[test]
    fn finds_the_model_of_every_test_rom() {
        let model = |bytes| RomImage::from_bytes(bytes).unwrap().model();
        assert_eq!(model(PEDROM_89), Some(CalculatorModel::Ti89));
        assert_eq!(model(PEDROM_TITANIUM), Some(CalculatorModel::Ti89Ti));
        assert_eq!(model(PEDROM_92_PLUS), Some(CalculatorModel::Ti92Plus));
        assert_eq!(model(PEDROM_89_RAW), None);
        assert_eq!(model(PEDROM_V200), None);
        let v200 = record("basecode", 0x88, PEDROM_V200);
        assert_eq!(model(&v200), Some(CalculatorModel::TiV200));
    }

    #[test]
    fn an_upgrade_becomes_a_flash_with_a_hardware_block() {
        let rom = RomImage::from_bytes(PEDROM_TITANIUM).unwrap();
        let flash = rom.flash(CalculatorModel::Ti89Ti).unwrap();

        assert_eq!(flash.len(), 4 << 20);
        assert_eq!(flash[0x65], 0xF0);
        assert_eq!(flash[0x104..0x108], [0x00, 0x80, 0x01, 0x08]);
        let longs = [0, 0, 0, 9, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 1, 0, 0, 0, 1];
        assert_eq!(flash[0x108..0x10A], [0, 24]);
        assert_eq!(flash[0x10A..0x11E], longs);
        assert_eq!(flash[0x11E..0x122], [0, 0, 0, 3]);
        assert_eq!(flash[0x1_2000..][..PEDROM_TITANIUM.len()], *PEDROM_TITANIUM);
        assert_eq!(flash.last(), Some(&0xFF));

        let start = find_start(&flash, CalculatorModel::Ti89Ti).unwrap();
        assert_eq!((start.stack, start.pc), (0x4C00, 0x81_2188));
    }

    #[test]
    fn a_license_record_is_skipped_before_or_around_the_system() {
        let system = record("basecode", 0x98, PEDROM_89_RAW);
        let mut before = record("License", 0x98, b"some text");
        before.extend_from_slice(&system);
        let around = record("license", 0x98, &system);

        for file in [before, around] {
            let rom = RomImage::from_bytes(&file).unwrap();
            assert_eq!(rom.model(), Some(CalculatorModel::Ti89));
            let flash = rom.flash(CalculatorModel::Ti89).unwrap();
            assert_eq!(flash[0x1_2000..][..PEDROM_89_RAW.len()], *PEDROM_89_RAW);
        }
    }

    #[test]
    fn a_full_dump_keeps_its_bytes_and_names_its_model() {
        for (file, model) in [
            (PEDROM_89_RAW, CalculatorModel::Ti89),
            (PEDROM_TITANIUM, CalculatorModel::Ti89Ti),
            (PEDROM_92_PLUS, CalculatorModel::Ti92Plus),
            (PEDROM_V200, CalculatorModel::TiV200),
        ] {
            let dump = RomImage::from_bytes(file).unwrap().flash(model).unwrap();
            let rom = RomImage::from_bytes(&dump).unwrap();
            assert_eq!(rom.model(), Some(model));
            assert!(rom.flash(model).unwrap() == dump);
        }
    }

    #[test]
    fn the_wrong_model_is_refused() {
        let refused = |file, chosen| {
            let error = RomImage::from_bytes(file).unwrap().flash(chosen).err();
            match error {
                Some(Error::WrongModel { rom, chosen: again }) if again == chosen => rom,
                other => panic!("{other:?}"),
            }
        };
        use CalculatorModel::{Ti89, Ti89Ti, Ti92Plus, TiV200};
        assert_eq!(refused(PEDROM_92_PLUS, Ti89), Ti92Plus);
        assert_eq!(refused(PEDROM_92_PLUS, TiV200), Ti92Plus);
        assert_eq!(refused(PEDROM_89, TiV200), Ti89);
        assert_eq!(refused(PEDROM_89_RAW, Ti89Ti), Ti89);
    }

    #[test]
    fn files_that_are_no_rom_are_refused() {
        let error = |bytes: &[u8]| RomImage::from_bytes(bytes).err();
        assert_eq!(error(b""), Some(Error::NotARom));
        assert_eq!(error(b"hello"), Some(Error::NotARom));
        assert_eq!(error(&vec![0; 2 << 20]), Some(Error::NotARom));
        assert_eq!(
            error(&PEDROM_89[..PEDROM_89.len() / 2]),
            Some(Error::DamagedRom)
        );
        assert_eq!(
            error(&record("basecode", 0x98, b"nothing")),
            Some(Error::DamagedRom)
        );
        assert_eq!(error(TAG), Some(Error::DamagedRom));
        assert_eq!(error(&vec![0; 5 << 20]), Some(Error::NotARom));
        let (size, capacity) = (5 << 20, 4 << 20);
        let mut large = vec![0; size];
        large[SYSTEM..][..PEDROM_89_RAW.len()].copy_from_slice(PEDROM_89_RAW);
        assert_eq!(error(&large), Some(Error::RomTooLarge { size, capacity }));
    }

    #[test]
    fn files_for_other_uses_say_so() {
        let error = |bytes: &[u8]| RomImage::from_bytes(bytes).err();
        let ti83 = record("basecode", 0x73, b":02000002");
        assert_eq!(error(&ti83), Some(Error::UnsupportedCalculator));
        let mut app = record("cellsheet", 0x98, b"an application");
        app[DATA_TYPE] = 0x24;
        assert_eq!(error(&app), Some(Error::NotASystem));
    }

    #[test]
    fn a_dump_without_its_system_is_damaged() {
        for model in CalculatorModel::ALL {
            let spec = model.spec();
            if spec.flash_maker.is_none() {
                continue;
            }
            let mut dump = vec![0xFF; spec.flash_size];
            write_hardware_block(&mut dump, model);
            let error = |dump: &[u8]| RomImage::from_bytes(dump).err();
            assert_eq!(error(&dump), Some(Error::DamagedRom), "{model}");
            // The boot code is still there, and starts like a TI-92's ROM.
            dump[..4].copy_from_slice(&0x4C00_u32.to_be_bytes());
            dump[4..8].copy_from_slice(&(spec.flash_base + 0x200).to_be_bytes());
            assert_eq!(error(&dump), Some(Error::DamagedRom), "{model}");
        }
    }

    #[test]
    fn only_a_ti92_with_1_mb_at_400000_is_read() {
        const MB: usize = 1 << 20;
        let dump = |size: usize, stack: u32, pc: u32| {
            let mut bytes = vec![0; size];
            bytes[..4].copy_from_slice(&stack.to_be_bytes());
            bytes[4..8].copy_from_slice(&pc.to_be_bytes());
            RomImage::from_bytes(&bytes)
        };
        let rom = dump(MB, 0x4440, 0x40_0100).unwrap();
        assert_eq!(rom.model(), Some(CalculatorModel::Ti92));
        assert!(matches!(
            rom.flash(CalculatorModel::Ti92Plus),
            Err(Error::WrongModel {
                rom: CalculatorModel::Ti92,
                ..
            })
        ));
        let unsupported = Some(Error::UnsupportedCalculator);
        assert_eq!(dump(2 * MB, 0x4440, 0x40_0100).err(), unsupported);
        assert_eq!(dump(MB, 0x4440, 0x20_0100).err(), unsupported);
        for (stack, pc) in [(0, 0x40_0100), (0x4440, 0x40_0101), (0x4440, 0x60_0000)] {
            assert_eq!(dump(MB, stack, pc).err(), Some(Error::NotARom));
        }
    }

    #[test]
    fn a_system_that_does_not_fit_is_refused() {
        let mut system = PEDROM_89_RAW.to_vec();
        system.resize(2 << 20, 0);
        let rom = RomImage::from_bytes(&record("basecode", 0x98, &system)).unwrap();
        let (size, capacity) = (2 << 20, (2 << 20) - 0x1_2000);
        assert_eq!(
            rom.flash(CalculatorModel::Ti89).err(),
            Some(Error::RomTooLarge { size, capacity })
        );
    }

    #[test]
    fn a_missing_file_is_an_error() {
        assert!(matches!(
            RomImage::from_path("/no/such/file"),
            Err(Error::Io(_))
        ));
    }
}
