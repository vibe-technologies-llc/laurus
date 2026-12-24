use std::collections::{BTreeMap, BTreeSet};

use laurus_platform::{PadId, PadState};

use crate::{
    input::{Input, Word},
    listening::{Listening, News},
    source::Source,
};

const IS_HELD_FROM: f32 = 0.5;
const IS_LET_GO_UNDER: f32 = 0.4;
const PADS_AS_ONE: PadId = PadId(0);

#[derive(Clone, Debug, Default)]
pub struct Heard {
    pub struck: BTreeSet<Source>,
    pub pushed: [f32; 2],
    pub turned: [f32; 2],
    pub notches: f32,
    pub named: BTreeMap<Word, [f32; 2]>,
    pub pushed_by_name: BTreeMap<Word, [f32; 2]>,
    pub before: Input,
    pub pressed_once: PressedOnce,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PressedOnce(BTreeSet<(&'static str, Word, &'static str)>);

#[derive(Clone, Debug, Default)]
pub struct Ears {
    pub held: BTreeSet<Source>,
    pub leans: BTreeMap<Source, f32>,
    pub named: BTreeMap<Word, [f32; 2]>,
    pub frame: Heard,
    pub step: Heard,
    deaf_to: BTreeMap<&'static str, BTreeSet<Source>>,
    began_together: BTreeSet<Source>,
    pads: PadState,
}

const fn other_side_of(side: &str) -> Option<&'static str> {
    Some(match side.as_bytes() {
        b"less" => "more",
        b"more" => "less",
        b"left" => "right",
        b"right" => "left",
        b"back" => "forward",
        b"forward" => "back",
        _ => return None,
    })
}

impl PressedOnce {
    pub fn stands(&self, context: &'static str, action: &Word, side: &'static str) -> bool {
        self.0.contains(&(context, action.clone(), side))
    }

    pub fn turns_over(&mut self, context: &'static str, action: &Word, side: &'static str) {
        if self.0.remove(&(context, action.clone(), side)) {
            return;
        }

        if let Some(other) = other_side_of(side) {
            self.0.remove(&(context, action.clone(), other));
        }

        self.0.insert((context, action.clone(), side));
    }

    fn lets_go_of(&mut self, context: &str) {
        self.0.retain(|(of, ..)| *of != context);
    }
}

pub fn is_a_key(source: &Source) -> bool {
    source.parts().any(|part| matches!(part, Source::Key(_)))
}

