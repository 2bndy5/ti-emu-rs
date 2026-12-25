mod app;
mod debugger;
mod keys;
mod logging;

use app::App;
use std::path::PathBuf;
use ti_emu_m68k::{Calculator, CalculatorModel, Error, RomImage};

/// PedroM, which is free software, is here for trying the example.
const DEFAULT_ROM: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../PedroM-89.89u");

fn main() -> eframe::Result<()> {
    if log::set_boxed_logger(Box::new(logging::SimpleLogger)).is_ok() {
        log::set_max_level(log::LevelFilter::Info);
    }
    let mut arguments = std::env::args_os().skip(1);
    let rom = arguments.next().unwrap_or(DEFAULT_ROM.into()).into();
    let model = arguments.next().map(|name| name.to_string_lossy().into());
    let calculator = load(rom, model);

    let viewport = egui::ViewportBuilder::default().with_inner_size([1_060.0, 700.0]);
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        "TI Emulator Example",
        options,
        Box::new(|_| Ok(Box::new(App::new(calculator)))),
    )
}

/// Starts the calculator, or says why it cannot.
fn load(rom: PathBuf, model: Option<String>) -> Result<Calculator, String> {
    let error = |error: Error| format!("{}: {error}", rom.display());
    let image = RomImage::from_path(&rom).map_err(error)?;
    let Some(name) = model else {
        return Calculator::new(image).map_err(error);
    };
    let model = match name.to_lowercase().as_str() {
        "ti89" => CalculatorModel::Ti89,
        "titanium" => CalculatorModel::Ti89Ti,
        "ti92plus" => CalculatorModel::Ti92Plus,
        "v200" => CalculatorModel::TiV200,
        "ti92" => CalculatorModel::Ti92,
        _ => {
            return Err(format!(
                "{name}: use ti89, titanium, ti92, ti92plus or v200"
            ))
        }
    };
    Calculator::with_model(image, model).map_err(error)
}
