//! Which key of the calculator each key of the computer is.

use egui::{Event, Key};
use std::time::Duration;
use ti_emu_m68k::{CalculatorModel, KeyMask};

/// The clocks to run in this time.
///
/// After a pause, such as when the window was moved, it does not catch up.
pub fn clocks_for(elapsed: Duration, model: CalculatorModel) -> u64 {
    let micros = elapsed.min(Duration::from_millis(100)).as_micros() as u64;
    micros * model.clocks_per_second() / 1_000_000
}

/// The key for a typed character.
///
/// Characters come from text, since `*` or `(` are on different keys of
/// different keyboards.
pub fn key_of_char(character: char) -> Option<KeyMask> {
    let name = character.to_ascii_uppercase();
    Some(match name {
        '+' => KeyMask::ADD,
        '-' => KeyMask::SUB,
        '*' => KeyMask::MUL,
        '/' => KeyMask::DIV,
        '^' => KeyMask::POWER,
        '=' => KeyMask::EQUALS,
        '(' => KeyMask::LPAREN,
        ')' => KeyMask::RPAREN,
        ',' => KeyMask::COMMA,
        '.' => KeyMask::DOT,
        '|' => KeyMask::PIPE,
        '~' | '_' => KeyMask::NEGATE,
        ' ' => KeyMask::SPACE,
        '0'..='9' => KeyMask::from_name(&format!("D{name}"))?,
        'A'..='Z' => KeyMask::from_name(&name.to_string())?,
        _ => return None,
    })
}

/// The keys for the characters typed in a frame.
///
/// A held key repeats faster than the calculator can follow, so it counts once.
pub fn typed_keys(events: &[Event]) -> impl Iterator<Item = KeyMask> + '_ {
    let mut repeats = false;
    let texts = events.iter().filter_map(move |event| match event {
        Event::Key { repeat, .. } => {
            repeats = *repeat;
            None
        }
        Event::Text(text) if !repeats => Some(text),
        _ => None,
    });
    texts.flat_map(|text| text.chars().filter_map(key_of_char))
}

/// The key for a key that types nothing.
pub fn key_of_key(key: Key) -> Option<KeyMask> {
    Some(match key {
        Key::Enter => KeyMask::ENTER,
        Key::Escape => KeyMask::ESC,
        Key::Backspace => KeyMask::BACKSPACE,
        Key::Delete => KeyMask::CLEAR,
        Key::Home => KeyMask::HOME,
        Key::End => KeyMask::ON,
        Key::PageUp => KeyMask::SECOND,
        Key::PageDown => KeyMask::DIAMOND,
        Key::Insert => KeyMask::ALPHA,
        Key::ArrowUp => KeyMask::UP,
        Key::ArrowDown => KeyMask::DOWN,
        Key::ArrowLeft => KeyMask::LEFT,
        Key::ArrowRight => KeyMask::RIGHT,
        Key::F1 => KeyMask::F1,
        Key::F2 => KeyMask::F2,
        Key::F3 => KeyMask::F3,
        Key::F4 => KeyMask::F4,
        Key::F5 => KeyMask::F5,
        Key::F6 => KeyMask::F6,
        Key::F7 => KeyMask::F7,
        Key::F8 => KeyMask::F8,
        Key::F9 => KeyMask::APPS,
        Key::F10 => KeyMask::MODE,
        _ => return None,
    })
}

type Row = &'static [(&'static str, KeyMask)];

/// The rows of buttons for a model.
pub fn buttons(model: CalculatorModel) -> &'static [Row] {
    match model {
        CalculatorModel::Ti89 | CalculatorModel::Ti89Ti => SMALL,
        _ => LARGE,
    }
}

