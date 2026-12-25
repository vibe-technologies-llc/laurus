use std::{collections::BTreeSet, time::Duration};

use bevy_ecs::{entity::Entity, world::World};

use super::{
    Interface, Laid, Raised, Reachable, Stroke, Taken, Toward, Way,
    choosing::{Offered, choice_above},
};
use crate::{
    amiss::Amiss,
    parts::{Alternative, Choice, Field, Slider, Tick},
};

const TYPED_ON_WITHIN: Duration = Duration::from_millis(1000);

#[derive(Clone, Debug, Default)]
pub(super) struct Sought {
    letters: String,
    since: Duration,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Stand {
    InWhatOpened(Entity),
    On(Entity),
    OnThePage { page: Entity, tab: Entity },
    WhereItWasSetDown { on: Option<Entity>, thing: Entity },
    UnderThePointer([f32; 2]),
    FirstIn(Entity),
}

impl Sought {
    pub fn time_passes(&mut self, passed: Duration) {
        self.since += passed;
    }
}

fn is_begun_by(says: &str, letters: &str) -> bool {
    let mut said = says.trim_start().chars().flat_map(char::to_lowercase);

    letters.chars().all(|letter| said.next() == Some(letter))
}

impl Laid {
    pub(super) fn block_of(&self, of: Entity) -> Option<usize> {
        self.opened()
            .map(|ordered| ordered.block)
            .find(|block| self.briefly[*block].of == of)
    }

    pub(super) fn is_within(&self, block: usize, above: usize) -> bool {
        self.itself_and_above(block).any(|one| one == above)
    }

    fn raised_by(&self, button: Entity) -> Option<&Raised> {
        self.raised
            .iter()
            .find(|raised| !raised.is_a_hint && self.shown[raised.from].of == button)
    }

    fn innermost_opened(&self, opened: &[Entity]) -> Option<usize> {
        self.raised_by(*opened.last()?).map(|raised| raised.block)
    }

    pub(super) fn innermost_that_keeps(&self, opened: &[Entity]) -> Option<usize> {
        self.innermost_opened(opened)
            .filter(|list| self.is_left_to_reach(*list))
            .or_else(|| self.holder())
    }

    pub(super) fn is_in_a_hint(&self, block: usize) -> bool {
        self.raised
            .iter()
            .any(|raised| raised.is_a_hint && self.is_within(block, raised.block))
    }

    pub(super) fn is_reached(&self, block: usize, innermost: Option<usize>) -> bool {
        !self.is_in_a_hint(block)
            && innermost.is_none_or(|innermost| self.is_kept_in(block, innermost))
    }

    pub(super) fn opens_once_chosen(&self, button: Entity) -> bool {
        self.hung.iter().any(|hung| {
            self.shown[hung.from].of == button
                && self.shown[hung.block].panel.shown
                && self.shown[hung.block]
                    .aside
                    .as_ref()
                    .is_some_and(|aside| aside.comes_once_chosen())
        })
    }

    pub(super) fn all_in(&self, block: usize) -> impl Iterator<Item = usize> {
        let mut left = vec![block];

        std::iter::from_fn(move || {
            let block = left.pop()?;

            left.extend(self.blocks[block].children.iter().rev());

            Some(block)
        })
    }

    fn first_said_in(&self, block: usize) -> Option<&str> {
        self.all_in(block)
            .find_map(|block| self.shown[block].words.as_ref())
            .map(|words| words.says.as_str())
    }
}

impl Interface {
    pub fn take_what_is_newly_amiss(&mut self) -> Vec<Amiss> {
        self.amiss.take_what_is_new()
    }

    pub fn looks_into(&mut self, panels: BTreeSet<Entity>) {
        self.looked_at = panels;
    }

    pub fn is_open(&self) -> bool {
        !self.opened.is_empty()
    }

    pub fn has_opened(&self, button: Entity) -> bool {
        self.opened.contains(&button)
    }

    pub fn has_pages(&self) -> bool {
        self.opened.is_empty()
            && self.carried.is_none()
            && self.typing.is_none()
            && self.turned().is_some()
    }

    pub fn take_choices_made(&mut self) -> Vec<Entity> {
        std::mem::take(&mut self.choices_made)
    }

    pub fn goes_back(&mut self) {
        if self.carried.is_some() {
            self.gives_up_what_is_carried();
        } else if let Some(button) = self.opened.pop() {
            self.stands = Some(Stand::On(button));
            self.sought = None;
        }
    }

    pub(super) fn closes_all(&mut self) {
        if let Some(button) = self.opened.first().copied() {
            self.opened.clear();
            self.stands = Some(Stand::On(button));
            self.sought = None;
        }
    }

