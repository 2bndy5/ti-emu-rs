use super::ModelInterruptControl;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::models) struct MachineInterruptState {
    pub(in crate::models) model_interrupt_cycle_accumulator: u64,
    pub(in crate::models) model_interrupt_control: ModelInterruptControl,
    pub(in crate::models) cpu_halted: bool,
    /// Global hardware update counter (incremented at fixed rates: HW1=427, HW2=732, HW4=977 CPU cycles)
    /// Used for timer prescaler and AI1/AI3 interrupt generation.
    pub(in crate::models) hw_update_counter: u32,
    /// Cycle accumulator for hardware updates (incremented every CPU cycle).
    /// When this reaches the hw_update period, hw_update_counter increments.
    pub(in crate::models) hw_update_cycle_accumulator: u64,
    pub(in crate::models) timer_control: u8,
    pub(in crate::models) keyboard_ai2_pending: bool,
    pub(in crate::models) keyboard_ai6_pending: bool,
    pub(in crate::models) keyboard_non_on_pressed_last_scan: bool,
    pub(in crate::models) keyboard_on_pressed_last_scan: bool,
}

impl MachineInterruptState {
    #[must_use]
    pub(in crate::models) fn new(has_model_interrupt_profile: bool) -> Self {
        Self {
            model_interrupt_cycle_accumulator: 0,
            model_interrupt_control: ModelInterruptControl::new(has_model_interrupt_profile),
            cpu_halted: false,
            hw_update_counter: 0,
            hw_update_cycle_accumulator: 0,
            timer_control: 0,
            keyboard_ai2_pending: false,
            keyboard_ai6_pending: false,
            keyboard_non_on_pressed_last_scan: false,
            keyboard_on_pressed_last_scan: false,
        }
    }
}
