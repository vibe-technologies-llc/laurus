use std::fmt;

use laurus_platform::{Button, Key};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Key(Key),
    Button { code: u32 },
    WheelUp,
    WheelDown,
}

const OTHER_BUTTON: &str = "Mouse";
const WHEEL_UP: &str = "WheelUp";
const WHEEL_DOWN: &str = "WheelDown";
const NAMED_BUTTONS: [(&str, Button); 5] = [
    ("MouseLeft", Button::Left),
    ("MouseRight", Button::Right),
    ("MouseMiddle", Button::Middle),
    ("MouseBack", Button::Back),
    ("MouseForward", Button::Forward),
];

const fn number_of(button: Button) -> u32 {
    match button {
        Button::Left => 0,
        Button::Right => 1,
        Button::Middle => 2,
        Button::Back => 3,
        Button::Forward => 4,
        Button::Other { code } => code.saturating_add(NAMED_BUTTONS.len() as u32),
    }
}

impl From<Key> for Source {
    fn from(key: Key) -> Self {
        Self::Key(key)
    }
}

impl From<Button> for Source {
    fn from(button: Button) -> Self {
        Self::Button {
            code: number_of(button),
        }
    }
}

impl Source {
    pub fn named(name: &str) -> Option<Self> {
        let button = || {
            NAMED_BUTTONS
                .iter()
                .find(|(known, _)| *known == name)
                .map(|(_, button)| *button)
                .or_else(|| {
                    let code = name.strip_prefix(OTHER_BUTTON)?.parse().ok()?;

                    Some(Button::Other { code })
                })
        };

        match name {
            WHEEL_UP => Some(Self::WheelUp),
            WHEEL_DOWN => Some(Self::WheelDown),
            _ => button()
                .map(Self::from)
                .or_else(|| Key::named(name).map(Self::from)),
        }
    }
}

impl fmt::Display for Source {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(key) => key.fmt(formatter),
            Self::WheelUp => formatter.write_str(WHEEL_UP),
            Self::WheelDown => formatter.write_str(WHEEL_DOWN),

            Self::Button { code } => match NAMED_BUTTONS.get(*code as usize) {
                Some((name, _)) => formatter.write_str(name),
                None => write!(
                    formatter,
                    "{OTHER_BUTTON}{}",
                    code - NAMED_BUTTONS.len() as u32
                ),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::{Button, Key};

    use super::Source;

    #[test]
    fn every_source_is_found_again_by_the_name_it_is_written_with() {
        let sources = [
            Source::from(Key::Space),
            Source::from(Button::Left),
            Source::from(Button::Forward),
            Source::from(Button::Other { code: 7 }),
            Source::WheelUp,
            Source::WheelDown,
        ];

        for source in sources {
            assert_eq!(Source::named(&source.to_string()), Some(source));
        }

        assert_eq!(Source::named("MouseLoft"), None);
        assert_eq!(Source::named(""), None);
    }
}
