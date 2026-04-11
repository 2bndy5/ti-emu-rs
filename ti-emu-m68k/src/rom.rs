use std::{fs, path::Path};

use crate::BackendError;

/// Maximum supported ROM image size across all TI-family models (4 MiB, TI-92/TI-V200).
const MAX_SUPPORTED_ROM_IMAGE_SIZE: usize = 4 * 1024 * 1024;
const TIEMU_FAKE_ROM_SIZE: usize = 2 * 1024 * 1024;
const TIFL_MAGIC: &[u8; 8] = b"**TIFL**";
const TIFL_SIZE_FIELD_OFFSET: usize = 0x4a;
const TIEMU_UPGRADE_LOAD_OFFSET: usize = 0x12000;
const TIFL_COMMON_RESET_VECTOR_OFFSET: usize = 0x1f0;

#[derive(Debug, Clone, PartialEq, Eq)]
/// ROM image container validated against supported TI-family ROM capacities.
pub struct RomImage {
    bytes: Vec<u8>,
}

impl RomImage {
    /// Creates a ROM image after capacity validation.
    pub fn new(bytes: Vec<u8>) -> Result<Self, BackendError> {
        if bytes.len() > MAX_SUPPORTED_ROM_IMAGE_SIZE {
            return Err(BackendError::RomTooLarge {
                provided: bytes.len(),
                capacity: MAX_SUPPORTED_ROM_IMAGE_SIZE,
            });
        }

        Ok(Self { bytes })
    }

    /// Reads a ROM image from a file path.
    ///
    /// Returns [`BackendError::IoFailure`] when the file cannot be read and
    /// [`BackendError::RomTooLarge`] when it exceeds the maximum supported size.
    ///
    /// TI 68k OS update containers (`.89u`, `.9xu`) are auto-detected by
    /// their `**TIFL**` magic and parsed using TiEmu-style record handling,
    /// including optional outer `License` wrappers. Parsed upgrades are then
    /// shaped into a TiEmu-like fake ROM image with payload mapped at 0x12000.
    pub fn from_path(path: impl AsRef<Path>) -> Result<Self, BackendError> {
        #[cfg(feature = "logging")]
        log::info!("RomImage: loading from {:?}", path.as_ref());

        let raw = fs::read(path.as_ref()).map_err(|e| BackendError::IoFailure(e.to_string()))?;
        let bytes = extract_rom_payload_if_tifl(raw)?;
        Self::new(bytes)
    }

    /// Returns image size in bytes.
    #[must_use]
    pub fn len(&self) -> usize {
        self.bytes.len()
    }

    /// Returns true when this image contains zero bytes.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.bytes.is_empty()
    }

    /// Returns immutable ROM image bytes.
    #[must_use]
    pub fn bytes(&self) -> &[u8] {
        &self.bytes
    }
}

fn extract_rom_payload_if_tifl(raw: Vec<u8>) -> Result<Vec<u8>, BackendError> {
    if !raw.starts_with(TIFL_MAGIC) {
        return Ok(raw);
    }

    let outer = parse_tifl_record(&raw, 0).ok_or(BackendError::InvalidInput)?;

    #[cfg(feature = "logging")]
    log::info!(
        "TIFL: outer record name={:?}, date={:02x}{:02x}{:02x}{:02x}, payload={} bytes",
        outer.name,
        outer.date[0],
        outer.date[1],
        outer.date[2],
        outer.date[3],
        outer.end_offset - outer.data_offset,
    );

    let payload = if outer.name.eq_ignore_ascii_case("license") {
        let inner = parse_tifl_record(&raw, outer.data_offset).ok_or(BackendError::InvalidInput)?;

        #[cfg(feature = "logging")]
        log::info!(
            "TIFL: license-wrapped inner record name={:?}, date={:02x}{:02x}{:02x}{:02x}, payload={} bytes",
            inner.name,
            inner.date[0],
            inner.date[1],
            inner.date[2],
            inner.date[3],
            inner.end_offset - inner.data_offset,
        );

        &raw[inner.data_offset..inner.end_offset]
    } else {
        &raw[outer.data_offset..outer.end_offset]
    };

    shape_tiemu_fake_rom_from_upgrade(payload)
}

