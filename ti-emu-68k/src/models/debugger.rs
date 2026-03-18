#[derive(Debug, Default, Clone)]
pub struct DebuggerTransportState {
    pub paused: bool,
    pub pending_single_step_budget: Option<u64>,
    pub breakpoints: Vec<u32>,
    pub watchpoints: Vec<u32>,
}
