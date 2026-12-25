//! What happens at each tick of the hardware.

use super::ports::Ports;
use crate::CalculatorModel;

/// The port that controls the timers.
const CONTROL: usize = 0x15;
/// The port with the value that the counter starts from.
pub(crate) const COUNTER: usize = 0x17;

/// The programmable timer, and the interrupts that come at fixed times.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) struct Timers {
    /// Counts up to 0, and then starts from the value in its port.
    pub counter: u8,
}

impl Timers {
    /// Does what is due at this tick. Returns the interrupts raised, bit n for
    /// level n.
    pub fn tick(&mut self, number: u64, ports: &mut Ports, model: CalculatorModel) -> u8 {
        let control = ports.io1[CONTROL];
        let oscillator_runs = control & 2 != 0;
        let mut timed = 0;

        let step = [1, 16, 128, 8_192][usize::from(control >> 4 & 3)];
        if oscillator_runs && control & 8 != 0 && number.is_multiple_of(step) {
            self.counter = match self.counter {
                0 => ports.io1[COUNTER],
                counter => counter.wrapping_add(1),
            };
            if self.counter == 0 {
                timed |= 1 << 5;
            }
        }
        if oscillator_runs && number.is_multiple_of(64) {
            timed |= 1 << 1;
        }
        // As in TiEmu, hardware 2 has this one even without the oscillator.
        let slow_one_runs = oscillator_runs || model.spec().gate_array == 2;
        if slow_one_runs && control & 4 != 0 && number.is_multiple_of(16_384) {
            timed |= 1 << 3;
        }
        if control & 0x80 != 0 || !ports.interrupts_allowed() {
            timed = 0;
        }

        // Programs wait for this bit to see when the screen starts again.
        if number.is_multiple_of(192) {
            ports.io2[0x1D] ^= 0x80;
        }
        // The link can always send, and says so if it is on and was asked.
        let link = ports.io1[0x0C];
        if link & 0x40 == 0 && link & 2 != 0 {
            timed |= 1 << 4;
        }
        timed
    }
}

#[cfg(test)]
mod tests {
    use super::Timers;
    use crate::CalculatorModel::{self, Ti89, Ti89Ti};
    use crate::machine::ports::Ports;

    /// How often each level came in one second of ticks, with this control byte.
    fn counts(control: u8, settings: u8, model: CalculatorModel) -> [u32; 8] {
        let (mut ports, mut timers) = (Ports::new(), Timers::default());
        ports.write1(0x15, control);
        ports.write1(0x17, 0xCC);
        ports.write2(0x1F, settings);
        let mut counts = [0; 8];
        for number in 1..=16_384 {
            let raised = timers.tick(number, &mut ports, model);
            for (level, count) in counts.iter_mut().enumerate() {
                *count += u32::from(raised >> level & 1);
            }
        }
        counts
    }

    #[test]
    fn timed_interrupts_have_their_rates() {
        // A full round of the counter takes 53 steps of 16 ticks.
        assert_eq!(counts(0x1B, 0, Ti89), [0, 256, 0, 0, 0, 19, 0, 0]);
        assert_eq!(counts(0x1F, 0, Ti89), [0, 256, 0, 1, 0, 19, 0, 0]);
        assert_eq!(counts(0x0B, 0, Ti89)[5], 16_384 / 53);
        assert_eq!(counts(0x13, 0, Ti89)[5], 0);
    }

    #[test]
    fn the_master_switch_and_the_stopped_oscillator_silence_them() {
        assert_eq!(counts(0x9F, 0, Ti89), [0; 8]);
        assert_eq!(counts(0x1F, 4, Ti89), [0; 8]);
        assert_eq!(counts(0x1D, 0, Ti89), [0, 0, 0, 1, 0, 0, 0, 0]);
        assert_eq!(counts(0x1D, 0, Ti89Ti), [0; 8]);
    }

    #[test]
    fn the_link_reports_an_empty_transmitter_when_asked() {
        let raised = |control| {
            let mut ports = Ports::new();
            ports.write1(0x0C, control);
            Timers::default().tick(1, &mut ports, Ti89)
        };
        assert_eq!([0x02, 0x00, 0x42].map(raised), [1 << 4, 0, 0]);
    }

    #[test]
    fn the_frame_bit_flips_every_192_ticks() {
        let (mut ports, mut timers) = (Ports::new(), Timers::default());
        let mut frame = |number| {
            timers.tick(number, &mut ports, Ti89);
            ports.read2(0x1D)
        };
        assert_eq!(
            [191, 192, 193, 384].map(&mut frame),
            [0x02, 0x82, 0x82, 0x02]
        );
    }
}