    pub(super) fn lets_go_of_what_is_closed(&mut self) {
        let stays = |button: &Entity| {
            self.laid.raised_by(*button).is_some_and(|raised| {
                let is_left = self.laid.is_left_to_reach(raised.block)
                    || self
                        .laid
                        .holder()
                        .is_some_and(|holder| self.laid.is_within(holder, raised.block));

                is_left
                    && self
                        .laid
                        .buttons()
                        .any(|one| self.laid.is_within(one.block, raised.block))
            })
        };

        let left = self
            .opened
            .iter()
            .position(|button| !stays(button))
            .unwrap_or(self.opened.len());

        if left < self.opened.len() {
            let button = self.opened[left];

            self.opened.truncate(left);
            self.stands = Some(Stand::On(button));
        }
    }

    pub(super) fn opens_or_closes(&mut self, button: Entity) -> bool {
        if let Some(at) = self.opened.iter().position(|opened| *opened == button) {
            self.opened.truncate(at);
            self.stands = Some(Stand::On(button));

            return true;
        }

        if !self.laid.opens_once_chosen(button) {
            return false;
        }

        self.opened.push(button);
        self.stands = Some(Stand::InWhatOpened(button));
        self.sought = None;

        true
    }

    pub(super) fn presses_beside_what_is_open(&mut self, at: [f32; 2]) -> bool {
        let is_over_one = self
            .laid
            .raised
            .iter()
            .any(|raised| !raised.is_a_hint && self.laid.rects[raised.block].holds(at));

        if self.opened.is_empty() || is_over_one {
            return false;
        }

        self.closes_all();

        true
    }

    pub(super) fn settles_on(&mut self, world: &mut World, option: Entity) {
        let Some(means) = world
            .get::<Alternative>(option)
            .map(|option| option.means.clone())
        else {
            return;
        };
        let Some(choice) = choice_above(world, option) else {
            return;
        };

        if let Some(mut said) = world.get_mut::<Choice>(choice)
            && said.chosen != means
        {
            said.chosen = means;
            self.choices_made.push(choice);
        }
    }

    pub(super) fn closes_once_chosen(&mut self, world: &World, chosen: Entity) {
        let stays_open = world.get::<Tick>(chosen).is_some()
            || world.get::<Slider>(chosen).is_some()
            || world.get::<Field>(chosen).is_some();

        if !stays_open {
            self.closes_all();
        }
    }

    fn turned(&self) -> Option<Entity> {
        let paged: Vec<(Entity, &Offered)> = self
            .laid
            .offered
            .iter()
            .filter(|(_, offered)| {
                offered.turns_pages()
                    && offered
                        .options
                        .iter()
                        .any(|offer| self.laid.is_left_to_reach(offer.block))
            })
            .map(|(choice, offered)| (*choice, offered))
            .collect();

        if paged.is_empty() {
            return None;
        }

        let of_the_choice_around = |block: usize| {
            paged
                .iter()
                .find(|(_, offered)| {
                    offered
                        .options
                        .iter()
                        .any(|offer| offer.page == Some(block) || offer.block == block)
                })
                .map(|(choice, _)| *choice)
        };
        let around = self
            .over
            .and_then(|over| self.laid.block_of(over))
            .into_iter()
            .flat_map(|over| self.laid.itself_and_above(over))
            .find_map(of_the_choice_around);

        around.or_else(|| {
            self.laid
                .opened()
                .filter(|ordered| {
                    self.laid.shown[ordered.block].option.is_some()
                        && self.laid.is_left_to_reach(ordered.block)
                })
                .find_map(|ordered| of_the_choice_around(ordered.block))
        })
    }

    pub fn turns_the_page(&mut self, world: &mut World, is_onward: bool) -> Option<Entity> {
        if !self.has_pages() {
            return None;
        }

        let offered = self.laid.offered.get(&self.turned()?)?;
        let count = offered.options.len();
        let steps = if is_onward { 1 } else { count - 1 };

        let next = (1..count)
            .scan(offered.chosen.unwrap_or(0), |at, _| {
                *at = (*at + steps) % count;

                Some(*at)
            })
            .map(|at| offered.options[at])
            .find(|offer| self.buttons.iter().any(|button| button.of == offer.of))?;

        let page = next.page.map(|page| self.laid.shown[page].of);

        self.settles_on(world, next.of);
        self.stands = Some(page.map_or(Stand::On(next.of), |page| Stand::OnThePage {
            page,
            tab: next.of,
        }));

        Some(next.of)
    }

    fn first_within(&self, block: usize) -> Option<Entity> {
        self.buttons
            .iter()
            .find(|button| self.laid.is_within(button.block, block))
            .map(|button| button.of)
    }

    fn is_chosen_within(&self, block: usize) -> Option<Entity> {
        self.buttons
            .iter()
            .find(|button| {
                self.laid.shown[button.block].is_chosen && self.laid.is_within(button.block, block)
            })
            .map(|button| button.of)
    }

