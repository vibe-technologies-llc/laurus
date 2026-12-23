use std::{collections::BTreeMap, sync::Arc};

use crate::key::Key;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Writes {
    pub alone: char,
    pub with_shift: Option<char>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Caps(Arc<BTreeMap<Key, char>>);

impl Writes {
    fn on_a_cap(self) -> Option<char> {
        let is_seen = !self.alone.is_control() && !self.alone.is_whitespace();
        let its_capital = self
            .with_shift
            .filter(|shifted| self.alone.is_lowercase() && shifted.is_uppercase());

        is_seen.then(|| its_capital.unwrap_or(self.alone))
    }
}

impl Caps {
    pub fn of_a_board_that(writes: impl Fn(Key) -> Option<Writes>) -> Self {
        let written = Key::all()
            .filter(|key| !key.is_on_the_numpad())
            .filter_map(|key| Some((key, writes(key)?.on_a_cap()?)))
            .collect();

        Self(Arc::new(written))
    }

    pub fn on(&self, key: Key) -> Option<char> {
        self.0.get(&key).copied()
    }

    pub fn are_unknown(&self) -> bool {
        self.0.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::{Caps, Writes};
    use crate::key::Key;

    fn on(writes: &[(Key, char, char)], key: Key) -> Option<char> {
        Caps::of_a_board_that(|asked| {
            writes
                .iter()
                .find(|(written, ..)| *written == asked)
                .map(|(_, alone, with_shift)| Writes {
                    alone: *alone,
                    with_shift: Some(*with_shift),
                })
        })
        .on(key)
    }

    #[test]
    fn a_cap_says_the_capital_the_board_itself_writes_and_else_what_its_key_writes_alone() {
        let turkish = [
            (Key::KeyI, 'ı', 'I'),
            (Key::Quote, 'i', 'İ'),
            (Key::Digit2, 'é', '2'),
            (Key::Minus, 'ß', '?'),
            (Key::Comma, ',', ';'),
        ];

        assert_eq!(on(&turkish, Key::KeyI), Some('I'));
        assert_eq!(on(&turkish, Key::Quote), Some('İ'));
        assert_eq!(on(&turkish, Key::Digit2), Some('é'));
        assert_eq!(on(&turkish, Key::Minus), Some('ß'));
        assert_eq!(on(&turkish, Key::Comma), Some(','));
        assert_eq!(on(&turkish, Key::KeyA), None);
    }

    #[test]
    fn what_writes_nothing_one_sees_or_what_another_key_writes_too_has_no_cap() {
        let board = [
            (Key::Space, ' ', '\u{a0}'),
            (Key::Enter, '\r', '\r'),
            (Key::Escape, '\u{1b}', '\u{1b}'),
            (Key::NumpadAdd, '+', '+'),
            (Key::Numpad7, '7', '7'),
        ];

        for (key, ..) in board {
            assert_eq!(on(&board, key), None, "{key}");
        }

        assert!(Caps::default().are_unknown());
    }
}
