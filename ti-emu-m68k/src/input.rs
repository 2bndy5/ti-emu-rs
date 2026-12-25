//! The keys, and where they are in the keyboard's matrix.

use crate::CalculatorModel;

/// The rows of the matrix, each from bit 7 to bit 0.
type Matrix = &'static [[KeyMask; 8]];

/// A byte for each row, in which a set bit is a key.
pub(crate) type Rows = [u8; 10];

mod key_mask {
    #![allow(missing_docs)]

    use bitflags::bitflags;

    bitflags! {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        /// A set of keys. The names are the labels on the calculators.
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

macro_rules! matrix {
    ($($($key:ident)*;)*) => { &[$([$(KeyMask::$key),*]),*] };
}

/// Section 6.3 of the hardware guide.
const TI89_KEYS: Matrix = matrix! {
    ALPHA DIAMOND SHIFT SECOND RIGHT DOWN LEFT UP;
    F5 CLEAR POWER DIV MUL SUB ADD ENTER;
    F4 BACKSPACE T COMMA D9 D6 D3 NEGATE;
    F3 CATALOG Z RPAREN D8 D5 D2 DOT;
    F2 MODE Y LPAREN D7 D4 D1 D0;
    F1 HOME X EQUALS PIPE EE STO APPS;
    NONE NONE NONE NONE NONE NONE NONE ESC;
};

/// The guide has a second ENTER in row 6, column 1. TI's systems ignore both
/// together, so only one is here.
const LARGE_KEYS: Matrix = matrix! {
    DOWN RIGHT UP LEFT HAND SHIFT DIAMOND SECOND;
    D3 D2 D1 F8 W S Z NONE;
    D6 D5 D4 F3 E D X NONE;
    D9 D8 D7 F7 R F C STO;
    COMMA RPAREN LPAREN F2 T G V SPACE;
    TAN COS SIN F6 Y H B DIV;
    P NONE LN F1 U J N POWER;
    MUL APPS CLEAR F5 I K M EQUALS;
    NONE ESC MODE ADD O L THETA BACKSPACE;
    NEGATE DOT D0 F4 Q A ENTER SUB;
};

impl KeyMask {
    /// A place in the matrix without a key.
    const NONE: Self = Self::empty();

    /// Which switches of a model's keyboard these keys close.
    pub(crate) fn matrix_rows(self, model: CalculatorModel) -> Rows {
        let matrix = match model {
            CalculatorModel::Ti89 | CalculatorModel::Ti89Ti => TI89_KEYS,
            CalculatorModel::Ti92 | CalculatorModel::Ti92Plus | CalculatorModel::TiV200 => {
                LARGE_KEYS
            }
        };
        let mut rows = [0; 10];
        for (row, keys) in rows.iter_mut().zip(matrix) {
            for key in keys {
                *row = *row << 1 | u8::from(self.intersects(*key));
            }
        }
        rows
    }
}

#[cfg(test)]
mod tests {
    use super::KeyMask;
    use crate::CalculatorModel;

    #[test]
    fn every_key_but_on_is_one_switch() {
        for model in CalculatorModel::ALL {
            let switches = |key: KeyMask| -> u32 {
                let rows = key.matrix_rows(model);
                rows.iter().map(|row| row.count_ones()).sum()
            };
            let expected = match model {
                CalculatorModel::Ti89 | CalculatorModel::Ti89Ti => 49,
                _ => 76,
            };
            let each: Vec<_> = KeyMask::all().iter().map(switches).collect();
            assert!(each.iter().all(|&count| count <= 1), "{model}");
            assert_eq!(each.iter().sum::<u32>(), expected, "{model}");
            assert_eq!(switches(KeyMask::ON), 0, "{model}");
        }
    }
}