    pub(super) fn stands_where_it_is_to(&mut self, world: &mut World) -> bool {
        let to = match self.stands.take() {
            None => return false,

            Some(Stand::UnderThePointer(at)) => {
                self.points_at(Some(at));

                return false;
            }

            Some(Stand::On(of)) => Some(of),

            Some(Stand::FirstIn(panel)) => self.laid.block_of(panel).and_then(|block| {
                self.is_chosen_within(block)
                    .or_else(|| self.first_within(block))
            }),

            Some(Stand::InWhatOpened(button)) => self
                .laid
                .raised_by(button)
                .map(|raised| raised.block)
                .and_then(|block| {
                    self.is_chosen_within(block)
                        .or_else(|| self.first_within(block))
                }),

            Some(Stand::OnThePage { page, tab }) => self
                .laid
                .block_of(page)
                .and_then(|page| self.first_within(page))
                .or(Some(tab)),

            Some(Stand::WhereItWasSetDown { on, thing }) => {
                let is_still_there = self.reachable(thing).map(|thing| thing.of);

                is_still_there.or_else(|| self.first_within(self.laid.block_of(on?)?))
            }
        };

        let Some(to) = to
            .and_then(|to| self.reachable(to))
            .or_else(|| self.buttons.first())
            .copied()
        else {
            return false;
        };

        self.over = Some(to.of);

        self.brings_into_sight(world, &to)
    }

    fn goes_to_an_end(&mut self, world: &mut World, is_the_last: bool) {
        let to = if is_the_last {
            self.buttons.last()
        } else {
            self.buttons.first()
        };

        if let Some(to) = to.copied() {
            self.over = Some(to.of);
            self.brings_into_sight(world, &to);
        }
    }

    fn goes_a_page(&mut self, world: &mut World, is_down: bool) {
        let Some(from) = self.over.and_then(|over| self.reachable(over)).copied() else {
            self.goes_to_an_end(world, false);

            return;
        };

        let long = from
            .cut
            .map_or(self.laid.screen[1], |cut| cut.size[1] - from.rect.size[1]);
        let middle = from.rect.middle();
        let ahead = |one: &Reachable| {
            let ahead = one.rect.middle()[1] - middle[1];

            if is_down { ahead } else { -ahead }
        };

        let to = self
            .buttons
            .iter()
            .filter(|one| ahead(one) > 0.0 && ahead(one) <= long.max(from.rect.size[1]))
            .max_by(|one, other| ahead(one).total_cmp(&ahead(other)))
            .copied();

        match to {
            Some(to) => {
                self.over = Some(to.of);
                self.brings_into_sight(world, &to);
            }

            None => self.goes_to_an_end(world, is_down),
        }
    }

    fn is_sought(&mut self, world: &mut World, letter: char) {
        let mut sought = self
            .sought
            .take()
            .filter(|sought| sought.since <= TYPED_ON_WITHIN)
            .unwrap_or_default();

        sought.letters.extend(letter.to_lowercase());
        sought.since = Duration::ZERO;

        let goes_round = {
            let mut letters = sought.letters.chars();

            let first = letters.next();

            letters.all(|letter| Some(letter) == first)
        };
        let begins: String = if goes_round {
            sought.letters.chars().take(1).collect()
        } else {
            sought.letters.clone()
        };

        let at = self
            .over
            .and_then(|over| self.buttons.iter().position(|button| button.of == over));
        let from = at.map_or(0, |at| if goes_round { at + 1 } else { at });

        let to = self
            .buttons
            .iter()
            .cycle()
            .skip(from)
            .take(self.buttons.len())
            .find(|button| {
                self.laid
                    .first_said_in(button.block)
                    .is_some_and(|says| is_begun_by(says, &begins))
            })
            .copied();

        if let Some(to) = to {
            self.over = Some(to.of);
            self.brings_into_sight(world, &to);
        }

        self.sought = Some(sought);
    }

    pub(super) fn is_typed_where_it_is_open(
        &mut self,
        world: &mut World,
        stroke: Stroke,
    ) -> Option<Entity> {
        let is_seeking = self
            .sought
            .as_ref()
            .is_some_and(|sought| sought.since <= TYPED_ON_WITHIN);

        match stroke {
            Stroke::Letter(' ') if !is_seeking => return self.chooses(world),
            Stroke::Letter(letter) => self.is_sought(world, letter),

            Stroke::Writes(says) => {
                for letter in says.chars() {
                    self.is_sought(world, letter);
                }
            }

            Stroke::Goes { toward, .. } => {
                let way = match toward {
                    Toward::Up => Way::Up,
                    Toward::Down => Way::Down,
                    Toward::Left | Toward::WordLeft => Way::Left,
                    Toward::Right | Toward::WordRight => Way::Right,

                    Toward::Start | Toward::End | Toward::First | Toward::Last => {
                        self.goes_to_an_end(world, matches!(toward, Toward::End | Toward::Last));

                        return None;
                    }

                    Toward::PageUp | Toward::PageDown => {
                        self.goes_a_page(world, toward == Toward::PageDown);

                        return None;
                    }
                };

                return self.moves(world, way);
            }

            Stroke::Takes(Taken::Back) => self.sought = None,
            Stroke::Breaks | Stroke::Done => return self.chooses(world),
            Stroke::GivesUp => self.goes_back(),
            _ => {}
        }

        None
    }
}
