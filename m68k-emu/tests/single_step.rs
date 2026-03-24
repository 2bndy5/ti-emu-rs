use m68k_emu::{M68k, M68kBus, M68kCore, M68kDebugProbe, M68kError};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

const FILE_MAGIC: u32 = 0x1A3F5D71;
const TEST_MAGIC: u32 = 0xABC12367;
const NAME_MAGIC: u32 = 0x89ABCDEF;
const STATE_MAGIC: u32 = 0x01234567;
const TX_MAGIC: u32 = 0x456789AB;

#[derive(Default)]
struct PrintProbe;

impl M68kDebugProbe for PrintProbe {
    fn on_event(&mut self, event: &m68k_emu::M68kDebugEvent) -> Result<(), M68kError> {
        match event {
            // m68k_emu::M68kDebugEvent::InstructionStart { pc, opcode } => {
            //     println!("InstructionStart pc=0x{:08x} opcode=0x{:04x}", pc, opcode);
            // }
            // m68k_emu::M68kDebugEvent::ExceptionEntered { vector, pc } => {
            //     println!("ExceptionEntered vector={} pc=0x{:08x}", vector, pc);
            // }
            _ => {}
        }
        Ok(())
    }
}

#[derive(Default)]
struct SparseBus {
    bytes: BTreeMap<u32, u8>,
    write_log: Vec<(u32, u8)>,
}

impl SparseBus {
    fn with_image(image: &[(u32, u8)]) -> Self {
        let mut bytes = BTreeMap::new();
        for (address, value) in image {
            bytes.insert(*address, *value);
        }
        Self { bytes, write_log: Vec::new() }
    }

    fn peek8(&self, address: u32) -> u8 {
        self.bytes.get(&address).copied().unwrap_or(0)
    }
}

impl M68kBus for SparseBus {
    fn read8(&mut self, address: u32) -> Result<u8, M68kError> {
        Ok(self.bytes.get(&address).copied().unwrap_or(0))
    }

    fn write8(&mut self, address: u32, value: u8) -> Result<(), M68kError> {
        self.bytes.insert(address, value);
        self.write_log.push((address, value));
        Ok(())
    }
}

#[derive(Debug)]
struct StepCase {
    name: String,
    initial: StepState,
    final_state: StepState,
}

#[derive(Debug)]
struct StepState {
    d0: u32,
    d1: u32,
    d2: u32,
    d3: u32,
    d4: u32,
    d5: u32,
    d6: u32,
    d7: u32,
    a0: u32,
    a1: u32,
    a2: u32,
    a3: u32,
    a4: u32,
    a5: u32,
    a6: u32,
    usp: u32,
    ssp: u32,
    sr: u16,
    pc: u32,
    ram: Vec<(u32, u8)>,
}

struct BinCursor<'a> {
    content: &'a [u8],
    ptr: usize,
}

impl<'a> BinCursor<'a> {
    fn new(content: &'a [u8]) -> Self {
        Self { content, ptr: 0 }
    }

    fn remaining(&self) -> usize {
        self.content.len().saturating_sub(self.ptr)
    }

    fn take_u8(&mut self) -> Result<u8, String> {
        if self.remaining() < 1 {
            return Err("unexpected EOF while reading u8".to_owned());
        }
        let value = self.content[self.ptr];
        self.ptr += 1;
        Ok(value)
    }

    fn take_u16_le(&mut self) -> Result<u16, String> {
        if self.remaining() < 2 {
            return Err("unexpected EOF while reading u16".to_owned());
        }
        let value = u16::from_le_bytes([self.content[self.ptr], self.content[self.ptr + 1]]);
        self.ptr += 2;
        Ok(value)
    }

    fn take_u32_le(&mut self) -> Result<u32, String> {
        if self.remaining() < 4 {
            return Err("unexpected EOF while reading u32".to_owned());
        }
        let value = u32::from_le_bytes([
            self.content[self.ptr],
            self.content[self.ptr + 1],
            self.content[self.ptr + 2],
            self.content[self.ptr + 3],
        ]);
        self.ptr += 4;
        Ok(value)
    }

    fn take_bytes(&mut self, len: usize) -> Result<&'a [u8], String> {
        if self.remaining() < len {
            return Err(format!("unexpected EOF while reading {len} bytes"));
        }
        let start = self.ptr;
        self.ptr += len;
        Ok(&self.content[start..self.ptr])
    }
}

fn write_u16(buf: &mut [u8], offset: usize, value: u16) {
    let bytes = value.to_be_bytes();
    buf[offset] = bytes[0];
    buf[offset + 1] = bytes[1];
}

