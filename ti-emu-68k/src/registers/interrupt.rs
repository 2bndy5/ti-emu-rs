#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// TI interrupt latch registers used for autovector IRQ injection.
pub struct InterruptRegisters {
    /// Pending autovector interrupt level (1-7, 0 = none).
    pub pending_autovector_level: u8,
}

impl InterruptRegisters {
    const PENDING_LEVEL_OFFSET: u32 = 0x00;
    const STATUS_OFFSET: u32 = 0x01;

    /// Creates interrupt registers with no pending IRQ.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pending_autovector_level: 0,
        }
    }

    pub(crate) fn read(self, offset: u32) -> Option<u8> {
        match offset {
            Self::PENDING_LEVEL_OFFSET => Some(self.pending_autovector_level & 0x07),
            Self::STATUS_OFFSET => Some(u8::from(self.pending_autovector_level != 0)),
            _ => None,
        }
    }

    pub(crate) fn write(&mut self, offset: u32, value: u8) -> bool {
        match offset {
            Self::PENDING_LEVEL_OFFSET => {
                self.pending_autovector_level = value & 0x07;
            }
            Self::STATUS_OFFSET => {
                if value == 0 {
                    self.pending_autovector_level = 0;
                }
            }
            _ => return false,
        }

        true
    }

    pub(crate) fn take_pending_autovector_interrupt(&mut self) -> Option<u8> {
        let pending = self.pending_autovector_level;
        self.pending_autovector_level = 0;
        if pending == 0 { None } else { Some(pending) }
    }
}