fn shape_tiemu_fake_rom_from_upgrade(payload: &[u8]) -> Result<Vec<u8>, BackendError> {
    let end_offset = TIEMU_UPGRADE_LOAD_OFFSET
        .checked_add(payload.len())
        .ok_or(BackendError::InvalidInput)?;

    if end_offset > TIEMU_FAKE_ROM_SIZE {
        return Err(BackendError::RomTooLarge {
            provided: end_offset,
            capacity: TIEMU_FAKE_ROM_SIZE,
        });
    }

    #[cfg(feature = "logging")]
    log::info!(
        "TIFL: shaping fake ROM: payload={} bytes at offset {:#x}, image size={} bytes",
        payload.len(),
        TIEMU_UPGRADE_LOAD_OFFSET,
        TIEMU_FAKE_ROM_SIZE,
    );

    let mut rom = vec![0xff; TIEMU_FAKE_ROM_SIZE];

    // Mark fake image as FLASH ROM in the same byte TiEmu inspects.
    rom[0x65] = 0xf0;

    rom[TIEMU_UPGRADE_LOAD_OFFSET..end_offset].copy_from_slice(payload);

    // Standalone backend compatibility: mirror reset SSP/PC to address 0
    // so reset can start execution even when vectors live at a known offset.
    if let Some(vector_offset) = find_reset_vector_offset(payload) {
        rom[0..8].copy_from_slice(&payload[vector_offset..vector_offset + 8]);
    }

    Ok(rom)
}

fn find_reset_vector_offset(payload: &[u8]) -> Option<usize> {
    if let Some(offset) = find_tiemu_flash_marker_vector_offset(payload) {
        return Some(offset);
    }

    let common_offset = TIFL_COMMON_RESET_VECTOR_OFFSET;
    if payload.len() >= common_offset + 8 && plausible_reset_vectors(&payload[common_offset..]) {
        return Some(common_offset);
    }

    if payload.len() >= 8 && plausible_reset_vectors(payload) {
        return Some(0);
    }

    if payload.len() < 8 {
        return None;
    }

    for offset in (0..=payload.len() - 8).step_by(2) {
        if plausible_reset_vectors(&payload[offset..]) {
            return Some(offset);
        }
    }

    None
}

fn find_tiemu_flash_marker_vector_offset(payload: &[u8]) -> Option<usize> {
    if payload.len() < 10 + 8 {
        return None;
    }

    // TiEmu flash.c looks for field 0x807f, skips four length bytes,
    // then expects four 0xCC bytes and reads SSP/PC at +10.
    for offset in 0..=payload.len().saturating_sub(10 + 8) {
        if payload[offset] == 0x80
            && payload[offset + 1] == 0x7f
            && payload[offset + 6] == 0xcc
            && payload[offset + 7] == 0xcc
            && payload[offset + 8] == 0xcc
            && payload[offset + 9] == 0xcc
        {
            return Some(offset + 10);
        }
    }

    None
}

fn plausible_reset_vectors(bytes: &[u8]) -> bool {
    let ssp = u32::from_be_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
    let pc = u32::from_be_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    let ssp_24 = ssp & 0x00ff_ffff;
    let pc_24 = pc & 0x00ff_ffff;

    if ssp_24 == 0 || pc_24 == 0 || (ssp_24 & 1) != 0 || (pc_24 & 1) != 0 {
        return false;
    }

    true
}

struct TiflRecord {
    name: String,
    /// Raw date bytes from TIFL header at offset +12..+16.
    #[cfg_attr(not(feature = "logging"), allow(dead_code))]
    date: [u8; 4],
    data_offset: usize,
    end_offset: usize,
}

fn parse_tifl_record(bytes: &[u8], start: usize) -> Option<TiflRecord> {
    if start >= bytes.len() || bytes.get(start..start + TIFL_MAGIC.len())? != TIFL_MAGIC {
        return None;
    }

    // TiEmu reads: magic(8), unknown(4), date(4), name_len(1), name bytes,
    // then skips to absolute record offset 0x4a before reading size (LE u32).
    let date_offset = start + 12;
    let date = [
        *bytes.get(date_offset)?,
        *bytes.get(date_offset + 1)?,
        *bytes.get(date_offset + 2)?,
        *bytes.get(date_offset + 3)?,
    ];
    let name_len_offset = start + 16;
    let name_len = *bytes.get(name_len_offset)? as usize;
    let name_start = name_len_offset + 1;
    let name_end = name_start.checked_add(name_len)?;
    let name_bytes = bytes.get(name_start..name_end)?;

    let size_offset = start + TIFL_SIZE_FIELD_OFFSET;
    let payload_len = read_le_u32(bytes, size_offset)? as usize;
    let data_offset = size_offset + 4;
    let end_offset = data_offset.checked_add(payload_len)?;
    if end_offset > bytes.len() {
        return None;
    }

    let name = String::from_utf8_lossy(name_bytes).to_string();
    Some(TiflRecord {
        name,
        date,
        data_offset,
        end_offset,
    })
}