fn write_u32(buf: &mut [u8], offset: usize, value: u32) {
    let bytes = value.to_be_bytes();
    buf[offset] = bytes[0];
    buf[offset + 1] = bytes[1];
    buf[offset + 2] = bytes[2];
    buf[offset + 3] = bytes[3];
}

fn read_u32(buf: &[u8], offset: usize) -> u32 {
    u32::from_be_bytes([
        buf[offset],
        buf[offset + 1],
        buf[offset + 2],
        buf[offset + 3],
    ])
}

fn read_u16(buf: &[u8], offset: usize) -> u16 {
    u16::from_be_bytes([buf[offset], buf[offset + 1]])
}

fn d_values(state: &StepState) -> [u32; 8] {
    [
        state.d0, state.d1, state.d2, state.d3, state.d4, state.d5, state.d6, state.d7,
    ]
}

fn a_values_without_stack_pointer(state: &StepState) -> [u32; 7] {
    [
        state.a0, state.a1, state.a2, state.a3, state.a4, state.a5, state.a6,
    ]
}

fn core_pc_from_fixture_au(fixture_pc: u32) -> u32 {
    fixture_pc.wrapping_sub(4)
}

fn read_block_header(cursor: &mut BinCursor<'_>, expected_magic: u32) -> Result<u32, String> {
    let num_bytes = cursor.take_u32_le()?;
    let magic = cursor.take_u32_le()?;
    if magic != expected_magic {
        return Err(format!(
            "unexpected block magic: expected 0x{expected_magic:08x}, got 0x{magic:08x}"
        ));
    }
    Ok(num_bytes)
}

fn decode_name(cursor: &mut BinCursor<'_>) -> Result<String, String> {
    let _ = read_block_header(cursor, NAME_MAGIC)?;
    let string_len = cursor.take_u32_le()? as usize;
    let name_bytes = cursor.take_bytes(string_len)?;
    String::from_utf8(name_bytes.to_vec()).map_err(|error| format!("invalid UTF-8 name: {error}"))
}

fn decode_state(cursor: &mut BinCursor<'_>) -> Result<StepState, String> {
    let _ = read_block_header(cursor, STATE_MAGIC)?;

    let d0 = cursor.take_u32_le()?;
    let d1 = cursor.take_u32_le()?;
    let d2 = cursor.take_u32_le()?;
    let d3 = cursor.take_u32_le()?;
    let d4 = cursor.take_u32_le()?;
    let d5 = cursor.take_u32_le()?;
    let d6 = cursor.take_u32_le()?;
    let d7 = cursor.take_u32_le()?;

    let a0 = cursor.take_u32_le()?;
    let a1 = cursor.take_u32_le()?;
    let a2 = cursor.take_u32_le()?;
    let a3 = cursor.take_u32_le()?;
    let a4 = cursor.take_u32_le()?;
    let a5 = cursor.take_u32_le()?;
    let a6 = cursor.take_u32_le()?;

    let usp = cursor.take_u32_le()?;
    let ssp = cursor.take_u32_le()?;
    let sr = cursor.take_u32_le()? as u16;
    let pc = cursor.take_u32_le()?;

    let _prefetch0 = cursor.take_u32_le()?;
    let _prefetch1 = cursor.take_u32_le()?;

    let ram_count = cursor.take_u32_le()? as usize;
    let mut ram = Vec::with_capacity(ram_count.saturating_mul(2));
    for _ in 0..ram_count {
        let address = cursor.take_u32_le()?;
        let word = cursor.take_u16_le()?;
        ram.push((address, (word >> 8) as u8));
        ram.push((address | 1, (word & 0x00ff) as u8));
    }

    Ok(StepState {
        d0,
        d1,
        d2,
        d3,
        d4,
        d5,
        d6,
        d7,
        a0,
        a1,
        a2,
        a3,
        a4,
        a5,
        a6,
        usp,
        ssp,
        sr,
        pc,
        ram,
    })
}

fn decode_transactions(cursor: &mut BinCursor<'_>) -> Result<(), String> {
    let _ = read_block_header(cursor, TX_MAGIC)?;
    let _num_cycles = cursor.take_u32_le()?;
    let tx_count = cursor.take_u32_le()? as usize;

    for _ in 0..tx_count {
        let tx_kind = cursor.take_u8()?;
        let _cycles = cursor.take_u32_le()?;
        if tx_kind == 0 {
            continue;
        }
        let _fc = cursor.take_u32_le()?;
        let _addr_bus = cursor.take_u32_le()?;
        let _data_bus = cursor.take_u32_le()?;
        let _uds = cursor.take_u32_le()?;
        let _lds = cursor.take_u32_le()?;
    }

    Ok(())
}

