//! The keys, and how long they stay down.

use crate::input::Rows;
use crate::state::{LAST_CLOCK, Reader, Saved, ensure};
use crate::{CalculatorModel, Error, KeyMask};
use std::collections::VecDeque;

/// A key stays down and up for at least this long, which is 60 ms. A system
/// can miss a shorter press: PedroM looks at the keys only every 52 ms while it
/// waits for one.
pub(crate) const fn key_clocks(model: CalculatorModel) -> u64 {
    model.clocks_per_second() / 100 * 6
}

/// While this many changes wait, no new press is accepted.
const FULL: usize = 1_024;

/// How many changes can wait if there is one less than [`FULL`], and then every
/// key goes down and up. The keys that are down count as waiting to go up.
const LONGEST_QUEUE: usize = FULL - 1 + 2 * KeyMask::all().bits().count_ones() as usize;

/// A key that goes down or up.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Change {
    /// Its bit in [`KeyMask`].
    key: u8,
    is_down: bool,
}

/// The keys. Changes wait in a queue, so that quick typing stays in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Keyboard {
    model: CalculatorModel,
    /// The keys that the calculator sees as pressed.
    down: KeyMask,
    /// The keys that are down after all the changes in the queue.
    wanted: KeyMask,
    queue: VecDeque<Change>,
    /// Until when each key stays as it is, by its bit.
    settled_at: [u64; 128],
}

impl Keyboard {
    pub fn new(model: CalculatorModel) -> Self {
        Self {
            model,
            down: KeyMask::empty(),
            wanted: KeyMask::empty(),
            queue: VecDeque::new(),
            settled_at: [0; 128],
        }
    }

    /// Returns whether there was room.
    pub fn press(&mut self, keys: KeyMask) -> bool {
        let has_room = self.queue.len() < FULL;
        if has_room {
            self.change(keys & !self.wanted, true);
        }
        has_room
    }

    pub fn release(&mut self, keys: KeyMask) {
        // Never refused, since the key would stay down.
        self.change(keys & self.wanted, false);
    }

    fn change(&mut self, keys: KeyMask, is_down: bool) {
        self.wanted.set(keys, is_down);
        self.queue.extend(keys.iter().map(|key| Change {
            key: key.bits().trailing_zeros() as u8,
            is_down,
        }));
    }

    /// Applies the changes that are due. Returns the interrupts raised, bit n
    /// for level n.
    pub fn advance(&mut self, now: u64) -> u8 {
        let mut raised = 0;
        while let Some(&Change { key, is_down }) = self.queue.front() {
            let settled_at = &mut self.settled_at[usize::from(key)];
            if now < *settled_at {
                break;
            }
            *settled_at = now + key_clocks(self.model);
            self.queue.pop_front();
            let key = KeyMask::from_bits_retain(1 << key);
            self.down.set(key, is_down);
            if is_down {
                raised |= self.interrupt_of(key);
            }
        }
        raised
    }

    fn interrupt_of(&self, key: KeyMask) -> u8 {
        let is_in_matrix = key.matrix_rows(self.model) != Rows::default();
        if key == KeyMask::ON {
            1 << 6
        } else {
            u8::from(is_in_matrix) << 2
        }
    }

    /// The columns with a pressed key in a row that is not hidden. Both are
    /// inverted: a 0 bit is a pressed key, and a 1 bit hides its row.
    pub fn columns(&self, hidden_rows: u16) -> u8 {
        let rows = self.down.matrix_rows(self.model);
        let pressed = rows
            .iter()
            .enumerate()
            .filter(|(row, _)| hidden_rows >> row & 1 == 0)
            .fold(0, |columns, (_, row)| columns | row);
        !pressed
    }

    pub fn on_is_down(&self) -> bool {
        self.down.contains(KeyMask::ON)
    }

    /// Whether no change waits.
    #[cfg(test)]
    pub fn is_idle(&self) -> bool {
        self.queue.is_empty()
    }
}

fn load_keys(from: &mut Reader<'_>) -> Result<KeyMask, Error> {
    let keys = u128::from_be_bytes(from.array()?);
    KeyMask::from_bits(keys).ok_or(Error::InvalidState("it is damaged"))
}

impl Saved for Keyboard {
    fn save(&self, out: &mut Vec<u8>) {
        out.extend(self.down.bits().to_be_bytes());
        out.extend(self.wanted.bits().to_be_bytes());
        out.extend(self.settled_at.iter().flat_map(|time| time.to_be_bytes()));
        // At most LONGEST_QUEUE.
        out.extend((self.queue.len() as u16).to_be_bytes());
        out.extend(
            self.queue
                .iter()
                .flat_map(|change| [change.key, change.is_down.into()]),
        );
    }