const SMALL: &[Row] = &[
    &[
        ("F1", KeyMask::F1),
        ("F2", KeyMask::F2),
        ("F3", KeyMask::F3),
        ("F4", KeyMask::F4),
        ("F5", KeyMask::F5),
    ],
    &[
        ("2nd", KeyMask::SECOND),
        ("Shift", KeyMask::SHIFT),
        ("Esc", KeyMask::ESC),
        ("Up", KeyMask::UP),
        ("Down", KeyMask::DOWN),
    ],
    &[
        ("Diam", KeyMask::DIAMOND),
        ("Alpha", KeyMask::ALPHA),
        ("Apps", KeyMask::APPS),
        ("Left", KeyMask::LEFT),
        ("Right", KeyMask::RIGHT),
    ],
    &[
        ("Home", KeyMask::HOME),
        ("Mode", KeyMask::MODE),
        ("Cat", KeyMask::CATALOG),
        ("Bksp", KeyMask::BACKSPACE),
        ("Clear", KeyMask::CLEAR),
    ],
    &[
        ("X", KeyMask::X),
        ("Y", KeyMask::Y),
        ("Z", KeyMask::Z),
        ("T", KeyMask::T),
        ("^", KeyMask::POWER),
    ],
    &[
        ("=", KeyMask::EQUALS),
        ("(", KeyMask::LPAREN),
        (")", KeyMask::RPAREN),
        (",", KeyMask::COMMA),
        ("/", KeyMask::DIV),
    ],
    &[
        ("|", KeyMask::PIPE),
        ("7", KeyMask::D7),
        ("8", KeyMask::D8),
        ("9", KeyMask::D9),
        ("*", KeyMask::MUL),
    ],
    &[
        ("EE", KeyMask::EE),
        ("4", KeyMask::D4),
        ("5", KeyMask::D5),
        ("6", KeyMask::D6),
        ("-", KeyMask::SUB),
    ],
    &[
        ("Sto", KeyMask::STO),
        ("1", KeyMask::D1),
        ("2", KeyMask::D2),
        ("3", KeyMask::D3),
        ("+", KeyMask::ADD),
    ],
    &[
        ("On", KeyMask::ON),
        ("0", KeyMask::D0),
        (".", KeyMask::DOT),
        ("(-)", KeyMask::NEGATE),
        ("Enter", KeyMask::ENTER),
    ],
];

