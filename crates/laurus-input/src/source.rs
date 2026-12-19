use std::fmt;

use laurus_platform::{Button, Key, PadButton, PadPart, Side, Way};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Key(Key),
    Button { code: u32 },
    WheelUp,
    WheelDown,
    Pad(PadButton),
    Stick { side: Side, way: Way },
    Trigger(Side),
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

const ON_A_PAD: [(&str, Source); 25] = [
    ("PadSouth", Source::Pad(PadButton::South)),
    ("PadEast", Source::Pad(PadButton::East)),
    ("PadWest", Source::Pad(PadButton::West)),
    ("PadNorth", Source::Pad(PadButton::North)),
    ("PadLeftShoulder", Source::Pad(PadButton::LeftShoulder)),
    ("PadRightShoulder", Source::Pad(PadButton::RightShoulder)),
    ("PadLeftStick", Source::Pad(PadButton::LeftStick)),
    ("PadRightStick", Source::Pad(PadButton::RightStick)),
    ("PadBack", Source::Pad(PadButton::Back)),
    ("PadStart", Source::Pad(PadButton::Start)),
    ("PadGuide", Source::Pad(PadButton::Guide)),
    ("PadUp", Source::Pad(PadButton::Up)),
    ("PadDown", Source::Pad(PadButton::Down)),
    ("PadLeft", Source::Pad(PadButton::Left)),
    ("PadRight", Source::Pad(PadButton::Right)),
    ("PadLeftTrigger", Source::Trigger(Side::Left)),
    ("PadRightTrigger", Source::Trigger(Side::Right)),
    ("PadLeftStickLeft", stick(Side::Left, Way::Left)),
    ("PadLeftStickRight", stick(Side::Left, Way::Right)),
    ("PadLeftStickDown", stick(Side::Left, Way::Down)),
    ("PadLeftStickUp", stick(Side::Left, Way::Up)),
    ("PadRightStickLeft", stick(Side::Right, Way::Left)),
    ("PadRightStickRight", stick(Side::Right, Way::Right)),
    ("PadRightStickDown", stick(Side::Right, Way::Down)),
    ("PadRightStickUp", stick(Side::Right, Way::Up)),
];

const fn stick(side: Side, way: Way) -> Source {
    Source::Stick { side, way }
}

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

impl From<PadButton> for Source {
    fn from(button: PadButton) -> Self {
        Self::Pad(button)
    }
}

impl From<PadPart> for Source {
    fn from(part: PadPart) -> Self {
        match part {
            PadPart::Button(button) => Self::Pad(button),
            PadPart::Stick { side, way } => Self::Stick { side, way },
            PadPart::Trigger(side) => Self::Trigger(side),
        }
    }
}

impl Source {
    pub const fn on_a_pad(self) -> Option<PadPart> {
        match self {
            Self::Pad(button) => Some(PadPart::Button(button)),
            Self::Stick { side, way } => Some(PadPart::Stick { side, way }),
            Self::Trigger(side) => Some(PadPart::Trigger(side)),
            Self::Key(_) | Self::Button { .. } | Self::WheelUp | Self::WheelDown => None,
        }
    }

    pub const fn four_ways_of(side: Side) -> [Self; 4] {
        [
            stick(side, Way::Left),
            stick(side, Way::Right),
            stick(side, Way::Down),
            stick(side, Way::Up),
        ]
    }

    pub const fn gives_by_how_much(self) -> bool {
        matches!(self, Self::Stick { .. } | Self::Trigger(_))
    }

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
                .or_else(|| {
                    ON_A_PAD
                        .iter()
                        .find(|(known, _)| *known == name)
                        .map(|(_, source)| *source)
                })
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

            on_a_pad @ (Self::Pad(_) | Self::Stick { .. } | Self::Trigger(_)) => ON_A_PAD
                .iter()
                .find(|(_, source)| source == on_a_pad)
                .map_or(Ok(()), |(name, _)| formatter.write_str(name)),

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

    use super::{ON_A_PAD, Source};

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

        for source in sources
            .into_iter()
            .chain(ON_A_PAD.map(|(_, source)| source))
        {
            assert_eq!(Source::named(&source.to_string()), Some(source));
        }

        assert_eq!(Source::named("MouseLoft"), None);
        assert_eq!(Source::named(""), None);
    }
}