    fn load(&mut self, from: &mut Reader<'_>) -> Result<(), Error> {
        self.down = load_keys(from)?;
        self.wanted = load_keys(from)?;
        for time in &mut self.settled_at {
            *time = from.u64(LAST_CLOCK)?;
        }
        let count = usize::from(from.u16()?);
        let down = self.wanted.bits().count_ones() as usize;
        ensure(count + down <= LONGEST_QUEUE)?;
        self.queue.clear();
        for _ in 0..count {
            let key = from.u8()?;
            ensure(u32::from(key) < KeyMask::all().bits().count_ones())?;
            let is_down = from.bool()?;
            self.queue.push_back(Change { key, is_down });
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::{Change, Keyboard, LONGEST_QUEUE, key_clocks};
    use crate::state::{Reader, Saved};
    use crate::{CalculatorModel, KeyMask};

    const KEY_CLOCKS: u64 = key_clocks(CalculatorModel::Ti89);

    /// Every row hidden but this one.
    const fn row(row: u16) -> u16 {
        !(1 << row)
    }

    fn keyboard() -> Keyboard {
        Keyboard::new(CalculatorModel::Ti89)
    }

    fn enter_is_down(keyboard: &Keyboard) -> bool {
        keyboard.columns(row(1)) == 0xFE
    }

    #[test]
    fn a_tap_within_one_frame_stays_down_for_60_ms() {
        let mut keyboard = keyboard();
        keyboard.press(KeyMask::ENTER);
        keyboard.release(KeyMask::ENTER);
        assert!(!enter_is_down(&keyboard));
        assert_eq!(keyboard.advance(5), 1 << 2);
        assert!(enter_is_down(&keyboard));
        assert_eq!(keyboard.advance(5 + KEY_CLOCKS - 1), 0);
        assert!(enter_is_down(&keyboard));
        assert_eq!(keyboard.advance(5 + KEY_CLOCKS), 0);
        assert!(!enter_is_down(&keyboard));
        assert!(keyboard.is_idle());
    }

    #[test]
    fn the_same_key_twice_gives_two_presses() {
        let mut keyboard = keyboard();
        for _ in 0..2 {
            keyboard.press(KeyMask::ENTER);
            keyboard.release(KeyMask::ENTER);
        }
        let seen = [0, 1, 2, 3].map(|step| {
            let raised = keyboard.advance(step * KEY_CLOCKS);
            (enter_is_down(&keyboard), raised)
        });
        assert_eq!(seen, [(true, 4), (false, 0), (true, 4), (false, 0)]);
    }

    #[test]
    fn keys_pressed_together_go_down_together() {
        let mut keyboard = keyboard();
        keyboard.press(KeyMask::SECOND | KeyMask::ENTER);
        keyboard.advance(0);
        assert_eq!(keyboard.columns(row(0)), !(1 << 4));
        assert!(enter_is_down(&keyboard));
    }

    #[test]
    fn holding_a_key_does_not_repeat_it() {
        let mut keyboard = keyboard();
        keyboard.press(KeyMask::ENTER);
        assert_eq!(keyboard.advance(0), 1 << 2);
        keyboard.press(KeyMask::ENTER);
        assert!(keyboard.is_idle());
        assert_eq!(keyboard.advance(KEY_CLOCKS), 0);
        keyboard.release(KeyMask::ENTER);
        keyboard.release(KeyMask::ENTER);
        keyboard.advance(2 * KEY_CLOCKS);
        assert!(keyboard.is_idle());
    }

    #[test]
    fn hidden_rows_read_as_released() {
        let mut keyboard = keyboard();
        keyboard.press(KeyMask::ENTER);
        keyboard.advance(0);
        assert_eq!(keyboard.columns(0xFFFF), 0xFF);
        assert_eq!(keyboard.columns(row(2)), 0xFF);
        assert_eq!(keyboard.columns(0), 0xFE);
    }

    #[test]
    fn on_is_not_in_the_matrix() {
        let mut keyboard = keyboard();
        keyboard.press(KeyMask::ON);
        assert_eq!(keyboard.advance(0), 1 << 6);
        assert!(keyboard.on_is_down());
        assert_eq!(keyboard.columns(0), 0xFF);
    }

    #[test]
    fn a_key_that_the_model_lacks_does_nothing() {
        let mut keyboard = keyboard();
        keyboard.press(KeyMask::THETA);
        assert_eq!(keyboard.advance(0), 0);
        assert_eq!(keyboard.columns(0), 0xFF);
    }

    #[test]
    fn a_flood_of_keys_leaves_none_stuck() {
        let keys = [
            KeyMask::D0,
            KeyMask::D1,
            KeyMask::D2,
            KeyMask::D3,
            KeyMask::D4,
            KeyMask::D5,
            KeyMask::D6,
            KeyMask::D7,
            KeyMask::D8,
            KeyMask::D9,
        ];
        let mut keyboard = keyboard();
        for number in 0..1_000 {
            keyboard.press(keys[number % 10]);
            keyboard.release(keys[number * 7 % 10]);
        }
        for key in keys {
            keyboard.release(key);
        }
        let mut now = 0;
        while !keyboard.is_idle() {
            keyboard.advance(now);
            now += KEY_CLOCKS;
            assert!(now < 1_000 * KEY_CLOCKS);
        }
        assert_eq!(keyboard.columns(0), 0xFF);
    }

    #[test]
    fn a_long_expression_fits_and_a_full_queue_says_so() {
        let mut keyboard = keyboard();
        let mut tap = |key| {
            let accepted = keyboard.press(key);
            keyboard.release(key);
            accepted
        };
        assert!((0..500).all(|_| tap(KeyMask::D1)));
        assert!(!(0..500).all(|_| tap(KeyMask::D1)));
    }

    #[test]
    fn a_queue_longer_than_possible_is_not_loaded() {
        let load = |count| {
            let mut keyboard = keyboard();
            let change = Change {
                key: 0,
                is_down: true,
            };
            keyboard.queue.extend(std::iter::repeat_n(change, count));
            let mut bytes = Vec::new();
            keyboard.save(&mut bytes);
            keyboard.load(&mut Reader::new(&bytes))
        };
        assert_eq!(load(LONGEST_QUEUE), Ok(()));
        assert!(load(LONGEST_QUEUE + 1).is_err());
    }
}