fn decode_case(cursor: &mut BinCursor<'_>) -> Result<StepCase, String> {
    let _ = read_block_header(cursor, TEST_MAGIC)?;
    let name = decode_name(cursor)?;
    let initial = decode_state(cursor)?;
    let final_state = decode_state(cursor)?;
    decode_transactions(cursor)?;

    Ok(StepCase {
        name,
        initial,
        final_state,
    })
}

fn decode_cases_from_bin(content: &[u8]) -> Result<Vec<StepCase>, String> {
    let mut cursor = BinCursor::new(content);

    let file_magic = cursor.take_u32_le()?;
    if file_magic != FILE_MAGIC {
        return Err(format!(
            "unexpected file magic: expected 0x{FILE_MAGIC:08x}, got 0x{file_magic:08x}"
        ));
    }

    let test_count = cursor.take_u32_le()? as usize;
    let mut cases = Vec::with_capacity(test_count);
    for _ in 0..test_count {
        cases.push(decode_case(&mut cursor)?);
    }

    Ok(cases)
}

fn build_snapshot(state: &StepState) -> [u8; 92] {
    let mut bytes = [0_u8; 92];
    bytes[0..4].copy_from_slice(b"M68K");
    write_u16(&mut bytes, 4, 1);

    let d = d_values(state);
    for (index, value) in d.iter().copied().enumerate() {
        write_u32(&mut bytes, 6 + (index * 4), value);
    }

    let a = a_values_without_stack_pointer(state);
    for (index, value) in a.iter().copied().enumerate() {
        write_u32(&mut bytes, 38 + (index * 4), value);
    }
    let active_sp = if (state.sr & 0x2000) != 0 {
        state.ssp
    } else {
        state.usp
    };
    write_u32(&mut bytes, 38 + (7 * 4), active_sp);

    write_u32(&mut bytes, 70, core_pc_from_fixture_au(state.pc));
    write_u32(&mut bytes, 74, state.usp);
    write_u32(&mut bytes, 78, state.ssp);
    write_u16(&mut bytes, 82, state.sr);
    bytes
}

