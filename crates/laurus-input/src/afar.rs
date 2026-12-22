use std::collections::{BTreeMap, BTreeSet};

use crate::input::{Input, Now, Word};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FromAfar {
    pub held: bool,
    pub presses: u8,
    pub by: [f32; 2],
}

pub fn asked_between(before: &BTreeMap<Word, FromAfar>, now: &BTreeMap<Word, FromAfar>) -> Input {
    now.iter().fold(Input::default(), |input, (action, from)| {
        let was = before.get(action).copied().unwrap_or_default();
        let pressed = was.presses != from.presses || from.held && !was.held;

        input.with(
            action.clone(),
            Now {
                held: from.held,
                pressed,
                released: (was.held || pressed) && !from.held,
                by: from.by,
            },
        )
    })
}

#[derive(Clone, Debug, Default)]
pub struct Since {
    before: Input,
    presses: BTreeMap<Word, u8>,
    deaf_to: BTreeSet<Word>,
}

#[derive(Clone, Debug, Default)]
pub struct Far {
    told: BTreeMap<Word, FromAfar>,
    pub frame: Since,
    pub step: Since,
    has_been_told: bool,
}

impl Since {
    fn begins_at(&mut self, told: &BTreeMap<Word, FromAfar>) {
        self.presses = told
            .iter()
            .map(|(action, from)| (action.clone(), from.presses))
            .collect();
        self.deaf_to = told
            .iter()
            .filter(|(_, from)| from.held)
            .map(|(action, _)| action.clone())
            .collect();
    }
}

impl Far {
    pub fn hears(&mut self, told: BTreeMap<Word, FromAfar>) {
        if !self.has_been_told {
            self.has_been_told = true;
            self.frame.begins_at(&told);
            self.step.begins_at(&told);
        }

        self.told = told;
    }

    pub fn asked(&self, since: &mut Since, knows: impl Fn(&str) -> bool) -> Input {
        let mut input = Input::default();

        for (action, from) in self.told.iter().filter(|(action, _)| knows(action)) {
            let seen = since
                .presses
                .insert(action.clone(), from.presses)
                .unwrap_or_default();

            if since.deaf_to.contains(action) {
                if from.held {
                    continue;
                }

                since.deaf_to.remove(action);
            }

            let was = since.before.now(action);
            let pressed = seen != from.presses || from.held && !was.held;

            input = input.with(
                action.clone(),
                Now {
                    held: from.held,
                    pressed,
                    released: (was.held || pressed) && !from.held,
                    by: from.by,
                },
            );
        }

        for (action, _) in since.before.actions() {
            if since.before.held(action) && !input.knows(action) {
                input = input.with(
                    action.to_owned(),
                    Now {
                        released: true,
                        ..Now::default()
                    },
                );
            }
        }

        since.before = input.clone();

        input
    }
}

#[cfg(test)]
mod tests;
