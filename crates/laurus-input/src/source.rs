use std::fmt;

use laurus_platform::{Button, Key, PadButton, PadPart, PenButton, PenEnd, Side, Way};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    Key(Key),
    Button { code: u32 },
    WheelUp,
    WheelDown,
    Pad(PadButton),
    Stick { side: Side, way: Way },
    Trigger(Side),
    Together { held: Single, struck: Single },
    Pen(PenPart),
    TabletButton { number: u32 },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PenPart {
    End(PenEnd),
    Button(PenButton),
    Pressure,
    Tilt(Way),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Single {
    Key(Key),
    Button { code: u32 },
    WheelUp,
    WheelDown,
    Pad(PadButton),
    Trigger(Side),
}

const TOGETHER: char = '+';
const OTHER_BUTTON: &str = "Mouse";
const TABLET_BUTTON: &str = "TabletButton";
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

const OF_A_PEN: [(&str, PenPart); 10] = [
    ("PenTip", PenPart::End(PenEnd::Tip)),
    ("PenEraser", PenPart::End(PenEnd::Eraser)),
    ("PenLower", PenPart::Button(PenButton::Lower)),
    ("PenUpper", PenPart::Button(PenButton::Upper)),
    ("PenThird", PenPart::Button(PenButton::Third)),
    ("PenPressure", PenPart::Pressure),
    ("PenTiltLeft", PenPart::Tilt(Way::Left)),
    ("PenTiltRight", PenPart::Tilt(Way::Right)),
    ("PenTiltDown", PenPart::Tilt(Way::Down)),
    ("PenTiltUp", PenPart::Tilt(Way::Up)),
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

impl From<Single> for Source {
    fn from(single: Single) -> Self {
        match single {
            Single::Key(key) => Self::Key(key),
            Single::Button { code } => Self::Button { code },
            Single::WheelUp => Self::WheelUp,
            Single::WheelDown => Self::WheelDown,
            Single::Pad(button) => Self::Pad(button),
            Single::Trigger(side) => Self::Trigger(side),
        }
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

impl From<PenPart> for Source {
    fn from(part: PenPart) -> Self {
        Self::Pen(part)
    }
}

impl Source {
    pub const fn on_a_pad(self) -> Option<PadPart> {
        match self {
            Self::Pad(button) => Some(PadPart::Button(button)),
            Self::Stick { side, way } => Some(PadPart::Stick { side, way }),
            Self::Trigger(side) => Some(PadPart::Trigger(side)),

            Self::Key(_)
            | Self::Button { .. }
            | Self::WheelUp
            | Self::WheelDown
            | Self::Pen(_)
            | Self::TabletButton { .. }
            | Self::Together { .. } => None,
        }
    }

    const fn single(self) -> Option<Single> {
        match self {
            Self::Key(key) => Some(Single::Key(key)),
            Self::Button { code } => Some(Single::Button { code }),
            Self::WheelUp => Some(Single::WheelUp),
            Self::WheelDown => Some(Single::WheelDown),
            Self::Pad(button) => Some(Single::Pad(button)),
            Self::Trigger(side) => Some(Single::Trigger(side)),
            Self::Stick { .. }
            | Self::Pen(_)
            | Self::TabletButton { .. }
            | Self::Together { .. } => None,
        }
    }

    pub fn is_a_turn_of_the_wheel(self) -> bool {
        matches!(
            self.struck_last().unwrap_or(self),
            Self::WheelUp | Self::WheelDown
        )
    }

    pub const fn may_be_held(self) -> bool {
        matches!(
            self,
            Self::Key(_) | Self::Button { .. } | Self::Pad(_) | Self::Trigger(_)
        )
    }

    pub fn held_with(self, struck: Self) -> Option<Self> {
        if self == struck || !self.may_be_held() {
            return None;
        }

        Some(Self::Together {
            held: self.single()?,
            struck: struck.single()?,
        })
    }

    pub fn parts(self) -> impl Iterator<Item = Self> {
        let (held, struck) = match self {
            Self::Together { held, struck } => (Some(held.into()), struck.into()),
            single => (None, single),
        };

        held.into_iter().chain([struck])
    }

    pub fn struck_last(self) -> Option<Self> {
        match self {
            Self::Together { struck, .. } => Some(struck.into()),
            _ => None,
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

    pub const fn four_ways_a_pen_tilts() -> [Self; 4] {
        [
            Self::Pen(PenPart::Tilt(Way::Left)),
            Self::Pen(PenPart::Tilt(Way::Right)),
            Self::Pen(PenPart::Tilt(Way::Down)),
            Self::Pen(PenPart::Tilt(Way::Up)),
        ]
    }

    pub const fn gives_by_how_much(self) -> bool {
        matches!(
            self,
            Self::Stick { .. } | Self::Trigger(_) | Self::Pen(PenPart::Pressure | PenPart::Tilt(_))
        )
    }

    pub fn named(name: &str) -> Option<Self> {
        if let Some((held, struck)) = name.split_once(TOGETHER) {
            return Self::named(held)?.held_with(Self::named(struck)?);
        }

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

        let tablet_button = || {
            let number = name.strip_prefix(TABLET_BUTTON)?.parse().ok()?;

            Some(Self::TabletButton { number })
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
                .or_else(|| {
                    OF_A_PEN
                        .iter()
                        .find(|(known, _)| *known == name)
                        .map(|(_, part)| Self::Pen(*part))
                })
                .or_else(tablet_button)
                .or_else(|| Key::named(name).map(Self::from)),
        }
    }
}

impl fmt::Display for Source {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Key(key) => key.fmt(formatter),
            Self::Together { held, struck } => write!(
                formatter,
                "{}{TOGETHER}{}",
                Self::from(*held),
                Self::from(*struck)
            ),

            Self::WheelUp => formatter.write_str(WHEEL_UP),
            Self::WheelDown => formatter.write_str(WHEEL_DOWN),

            on_a_pad @ (Self::Pad(_) | Self::Stick { .. } | Self::Trigger(_)) => ON_A_PAD
                .iter()
                .find(|(_, source)| source == on_a_pad)
                .map_or(Ok(()), |(name, _)| formatter.write_str(name)),

            Self::Pen(part) => OF_A_PEN
                .iter()
                .find(|(_, known)| known == part)
                .map_or(Ok(()), |(name, _)| formatter.write_str(name)),

            Self::TabletButton { number } => write!(formatter, "{TABLET_BUTTON}{number}"),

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

    use super::{OF_A_PEN, ON_A_PAD, Source};

    #[test]
    fn two_together_are_named_by_both_and_by_no_more_than_two() {
        let saves = Source::from(Key::ControlLeft).held_with(Key::KeyS.into());

        assert_eq!(saves.expect("both").to_string(), "ControlLeft+KeyS");
        assert_eq!(Source::named("ControlLeft+KeyS"), saves);
        assert!(Source::named("AltLeft+WheelUp").is_some());
        assert!(Source::named("PadLeftTrigger+PadSouth").is_some());

        for nothing in [
            "ControlLeft+",
            "+KeyS",
            "KeyS+KeyS",
            "WheelUp+KeyS",
            "ControlLeft+PadLeftStickUp",
            "ControlLeft+ShiftLeft+KeyS",
        ] {
            assert_eq!(Source::named(nothing), None, "{nothing}");
        }
    }

    #[test]
    fn every_source_is_found_again_by_the_name_it_is_written_with() {
        let sources = [
            Source::from(Key::Space),
            Source::from(Button::Left),
            Source::from(Button::Forward),
            Source::from(Button::Other { code: 7 }),
            Source::WheelUp,
            Source::WheelDown,
            Source::TabletButton { number: 3 },
        ];

        for source in sources
            .into_iter()
            .chain(ON_A_PAD.map(|(_, source)| source))
            .chain(OF_A_PEN.map(|(_, part)| part.into()))
        {
            assert_eq!(Source::named(&source.to_string()), Some(source));
        }

        assert_eq!(Source::named("MouseLoft"), None);
        assert_eq!(Source::named(""), None);
        assert_eq!(Source::named("TabletButton"), None);
    }
}
