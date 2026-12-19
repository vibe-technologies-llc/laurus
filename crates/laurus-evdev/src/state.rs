use std::collections::BTreeSet;

use laurus_platform::{Event, Lean, PadButton, Press, Side};

const SIDES: [Side; 2] = [Side::Left, Side::Right];
const PLAYED_WITH_FROM: f32 = 0.5;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct State {
    pub held: BTreeSet<PadButton>,
    pub sticks: [Lean; 2],
    pub triggers: [f32; 2],
}

impl State {
    pub fn is_played_with(&self) -> bool {
        !self.held.is_empty()
            || self
                .sticks
                .iter()
                .map(|stick| stick.length())
                .chain(self.triggers)
                .any(|by| by > PLAYED_WITH_FROM)
    }

    pub fn of_all<'a>(pads: impl IntoIterator<Item = &'a Self>) -> Self {
        pads.into_iter().fold(Self::default(), |mut all, pad| {
            all.held.extend(&pad.held);

            for (most, stick) in all.sticks.iter_mut().zip(pad.sticks) {
                if stick.length() > most.length() {
                    *most = stick;
                }
            }

            for (most, trigger) in all.triggers.iter_mut().zip(pad.triggers) {
                *most = most.max(trigger);
            }

            all
        })
    }

    pub fn says_since(&self, before: &Self, events: &mut Vec<Event>) {
        let buttons = |of: &Self, not_in: &Self, press| -> Vec<Event> {
            of.held
                .difference(&not_in.held)
                .map(|button| Event::PadButton {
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
                    side,
                    to: self.sticks[index],
                });
            }

            if self.triggers[index] != before.triggers[index] {
                events.push(Event::PadTrigger {
                    side,
                    to: self.triggers[index],
                });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::{Event, Lean, PadButton, Press, Side};

    use super::State;

    fn holding(button: PadButton, right: f32) -> State {
        State {
            held: [button].into(),
            sticks: [Lean { right, up: 0.0 }, Lean::default()],
            ..State::default()
        }
    }

    #[test]
    fn pads_are_heard_as_one_and_an_idle_one_hides_nothing() {
        let held = holding(PadButton::South, -0.75);
        let idle = State {
            triggers: [0.0, 0.25],
            ..State::default()
        };

        let both = State::of_all([&held, &idle]);

        assert_eq!(both.held, held.held);
        assert_eq!(both.sticks, held.sticks);
        assert_eq!(both.triggers, idle.triggers);
    }

    #[test]
    fn a_pad_that_trembles_where_it_lies_is_not_played_with() {
        let drifts = State {
            sticks: [
                Lean {
                    right: 0.1,
                    up: 0.2,
                },
                Lean::default(),
            ],
            triggers: [0.05, 0.0],
            ..State::default()
        };
        let pulled = State {
            triggers: [0.0, 0.8],
            ..State::default()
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

        after.says_since(&before, &mut events);

        assert_eq!(
            events,
            [
                Event::PadButton {
                    button: PadButton::South,
                    press: Press::Released
                },
                Event::PadButton {
                    button: PadButton::East,
                    press: Press::Pressed
                },
            ]
        );

        events.clear();
        State::default().says_since(&after, &mut events);

        assert!(events.contains(&Event::PadStick {
            side: Side::Left,
            to: Lean::default()
        }));
    }
}
