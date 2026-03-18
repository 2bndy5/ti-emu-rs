use std::path::PathBuf;

use crate::BackendError;

pub(super) const SNAPSHOT_MAGIC: [u8; 4] = *b"T89S";
pub(super) const SNAPSHOT_VERSION: u16 = 1;

#[derive(Debug, Default, Clone)]
pub struct SnapshotCache {
    pub path: Option<PathBuf>,
    pub bytes: Option<Vec<u8>>,
}

#[derive(Debug)]
pub struct SnapshotReader<'a> {
    bytes: &'a [u8],
    cursor: usize,
}

impl<'a> SnapshotReader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self { bytes, cursor: 0 }
    }

    pub fn read_exact(&mut self, len: usize) -> Result<&'a [u8], BackendError> {
        let end = self
            .cursor
            .checked_add(len)
            .ok_or(BackendError::SnapshotFormat("snapshot cursor overflow"))?;
        let slice = self
            .bytes
            .get(self.cursor..end)
            .ok_or(BackendError::SnapshotFormat("snapshot truncated"))?;
        self.cursor = end;
        Ok(slice)
    }

    pub fn read_u8(&mut self) -> Result<u8, BackendError> {
        Ok(self.read_exact(1)?[0])
    }

    pub fn read_u16(&mut self) -> Result<u16, BackendError> {
        let bytes = self.read_exact(2)?;
        Ok(u16::from_be_bytes([bytes[0], bytes[1]]))
    }

    pub fn read_u32(&mut self) -> Result<u32, BackendError> {
        let bytes = self.read_exact(4)?;
        Ok(u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    pub fn read_u64(&mut self) -> Result<u64, BackendError> {
        let bytes = self.read_exact(8)?;
        Ok(u64::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        ]))
    }

    pub fn read_u128(&mut self) -> Result<u128, BackendError> {
        let bytes = self.read_exact(16)?;
        Ok(u128::from_be_bytes([
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
            bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15],
        ]))
    }

    pub fn finish(self) -> Result<(), BackendError> {
        if self.cursor == self.bytes.len() {
            Ok(())
        } else {
            Err(BackendError::SnapshotFormat("snapshot trailing bytes"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{SNAPSHOT_MAGIC, SNAPSHOT_VERSION};
    use crate::cpu68k::NullM68kCore;
    use crate::{EmulationBackend, EmulationTiming, InputMessage, KeyMask, M68k, ModelBackend};
    use std::{env, fs, time::SystemTime};

    fn write_be_u32(buffer: &mut [u8], offset: usize, value: u32) {
        buffer[offset] = ((value >> 24) & 0xff) as u8;
        buffer[offset + 1] = ((value >> 16) & 0xff) as u8;
        buffer[offset + 2] = ((value >> 8) & 0xff) as u8;
        buffer[offset + 3] = (value & 0xff) as u8;
    }

    #[test]
    fn snapshot_format_constants_are_stable() {
        assert_eq!(SNAPSHOT_MAGIC, *b"T89S");
        assert_eq!(SNAPSHOT_VERSION, 1);
    }

    #[test]
    fn snapshot_cache_round_trip_restores_state_from_memory() {
        let mut backend = ModelBackend::with_cpu(Box::new(NullM68kCore));
        let map = backend.memory_map();
        let ram_addr = map.ram_base + 0x55;
        let remap_port = map.lcd_register_base + 0x04;

        backend.set_timing(EmulationTiming {
            cpu_clock_hz: 9_000_000,
            lcd_refresh_hz: 50,
        });
        backend.write_byte(ram_addr, 0xab).unwrap();
        backend.write_byte(remap_port, 0x00).unwrap();
        backend
            .queue_input(InputMessage::press(KeyMask::F1 | KeyMask::ON))
            .unwrap();
        backend.step_cycles(1).unwrap();
        backend.write_byte(map.interrupt_register_base, 1).unwrap();

        let snapshot_size = backend.write_snapshot_cache().unwrap();
        assert!(snapshot_size > 0);

        backend.write_byte(ram_addr, 0x11).unwrap();
        backend.write_byte(map.interrupt_register_base, 0).unwrap();
        backend.write_byte(remap_port, 0x08).unwrap();
        backend.set_timing(EmulationTiming::default());

        backend.load_snapshot_cache().unwrap();

        assert_eq!(backend.read_byte(ram_addr).unwrap(), 0xab);
        assert_eq!(backend.read_byte(0x55).unwrap(), 0xab);
        assert_eq!(
            backend.read_byte(map.interrupt_register_base).unwrap(),
            0x01
        );
        assert_eq!(backend.timing().cpu_clock_hz, 9_000_000);
        assert_eq!(backend.timing().lcd_refresh_hz, 50);
    }

    #[test]
    fn snapshot_cache_round_trip_restores_in_house_cpu_execution_position() {
        let mut backend = ModelBackend::with_cpu(Box::new(M68k::new()));
        let code_base = backend.memory_map().rom_base + 0x100;
        let mut rom = vec![0_u8; 0x200];
        let target_a = backend.memory_map().ram_base + 0x10;
        let target_b = backend.memory_map().ram_base + 0x11;

        write_be_u32(&mut rom, 0x00, backend.memory_map().ram_base + 0x1000);
        write_be_u32(&mut rom, 0x04, code_base);

        // MOVE.B #$AA, target_a
        rom[0x100] = 0x13;
        rom[0x101] = 0xfc;
        rom[0x102] = 0x00;
        rom[0x103] = 0xaa;
        write_be_u32(&mut rom, 0x104, target_a);

        // MOVE.B #$55, target_b
        rom[0x108] = 0x13;
        rom[0x109] = 0xfc;
        rom[0x10a] = 0x00;
        rom[0x10b] = 0x55;
        write_be_u32(&mut rom, 0x10c, target_b);

        // BRA.S -2 (stay in place after the second write)
        rom[0x110] = 0x60;
        rom[0x111] = 0xfe;

        backend.load_rom_bytes(&rom).unwrap();
        backend.reset().unwrap();

        // in-house MOVE.B #imm,(abs.l) currently accounts for 12 cycles.
        backend.step_cycles(12).unwrap();
        assert_eq!(backend.read_byte(target_a).unwrap(), 0xaa);
        assert_eq!(backend.read_byte(target_b).unwrap(), 0x00);

        backend.write_snapshot_cache().unwrap();

        backend.step_cycles(12).unwrap();
        assert_eq!(backend.read_byte(target_b).unwrap(), 0x55);

        backend.write_byte(target_b, 0x00).unwrap();
        backend.load_snapshot_cache().unwrap();

        assert_eq!(backend.read_byte(target_a).unwrap(), 0xaa);
        assert_eq!(backend.read_byte(target_b).unwrap(), 0x00);

        backend.step_cycles(12).unwrap();
        assert_eq!(backend.read_byte(target_b).unwrap(), 0x55);
    }

    #[test]
    fn snapshot_cache_round_trip_restores_state_from_custom_path() {
        let unique = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let path = env::temp_dir().join(format!("ti89-snapshot-{unique}.bin"));

        let mut writer = ModelBackend::new();
        let map = writer.memory_map();
        let ram_addr = map.ram_base + 0x66;
        writer.set_snapshot_cache_path(path.clone());
        writer.write_byte(ram_addr, 0xcd).unwrap();
        writer.write_snapshot_cache().unwrap();

        let mut reader = ModelBackend::new();
        reader.set_snapshot_cache_path(path.clone());
        reader.load_snapshot_cache().unwrap();

        assert_eq!(reader.read_byte(ram_addr).unwrap(), 0xcd);

        let _ = fs::remove_file(path);
    }
}
