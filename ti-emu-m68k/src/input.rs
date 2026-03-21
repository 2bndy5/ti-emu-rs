use crate::models::CalculatorModel;

const KEYBOARD_ROWS: usize = 10;
const KEYBOARD_COLUMNS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Row-major keyboard matrix snapshot used by backend register emulation.
pub struct KeyboardScan {
    rows: [u8; KEYBOARD_ROWS],
}

impl KeyboardScan {
    /// Creates a scan from precomputed row bitmasks.
    #[must_use]
    pub const fn new(rows: [u8; KEYBOARD_ROWS]) -> Self {
        Self { rows }
    }

    /// Returns all matrix row bitmasks.
    #[must_use]
    pub const fn rows(&self) -> [u8; KEYBOARD_ROWS] {
        self.rows
    }

    /// Returns one matrix row bitmask when row index is valid.
    #[must_use]
    pub const fn row(&self, row: usize) -> Option<u8> {
        if row < KEYBOARD_ROWS {
            Some(self.rows[row])
        } else {
            None
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MatrixKey {
    key: KeyMask,
    row: u8,
    col: u8,
}

mod key_mask {
    #![allow(missing_docs)]

    use bitflags::bitflags;

    bitflags! {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        /// Bitflag set representing keys currently pressed/held/released.
        pub struct KeyMask: u128 {
            const SECOND = 1 << 0;
            const UP = 1 << 1;
            const DOWN = 1 << 2;
            const LEFT = 1 << 3;
            const RIGHT = 1 << 4;
            const ENTER = 1 << 5;
            const ESC = 1 << 6;
            const SHIFT = 1 << 7;
            const DIAMOND = 1 << 8;
            const ALPHA = 1 << 9;
            const F1 = 1 << 10;
            const F2 = 1 << 11;
            const F3 = 1 << 12;
            const F4 = 1 << 13;
            const F5 = 1 << 14;
            const APPS = 1 << 15;
            const MODE = 1 << 16;
            const HOME = 1 << 17;
            const CATALOG = 1 << 18;
            const VAR = 1 << 19;
            const STO = 1 << 20;
            const Y_EQU = 1 << 21;
            const WINDOW = 1 << 22;
            const ZOOM = 1 << 23;
            const TRACE = 1 << 24;
            const GRAPH = 1 << 25;
            const TABLE = 1 << 26;
            const MATH = 1 << 27;
            const CLEAR = 1 << 28;
            const BACKSPACE = 1 << 29;
            const ON = 1 << 30;
            const LPAREN = 1 << 31;
            const RPAREN = 1 << 32;
            const COMMA = 1 << 33;
            const DOT = 1 << 34;
            const ADD = 1 << 35;
            const SUB = 1 << 36;
            const MUL = 1 << 37;
            const DIV = 1 << 38;
            const POWER = 1 << 39;
            const EQUALS = 1 << 40;
            const NEGATE = 1 << 41;
            const D0 = 1 << 42;
            const D1 = 1 << 43;
            const D2 = 1 << 44;
            const D3 = 1 << 45;
            const D4 = 1 << 46;
            const D5 = 1 << 47;
            const D6 = 1 << 48;
            const D7 = 1 << 49;
            const D8 = 1 << 50;
            const D9 = 1 << 51;
            const A = 1 << 52;
            const B = 1 << 53;
            const C = 1 << 54;
            const D = 1 << 55;
            const E = 1 << 56;
            const F = 1 << 57;
            const G = 1 << 58;
            const H = 1 << 59;
            const I = 1 << 60;
            const J = 1 << 61;
            const K = 1 << 62;
            const L = 1 << 63;
            const M = 1 << 64;
            const N = 1 << 65;
            const O = 1 << 66;
            const P = 1 << 67;
            const Q = 1 << 68;
            const R = 1 << 69;
            const S = 1 << 70;
            const T = 1 << 71;
            const U = 1 << 72;
            const V = 1 << 73;
            const W = 1 << 74;
            const X = 1 << 75;
            const Y = 1 << 76;
            const Z = 1 << 77;
            const SPACE = 1 << 78;
            const EE = 1 << 79;
            const PIPE = 1 << 80;
        }
    }
}

pub use key_mask::KeyMask;

const TI89_LAYOUT: [MatrixKey; 49] = [
    MatrixKey {
        key: KeyMask::ALPHA,
        row: 0,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::DIAMOND,
        row: 0,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::SHIFT,
        row: 0,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::SECOND,
        row: 0,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::RIGHT,
        row: 0,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::DOWN,
        row: 0,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::LEFT,
        row: 0,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::UP,
        row: 0,
        col: 7,
    },
    MatrixKey {
        key: KeyMask::F5,
        row: 1,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::CLEAR,
        row: 1,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::POWER,
        row: 1,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::DIV,
        row: 1,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::MUL,
        row: 1,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::SUB,
        row: 1,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::ADD,
        row: 1,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::ENTER,
        row: 1,
        col: 7,
    },
    MatrixKey {
        key: KeyMask::F4,
        row: 2,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::BACKSPACE,
        row: 2,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::T,
        row: 2,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::COMMA,
        row: 2,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::D9,
        row: 2,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::D6,
        row: 2,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::D3,
        row: 2,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::NEGATE,
        row: 2,
        col: 7,
    },
    MatrixKey {
        key: KeyMask::F3,
        row: 3,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::CATALOG,
        row: 3,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::Z,
        row: 3,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::RPAREN,
        row: 3,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::D8,
        row: 3,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::D5,
        row: 3,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::D2,
        row: 3,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::DOT,
        row: 3,
        col: 7,
    },
    MatrixKey {
        key: KeyMask::F2,
        row: 4,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::MODE,
        row: 4,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::Y,
        row: 4,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::LPAREN,
        row: 4,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::D7,
        row: 4,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::D4,
        row: 4,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::D1,
        row: 4,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::D0,
        row: 4,
        col: 7,
    },
    MatrixKey {
        key: KeyMask::F1,
        row: 5,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::HOME,
        row: 5,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::X,
        row: 5,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::EQUALS,
        row: 5,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::PIPE,
        row: 5,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::EE,
        row: 5,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::STO,
        row: 5,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::APPS,
        row: 5,
        col: 7,
    },
    MatrixKey {
        key: KeyMask::ESC,
        row: 6,
        col: 7,
    },
];

const TI92_V200_LAYOUT: [MatrixKey; 69] = [
    MatrixKey {
        key: KeyMask::DOWN,
        row: 0,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::RIGHT,
        row: 0,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::UP,
        row: 0,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::LEFT,
        row: 0,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::HOME,
        row: 0,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::SHIFT,
        row: 0,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::DIAMOND,
        row: 0,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::SECOND,
        row: 0,
        col: 7,
    },
    MatrixKey {
        key: KeyMask::D3,
        row: 1,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::D2,
        row: 1,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::D1,
        row: 1,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::W,
        row: 1,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::S,
        row: 1,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::Z,
        row: 1,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::D6,
        row: 2,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::D5,
        row: 2,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::D4,
        row: 2,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::F3,
        row: 2,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::E,
        row: 2,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::D,
        row: 2,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::X,
        row: 2,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::D9,
        row: 3,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::D8,
        row: 3,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::D7,
        row: 3,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::R,
        row: 3,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::F,
        row: 3,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::C,
        row: 3,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::STO,
        row: 3,
        col: 7,
    },
    MatrixKey {
        key: KeyMask::COMMA,
        row: 4,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::RPAREN,
        row: 4,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::LPAREN,
        row: 4,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::F2,
        row: 4,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::T,
        row: 4,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::G,
        row: 4,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::V,
        row: 4,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::SPACE,
        row: 4,
        col: 7,
    },
    MatrixKey {
        key: KeyMask::Y,
        row: 5,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::H,
        row: 5,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::B,
        row: 5,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::DIV,
        row: 5,
        col: 7,
    },
    MatrixKey {
        key: KeyMask::P,
        row: 6,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::ENTER,
        row: 6,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::F1,
        row: 6,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::U,
        row: 6,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::J,
        row: 6,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::N,
        row: 6,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::POWER,
        row: 6,
        col: 7,
    },
    MatrixKey {
        key: KeyMask::MUL,
        row: 7,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::APPS,
        row: 7,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::CLEAR,
        row: 7,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::F5,
        row: 7,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::I,
        row: 7,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::K,
        row: 7,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::M,
        row: 7,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::EQUALS,
        row: 7,
        col: 7,
    },
    MatrixKey {
        key: KeyMask::ESC,
        row: 8,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::MODE,
        row: 8,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::ADD,
        row: 8,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::O,
        row: 8,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::L,
        row: 8,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::BACKSPACE,
        row: 8,
        col: 7,
    },
    MatrixKey {
        key: KeyMask::NEGATE,
        row: 9,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::DOT,
        row: 9,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::D0,
        row: 9,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::F4,
        row: 9,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::Q,
        row: 9,
        col: 4,
    },
    MatrixKey {
        key: KeyMask::A,
        row: 9,
        col: 5,
    },
    MatrixKey {
        key: KeyMask::ENTER,
        row: 9,
        col: 6,
    },
    MatrixKey {
        key: KeyMask::SUB,
        row: 9,
        col: 7,
    },
];

fn layout_for_model(model: CalculatorModel) -> &'static [MatrixKey] {
    match model {
        CalculatorModel::Ti89 | CalculatorModel::Ti89Ti => &TI89_LAYOUT,
        CalculatorModel::Ti92 | CalculatorModel::Ti92Plus | CalculatorModel::TiV200 => {
            &TI92_V200_LAYOUT
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Input transport message consumed by emulation backends.
pub struct InputMessage {
    /// Keys that transitioned to pressed in this message.
    pub pressed: KeyMask,

    /// Keys that transitioned to released in this message.
    pub released: KeyMask,

    /// Keys considered held after applying this message.
    pub held: KeyMask,

    /// Frontend-provided monotonic sequence for ordering/replay.
    pub sequence: u64,
}

impl InputMessage {
    /// Creates a message from explicit key state deltas.
    #[must_use]
    pub const fn new(pressed: KeyMask, released: KeyMask, held: KeyMask, sequence: u64) -> Self {
        Self {
            pressed,
            released,
            held,
            sequence,
        }
    }

    /// Convenience constructor for key-press events.
    #[must_use]
    pub const fn press(keys: KeyMask) -> Self {
        Self::new(keys, KeyMask::empty(), keys, 0)
    }

    /// Convenience constructor for key-release events.
    #[must_use]
    pub const fn release(keys: KeyMask) -> Self {
        Self::new(KeyMask::empty(), keys, KeyMask::empty(), 0)
    }

    /// Convenience constructor for hold-state updates.
    #[must_use]
    pub const fn hold(keys: KeyMask) -> Self {
        Self::new(KeyMask::empty(), KeyMask::empty(), keys, 0)
    }

    /// Returns a copy of this message with the provided sequence number.
    #[must_use]
    pub const fn with_sequence(self, sequence: u64) -> Self {
        Self { sequence, ..self }
    }

    /// Computes active keys after applying pressed/released deltas.
    #[must_use]
    pub const fn active_keys(self) -> KeyMask {
        self.held.union(self.pressed).difference(self.released)
    }

    /// Converts active keys to a matrix scan for the selected model.
    #[must_use]
    pub fn keyboard_scan(self, model: CalculatorModel) -> KeyboardScan {
        self.active_keys().to_keyboard_scan(model)
    }
}

impl KeyMask {
    /// Projects this key set into a model-specific keyboard scan matrix.
    #[must_use]
    pub fn to_keyboard_scan(self, model: CalculatorModel) -> KeyboardScan {
        let mut rows = [0_u8; KEYBOARD_ROWS];
        let layout = layout_for_model(model);
        let mut index = 0;

        while index < layout.len() {
            let entry = layout[index];
            if usize::from(entry.col) < KEYBOARD_COLUMNS && self.contains(entry.key) {
                rows[entry.row as usize] |= 1_u8 << (7 - entry.col);
            }

            index += 1;
        }

        KeyboardScan::new(rows)
    }
}

#[cfg(test)]
mod tests {
    use crate::models::CalculatorModel;

    use super::{InputMessage, KeyMask};

    #[test]
    fn press_message_sets_pressed_and_held() {
        let message = InputMessage::press(KeyMask::ENTER | KeyMask::SHIFT).with_sequence(9);

        assert!(message.pressed.contains(KeyMask::ENTER));
        assert!(message.held.contains(KeyMask::SHIFT));
        assert!(message.released.is_empty());
        assert_eq!(message.sequence, 9);
    }

    #[test]
    fn keyboard_scan_maps_ti89_common_keys() {
        let keys = KeyMask::F1 | KeyMask::D9 | KeyMask::ENTER | KeyMask::SECOND;
        let scan = keys.to_keyboard_scan(CalculatorModel::Ti89);

        assert_eq!(scan.row(0), Some(0b0001_0000));
        assert_eq!(scan.row(1), Some(0b0000_0001));
        assert_eq!(scan.row(2), Some(0b0000_1000));
        assert_eq!(scan.row(5), Some(0b1000_0000));
    }

    #[test]
    fn keyboard_scan_maps_ti92_letter_keys() {
        let keys = KeyMask::Q | KeyMask::A | KeyMask::Z;
        let scan = keys.to_keyboard_scan(CalculatorModel::Ti92);

        assert_eq!(scan.row(1), Some(0b0000_0010));
        assert_eq!(scan.row(9), Some(0b0000_1100));
    }

    #[test]
    fn keyboard_scan_matches_ti92_reference_row0_cluster() {
        let keys = KeyMask::DOWN
            | KeyMask::RIGHT
            | KeyMask::UP
            | KeyMask::LEFT
            | KeyMask::HOME
            | KeyMask::SHIFT
            | KeyMask::DIAMOND
            | KeyMask::SECOND;
        let scan = keys.to_keyboard_scan(CalculatorModel::Ti92);

        assert_eq!(scan.row(0), Some(0xff));
    }

    #[test]
    fn keyboard_scan_excludes_on_key_from_matrix_for_ti92_family() {
        let scan_ti92 = KeyMask::ON.to_keyboard_scan(CalculatorModel::Ti92);
        let scan_ti92_plus = KeyMask::ON.to_keyboard_scan(CalculatorModel::Ti92Plus);
        let scan_v200 = KeyMask::ON.to_keyboard_scan(CalculatorModel::TiV200);

        assert_eq!(scan_ti92.rows(), [0; 10]);
        assert_eq!(scan_ti92_plus.rows(), [0; 10]);
        assert_eq!(scan_v200.rows(), [0; 10]);
    }

    #[test]
    fn ti92_plus_uses_same_keyboard_layout_as_ti92() {
        let keys = KeyMask::Q | KeyMask::W | KeyMask::E | KeyMask::R | KeyMask::T;
        let ti92 = keys.to_keyboard_scan(CalculatorModel::Ti92);
        let ti92_plus = keys.to_keyboard_scan(CalculatorModel::Ti92Plus);

        assert_eq!(ti92.rows(), ti92_plus.rows());
    }

    #[test]
    fn input_message_scan_uses_active_keys() {
        let message = InputMessage::new(KeyMask::F2, KeyMask::F1, KeyMask::F1, 0);
        let scan = message.keyboard_scan(CalculatorModel::Ti89);

        assert_eq!(scan.row(4), Some(0b1000_0000));
    }
}
