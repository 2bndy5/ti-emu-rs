use crate::CalculatorModel;

const KEYBOARD_ROWS: usize = 10;
const KEYBOARD_COLUMNS: usize = 8;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
/// Row-major keyboard matrix snapshot used by backend register emulation.
pub(crate) struct KeyboardScan {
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
            const F6 = 1 << 81;
            const F7 = 1 << 82;
            const F8 = 1 << 83;
            const SIN = 1 << 84;
            const COS = 1 << 85;
            const TAN = 1 << 86;
            const LN = 1 << 87;
            const THETA = 1 << 88;
            const HAND = 1 << 89;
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

const LARGE_LAYOUT: [MatrixKey; 76] = [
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
        key: KeyMask::HAND,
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
    MatrixKey {
        key: KeyMask::F8,
        row: 1,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::F7,
        row: 3,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::TAN,
        row: 5,
        col: 0,
    },
    MatrixKey {
        key: KeyMask::COS,
        row: 5,
        col: 1,
    },
    MatrixKey {
        key: KeyMask::SIN,
        row: 5,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::F6,
        row: 5,
        col: 3,
    },
    MatrixKey {
        key: KeyMask::LN,
        row: 6,
        col: 2,
    },
    MatrixKey {
        key: KeyMask::THETA,
        row: 8,
        col: 6,
    },
];

fn layout_for_model(model: CalculatorModel) -> &'static [MatrixKey] {
    match model {
        CalculatorModel::Ti89 | CalculatorModel::Ti89Ti => &TI89_LAYOUT,
        CalculatorModel::Ti92 | CalculatorModel::Ti92Plus | CalculatorModel::TiV200 => {
            &LARGE_LAYOUT
        }
    }
}

impl KeyMask {
    /// Projects this key set into a model-specific keyboard scan matrix.
    #[must_use]
    pub(crate) fn to_keyboard_scan(self, model: CalculatorModel) -> KeyboardScan {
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
    use super::KeyMask;
    use crate::CalculatorModel;

    /// The matrix in section 6.3 of the hardware guide, from bit 7 to bit 0.
    const TI89: [&str; 7] = [
        "ALPHA DIAMOND SHIFT SECOND RIGHT DOWN LEFT UP",
        "F5 CLEAR POWER DIV MUL SUB ADD ENTER",
        "F4 BACKSPACE T COMMA D9 D6 D3 NEGATE",
        "F3 CATALOG Z RPAREN D8 D5 D2 DOT",
        "F2 MODE Y LPAREN D7 D4 D1 D0",
        "F1 HOME X EQUALS PIPE EE STO APPS",
        "- - - - - - - ESC",
    ];
    // The guide has a second ENTER in row 6, column 1. TI's systems ignore both
    // together, so only one is in the table.
    const LARGE: [&str; 10] = [
        "DOWN RIGHT UP LEFT HAND SHIFT DIAMOND SECOND",
        "D3 D2 D1 F8 W S Z -",
        "D6 D5 D4 F3 E D X -",
        "D9 D8 D7 F7 R F C STO",
        "COMMA RPAREN LPAREN F2 T G V SPACE",
        "TAN COS SIN F6 Y H B DIV",
        "P - LN F1 U J N POWER",
        "MUL APPS CLEAR F5 I K M EQUALS",
        "- ESC MODE ADD O L THETA BACKSPACE",
        "NEGATE DOT D0 F4 Q A ENTER SUB",
    ];

    #[test]
    fn the_tables_match_the_hardware_guide() {
        for (model, matrix) in [
            (CalculatorModel::Ti89, &TI89[..]),
            (CalculatorModel::Ti89Ti, &TI89[..]),
            (CalculatorModel::Ti92Plus, &LARGE[..]),
            (CalculatorModel::TiV200, &LARGE[..]),
            (CalculatorModel::Ti92, &LARGE[..]),
        ] {
            for (name, key) in KeyMask::all().iter_names() {
                let mut expected = [0; 10];
                for (row, keys) in matrix.iter().enumerate() {
                    for (column, key) in keys.split(' ').enumerate() {
                        if key == name {
                            expected[row] |= 0x80 >> column;
                        }
                    }
                }
                assert_eq!(
                    key.to_keyboard_scan(model).rows(),
                    expected,
                    "{name} on {model}"
                );
            }
        }
    }

    #[test]
    fn a_key_is_one_switch() {
        for model in CalculatorModel::ALL {
            for (name, key) in KeyMask::all().iter_names() {
                let rows = key.to_keyboard_scan(model).rows();
                let switches: u32 = rows.iter().map(|row| row.count_ones()).sum();
                assert!(switches <= 1, "{name} on {model}");
            }
        }
    }
}