fn read_le_u32(bytes: &[u8], offset: usize) -> Option<u32> {
    let b0 = *bytes.get(offset)?;
    let b1 = *bytes.get(offset + 1)?;
    let b2 = *bytes.get(offset + 2)?;
    let b3 = *bytes.get(offset + 3)?;
    Some(u32::from_le_bytes([b0, b1, b2, b3]))
}

#[cfg(test)]
mod tests {
    #![allow(clippy::unwrap_used)]
    use std::{io::Write, path::Path};

    use super::*;

    fn make_tifl_record(name: &str, payload: &[u8]) -> Vec<u8> {
        let mut out = Vec::new();
        out.extend_from_slice(TIFL_MAGIC);
        out.extend_from_slice(&[0; 4]);
        out.extend_from_slice(&[0; 4]);
        out.push(name.len() as u8);
        out.extend_from_slice(name.as_bytes());
        out.resize(TIFL_SIZE_FIELD_OFFSET, 0);
        out.extend_from_slice(&(payload.len() as u32).to_le_bytes());
        out.extend_from_slice(payload);
        out
    }

    #[test]
    fn rom_image_new_rejects_oversized_bytes() {
        let oversized = vec![0u8; MAX_SUPPORTED_ROM_IMAGE_SIZE + 1];
        let err = RomImage::new(oversized).unwrap_err();
        assert_eq!(
            err,
            BackendError::RomTooLarge {
                provided: MAX_SUPPORTED_ROM_IMAGE_SIZE + 1,
                capacity: MAX_SUPPORTED_ROM_IMAGE_SIZE,
            }
        );
    }

    #[test]
    fn rom_image_is_empty_returns_true_for_zero_bytes() {
        let image = RomImage::new(vec![]).unwrap();
        assert!(image.is_empty());
        assert_eq!(image.len(), 0);
    }

    #[test]
    fn rom_image_from_path_returns_io_failure_for_missing_file() {
        let err = RomImage::from_path("/nonexistent/path/to/rom.bin").unwrap_err();
        assert!(matches!(err, BackendError::IoFailure(_)));
    }

    #[test]
    fn rom_image_from_path_loads_file_contents() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        let payload = b"\x12\x34\x56\x78";
        tmp.write_all(payload).unwrap();

