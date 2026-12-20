use std::collections::BTreeSet;

use crate::{
    event::{Event, Press},
    pad::{Lean, PadButton, PadId, Side},
};

const SIDES: [Side; 2] = [Side::Left, Side::Right];
const PLAYED_WITH_FROM: f32 = 0.5;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct PadState {
    pub held: BTreeSet<PadButton>,
    pub sticks: [Lean; 2],
    pub triggers: [f32; 2],
}

impl PadState {
    pub fn is_played_with(&self) -> bool {
        !self.held.is_empty()
            || self
                .sticks
                .iter()
                .map(|stick| stick.length())
                .chain(self.triggers)
                .any(|by| by > PLAYED_WITH_FROM)
    }

    pub fn hears(&mut self, event: &Event) {
        match *event {
            Event::PadButton {
                button,
                press: Press::Pressed,
                ..
            } => {
                self.held.insert(button);
            }

            Event::PadButton {
                button,
                press: Press::Released,
                ..
            } => {
                self.held.remove(&button);
            }

            Event::PadStick { side, to, .. } => self.sticks[side.index()] = to,
            Event::PadTrigger { side, to, .. } => self.triggers[side.index()] = to,
            _ => {}
        }
    }

    pub fn says_since(&self, before: &Self, pad: PadId, events: &mut Vec<Event>) {
        let buttons = |of: &Self, not_in: &Self, press| -> Vec<Event> {
            of.held
                .difference(&not_in.held)
                .map(|button| Event::PadButton {
                    pad,
                    button: *button,
                    press,
                })
                .collect()
        };

        events.extend(buttons(before, self, Press::Released));
        events.extend(buttons(self, before, Press::Pressed));

        for (index, side) in SIDES.into_iter().enumerate() {
            if self.sticks[index] != before.sticks[index] {
                events.push(Event::PadStick {
                    pad,
                    side,
                    to: self.sticks[index],
                });
            }

            if self.triggers[index] != before.triggers[index] {
                events.push(Event::PadTrigger {
                    pad,
                    side,
                    to: self.triggers[index],
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::PadState;
    use crate::{
        event::{Event, Press},
        pad::{Lean, PadButton, PadId, Side},
    };

    const PAD: PadId = PadId(7);

    fn holding(button: PadButton, right: f32) -> PadState {
        PadState {
            held: [button].into(),
            sticks: [Lean { right, up: 0.0 }, Lean::default()],
            ..PadState::default()
        }
    }

    #[test]
    fn a_pad_that_trembles_where_it_lies_is_not_played_with() {
        let drifts = PadState {
            sticks: [
                Lean {
                    right: 0.1,
                    up: 0.2,
                },
                Lean::default(),
            ],
            triggers: [0.05, 0.0],
            ..PadState::default()
        };
        let pulled = PadState {
            triggers: [0.0, 0.8],
            ..PadState::default()
        };

        assert!(!drifts.is_played_with());
        assert!(pulled.is_played_with());
        assert!(holding(PadButton::South, 0.0).is_played_with());
    }

    #[test]
    fn only_what_changed_is_said_and_what_was_let_go_is_said_first() {
        let before = holding(PadButton::South, 0.5);
        let after = holding(PadButton::East, 0.5);
        let mut events = Vec::new();

        after.says_since(&before, PAD, &mut events);

        assert_eq!(
            events,
            [
                Event::PadButton {
                    pad: PAD,
                    button: PadButton::South,
                    press: Press::Released
                },
                Event::PadButton {
                    pad: PAD,
                    button: PadButton::East,
                    press: Press::Pressed
                },
            ]
        );

        events.clear();
        PadState::default().says_since(&after, PAD, &mut events);

        assert!(events.contains(&Event::PadStick {
            pad: PAD,
            side: Side::Left,
            to: Lean::default()
        }));
    }

    #[test]
    fn who_hears_all_that_is_said_of_a_pad_knows_what_it_holds() {
        let first = holding(PadButton::South, 0.5);
        let then = PadState {
            triggers: [0.25, 1.0],
            ..holding(PadButton::East, -0.5)
        };
        let mut heard = PadState::default();
        let mut events = Vec::new();

        first.says_since(&PadState::default(), PAD, &mut events);
        then.says_since(&first, PAD, &mut events);

        for event in &events {
            heard.hears(event);
        }

        assert_eq!(heard, then);
    }
}
