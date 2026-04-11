use crate::app::App;
use ti_emu_m68k::m68k_emu::Registers as M68kRegisters;
pub fn parse_u32_input(value: &str) -> Option<u32> {
    let trimmed = value.trim();
    if let Some(hex) = trimmed
        .strip_prefix("0x")
        .or_else(|| trimmed.strip_prefix("0X"))
    {
        u32::from_str_radix(hex, 16).ok()
    } else {
        trimmed.parse::<u32>().ok()
    }
}

pub fn parse_memory_length(value: &str) -> Option<u32> {
    parse_u32_input(value).map(|len| len.clamp(1, 256))
}

pub fn refresh_register_snapshot(app: &mut App) {
    app.register_snapshot = Some(app.backend.cpu.registers.clone());
}

pub fn refresh_memory_dump(app: &mut App) {
    let address = match parse_u32_input(&app.memory_address_input) {
        Some(address) => address,
        None => {
            app.last_error = Some("Invalid memory address".to_string());
            return;
        }
    };

    let length = match parse_memory_length(&app.memory_length_input) {
        Some(length) => length,
        None => {
            app.last_error = Some("Invalid memory length".to_string());
            return;
        }
    };

    let mut buf = vec![];
    for offset in address..address.wrapping_add(length) {
        match app.backend.cpu.bus.read_byte(address.wrapping_add(offset)) {
            Ok(byte) => buf.push(byte),
            Err(error) => {
                app.last_error = Some(format!("Memory read failed at 0x{:08X}: {error}", address.wrapping_add(offset)));
                return;
            }
        }
    }
}

pub fn render_registers(ui: &mut egui::Ui, regs: &M68kRegisters) {
    ui.label(format!("PC: 0x{:08X}", regs.pc()));
    ui.label(format!("SR: 0x{:04X}", regs.status().into_bits()));

    ui.separator();
    ui.label("Data registers");
    for index in 0..8 {
        let value = regs.data(index).unwrap_or(u32::MAX);
        let line = format!("D{index}: 0x{value:08X}");
        // log::debug!("Register {line}");
        ui.label(line);
    }

    ui.separator();
    ui.label("Address registers");
    for index in 0..7 {
        let value = regs.addr(index).unwrap_or(u32::MAX);
        let line = format!("A{index}: 0x{value:08X}");
        // log::debug!("Register {line}");
        ui.label(line);
    }
}

pub fn render_memory_dump(ui: &mut egui::Ui, base: u32, bytes: &[u8]) {
    if bytes.is_empty() {
        ui.label("No memory captured yet");
        return;
    }

    for (row, chunk) in bytes.chunks(16).enumerate() {
        let address = base.wrapping_add((row * 16) as u32);
        let mut line = format!("0x{address:08X}: ");
        for byte in chunk {
            line.push_str(&format!("{byte:02X} "));
        }
        // log::debug!("Memory {line}");
        ui.monospace(line);
    }
}
