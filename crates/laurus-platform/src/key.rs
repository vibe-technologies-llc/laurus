use std::fmt;

macro_rules! keys {
    ($($key:ident,)*) => {
        #[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
        pub enum Key {
            $($key,)*
            Unplaced { code: u32 },
        }

        const NAMED: &[(&str, Key)] = &[$((stringify!($key), Key::$key),)*];

        impl fmt::Display for Key {
            fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
                match self {
                    $(Self::$key => formatter.write_str(stringify!($key)),)*
                    Self::Unplaced { code } => write!(formatter, "{UNPLACED}{code}"),
                }
            }
        }
    };
}

const UNPLACED: &str = "Unplaced";

keys! {
    Backquote,
    Backslash,
    BracketLeft,
    BracketRight,
    Comma,
    Digit0,
    Digit1,
    Digit2,
    Digit3,
    Digit4,
    Digit5,
    Digit6,
    Digit7,
    Digit8,
    Digit9,
    Equal,
    IntlBackslash,
    IntlRo,
    IntlYen,
    KeyA,
    KeyB,
    KeyC,
    KeyD,
    KeyE,
    KeyF,
    KeyG,
    KeyH,
    KeyI,
    KeyJ,
    KeyK,
    KeyL,
    KeyM,
    KeyN,
    KeyO,
    KeyP,
    KeyQ,
    KeyR,
    KeyS,
    KeyT,
    KeyU,
    KeyV,
    KeyW,
    KeyX,
    KeyY,
    KeyZ,
    Minus,
    Period,
    Quote,
    Semicolon,
    Slash,
    AltLeft,
    AltRight,
    Backspace,
    CapsLock,
    ContextMenu,
    ControlLeft,
    ControlRight,
    Enter,
    SuperLeft,
    SuperRight,
    ShiftLeft,
    ShiftRight,
    Space,
    Tab,
    Delete,
    End,
    Home,
    Insert,
    PageDown,
    PageUp,
    ArrowDown,
    ArrowLeft,
    ArrowRight,
    ArrowUp,
    NumLock,
    Numpad0,
    Numpad1,
    Numpad2,
    Numpad3,
    Numpad4,
    Numpad5,
    Numpad6,
    Numpad7,
    Numpad8,
    Numpad9,
    NumpadAdd,
    NumpadComma,
    NumpadDecimal,
    NumpadDivide,
    NumpadEnter,
    NumpadEqual,
    NumpadMultiply,
    NumpadSubtract,
    Escape,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    F13,
    F14,
    F15,
    F16,
    F17,
    F18,
    F19,
    F20,
    F21,
    F22,
    F23,
    F24,
    PrintScreen,
    ScrollLock,
    Pause,
}

impl Key {
    pub fn all() -> impl Iterator<Item = Self> {
        NAMED.iter().map(|(_, key)| *key)
    }

    pub fn is_on_the_numpad(self) -> bool {
        (Self::Numpad0..=Self::NumpadSubtract).contains(&self)
    }

    pub fn named(name: &str) -> Option<Self> {
        NAMED
            .iter()
            .find(|(known, _)| *known == name)
            .map(|(_, key)| *key)
            .or_else(|| {
                let code = name.strip_prefix(UNPLACED)?.parse().ok()?;

                Some(Self::Unplaced { code })
            })
    }
}

#[cfg(test)]
mod tests {
    use super::{Key, NAMED};

    #[test]
    fn a_key_is_on_the_numpad_as_its_name_says() {
        for key in Key::all() {
            assert_eq!(
                key.is_on_the_numpad(),
                key.to_string().starts_with("Numpad"),
                "{key}"
            );
        }
    }

    #[test]
    fn every_key_is_found_again_by_the_name_it_is_written_with() {
        let unplaced = Key::Unplaced { code: 183 };

        assert!(
            NAMED
                .iter()
                .all(|(_, key)| Key::named(&key.to_string()) == Some(*key))
        );
        assert_eq!(Key::KeyW.to_string(), "KeyW");
        assert_eq!(Key::named(&unplaced.to_string()), Some(unplaced));
        assert_eq!(Key::named("Keyw"), None);
        assert_eq!(Key::named("Unplaced"), None);
    }
}