fn assert_case_matches(case: &StepCase) -> Result<(), String> {
    let mut bus = SparseBus::with_image(&case.initial.ram);
    let mut core = M68k::<PrintProbe>::new();
    core.set_debug_probe(Some(PrintProbe::default()));
    // println!("Running case '{}' initial SR=0x{:04x} expected SR=0x{:04x} A4=0x{:08x} A5=0x{:08x}",
    //     case.name, case.initial.sr, case.final_state.sr, case.initial.a4, case.initial.a5);

    let snapshot = build_snapshot(&case.initial);
    core.load_state(&snapshot)
        .map_err(|error| format!("{}: load_state failed: {error}", case.name))?;

    core.execute_cycles(&mut bus, 1)
        .map_err(|error| format!("{}: execute_cycles failed: {error}", case.name))?;

    let regs = core
        .debug_registers()
        .map_err(|error| format!("{}: debug_registers failed: {error}", case.name))?;
    let saved = core
        .save_state()
        .map_err(|error| format!("{}: save_state failed: {error}", case.name))?;

    let expected_d = d_values(&case.final_state);
    for (index, expected) in expected_d.iter().copied().enumerate() {
        let actual = regs.d[index];
        if actual != expected {
            return Err(format!(
                "{}: D{} mismatch: expected 0x{expected:08x}, got 0x{actual:08x}",
                case.name, index
            ));
        }
    }

    let expected_a = a_values_without_stack_pointer(&case.final_state);
    for (index, expected) in expected_a.iter().copied().enumerate() {
        let actual = regs.a[index];
        if actual != expected {
            return Err(format!(
                "{}: A{} mismatch: expected 0x{expected:08x}, got 0x{actual:08x}",
                case.name, index
            ));
        }
    }

    let expected_sr = case.final_state.sr;
    if regs.sr != expected_sr {
        // Include recent bus writes for diagnosis.
        let mut writes = String::new();
        for (addr, val) in &bus.write_log {
            writes.push_str(&format!("W: {addr:08x}:{val:02x}  "));
        }
        return Err(format!(
            "{}: SR mismatch: expected 0x{expected_sr:04x}, got 0x{:04x}\nWrites: {}",
            case.name, regs.sr, writes
        ));
    }

    let expected_pc = core_pc_from_fixture_au(case.final_state.pc);
    if regs.pc != expected_pc {
        return Err(format!(
            "{}: PC mismatch: expected 0x{expected_pc:08x}, got 0x{:08x}",
            case.name, regs.pc
        ));
    }

    let actual_usp = read_u32(&saved, 74);
    if actual_usp != case.final_state.usp {
        return Err(format!(
            "{}: USP mismatch: expected 0x{:08x}, got 0x{actual_usp:08x}",
            case.name, case.final_state.usp
        ));
    }

    let actual_ssp = read_u32(&saved, 78);
    if actual_ssp != case.final_state.ssp {
        return Err(format!(
            "{}: SSP mismatch: expected 0x{:08x}, got 0x{actual_ssp:08x}",
            case.name, case.final_state.ssp
        ));
    }

    let saved_sr = read_u16(&saved, 82);
    if saved_sr != expected_sr {
        return Err(format!(
            "{}: saved snapshot SR mismatch: expected 0x{expected_sr:04x}, got 0x{saved_sr:04x}",
            case.name
        ));
    }

    for (address, expected) in &case.final_state.ram {
        let actual = bus.peek8(*address);
        if actual != *expected {
            // Build a small hexdump around the failing address for diagnosis.
            let start = address.saturating_sub(8);
            let end = address.saturating_add(8);
            let mut dump = String::new();
            for addr in start..=end {
                let byte = bus.peek8(addr);
                if addr == *address {
                    dump.push_str(&format!("[{addr:08x}:{byte:02x}] "));
                } else {
                    dump.push_str(&format!(" {addr:08x}:{byte:02x}  "));
                }
            }
            // Also include recent writes touching this region.
            let mut writes = String::new();
            let start_w = start;
            let end_w = end;
            for (addr, val) in &bus.write_log {
                if *addr >= start_w && *addr <= end_w {
                    writes.push_str(&format!("W: {addr:08x}:{val:02x}  "));
                }
            }
            return Err(format!(
                "{}: RAM[0x{address:08x}] mismatch: expected 0x{expected:02x}, got 0x{actual:02x}\nMemory around: {}\nWrites: {}",
                case.name, dump, writes
            ));
        }
    }

    Ok(())
}

fn load_cases(file_path: &Path) -> Result<Vec<StepCase>, String> {
    let content = fs::read(file_path)
        .map_err(|error| format!("failed to read {}: {error}", file_path.display()))?;
    decode_cases_from_bin(&content)
        .map_err(|error| format!("failed to parse {}: {error}", file_path.display()))
}

fn run_fixture_file(file_name: &str, max_cases: usize) -> Result<(), String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("single-step-assets")
        .join("v1")
        .join(file_name);

    let mut cases = load_cases(&path)?;
    if max_cases < cases.len() {
        cases.truncate(max_cases);
    }

    for case in &cases {
        assert_case_matches(case)?;
    }

    Ok(())
}

fn all_json_fixture_files() -> Result<Vec<PathBuf>, String> {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("single-step-assets")
        .join("v1");

    let mut paths = Vec::new();
    for entry in fs::read_dir(&folder)
        .map_err(|error| format!("failed to read {}: {error}", folder.display()))?
    {
        let entry = entry.map_err(|error| format!("read_dir entry error: {error}"))?;
        let path = entry.path();
        if let Some(file_name) = path.file_name().and_then(|name| name.to_str())
            && file_name.ends_with(".json.bin")
        {
            paths.push(path);
        }
    }

    paths.sort();
    Ok(paths)
}

#[test]
fn smoke_cases() -> Result<(), String> {
    run_fixture_file("NOP.json.bin", 16)?;
    run_fixture_file("NOT.b.json.bin", 16)?;

    Ok(())
}

#[test]
#[ignore = "broader instruction compatibility sweep while parity work is in progress"]
fn cross_check_selected_instruction_groups() -> Result<(), String> {
    let files = [
        "ADD.b.json.bin",
        "MOVE.l.json.bin",
        "Bcc.json.bin",
        "JSR.json.bin",
        "RTE.json.bin",
    ];

    for file in files {
        run_fixture_file(file, 8)?;
    }

    Ok(())
}

#[test]
#[ignore = "large cross-check suite for local or CI validation jobs"]
fn cross_check_all_v1_files() -> Result<(), String> {
    let files = all_json_fixture_files()?;

    for file in files {
        let file_name = file
            .file_name()
            .and_then(|name| name.to_str())
            .ok_or_else(|| format!("invalid file name: {}", file.display()))?
            .to_owned();

        if file_name == "TAS.json.bin"
            || file_name == "TRAPV.json.bin"
            || file_name == "ABCD.json.bin"
        {
            continue;
        }

        run_fixture_file(&file_name, usize::MAX)?;
    }

    Ok(())
}