const LARGE: &[Row] = &[
    &[
        ("F1", KeyMask::F1),
        ("F2", KeyMask::F2),
        ("F3", KeyMask::F3),
        ("F4", KeyMask::F4),
        ("F5", KeyMask::F5),
        ("F6", KeyMask::F6),
        ("F7", KeyMask::F7),
        ("F8", KeyMask::F8),
    ],
    &[
        ("Q", KeyMask::Q),
        ("W", KeyMask::W),
        ("E", KeyMask::E),
        ("R", KeyMask::R),
        ("T", KeyMask::T),
        ("Y", KeyMask::Y),
        ("U", KeyMask::U),
        ("I", KeyMask::I),
        ("O", KeyMask::O),
        ("P", KeyMask::P),
    ],
    &[
        ("A", KeyMask::A),
        ("S", KeyMask::S),
        ("D", KeyMask::D),
        ("F", KeyMask::F),
        ("G", KeyMask::G),
        ("H", KeyMask::H),
        ("J", KeyMask::J),
        ("K", KeyMask::K),
        ("L", KeyMask::L),
        ("Theta", KeyMask::THETA),
    ],
    &[
        ("Z", KeyMask::Z),
        ("X", KeyMask::X),
        ("C", KeyMask::C),
        ("V", KeyMask::V),
        ("B", KeyMask::B),
        ("N", KeyMask::N),
        ("M", KeyMask::M),
        ("=", KeyMask::EQUALS),
        ("Space", KeyMask::SPACE),
        ("Sto", KeyMask::STO),
    ],
    &[
        ("2nd", KeyMask::SECOND),
        ("Diam", KeyMask::DIAMOND),
        ("Shift", KeyMask::SHIFT),
        ("Hand", KeyMask::HAND),
        ("Left", KeyMask::LEFT),
        ("Up", KeyMask::UP),
        ("Down", KeyMask::DOWN),
        ("Right", KeyMask::RIGHT),
    ],
    &[
        ("On", KeyMask::ON),
        ("Esc", KeyMask::ESC),
        ("Apps", KeyMask::APPS),
        ("Mode", KeyMask::MODE),
        ("Clear", KeyMask::CLEAR),
        ("Bksp", KeyMask::BACKSPACE),
    ],
    &[
        ("Ln", KeyMask::LN),
        ("Sin", KeyMask::SIN),
        ("Cos", KeyMask::COS),
        ("Tan", KeyMask::TAN),
        ("^", KeyMask::POWER),
        ("/", KeyMask::DIV),
    ],
    &[
        ("(", KeyMask::LPAREN),
        ("7", KeyMask::D7),
        ("8", KeyMask::D8),
        ("9", KeyMask::D9),
        ("*", KeyMask::MUL),
    ],
    &[
        (")", KeyMask::RPAREN),
        ("4", KeyMask::D4),
        ("5", KeyMask::D5),
        ("6", KeyMask::D6),
        ("-", KeyMask::SUB),
    ],
    &[
        (",", KeyMask::COMMA),
        ("1", KeyMask::D1),
        ("2", KeyMask::D2),
        ("3", KeyMask::D3),
        ("+", KeyMask::ADD),
    ],
    &[
        ("0", KeyMask::D0),
        (".", KeyMask::DOT),
        ("(-)", KeyMask::NEGATE),
        ("Enter", KeyMask::ENTER),
    ],
];

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn a_frame_runs_real_time_but_never_a_burst() {
        let clocks =
            |model| [0, 16, 100, 5_000].map(|ms| clocks_for(Duration::from_millis(ms), model));
        assert_eq!(
            clocks(CalculatorModel::Ti89),
            [0, 192_000, 1_200_000, 1_200_000]
        );
        assert_eq!(
            clocks(CalculatorModel::Ti92),
            [0, 160_000, 1_000_000, 1_000_000]
        );
    }

    #[test]
    fn the_computer_keyboard_types_a_calculation() {
        let typed: Vec<_> = "1+x*(.".chars().filter_map(key_of_char).collect();
        assert_eq!(
            typed,
            [
                KeyMask::D1,
                KeyMask::ADD,
                KeyMask::X,
                KeyMask::MUL,
                KeyMask::LPAREN,
                KeyMask::DOT
            ]
        );
        assert_eq!(key_of_char('é'), None);
        assert_eq!(key_of_key(Key::Enter), Some(KeyMask::ENTER));
        assert_eq!(key_of_key(Key::Escape), Some(KeyMask::ESC));
        assert_eq!(key_of_key(Key::Backspace), Some(KeyMask::BACKSPACE));
        assert_eq!(key_of_key(Key::ArrowUp), Some(KeyMask::UP));
        assert_eq!(key_of_key(Key::F1), Some(KeyMask::F1));
        assert_eq!(key_of_key(Key::End), Some(KeyMask::ON));
        // These also arrive as text, and must not count twice.
        assert_eq!([Key::Num8, Key::Plus, Key::X].map(key_of_key), [None; 3]);
    }

    #[test]
    fn every_key_has_one_button() {
        for (model, count) in [
            (CalculatorModel::Ti89Ti, 50),
            (CalculatorModel::TiV200, 77),
            (CalculatorModel::Ti92, 77),
        ] {
            let keys: Vec<_> = buttons(model).iter().flat_map(|row| row.iter()).collect();
            let different: HashSet<_> = keys.iter().map(|(_, key)| *key).collect();
            assert_eq!((keys.len(), different.len()), (count, count), "{model}");
        }
    }

    #[test]
    fn a_held_character_is_typed_once() {
        let key = |repeat| Event::Key {
            key: Key::Num1,
            physical_key: None,
            pressed: true,
            repeat,
            modifiers: egui::Modifiers::NONE,
        };
        let text = || Event::Text("1".into());
        let typed = |events: &[Event]| typed_keys(events).collect::<Vec<_>>();
        assert_eq!(typed(&[key(false), text()]), [KeyMask::D1]);
        assert_eq!(typed(&[key(true), text(), key(true), text()]), []);
        assert_eq!(
            typed(&[key(true), text(), key(false), text()]),
            [KeyMask::D1]
        );
        assert_eq!(
            typed(&[Event::Text("12".into())]),
            [KeyMask::D1, KeyMask::D2]
        );
    }
}
