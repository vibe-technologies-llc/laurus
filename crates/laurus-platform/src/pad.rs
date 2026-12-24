use std::{collections::BTreeMap, fmt, time::Duration};

use crate::event::Event;

pub const MOST_PADS: usize = 32;

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct PadId(pub u64);

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum PadButton {
    South,
    East,
    West,
    North,
    LeftShoulder,
    RightShoulder,
    LeftStick,
    RightStick,
    Back,
    Start,
    Guide,
    Up,
    Down,
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Side {
    Left,
    Right,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Lean {
    pub right: f32,
    pub up: f32,
}

impl Lean {
    pub fn length(self) -> f32 {
        self.right.hypot(self.up)
    }
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Way {
    Left,
    Right,
    Down,
    Up,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum PadPart {
    Button(PadButton),
    Stick { side: Side, way: Way },
    Trigger(Side),
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Toward {
    Less,
    More,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Wire {
    Button { number: u16 },
    Axis { number: u16, toward: Toward },
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct PadModel {
    pub vendor: u16,
    pub product: u16,
    pub version: u16,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WiredPad {
    pub model: PadModel,
    pub name: String,
    pub is_known: bool,
}

pub type Wiring = BTreeMap<PadPart, Wire>;

pub type Wirings = BTreeMap<PadModel, Wiring>;

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rumble {
    pub low: f32,
    pub high: f32,
    pub lasts: Duration,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Motion {
    pub radians_a_second: [f32; 3],
    pub gravity: [f32; 3],
    pub lasts: Duration,
}

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub struct PadLight([u8; 3]);

pub trait Gamepads {
    fn pump(&mut self, is_listened_to: bool, events: &mut Vec<Event>);

    fn there(&self) -> &[PadId];

    fn rumble(&mut self, pad: PadId, rumble: Rumble);

    fn feel_motion(&mut self, is_wanted: bool);

    fn light(&mut self, pad: PadId, light: Option<PadLight>);

    fn wired(&self) -> &[WiredPad];

    fn are_wired_as(&mut self, wirings: Wirings);
}

const BUTTON: &str = "button";
const AXIS: &str = "axis";
const LESS: &str = "less";
const MORE: &str = "more";

impl Side {
    pub const fn index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }
}

impl Toward {
    #[must_use]
    pub const fn opposite(self) -> Self {
        match self {
            Self::Less => Self::More,
            Self::More => Self::Less,
        }
    }
}

impl Wire {
    pub fn named(name: &str) -> Option<Self> {
        let mut words = name.split_whitespace();

        let kind = words.next()?;
        let number = words.next()?.parse().ok()?;
        let toward = words.next();

        if words.next().is_some() {
            return None;
        }

        match (kind, toward) {
            (BUTTON, None) => Some(Self::Button { number }),

            (AXIS, Some(LESS)) => Some(Self::Axis {
                number,
                toward: Toward::Less,
            }),

            (AXIS, Some(MORE)) => Some(Self::Axis {
                number,
                toward: Toward::More,
            }),

            _ => None,
        }
    }
}

impl fmt::Display for Wire {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Button { number } => write!(formatter, "{BUTTON} {number}"),

            Self::Axis { number, toward } => {
                let toward = match toward {
                    Toward::Less => LESS,
                    Toward::More => MORE,
                };

                write!(formatter, "{AXIS} {number} {toward}")
            }
        }
    }
}

impl PadModel {
    pub fn named(name: &str) -> Option<Self> {
        let mut numbers = name.split(':').map(|number| {
            (number.len() == 4)
                .then(|| u16::from_str_radix(number, 16).ok())
                .flatten()
        });

        let model = Self {
            vendor: numbers.next()??,
            product: numbers.next()??,
            version: numbers.next()??,
        };

        numbers.next().is_none().then_some(model)
    }
}

impl fmt::Display for PadModel {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            formatter,
            "{:04x}:{:04x}:{:04x}",
            self.vendor, self.product, self.version
        )
    }
}

impl Rumble {
    pub const NOTHING: Self = Self {
        low: 0.0,
        high: 0.0,
        lasts: Duration::ZERO,
    };
    pub const LONGEST: Duration = Duration::from_secs(30);

    pub fn new(low: f32, high: f32, seconds: f32) -> Self {
        let within = |given: f32, most: f32| {
            if given.is_finite() {
                given.clamp(0.0, most)
            } else {
                0.0
            }
        };

        Self {
            low: within(low, 1.0),
            high: within(high, 1.0),
            lasts: Duration::from_secs_f32(within(seconds, Self::LONGEST.as_secs_f32())),
        }
    }

    pub const fn is_nothing(self) -> bool {
        (self.low <= 0.0 && self.high <= 0.0) || self.lasts.is_zero()
    }
}

impl Motion {
    pub const LONGEST: Duration = Duration::from_millis(100);
}

impl PadLight {
    pub fn of(red_green_blue: [f32; 3]) -> Self {
        Self(red_green_blue.map(|part| {
            let part = if part.is_finite() { part } else { 0.0 };

            (part.clamp(0.0, 1.0) * f32::from(u8::MAX)).round() as u8
        }))
    }

    pub const fn red_green_blue(self) -> [u8; 3] {
        self.0
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;

    use super::{PadLight, PadModel, Rumble, Toward, Wire};

    #[test]
    fn a_light_is_held_to_what_a_lamp_can_do() {
        let light = PadLight::of([2.0, 0.5, f32::NAN]);

        assert_eq!(light.red_green_blue(), [255, 128, 0]);
        assert_eq!(PadLight::of([-1.0, f32::INFINITY, 1.0]).0, [0, 0, 255]);
    }

    #[test]
    fn a_wire_and_a_model_are_found_again_by_what_they_are_written_as() {
        let model = PadModel {
            vendor: 0x0810,
            product: 0xe501,
            version: 0x0110,
        };

        assert_eq!(model.to_string(), "0810:e501:0110");
        assert_eq!(PadModel::named(&model.to_string()), Some(model));

        for wire in [
            Wire::Button { number: 289 },
            Wire::Axis {
                number: 5,
                toward: Toward::Less,
            },
            Wire::Axis {
                number: 0,
                toward: Toward::More,
            },
        ] {
            assert_eq!(Wire::named(&wire.to_string()), Some(wire));
        }

        for wrong in [
            "",
            "button",
            "button 289 more",
            "button 70000",
            "axis 1",
            "axis 1 up",
            "axis 1 less less",
        ] {
            assert_eq!(Wire::named(wrong), None, "{wrong}");
        }

        for wrong in ["", "0810:e501", "0810:e501:0110:1", "810:e501:0110", "x"] {
            assert_eq!(PadModel::named(wrong), None, "{wrong}");
        }
    }

    #[test]
    fn a_rumble_is_held_to_what_a_motor_can_do_and_to_half_a_minute() {
        let much = Rumble::new(4.0, -1.0, 1e9);

        assert_eq!((much.low, much.high), (1.0, 0.0));
        assert_eq!(much.lasts, Rumble::LONGEST);
        assert!(!much.is_nothing());

        assert!(Rumble::new(f32::NAN, f32::INFINITY, 1.0).is_nothing());
        assert!(Rumble::new(1.0, 1.0, f32::NAN).is_nothing());
        assert!(Rumble::new(0.0, 0.0, 1.0).is_nothing());
        assert_eq!(
            Rumble::new(0.5, 0.0, 0.25).lasts,
            Duration::from_millis(250)
        );
    }
}
