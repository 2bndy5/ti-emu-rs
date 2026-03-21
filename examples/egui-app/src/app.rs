use ti_emu_m68k::{
    CalculatorModel, EmulationBackend, M68kDebugProbe, M68kDebugRegisters, ModelBackend,
};

pub struct DebugProbeLogger;

impl M68kDebugProbe for DebugProbeLogger {
    fn on_event(
        &mut self,
        event: &ti_emu_m68k::M68kDebugEvent,
    ) -> Result<(), ti_emu_m68k::M68kError> {
        log::debug!("Debug event: {event:?}");
        Ok(())
    }
}

pub struct App {
    pub backend: ModelBackend<DebugProbeLogger>,
    pub scale: f32,
    pub texture: Option<egui::TextureHandle>,
    pub last_frame_cycles: u64,
    pub breakpoint_input: String,
    pub watchpoint_input: String,
    pub breakpoints: Vec<u32>,
    pub watchpoints: Vec<u32>,
    pub memory_address_input: String,
    pub memory_length_input: String,
    pub memory_dump_base: u32,
    pub memory_dump: Vec<u8>,
    pub register_snapshot: Option<M68kDebugRegisters>,
    pub last_error: Option<String>,
}

impl Default for App {
    fn default() -> Self {
        let mut backend = ModelBackend::<DebugProbeLogger>::with_model(CalculatorModel::Ti89Ti);
        let mut last_error = None;

        let probe_logger: DebugProbeLogger = DebugProbeLogger;
        backend.set_cpu_debug_probe(Some(probe_logger));

        if let Err(error) = backend.load_rom_from_path("examples/TI89Titanium_OS.89u") {
            let err_str = error.to_string();
            last_error = Some(format!("ROM load failed: {err_str}"));
            log::error!("ROM load failed: {err_str}");
        } else if let Err(error) = backend.reset() {
            let err_str = error.to_string();
            last_error = Some(format!("Reset failed: {err_str}"));
            log::error!("Reset failed: {err_str}");
        }

        Self {
            backend,
            scale: 1.5,
            texture: None,
            last_frame_cycles: 0,
            breakpoint_input: String::new(),
            watchpoint_input: String::new(),
            breakpoints: Vec::new(),
            watchpoints: Vec::new(),
            memory_address_input: String::from("0x00000000"),
            memory_length_input: String::from("64"),
            memory_dump_base: 0,
            memory_dump: Vec::new(),
            register_snapshot: None,
            last_error,
        }
    }
}
