//! Shows and controls what the CPU does.

use ti_emu_m68k::Calculator;

pub struct Debugger {
    pub is_paused: bool,
    address: String,
    length: String,
}

impl Default for Debugger {
    fn default() -> Self {
        Self {
            is_paused: false,
            address: "0x4C00".into(),
            length: "64".into(),
        }
    }
}

/// Reads a number, which is hexadecimal after `0x`.
fn parse(text: &str) -> Option<u32> {
    let text = text.trim().to_lowercase();
    match text.strip_prefix("0x") {
        Some(digits) => u32::from_str_radix(digits, 16).ok(),
        None => text.parse().ok(),
    }
}

impl Debugger {
    /// Returns whether the calculator was reset.
    pub fn show(&mut self, ui: &mut egui::Ui, calculator: &mut Calculator) -> bool {
        let mut is_reset = false;
        ui.heading("Debugger");
        ui.horizontal(|ui| {
            let label = if self.is_paused { "Resume" } else { "Pause" };
            if ui.button(label).clicked() {
                self.is_paused = !self.is_paused;
            }
            let step = ui.add_enabled(self.is_paused, egui::Button::new("Step"));
            if step.clicked() {
                calculator.step();
            }
            if ui.button("Reset").clicked() {
                match calculator.reset() {
                    Ok(()) => is_reset = true,
                    Err(error) => log::error!("{error}"),
                }
            }
            let state = if calculator.is_asleep() {
                "Asleep".into()
            } else {
                format!("{:?}", calculator.run_state())
            };
            ui.label(format!("{state}, clock {}", calculator.clock()));
        });

        ui.separator();
        show_registers(ui, calculator);
        ui.separator();
        ui.horizontal(|ui| {
            ui.label("Memory at");
            ui.add(egui::TextEdit::singleline(&mut self.address).desired_width(90.0));
            ui.label("length");
            ui.add(egui::TextEdit::singleline(&mut self.length).desired_width(50.0));
        });
        match (parse(&self.address), parse(&self.length)) {
            (Some(address), Some(length)) => {
                show_memory(ui, calculator, address, length.clamp(1, 256));
            }
            _ => {
                ui.colored_label(ui.visuals().error_fg_color, "Not a number");
            }
        }
        is_reset
    }
}

fn show_registers(ui: &mut egui::Ui, calculator: &Calculator) {
    let registers = calculator.registers();
    let status = registers.status().into_bits();
    ui.monospace(format!("PC {:08X}  SR {status:04X}", registers.pc()));
    for index in 0..8 {
        let data = registers.data(index).unwrap_or_default();
        let address = match registers.addr(index) {
            Some(address) => format!("A{index}  {address:08X}"),
            // There are two stack pointers.
            None => format!("USP {:08X}  SSP {:08X}", registers.usp(), registers.ssp()),
        };
        ui.monospace(format!("D{index} {data:08X}  {address}"));
    }
}

fn show_memory(ui: &mut egui::Ui, calculator: &Calculator, start: u32, length: u32) {
    for row in (0..length).step_by(16) {
        let bytes: String = (row..length.min(row + 16))
            .map(|offset| format!(" {:02X}", calculator.peek(start.wrapping_add(offset))))
            .collect();
        ui.monospace(format!("{:06X}:{bytes}", start.wrapping_add(row)));
    }
}
