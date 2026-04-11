#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// TI interrupt latch registers used for autovector IRQ injection.
pub struct InterruptRegisters {
    /// Pending autovector interrupt bitmask (bits 1..=7).
    pub pending_autovector_mask: u8,
}

impl InterruptRegisters {
    const PENDING_LEVEL_OFFSET: u32 = 0x00;
    const STATUS_OFFSET: u32 = 0x01;
    const PENDING_LEVEL_MASK: u8 = 0xfe;

    /// Creates interrupt registers with no pending IRQ.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            pending_autovector_mask: 0,
        }
    }

    /// Returns the highest pending autovector level (1-7), or 0 when none.
    #[must_use]
    pub const fn highest_pending_autovector_level(self) -> u8 {
        let mut level = 7;
        while level > 0 {
            if (self.pending_autovector_mask & (1_u8 << level)) != 0 {
                return level;
            }
            level -= 1;
        }

        0
    }

    /// Queues one pending autovector level.
    pub(crate) fn queue_pending_autovector_level(&mut self, level: u8) {
        let clamped = level & 0x07;
        if clamped == 0 {
            return;
        }

        self.pending_autovector_mask |= 1_u8 << clamped;
    }

    /// Clears all pending autovector levels.
    pub(crate) fn clear_pending_autovector_levels(&mut self) {
        self.pending_autovector_mask = 0;
    }

    pub(crate) fn read(self, offset: u32) -> Option<u8> {
        match offset {
            Self::PENDING_LEVEL_OFFSET => Some(self.highest_pending_autovector_level()),
            Self::STATUS_OFFSET => Some(u8::from(self.pending_autovector_mask != 0)),
            _ => None,
        }
    }

    pub(crate) fn write(&mut self, offset: u32, value: u8) -> bool {
        match offset {
            Self::PENDING_LEVEL_OFFSET => {
                let level = value & 0x07;
                if level == 0 {
                    self.pending_autovector_mask = 0;
                } else {
                    self.pending_autovector_mask = 1_u8 << level;
                }
            }
            Self::STATUS_OFFSET => {
                if value == 0 {
                    self.pending_autovector_mask = 0;
                }
            }
            _ => return false,
        }

        self.pending_autovector_mask &= Self::PENDING_LEVEL_MASK;
        true
    }

    #[cfg(test)]
    pub(crate) fn take_pending_autovector_interrupt(&mut self) -> Option<u8> {
        let pending = self.highest_pending_autovector_level();
        if pending == 0 {
            return None;
        }

        self.pending_autovector_mask &= !(1_u8 << pending);
        Some(pending)
    }
}

#[cfg(test)]
mod tests {
    use super::InterruptRegisters;

    #[test]
    fn queues_multiple_levels_and_dequeues_highest_first() {
        let mut registers = InterruptRegisters::new();
        registers.queue_pending_autovector_level(1);
        registers.queue_pending_autovector_level(5);
        registers.queue_pending_autovector_level(3);

        assert_eq!(registers.highest_pending_autovector_level(), 5);
        assert_eq!(registers.take_pending_autovector_interrupt(), Some(5));
        assert_eq!(registers.take_pending_autovector_interrupt(), Some(3));
        assert_eq!(registers.take_pending_autovector_interrupt(), Some(1));
        assert_eq!(registers.take_pending_autovector_interrupt(), None);
    }

    #[test]
    fn pending_level_port_write_sets_single_level() {
        let mut registers = InterruptRegisters::new();
        assert!(registers.write(0x00, 0x07));

        assert_eq!(registers.highest_pending_autovector_level(), 7);
        assert_eq!(registers.take_pending_autovector_interrupt(), Some(7));
        assert_eq!(registers.take_pending_autovector_interrupt(), None);
    }
}
