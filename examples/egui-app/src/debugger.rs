use crate::app::App;
use ti_emu_m68k::M68kDebugRegisters;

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
    match app.backend.debugger_inspect_registers() {
        Ok(registers) => {
            app.register_snapshot = Some(registers);
        }
        Err(error) => {
            app.last_error = Some(format!("Register inspect failed: {error}"));
        }
    }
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

    match app.backend.debugger_inspect_memory(address, length) {
        Ok(bytes) => {
            app.memory_dump_base = address;
            app.memory_dump = bytes;
        }
        Err(error) => {
            app.last_error = Some(format!("Memory inspect failed: {error}"));
        }
    }
}

pub fn render_registers(ui: &mut egui::Ui, regs: &M68kDebugRegisters) {
    ui.label(format!("PC: 0x{:08X}", regs.pc));
    ui.label(format!("SR: 0x{:04X}", regs.sr));

    ui.separator();
    ui.label("Data registers");
    for (index, value) in regs.d.iter().enumerate() {
        let line = format!("D{index}: 0x{value:08X}");
        // log::debug!("Register {line}");
        ui.label(line);
    }

    ui.separator();
    ui.label("Address registers");
    for (index, value) in regs.a.iter().enumerate() {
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