#[test]
fn clr_byte() -> Result<(), String> {
    run_fixture_file("CLR.b.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn clr_word() -> Result<(), String> {
    run_fixture_file("CLR.w.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn clr_long() -> Result<(), String> {
    run_fixture_file("CLR.l.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn or_byte() -> Result<(), String> {
    run_fixture_file("OR.b.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn or_word() -> Result<(), String> {
    run_fixture_file("OR.w.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn or_long() -> Result<(), String> {
    run_fixture_file("OR.l.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn ori_to_ccr() -> Result<(), String> {
    run_fixture_file("ORItoCCR.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn ori_to_sr() -> Result<(), String> {
    run_fixture_file("ORItoSR.json.bin", usize::MAX)?;
    Ok(())
}

fn run_shift_rotate_family(base: &str) -> Result<(), String> {
    run_fixture_file(&format!("{base}.b.json.bin"), usize::MAX)?;
    run_fixture_file(&format!("{base}.w.json.bin"), usize::MAX)?;
    run_fixture_file(&format!("{base}.l.json.bin"), usize::MAX)?;
    Ok(())
}

#[test]
fn asl() -> Result<(), String> {
    run_shift_rotate_family("ASL")
}

#[test]
fn asr() -> Result<(), String> {
    run_shift_rotate_family("ASR")
}

#[test]
fn lsl() -> Result<(), String> {
    run_shift_rotate_family("LSL")
}

#[test]
fn lsr() -> Result<(), String> {
    run_shift_rotate_family("LSR")
}

#[test]
fn rol() -> Result<(), String> {
    run_shift_rotate_family("ROL")
}

#[test]
fn ror() -> Result<(), String> {
    run_shift_rotate_family("ROR")
}

#[test]
fn roxl() -> Result<(), String> {
    run_shift_rotate_family("ROXL")
}

#[test]
fn roxr() -> Result<(), String> {
    run_shift_rotate_family("ROXR")
}

#[test]
fn and_byte() -> Result<(), String> {
    run_fixture_file("AND.b.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn and_word() -> Result<(), String> {
    run_fixture_file("AND.w.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn and_long() -> Result<(), String> {
    run_fixture_file("AND.l.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn andi_to_ccr() -> Result<(), String> {
    run_fixture_file("ANDItoCCR.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn andi_to_sr() -> Result<(), String> {
    run_fixture_file("ANDItoSR.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn eor_byte() -> Result<(), String> {
    run_fixture_file("EOR.b.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn eor_word() -> Result<(), String> {
    run_fixture_file("EOR.w.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn eor_long() -> Result<(), String> {
    run_fixture_file("EOR.l.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn eori_to_ccr() -> Result<(), String> {
    run_fixture_file("EORItoCCR.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn eori_to_sr() -> Result<(), String> {
    run_fixture_file("EORItoSR.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn tas() -> Result<(), String> {
    run_fixture_file("TAS.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
#[ignore = "may be an unreliable fixture. See single-step-assets/README.md for details."]
fn trapv() -> Result<(), String> {
    run_fixture_file("TRAPV.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn abcd() -> Result<(), String> {
    run_fixture_file("ABCD.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn illegal_line_a() -> Result<(), String> {
    run_fixture_file("ILLEGAL_LINEA.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn illegal_line_f() -> Result<(), String> {
    run_fixture_file("ILLEGAL_LINEF.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn jmp_fixture() -> Result<(), String> {
    run_fixture_file("JMP.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn lea_fixture() -> Result<(), String> {
    run_fixture_file("LEA.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn link_fixture() -> Result<(), String> {
    run_fixture_file("LINK.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn move_byte_fixture() -> Result<(), String> {
    run_fixture_file("MOVE.b.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn move_long_fixture() -> Result<(), String> {
    run_fixture_file("MOVE.l.json.bin", usize::MAX)?;
    Ok(())
}

#[test]
fn dbcc_fixture() -> Result<(), String> {
    run_fixture_file("DBcc.json.bin", usize::MAX)?;
    Ok(())
}

// Focused runner for debugging the RTE fixture.
#[test]
fn rte_fixture_only() -> Result<(), String> {
    run_fixture_file("RTE.json.bin", usize::MAX)?;
    Ok(())
}
