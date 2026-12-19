use std::collections::BTreeMap;

use evdev::{AbsoluteAxisCode as Axis, KeyCode as Code};
use laurus_platform::{Lean, PadButton};

use crate::state::State;

const LEFT: usize = 0;
const RIGHT: usize = 1;
const MICROSOFT: u16 = 0x045e;
const VALVE: u16 = 0x28de;
const DRIVERS_THAT_NAME_BY_LETTER: [&str; 4] = ["xpad", "xpadneo", "microsoft", "steam"];
const NAMES_OF_AN_XBOX_PAD: [&str; 2] = ["xbox", "x-box"];

const PLACED: [(Code, PadButton); 13] = [
    (Code::BTN_SOUTH, PadButton::South),
    (Code::BTN_EAST, PadButton::East),
    (Code::BTN_TL, PadButton::LeftShoulder),
    (Code::BTN_TR, PadButton::RightShoulder),
    (Code::BTN_THUMBL, PadButton::LeftStick),
    (Code::BTN_THUMBR, PadButton::RightStick),
    (Code::BTN_SELECT, PadButton::Back),
    (Code::BTN_START, PadButton::Start),
    (Code::BTN_MODE, PadButton::Guide),
    (Code::BTN_DPAD_UP, PadButton::Up),
    (Code::BTN_DPAD_DOWN, PadButton::Down),
    (Code::BTN_DPAD_LEFT, PadButton::Left),
    (Code::BTN_DPAD_RIGHT, PadButton::Right),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Maker<'a> {
    pub vendor: u16,
    pub driver: &'a str,
    pub name: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reach {
    pub least: i32,
    pub most: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Part {
    StickAcross(usize),
    StickDown(usize),
    Trigger(usize),
    HatAcross,
    HatDown,
}

#[derive(Debug)]
pub struct Layout {
    names_by_letter: bool,
    axes: BTreeMap<u16, (Part, Reach)>,
}

impl Maker<'_> {
    fn names_by_letter(&self) -> bool {
        let name = self.name.to_ascii_lowercase();

        [MICROSOFT, VALVE].contains(&self.vendor)
            || DRIVERS_THAT_NAME_BY_LETTER.contains(&self.driver)
            || NAMES_OF_AN_XBOX_PAD.iter().any(|xbox| name.contains(xbox))
    }
}

impl Reach {
    fn share(self, value: i32) -> f32 {
        let whole = f64::from(self.most) - f64::from(self.least);

        if whole <= 0.0 {
            return 0.0;
        }

        ((f64::from(value) - f64::from(self.least)) / whole).clamp(0.0, 1.0) as f32
    }

    pub fn off_the_middle(self, value: i32) -> f32 {
        if self.most <= self.least {
            return 0.0;
        }

        let steps = f64::from(self.most) - f64::from(self.least);
        let off_the_middle = 2.0 * (f64::from(value) - f64::from(self.least)) - steps;

        let is_one_of_two_middles = off_the_middle.abs() <= 1.0 && steps > 2.0;

        if is_one_of_two_middles {
            0.0
        } else {
            (off_the_middle / steps).clamp(-1.0, 1.0) as f32
        }
    }
}

impl Layout {
    pub fn of(maker: Maker<'_>, reaches: &BTreeMap<u16, Reach>) -> Self {
        let has = |axis: Axis| reaches.contains_key(&axis.0);
        let has_a_right_stick = has(Axis::ABS_RX) && has(Axis::ABS_RY);

        let (looks_across, looks_down) = if has_a_right_stick {
            (Axis::ABS_RX, Axis::ABS_RY)
        } else {
            (Axis::ABS_Z, Axis::ABS_RZ)
        };

        let mut parts = vec![
            (Axis::ABS_X, Part::StickAcross(LEFT)),
            (Axis::ABS_Y, Part::StickDown(LEFT)),
            (looks_across, Part::StickAcross(RIGHT)),
            (looks_down, Part::StickDown(RIGHT)),
            (Axis::ABS_BRAKE, Part::Trigger(LEFT)),
            (Axis::ABS_GAS, Part::Trigger(RIGHT)),
            (Axis::ABS_HAT2Y, Part::Trigger(LEFT)),
            (Axis::ABS_HAT2X, Part::Trigger(RIGHT)),
            (Axis::ABS_HAT0X, Part::HatAcross),
            (Axis::ABS_HAT0Y, Part::HatDown),
        ];

        if has_a_right_stick {
            parts.push((Axis::ABS_Z, Part::Trigger(LEFT)));
            parts.push((Axis::ABS_RZ, Part::Trigger(RIGHT)));
        }

        Self {
            names_by_letter: maker.names_by_letter(),
            axes: parts
                .into_iter()
                .filter_map(|(axis, part)| Some((axis.0, (part, *reaches.get(&axis.0)?))))
                .collect(),
        }
    }

    fn button(&self, code: u16) -> Option<PadButton> {
        let (north, west) = if self.names_by_letter {
            (Code::BTN_WEST, Code::BTN_NORTH)
        } else {
            (Code::BTN_NORTH, Code::BTN_WEST)
        };

        PLACED
            .iter()
            .chain(&[(north, PadButton::North), (west, PadButton::West)])
            .find(|(placed, _)| placed.0 == code)
            .map(|(_, button)| *button)
    }

    fn has_a_trigger_that_gives(&self, side: usize) -> bool {
        self.axes
            .values()
            .any(|(part, _)| *part == Part::Trigger(side))
    }

    pub fn press(&self, code: u16, is_down: bool, state: &mut State) {
        let trigger = [(Code::BTN_TL2, LEFT), (Code::BTN_TR2, RIGHT)]
            .into_iter()
            .find(|(placed, _)| placed.0 == code);

        if let Some((_, side)) = trigger {
            if !self.has_a_trigger_that_gives(side) {
                state.triggers[side] = f32::from(u8::from(is_down));
            }
        } else if let Some(button) = self.button(code) {
            if is_down {
                state.held.insert(button);
            } else {
                state.held.remove(&button);
            }
        }
    }

    pub fn lean(&self, axis: u16, value: i32, state: &mut State) {
        let Some((part, reach)) = self.axes.get(&axis) else {
            return;
        };
        let mut hat = |less, more| {
            let leans = reach.off_the_middle(value);

            for (button, is_down) in [(less, leans < -0.5), (more, leans > 0.5)] {
                if is_down {
                    state.held.insert(button);
                } else {
                    state.held.remove(&button);
                }
            }
        };

        match *part {
            Part::HatAcross => hat(PadButton::Left, PadButton::Right),
            Part::HatDown => hat(PadButton::Up, PadButton::Down),
            Part::Trigger(side) => state.triggers[side] = reach.share(value),

            Part::StickAcross(side) => {
                state.sticks[side] = Lean {
                    right: reach.off_the_middle(value),
                    ..state.sticks[side]
                }
            }

            Part::StickDown(side) => {
                state.sticks[side] = Lean {
                    up: 0.0 - reach.off_the_middle(value),
                    ..state.sticks[side]
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use evdev::{AbsoluteAxisCode as Axis, KeyCode as Code};
    use laurus_platform::{Lean, PadButton};

    use super::{Layout, Maker, Reach};
    use crate::state::State;

    const A_BYTE: Reach = Reach {
        least: 0,
        most: 255,
    };
    const A_WORD: Reach = Reach {
        least: -32_768,
        most: 32_767,
    };
    const A_HAT: Reach = Reach { least: -1, most: 1 };

    fn laid(vendor: u16, driver: &str, axes: &[(Axis, Reach)]) -> Layout {
        Layout::of(
            Maker {
                vendor,
                driver,
                name: "A pad",
            },
            &axes.iter().map(|(axis, reach)| (axis.0, *reach)).collect(),
        )
    }

    fn of_an_xbox() -> Layout {
        laid(
            0x2dc8,
            "xpad",
            &[
                (Axis::ABS_X, A_WORD),
                (Axis::ABS_Y, A_WORD),
                (Axis::ABS_RX, A_WORD),
                (Axis::ABS_RY, A_WORD),
                (Axis::ABS_Z, A_BYTE),
                (Axis::ABS_RZ, A_BYTE),
                (Axis::ABS_HAT0X, A_HAT),
                (Axis::ABS_HAT0Y, A_HAT),
            ],
        )
    }

    fn pressed(layout: &Layout, code: Code) -> Vec<PadButton> {
        let mut state = State::default();

        layout.press(code.0, true, &mut state);

        state.held.into_iter().collect()
    }

    #[test]
    fn a_button_is_where_it_is_on_the_pad_whatever_the_driver_calls_it() {
        let of_a_playstation = laid(0x054c, "playstation", &[]);

        assert_eq!(pressed(&of_an_xbox(), Code::BTN_NORTH), [PadButton::West]);
        assert_eq!(pressed(&of_an_xbox(), Code::BTN_WEST), [PadButton::North]);
        assert_eq!(
            pressed(&of_a_playstation, Code::BTN_NORTH),
            [PadButton::North]
        );
        assert_eq!(
            pressed(&of_a_playstation, Code::BTN_SOUTH),
            [PadButton::South]
        );
        assert_eq!(pressed(&of_a_playstation, Code::KEY_A), []);
    }

    #[test]
    fn sticks_lean_up_and_right_and_rest_at_nothing() {
        let layout = of_an_xbox();
        let mut state = State::default();

        layout.lean(Axis::ABS_X.0, 32_767, &mut state);
        layout.lean(Axis::ABS_Y.0, -32_768, &mut state);
        layout.lean(Axis::ABS_RX.0, 0, &mut state);
        layout.lean(Axis::ABS_RY.0, -1, &mut state);

        assert_eq!(
            state.sticks[0],
            Lean {
                right: 1.0,
                up: 1.0
            }
        );
        assert_eq!(state.sticks[1], Lean::default());
    }

    #[test]
    fn a_trigger_gives_where_it_can_and_is_all_or_nothing_where_it_cannot() {
        let gives = of_an_xbox();
        let clicks = laid(0x057e, "nintendo", &[]);
        let mut given = State::default();
        let mut clicked = State::default();

        gives.lean(Axis::ABS_Z.0, 51, &mut given);
        gives.press(Code::BTN_TL2.0, true, &mut given);
        clicks.press(Code::BTN_TR2.0, true, &mut clicked);

        assert!((given.triggers[0] - 0.2).abs() < 1e-6);
        assert_eq!(clicked.triggers, [0.0, 1.0]);
    }

    #[test]
    fn a_pad_that_has_its_right_stick_elsewhere_still_has_one() {
        let layout = laid(
            0x045e,
            "hid-generic",
            &[
                (Axis::ABS_Z, A_WORD),
                (Axis::ABS_RZ, A_WORD),
                (Axis::ABS_GAS, A_BYTE),
            ],
        );
        let mut state = State::default();

        layout.lean(Axis::ABS_Z.0, -32_768, &mut state);
        layout.lean(Axis::ABS_GAS.0, 255, &mut state);

        assert_eq!(state.sticks[1].right, -1.0);
        assert_eq!(state.triggers, [0.0, 1.0]);
    }

    #[test]
    fn a_hat_is_four_buttons_of_which_two_at_most_are_down() {
        let layout = of_an_xbox();
        let mut state = State::default();

        layout.lean(Axis::ABS_HAT0X.0, 1, &mut state);
        layout.lean(Axis::ABS_HAT0Y.0, -1, &mut state);

        assert_eq!(state.held, [PadButton::Up, PadButton::Right].into());

        layout.lean(Axis::ABS_HAT0X.0, -1, &mut state);
        layout.lean(Axis::ABS_HAT0Y.0, 0, &mut state);

        assert_eq!(state.held, [PadButton::Left].into());
    }

    #[test]
    fn an_axis_that_reaches_nowhere_leans_nowhere() {
        let nowhere = Reach { least: 5, most: 5 };

        assert_eq!(nowhere.share(5), 0.0);
        assert_eq!(nowhere.off_the_middle(5), 0.0);
        assert_eq!(
            Reach {
                least: i32::MIN,
                most: i32::MAX
            }
            .off_the_middle(i32::MAX),
            1.0
        );
    }
}
