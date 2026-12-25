use crate::debugger::Debugger;
use crate::keys::{buttons, clocks_for, key_of_key, typed_keys};
use egui::{Color32, ColorImage, Event, Sense, TextureHandle, TextureOptions, Vec2};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use ti_emu_m68k::{Calculator, KeyMask};

const DARK: Color32 = Color32::from_rgb(0x1C, 0x24, 0x20);
const LIGHT: Color32 = Color32::from_rgb(0xC4, 0xCF, 0xA1);

pub struct App {
    /// The calculator, or why there is none.
    calculator: Result<Calculator, String>,
    debugger: Debugger,
    /// Whether the calculator's clock was set, after its system had started.
    has_time: bool,
    texture: Option<TextureHandle>,
    scale: f32,
    last_frame: Instant,
    /// The keys held on the computer's keyboard, and the button held with the
    /// mouse.
    held: KeyMask,
    clicked: KeyMask,
}

impl App {
    pub fn new(calculator: Result<Calculator, String>) -> Self {
        if let Err(error) = &calculator {
            log::error!("{error}");
        }
        Self {
            calculator,
            debugger: Debugger::default(),
            has_time: false,
            texture: None,
            scale: 2.0,
            last_frame: Instant::now(),
            held: KeyMask::empty(),
            clicked: KeyMask::empty(),
        }
    }
}

/// The time in UTC.
fn seconds_since_1997() -> u32 {
    let start = UNIX_EPOCH + Duration::from_secs(852_076_800);
    let elapsed = SystemTime::now().duration_since(start);
    elapsed.unwrap_or_default().as_secs() as u32
}

/// Passes the computer's keyboard on to the calculator.
fn read_keyboard(ui: &egui::Ui, calculator: &mut Calculator, held: &mut KeyMask) {
    if ui.ctx().egui_wants_keyboard_input() {
        calculator.release(*held);
        *held = KeyMask::empty();
        return;
    }
    ui.input(|input| {
        for key in typed_keys(&input.events) {
            calculator.press(key);
            calculator.release(key);
        }
        for event in &input.events {
            match event {
                Event::Key { key, pressed, .. } => {
                    let Some(key) = key_of_key(*key) else {
                        continue;
                    };
                    held.set(key, *pressed);
                    if *pressed {
                        calculator.press(key);
                    } else {
                        calculator.release(key);
                    }
                }
                Event::WindowFocused(false) => {
                    calculator.release(*held);
                    *held = KeyMask::empty();
                }
                _ => {}
            }
        }
    });
}

/// Shows the calculator's keys. Returns the one that the mouse holds down.
fn show_keys(ui: &mut egui::Ui, calculator: &Calculator) -> KeyMask {
    let mut down = KeyMask::empty();
    for row in buttons(calculator.model()) {
        ui.horizontal(|ui| {
            for (label, key) in *row {
                // Without focus, so that Enter does not click it.
                let button = egui::Button::new(*label)
                    .min_size(Vec2::new(46.0, 24.0))
                    .sense(Sense::CLICK);
                if ui.add(button).is_pointer_button_down_on() {
                    down |= *key;
                }
            }
        });
    }
    down
}

fn show_screen(
    ui: &mut egui::Ui,
    calculator: &Calculator,
    texture: &mut Option<TextureHandle>,
    scale: f32,
) {
    let screen = calculator.display();
    let size = [screen.geometry().width, screen.geometry().height];
    let colors = screen.pixels().iter();
    let colors = colors.map(|&pixel| if pixel == 0 { LIGHT } else { DARK });
    let image = ColorImage::new(size, colors.collect());
    let texture = texture.get_or_insert_with(|| {
        ui.ctx()
            .load_texture("screen", image.clone(), TextureOptions::NEAREST)
    });
    texture.set(image, TextureOptions::NEAREST);
    ui.image((texture.id(), texture.size_vec2() * scale));
}

/// Lets the user make the CPU faster than the real one.
fn choose_speed(ui: &mut egui::Ui, calculator: &mut Calculator) {
    let real = calculator.model().clocks_per_second();
    let mut factor = calculator.clock_speed() / real;
    let slider = egui::Slider::new(&mut factor, 1..=10).text("x CPU speed");
    if ui.add(slider).changed() {
        calculator.set_clock_speed(factor * real);
    }
}

impl eframe::App for App {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let elapsed = self.last_frame.elapsed();
        self.last_frame = Instant::now();

        let calculator = match &mut self.calculator {
            Ok(calculator) => calculator,
            Err(error) => {
                egui::CentralPanel::default().show_inside(ui, |ui| {
                    ui.colored_label(ui.visuals().error_fg_color, &*error);
                });
                return;
            }
        };

        read_keyboard(ui, calculator, &mut self.held);
        if !self.debugger.is_paused {
            calculator.run(clocks_for(elapsed, calculator.model()));
        }
        if !self.has_time && calculator.is_asleep() {
            calculator.set_time(seconds_since_1997());
            self.has_time = true;
        }

        egui::Panel::left("debugger")
            .default_size(490.0)
            .show_inside(ui, |ui| {
                if self.debugger.show(ui, calculator) {
                    self.has_time = false;
                }
            });
        egui::CentralPanel::default().show_inside(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label(calculator.model().to_string());
                ui.add(egui::Slider::new(&mut self.scale, 1.0..=4.0).text("scale"));
                choose_speed(ui, calculator);
            });
            show_screen(ui, calculator, &mut self.texture, self.scale);
            ui.separator();
            let down = show_keys(ui, calculator);
            calculator.press(down - self.clicked);
            calculator.release(self.clicked - down);
            self.clicked = down;
        });
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load;
    use egui::{Modifiers, PointerButton, Pos2, RawInput, Rect};
    use std::collections::HashSet;

    /// Draws the keys with these events, and returns the one held down.
    fn frame(context: &egui::Context, calculator: &Calculator, events: Vec<Event>) -> KeyMask {
        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, Vec2::new(600.0, 400.0))),
            events,
            ..Default::default()
        };
        let mut down = KeyMask::empty();
        let _ = context.run_ui(input, |ui| down = show_keys(ui, calculator));
        down
    }

    #[test]
    fn the_mouse_reaches_every_key() {
        let context = egui::Context::default();
        let calculator = load(crate::DEFAULT_ROM.into(), None).unwrap();
        frame(&context, &calculator, vec![]);
        let mut found = HashSet::new();
        for y in (6..300).step_by(12) {
            for x in (10..300).step_by(24) {
                let pos = Pos2::new(x as f32, y as f32);
                let button = |pressed| Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed,
                    modifiers: Modifiers::NONE,
                };
                let events = vec![Event::PointerMoved(pos), button(true)];
                found.insert(frame(&context, &calculator, events));
                let after = frame(&context, &calculator, vec![button(false)]);
                assert_eq!(after, KeyMask::empty());
            }
        }
        found.remove(&KeyMask::empty());
        assert_eq!(found.len(), 50);
    }
}
