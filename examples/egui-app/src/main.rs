pub mod app;
use app::App;
mod debugger;
mod logging;
use eframe::egui;
use egui::ColorImage;
use egui::TextureOptions;
use ti_emu_m68k::EmulationBackend;

fn main() -> eframe::Result<()> {
    let logger = logging::SimpleLogger;
    if let Err(e) =
        log::set_boxed_logger(Box::new(logger)).map(|()| log::set_max_level(log::LevelFilter::Info))
    {
        // logger singleton already instantiated.
        // we'll just use whatever the current config is.
        log::debug!("{e:?}");
    }

    let options = eframe::NativeOptions::default();
    eframe::run_native(
        "TI Emulator Example",
        options,
        Box::new(|_cc| Ok(Box::new(App::default()))),
    )?;
    Ok(())
}

fn run_single_step(app: &mut App, budget: u64) {
    match app.backend.step_cycles(budget) {
        Ok(frame) => {
            app.last_frame_cycles = frame.cycles_executed;
            debugger::refresh_register_snapshot(app);
        }
        Err(error) => {
            let err_str = error.to_string();
            log::error!("Step failed: {err_str}");
            app.last_error = Some(format!("Step failed: {err_str}"));
        }
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        egui::Panel::left("debugger_panel")
            .default_size(485.0)
            .resizable(true)
            .show_inside(ui, |ui| {
                
                ui.heading("Debugger");
                ui.horizontal_wrapped(|ui| {
                    if ui.button("Step 1k cycles").clicked() {
                        run_single_step(self, 1_000);
                    }
                    
                    // let paused = self.backend.cpu.debugger_is_paused();
                    // if ui.button(if paused { "Resume" } else { "Pause" }).clicked() {
                    //     if paused {
                    //         self.backend.debugger_resume();
                    //     } else {
                    //         self.backend.debugger_pause();
                    //     }
                    // }
                    ui.label(format!("Last cycles: {}", self.last_frame_cycles));
                });

                ui.separator();

                ui.horizontal_wrapped(|ui| {
                    ui.label("Breakpoint:");
                    ui.add_sized(
                        [120.0, 20.0],
                        egui::TextEdit::singleline(&mut self.breakpoint_input),
                    );
                    // if ui.button("Add").clicked() {
                    //     if let Some(address) = debugger::parse_u32_input(&self.breakpoint_input) {
                    //         if !self.breakpoints.contains(&address) {
                    //             self.breakpoints.push(address);
                    //             self.backend.debugger_add_breakpoint(address);
                    //         }
                    //         self.breakpoint_input.clear();
                    //     } else {
                    //         self.last_error = Some("Invalid breakpoint address".to_string());
                    //     }
                    // }
                });

                // ui.horizontal_wrapped(|ui| {
                //     for address in self.breakpoints.clone() {
                //         if ui.button(format!("Remove BP 0x{address:08X}")).clicked() {
                //             self.breakpoints.retain(|&entry| entry != address);
                //             self.backend.debugger_remove_breakpoint(address);
                //         }
                //     }
                // });

                ui.horizontal_wrapped(|ui| {
                    ui.label("Watchpoint:");
                    ui.add_sized(
                        [120.0, 20.0],
                        egui::TextEdit::singleline(&mut self.watchpoint_input),
                    );
                    // if ui.button("Add").clicked() {
                    //     if let Some(address) = debugger::parse_u32_input(&self.watchpoint_input) {
                    //         if !self.watchpoints.contains(&address) {
                    //             self.watchpoints.push(address);
                    //             self.backend.debugger_add_watchpoint(address);
                    //         }
                    //         self.watchpoint_input.clear();
                    //     } else {
                    //         self.last_error = Some("Invalid watchpoint address".to_string());
                    //     }
                    // }
                });

                // ui.horizontal_wrapped(|ui| {
                //     for address in self.watchpoints.clone() {
                //         if ui.button(format!("Remove WP 0x{address:08X}")).clicked() {
                //             self.watchpoints.retain(|&entry| entry != address);
                //             self.backend.debugger_remove_watchpoint(address);
                //         }
                //     }
                // });

                ui.separator();

                ui.label("CPU registers");
                if ui.button("Refresh registers").clicked() {
                    debugger::refresh_register_snapshot(self);
                }
                egui::ScrollArea::vertical()
                    .id_salt("cpu_registers")
                    .max_height(220.0)
                    .show(ui, |ui| {
                        if let Some(registers) = &self.register_snapshot {
                            debugger::render_registers(ui, registers);
                        } else {
                            ui.label("No register snapshot yet");
                        }
                    });

                ui.separator();

                ui.label("Memory dump");

                ui.horizontal_wrapped(|ui| {
                    ui.label("Memory addr:");
                    ui.add_sized(
                        [120.0, 20.0],
                        egui::TextEdit::singleline(&mut self.memory_address_input),
                    );
                    ui.label("len:");
                    ui.add_sized(
                        [60.0, 20.0],
                        egui::TextEdit::singleline(&mut self.memory_length_input),
                    );
                    if ui.button("Inspect memory").clicked() {
                        debugger::refresh_memory_dump(self);
                    }
                });

                ui.separator();
                egui::ScrollArea::vertical()
                    .id_salt("memory_dump")
                    .max_height(220.0)
                    .show(ui, |ui| {
                        debugger::render_memory_dump(ui, self.memory_dump_base, &self.memory_dump);
                    });
            });

        egui::CentralPanel::default().show_inside(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Scale:");
                ui.add(egui::Slider::new(&mut self.scale, 1.0..=3.0));
            });
            ui.separator();

            // if !self.backend.debugger_is_paused() {
                match self.backend.step_cycles(1_000) {
                    Ok(frame) => {
                        self.last_frame_cycles = frame.cycles_executed;
                    }
                    Err(error) => {
                        let err_str = error.to_string();
                        self.last_error = Some(format!("Step failed: {err_str}"));
                        log::error!("Step failed: {err_str}");
                        // self.backend.debugger_pause();
                    }
                }
            // }

            if let Some(error) = &self.last_error {
                ui.colored_label(egui::Color32::from_rgb(220, 80, 70), error);
            }

            let disp = self.backend.display();
            let geom = disp.geometry();
            let pixels = disp.pixels();

            // Convert grayscale byte-per-pixel to RGBA
            let mut rgba: Vec<u8> = Vec::with_capacity(geom.width * geom.height * 4);
            for &g in pixels.iter() {
                rgba.push(g); // R
                rgba.push(g); // G
                rgba.push(g); // B
                rgba.push(255); // A
            }

            let image = ColorImage::from_rgba_unmultiplied([geom.width, geom.height], &rgba);

            // upload or update texture
            let tex = match &mut self.texture {
                Some(t) => {
                    t.set(image, TextureOptions::default());
                    t
                }
                None => {
                    self.texture = Some(ui.load_texture("vram", image, TextureOptions::default()));
                    if let Some(texture) = self.texture.as_mut() {
                        texture
                    } else {
                        return;
                    }
                }
            };

            let size = egui::Vec2::new(
                geom.width as f32 * self.scale,
                geom.height as f32 * self.scale,
            );
            ui.add(egui::Image::new((tex.id(), size)));
        });

        ui.request_repaint();
    }
}
