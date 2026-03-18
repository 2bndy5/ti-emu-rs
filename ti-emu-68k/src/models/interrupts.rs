use crate::CalculatorModel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ModelInterruptControl {
    pub(super) control: u8,
    pub(super) pending_periodic: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ModelInterruptRegisterProfile {
    pub control_offset: u32,
    pub status_offset: u32,
    pub enable_mask: u8,
    pub pending_mask: u8,
    /// Periodic interrupt rate in Hz.
    pub periodic_hz: u32,
    /// Autovector interrupt level delivered to the CPU (1–7).
    pub interrupt_level: u8,
}

impl ModelInterruptRegisterProfile {
    pub(super) const fn for_model(model: CalculatorModel) -> Option<Self> {
        match model {
            CalculatorModel::Ti89 | CalculatorModel::Ti89Ti => None,
            CalculatorModel::Ti92 => Some(Self {
                control_offset: 0x00,
                status_offset: 0x01,
                enable_mask: ModelInterruptControl::PERIODIC_ENABLE_MASK,
                pending_mask: ModelInterruptControl::PERIODIC_PENDING_MASK,
                periodic_hz: 200,
                interrupt_level: 1,
            }),
            CalculatorModel::TiV200 => Some(Self {
                control_offset: 0x00,
                status_offset: 0x01,
                enable_mask: ModelInterruptControl::PERIODIC_ENABLE_MASK,
                pending_mask: ModelInterruptControl::PERIODIC_PENDING_MASK,
                periodic_hz: 100,
                interrupt_level: 2,
            }),
        }
    }
}

impl ModelInterruptControl {
    pub(super) const PERIODIC_ENABLE_MASK: u8 = 0x01;
    pub(super) const PERIODIC_PENDING_MASK: u8 = 0x80;

    pub(super) const fn new(periodic_enabled: bool) -> Self {
        Self {
            control: if periodic_enabled {
                Self::PERIODIC_ENABLE_MASK
            } else {
                0
            },
            pending_periodic: false,
        }
    }

    pub(super) const fn periodic_enabled(self) -> bool {
        (self.control & Self::PERIODIC_ENABLE_MASK) != 0
    }

    pub(super) fn set_periodic_enabled(&mut self, enabled: bool) {
        if enabled {
            self.control |= Self::PERIODIC_ENABLE_MASK;
        } else {
            self.control &= !Self::PERIODIC_ENABLE_MASK;
            self.pending_periodic = false;
        }
    }

    pub(super) fn write_control(&mut self, value: u8) {
        self.set_periodic_enabled((value & Self::PERIODIC_ENABLE_MASK) != 0);
        if (value & Self::PERIODIC_PENDING_MASK) != 0 {
            self.pending_periodic = false;
        }
    }

    pub(super) const fn status(self) -> u8 {
        (self.control & Self::PERIODIC_ENABLE_MASK)
            | if self.pending_periodic {
                Self::PERIODIC_PENDING_MASK
            } else {
                0
            }
    }

    pub(super) fn mark_periodic_pending(&mut self) {
        self.pending_periodic = true;
    }

    pub(super) fn take_periodic_pending(&mut self) -> bool {
        let pending = self.pending_periodic;
        self.pending_periodic = false;
        pending
    }

    pub(super) fn clear_periodic_pending(&mut self) {
        self.pending_periodic = false;
    }
}
