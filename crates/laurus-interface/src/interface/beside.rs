use std::{collections::BTreeSet, sync::Arc, time::Duration};

use bevy_ecs::entity::Entity;

use super::{Ordered, Shown};
use crate::{
    laid::{Beside, Block, Leans},
    parts::{ABOVE, Aside, LEFT, RIGHT},
};

#[derive(Clone, Copy, Debug)]
pub(super) struct Hung {
    pub from: usize,
    pub block: usize,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Raised {
    pub from: usize,
    pub block: usize,
    pub is_a_hint: bool,
}

#[derive(Clone, Copy, Debug)]
pub(super) struct Rests {
    pub on: Option<Entity>,
    pub since: Duration,
    pub is_hushed: bool,
}

pub(super) struct Raises<'a> {
    pub opened: &'a [Entity],
    pub looked_at: &'a BTreeSet<Entity>,
    pub rests: Rests,
}

impl Default for Rests {
    fn default() -> Self {
        Self {
            on: None,
            since: Duration::ZERO,
            is_hushed: false,
        }
    }
}

impl Rests {
    pub fn comes_to(&mut self, on: Option<Entity>) {
        if self.on != on {
            *self = Self {
                on,
                ..Self::default()
            };
        }
    }

    fn has_rested(&self, on: Entity, aside: &Aside) -> bool {
        self.on == Some(on) && !self.is_hushed && self.since.as_secs_f32() >= aside.after
    }
}

impl Aside {
    pub(super) fn stands_at(&self, mirrors: bool) -> Beside {
        match self.stands.as_str() {
            ABOVE => Beside::Above,
            LEFT if mirrors => Beside::Right,
            RIGHT if mirrors => Beside::Left,
            LEFT => Beside::Left,
            RIGHT => Beside::Right,
            _ => Beside::Below,
        }
    }
}

impl Raises<'_> {
    fn has_come(&self, hung: &Hung, shown: &[Arc<Shown>]) -> bool {
        let Some(aside) = shown[hung.block].aside.as_ref() else {
            return false;
        };
        let button = shown[hung.from].of;

        if self.looked_at.contains(&shown[hung.block].of) {
            true
        } else if aside.comes_once_chosen() {
            self.opened.contains(&button)
        } else {
            self.rests.has_rested(button, aside)
        }
    }

    pub fn raised(
        &self,
        hung: &[Hung],
        (blocks, shown): (&[Block], &[Arc<Shown>]),
        laid: &[Ordered],
    ) -> Vec<Raised> {
        let mut waiting: Vec<&Hung> = hung
            .iter()
            .filter(|hung| shown[hung.block].panel.shown && self.has_come(hung, shown))
            .collect();

        if waiting.is_empty() {
            return Vec::new();
        }

        let mut there = vec![false; blocks.len()];
        let mut raised = Vec::new();

        for ordered in laid {
            there[ordered.block] = true;
        }

        loop {
            let (ready, left): (Vec<&Hung>, Vec<&Hung>) =
                waiting.into_iter().partition(|hung| there[hung.from]);

            if ready.is_empty() {
                break;
            }

            for Hung { from, block } in ready {
                for block in those_within(*block, blocks) {
                    there[block] = true;
                }

                raised.push(Raised {
                    from: *from,
                    block: *block,
                    is_a_hint: shown[*block]
                        .aside
                        .as_ref()
                        .is_some_and(|aside| !aside.comes_once_chosen()),
                });
            }

            waiting = left;
        }

        raised.sort_by_key(|raised| raised.is_a_hint);

        raised
    }
}

pub(super) fn those_within(block: usize, blocks: &[Block]) -> Vec<usize> {
    let mut within = vec![block];
    let mut next = 0;

    while let Some(block) = within.get(next).copied() {
        within.extend(&blocks[block].children);
        next += 1;
    }

    within
}

impl Rests {
    pub fn while_nothing_is_done(self, is_busy: bool) -> Self {
        Self {
            is_hushed: self.is_hushed || is_busy,
            ..self
        }
    }
}

impl Raised {
    pub fn leans(&self, shown: &[Arc<Shown>], mirrors: bool) -> Leans {
        let toward = shown[self.block]
            .aside
            .as_ref()
            .map_or(Beside::Below, |aside| aside.stands_at(mirrors));

        let at_its_start = if mirrors { 1.0 } else { 0.0 };

        Leans {
            toward,
            along_it: if self.is_a_hint { 0.5 } else { at_its_start },
            is_as_wide: !self.is_a_hint,
            goes_round: self.is_a_hint,
        }
    }
}