fn as_one<'a>(pads: impl IntoIterator<Item = &'a PadState>) -> PadState {
    pads.into_iter().fold(PadState::default(), |mut all, pad| {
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

impl Ears {
    pub fn hear(&mut self, news: News, keys_are_typed_with: bool) {
        let News {
            mut struck,
            mut stays_held,
            mut let_go,
            pushed,
            notches,
            leans,
        } = news;

        for (source, by) in leans {
            let was_held = self.held.contains(&source);

            self.leans.insert(source, by);

            if !was_held && by >= IS_HELD_FROM {
                struck.push(source);
                stays_held = true;
            } else if was_held && by < IS_LET_GO_UNDER {
                let_go.push(source);
            }
        }

        for source in let_go {
            self.held
                .retain(|held| held.parts().all(|part| part != source));
            self.began_together
                .retain(|began| began.struck_last() != Some(source));
        }

        let together: Vec<Source> = struck
            .iter()
            .flat_map(|struck| self.held.iter().filter_map(|held| held.held_with(*struck)))
            .collect();

        struck.extend(&together);

        if stays_held {
            self.held.extend(&struck);
            self.began_together.extend(together);
        }

        if keys_are_typed_with {
            struck.retain(|source| !is_a_key(source));
        }

        for heard in [&mut self.frame, &mut self.step] {
            heard.struck.extend(&struck);
            heard.notches += notches;

            for (all, by) in heard.pushed.iter_mut().zip(pushed) {
                *all += by;
            }
        }

        self.hear_again_what_was_let_go();
    }

    pub fn hear_by_name(&mut self, action: &Word, by: [f32; 2]) {
        if by == [0.0; 2] {
            self.named.remove(action);

            return;
        }

        self.named.insert(action.clone(), by);

        for heard in [&mut self.frame, &mut self.step] {
            heard.named.insert(action.clone(), by);
        }
    }

    pub fn hear_a_push_by_name(&mut self, action: &Word, by: [f32; 2]) {
        for heard in [&mut self.frame, &mut self.step] {
            let all = heard.pushed_by_name.entry(action.clone()).or_default();

            for (all, by) in all.iter_mut().zip(by) {
                *all += by;
            }
        }
    }

    pub fn feel_a_turn(&mut self, by: [f32; 2]) {
        for heard in [&mut self.frame, &mut self.step] {
            for (all, by) in heard.turned.iter_mut().zip(by) {
                *all += by;
            }
        }
    }

    pub fn hear_pads<'a>(
        &mut self,
        pads: impl IntoIterator<Item = &'a PadState>,
        listening: &mut Listening,
    ) {
        let pads = as_one(pads);
        let mut events = Vec::new();

        pads.says_since(&self.pads, PADS_AS_ONE, &mut events);
        self.pads = pads;

        for event in &events {
            self.hear(listening.to(event), false);
        }
    }

    fn hear_again_what_was_let_go(&mut self) {
        for deaf_to in self.deaf_to.values_mut() {
            deaf_to.retain(|source| self.held.contains(source));
        }
    }

    pub fn let_everything_go(&mut self) {
        self.held.clear();
        self.began_together.clear();
        self.leans.clear();
        self.named.clear();
        self.pads = PadState::default();

        for heard in [&mut self.frame, &mut self.step] {
            heard.pressed_once = PressedOnce::default();
        }

        self.hear_again_what_was_let_go();
    }

    pub fn forget_what_was_struck(&mut self) {
        for heard in [&mut self.frame, &mut self.step] {
            heard.struck.clear();
            heard.pushed = [0.0; 2];
            heard.turned = [0.0; 2];
            heard.notches = 0.0;
            heard.named.clear();
            heard.pushed_by_name.clear();
        }
    }

    pub fn began_together(&self, source: Source) -> bool {
        self.began_together.contains(&source)
    }

    pub fn is_deaf_to(&self, context: &str, source: Source) -> bool {
        self.deaf_to
            .get(context)
            .is_some_and(|deaf_to| deaf_to.contains(&source))
    }

    pub fn enter(&mut self, context: &'static str) {
        self.deaf_to.insert(context, self.held.clone());
    }

    pub fn leave(
        &mut self,
        context: &str,
        entered: &[&'static str],
        used_there: &BTreeSet<Source>,
    ) {
        self.deaf_to.remove(context);

        for heard in [&mut self.frame, &mut self.step] {
            heard.pressed_once.lets_go_of(context);
        }

        self.are_deaf_to_what_is_held(entered, |source| used_there.contains(source));
    }

    pub fn are_deaf_to_what_is_held(
        &mut self,
        entered: &[&'static str],
        of_these: impl Fn(&Source) -> bool,
    ) {
        for context in entered {
            self.deaf_to
                .entry(context)
                .or_default()
                .extend(self.held.iter().filter(|source| of_these(source)));
        }
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::{Lean, PadButton, PadState};

    use super::as_one;

    #[test]
    fn pads_are_heard_as_one_and_an_idle_one_hides_nothing() {
        let held = PadState {
            held: [PadButton::South].into(),
            sticks: [
                Lean {
                    right: -0.75,
                    up: 0.0,
                },
                Lean::default(),
            ],
            ..PadState::default()
        };
        let idle = PadState {
            triggers: [0.0, 0.25],
            ..PadState::default()
        };

        let both = as_one([&held, &idle]);

        assert_eq!(both.held, held.held);
        assert_eq!(both.sticks, held.sticks);
        assert_eq!(both.triggers, idle.triggers);
    }
}