        let image = RomImage::from_path(tmp.path()).unwrap();
        assert_eq!(image.bytes(), payload);
        assert_eq!(image.len(), 4);
        assert!(!image.is_empty());
    }

    #[test]
    fn rom_image_from_path_extracts_tifl_payload() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        let mut payload = vec![0xAA; 0x100];
        payload[0..8].copy_from_slice(&[0x00, 0x40, 0x00, 0x70, 0x00, 0x10, 0x13, 0xFC]);
        let container = make_tifl_record("basecode", &payload);
        tmp.write_all(&container).unwrap();

        let image = RomImage::from_path(tmp.path()).unwrap();
        assert_eq!(image.len(), TIEMU_FAKE_ROM_SIZE);
        assert_eq!(&image.bytes()[0..8], &payload[0..8]);
        assert_eq!(image.bytes()[0x65], 0xf0);
        assert_eq!(
            &image.bytes()[TIEMU_UPGRADE_LOAD_OFFSET..TIEMU_UPGRADE_LOAD_OFFSET + payload.len()],
            payload.as_slice()
        );
    }

    #[test]
    fn rom_image_from_path_extracts_tifl_payload_after_license_record() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        let mut payload = vec![0x11; 0x120];
        payload[0..8].copy_from_slice(&[0x00, 0x40, 0x00, 0x70, 0x00, 0x10, 0x13, 0xFC]);
        let inner = make_tifl_record("basecode", &payload);
        let container = make_tifl_record("License", &inner);
        tmp.write_all(&container).unwrap();

        let image = RomImage::from_path(tmp.path()).unwrap();
        assert_eq!(&image.bytes()[0..8], &payload[0..8]);
        assert_eq!(
            &image.bytes()[TIEMU_UPGRADE_LOAD_OFFSET..TIEMU_UPGRADE_LOAD_OFFSET + payload.len()],
            payload.as_slice()
        );
    }

    #[test]
    fn rom_image_from_path_prefers_common_tifl_vector_offset() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        let mut payload = vec![0x11; 0x400];
        payload[0..8].copy_from_slice(&[0x80, 0x0f, 0x00, 0x15, 0x5c, 0x3e, 0x80, 0x11]);
        payload[TIFL_COMMON_RESET_VECTOR_OFFSET..TIFL_COMMON_RESET_VECTOR_OFFSET + 8]
            .copy_from_slice(&[0x00, 0x40, 0x00, 0x70, 0x00, 0x10, 0x13, 0xFC]);

        let container = make_tifl_record("basecode", &payload);
        tmp.write_all(&container).unwrap();

        let image = RomImage::from_path(tmp.path()).unwrap();
        assert_eq!(
            &image.bytes()[0..8],
            &payload[TIFL_COMMON_RESET_VECTOR_OFFSET..TIFL_COMMON_RESET_VECTOR_OFFSET + 8]
        );
    }

    #[test]
    fn rom_image_from_path_prefers_tiemu_flash_marker_vectors_over_common_offset() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        let mut payload = vec![0x11; 0x400];

        // Valid but lower-priority common offset vectors.
        payload[TIFL_COMMON_RESET_VECTOR_OFFSET..TIFL_COMMON_RESET_VECTOR_OFFSET + 8]
            .copy_from_slice(&[0x00, 0x40, 0x00, 0x70, 0x00, 0x10, 0x13, 0xfc]);

        // TiEmu marker and preferred vectors at offset 0x30 (+10 after marker).
        payload[0x30] = 0x80;
        payload[0x31] = 0x7f;
        payload[0x36] = 0xcc;
        payload[0x37] = 0xcc;
        payload[0x38] = 0xcc;
        payload[0x39] = 0xcc;
        payload[0x3a..0x42].copy_from_slice(&[0x00, 0x60, 0x00, 0x20, 0x00, 0x20, 0x00, 0x40]);

        let container = make_tifl_record("basecode", &payload);
        tmp.write_all(&container).unwrap();

        let image = RomImage::from_path(tmp.path()).unwrap();
        assert_eq!(&image.bytes()[0..8], &payload[0x3a..0x42]);
    }

    #[test]
    fn rom_image_from_path_accepts_common_vectors_with_high_address_byte() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        let mut payload = vec![0x22; 0x400];
        payload[0..8].copy_from_slice(&[0x80, 0x0f, 0x00, 0x15, 0x5c, 0x3e, 0x80, 0x11]);
        payload[TIFL_COMMON_RESET_VECTOR_OFFSET..TIFL_COMMON_RESET_VECTOR_OFFSET + 8]
            .copy_from_slice(&[0x00, 0x70, 0x00, 0x00, 0x3d, 0x7c, 0x00, 0x40]);

        let container = make_tifl_record("basecode", &payload);
        tmp.write_all(&container).unwrap();

        let image = RomImage::from_path(tmp.path()).unwrap();
        assert_eq!(
            &image.bytes()[0..8],
            &payload[TIFL_COMMON_RESET_VECTOR_OFFSET..TIFL_COMMON_RESET_VECTOR_OFFSET + 8]
        );
    }

    #[test]
    fn rom_image_from_path_extracts_bundled_ti89u_container() {
        let rom_path = Path::new(env!("CARGO_MANIFEST_DIR"))
            .join("..")
            .join("examples")
            .join("PedroM-89.89u");

        let image = RomImage::from_path(rom_path).unwrap();
        assert!(!image.bytes().starts_with(TIFL_MAGIC));
    }

    #[test]
    fn rom_image_from_path_rejects_truncated_tifl_record() {
        let mut tmp = tempfile::NamedTempFile::new().unwrap();
        // spellchecker: disable-next-line
        let mut container = make_tifl_record("basecode", &[1, 2, 3]);
        container.truncate(TIFL_SIZE_FIELD_OFFSET + 5);
        tmp.write_all(&container).unwrap();

        let err = RomImage::from_path(tmp.path()).unwrap_err();
        assert_eq!(err, BackendError::InvalidInput);
    }
}
