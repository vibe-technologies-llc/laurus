use std::time::Duration;

use bevy_ecs::{entity::Entity, world::World};
use laurus_core::Asks;
use laurus_scene::Id;

use super::{Does, Held, Interface, Pressed, Reachable, Scrolled, Typing, Way, carried::Hand};
use crate::{
    parts::{Drags, Field, Scrolls, Slider, Tick, Words},
    typed::{
        Caret, Composed, Lines, Written, after, before, in_lines, on_one_line, put_in, take_back,
        word_after, word_at, word_before,
    },
    worn::Worn,
};

const ASIDE_COUNTS: f32 = 3.0;
const OFF_THE_MIDDLE_COUNTS: f32 = 0.1;
const SCROLLED_BY_A_STEP: f32 = 90.0;
const PRESSED_AGAIN_WITHIN: Duration = Duration::from_millis(400);
const PRESSED_AGAIN_AS_NEAR_AS: f32 = 6.0;
const MOVED_FARTHER_THAN: f32 = 3.0;
const PICKED_UP_FARTHER_THAN: f32 = 6.0;
const PRESSES_THAT_DIFFER: u32 = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Toward {
    Left,
    Right,
    WordLeft,
    WordRight,
    Start,
    End,
    Up,
    Down,
    PageUp,
    PageDown,
    First,
    Last,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Taken {
    Back,
    Ahead,
    WordBack,
    WordAhead,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Stroke {
    Letter(char),
    Writes(String),
    PastesAt {
        at: [f32; 2],
        says: String,
    },
    Composes {
        says: String,
        caret: Option<[usize; 2]>,
    },
    Goes {
        toward: Toward,
        chooses: bool,
    },
    Takes(Taken),
    TakesBack {
        before: usize,
        after: usize,
    },
    ChoosesAll,
    Copies,
    Cuts,
    Breaks,
    Done,
    GivesUp,
    AsksOf {
        id: Id,
        asks: Asks,
    },
    PressesTwice {
        id: Id,
    },
    PressesSecond {
        id: Id,
    },
}

pub(super) struct Page {
    written: Written,
    pub(super) rows_shown: usize,
    pub(super) places: Lines,
}

impl Reachable {
    fn is_seen(&self) -> bool {
        self.cut.is_none_or(|cut| cut.holds(self.rect.middle()))
    }
}

fn apart(one: [f32; 2], other: [f32; 2]) -> f32 {
    (one[0] - other[0]).hypot(one[1] - other[1])
}

impl Interface {
    pub(super) fn reachable(&self, of: Entity) -> Option<&Reachable> {
        self.all_reachable().find(|reachable| reachable.of == of)
    }

    fn all_reachable(&self) -> impl Iterator<Item = &Reachable> {
        self.buttons.iter().chain(&self.lists)
    }

    pub fn time_passes(&mut self, passed: Duration) {
        if let Some(pressed) = &mut self.pressed {
            pressed.since += passed;
        }

        if let Some(sought) = &mut self.sought {
            sought.time_passes(passed);
        }

        self.rests.comes_to(self.over);
        self.rests.since += passed;
    }

    pub fn points_at(&mut self, at: Option<[f32; 2]>) -> Option<Entity> {
        self.is_carried_to(at);

        self.over = at.and_then(|at| {
            self.buttons
                .iter()
                .rev()
                .find(|button| self.laid.is_at(button, at))
                .map(|button| button.of)
        });

        self.over
    }

    pub fn moves(&mut self, world: &mut World, way: Way) -> Option<Entity> {
        self.is_carried_by_the_keys();

        let over = self.over.and_then(|over| self.reachable(over)).copied();
        let from = match over {
            Some(over) => over,

            None => {
                let first = self.all_reachable().find(|one| one.is_seen()).copied()?;

                self.over = Some(first.of);

                if self.is_a_button(&first) {
                    return None;
                }

                first
            }
        };

        let (along, sign) = match way {
            Way::Left => (0, -1.0),
            Way::Right => (0, 1.0),
            Way::Up => (1, -1.0),
            Way::Down => (1, 1.0),
        };

        if along == 0
            && self.carried.is_none()
            && let Some(mut slider) = world.get_mut::<Slider>(from.of)
        {
            let to = slider.a_step_on(if self.laid.mirrors[from.block] {
                -sign
            } else {
                sign
            });

            if slider.at == to {
                return None;
            }

            slider.at = to;

            return Some(from.of);
        }

        let onward = if along == 0 && self.laid.mirrors[from.block] {
            -sign
        } else {
            sign
        };

        if self.goes_on_through_the_list(world, &from, along, onward) {
            return None;
        }

        let middle = from.rect.middle();
        let how_far = |button: &Reachable| {
            let to = button.rect.middle();
            let across = 1 - along;
            let ahead = (to[along] - middle[along]) * sign;

            let off_the_middle = (to[across] - middle[across]).abs();
            let both_halves = (button.rect.size[across] + from.rect.size[across]) / 2.0;

            let aside = (off_the_middle - both_halves).max(0.0);
            let between =
                (ahead - (button.rect.size[along] + from.rect.size[along]) / 2.0).max(0.0);

            let is_in_another_row = along == 0 && off_the_middle >= both_halves;
            let how_far = between + ASIDE_COUNTS * aside + OFF_THE_MIDDLE_COUNTS * off_the_middle;

            (ahead > 0.5).then_some((is_in_another_row, how_far))
        };
        let nearest = |is_one: &dyn Fn(&Reachable) -> bool| {
            self.all_reachable()
                .filter(|button| button.of != from.of && is_one(button))
                .filter_map(|button| Some((*button, how_far(button)?)))
                .min_by(|(_, one), (_, other)| one.0.cmp(&other.0).then(one.1.total_cmp(&other.1)))
                .map(|(button, _)| button)
        };

        let through_the_rows = || {
            let here = self.laid.row_it_stands_in(from.block)?;
            let row_of = |button: &Reachable| self.laid.row_within(here.of, button.block);

            if along == 0 {
                return nearest(&|button| row_of(button) == Some(here.row));
            }

            let rows_on = |button: &Reachable| {
                let row = row_of(button)?;

                (if sign > 0.0 {
                    row.checked_sub(here.row)
                } else {
                    here.row.checked_sub(row)
                })
                .filter(|rows| *rows > 0)
            };
            let next = self
                .all_reachable()
                .filter(|button| how_far(button).is_some())
                .filter_map(&rows_on)
                .min()?;

            nearest(&|button| rows_on(button) == Some(next))
        };

        let to = through_the_rows()
            .or_else(|| {
                from.list
                    .and_then(|list| nearest(&|button| button.list == Some(list)))
            })
            .or_else(|| nearest(&Reachable::is_seen));

        if let Some(to) = to {
            self.over = Some(to.of);
            self.brings_into_sight(world, &to);
        }

        None
    }

    fn is_a_button(&self, one: &Reachable) -> bool {
        self.buttons.iter().any(|button| button.of == one.of)
    }

    fn goes_on_through_the_list(
        &self,
        world: &mut World,
        list: &Reachable,
        along: usize,
        sign: f32,
    ) -> bool {
        let Some(scrolled) = self.laid.scrolled.get(&list.block) else {
            return false;
        };

        if scrolled.along != along || self.is_a_button(list) {
            return false;
        }

        let scale = self.laid.scales[list.block];
        let Some(mut scrolls) = world.get_mut::<Scrolls>(list.of) else {
            return false;
        };

        let at = scale.pixels(scrolls.at).clamp(0.0, scrolled.most);
        let to = (at + sign * scale.pixels(SCROLLED_BY_A_STEP)).clamp(0.0, scrolled.most);

        if to == at {
            return false;
        }

        scrolls.at = to / scale.a_unit;

        true
    }

    pub fn stands_on(&mut self, button: Option<Entity>) {
        self.over = button;
    }

    pub fn brings_what_is_over_into_sight(&self, world: &mut World) {
        if let Some(over) = self.over.and_then(|over| self.reachable(over)) {
            self.brings_into_sight(world, over);
        }
    }

    pub(super) fn brings_into_sight(&self, world: &mut World, button: &Reachable) -> bool {
        let Some((list, scrolled)) = button
            .list
            .and_then(|list| Some((list, *self.laid.scrolled.get(&list)?)))
        else {
            return false;
        };
        let Scrolled { inside, along, .. } = scrolled;

        let before = inside.at[along] - button.rect.at[along];
        let past =
            button.rect.at[along] + button.rect.size[along] - inside.at[along] - inside.size[along];

        let [before, past] = if along == 0 && self.laid.mirrors[list] {
            [past, before]
        } else {
            [before, past]
        };

        if before > 0.0 {
            self.scrolls_by(world, list, -before)
        } else if past > 0.0 {
            self.scrolls_by(world, list, past.min(-before))
        } else {
            false
        }
    }

    pub(super) fn scrolls_by(&self, world: &mut World, list: usize, pixels: f32) -> bool {
        let Some(scrolled) = self.laid.scrolled.get(&list) else {
            return false;
        };
        let to = (scrolled.at + pixels).clamp(0.0, scrolled.most);

        if let Some(mut scrolls) = world.get_mut::<Scrolls>(self.laid.shown[list].of)
            && to != scrolled.at
        {
            scrolls.at = to / self.laid.scales[list].a_unit;

            return true;
        }

        false
    }

    fn looks_through_what_is_typed(&mut self, at: [f32; 2], units: f32) -> bool {
        let is_over = self
            .typed_in()
            .and_then(|of| self.reachable(of))
            .filter(|field| self.laid.is_at(field, at))
            .is_some_and(|field| match &self.laid.shown[field.block].does {
                Does::Type(written) => written.is_of_lines(),
                _ => false,
            });

        if let Some(typing) = self.typing.as_mut().filter(|_| is_over) {
            typing.slid += units;
            typing.is_looked_through = true;
        }

        is_over
    }

    pub fn scrolls(&mut self, world: &mut World, at: [f32; 2], units: f32) -> bool {
        if self.looks_through_what_is_typed(at, units) {
            return true;
        }

        let mut opened = self
            .laid
            .order
            .iter()
            .rev()
            .filter(|ordered| !ordered.closes);

        let list = opened.find(|ordered| {
            let is_under = |scrolled: &Scrolled| {
                let cut = self.laid.within[ordered.block].cut;

                scrolled.most > 0.0
                    && scrolled.inside.cut_to(cut.as_ref()).holds(at)
                    && !self.laid.is_cut_by_a_corner(ordered.block, at)
            };

            self.laid.scrolled.get(&ordered.block).is_some_and(is_under)
                && self
                    .laid
                    .is_reached(ordered.block, self.laid.innermost_that_keeps(&self.opened))
        });

        if let Some(list) = list {
            self.scrolls_by(
                world,
                list.block,
                self.laid.scales[list.block].pixels(units),
            );
        }

        list.is_some()
    }

    pub fn chooses(&mut self, world: &mut World) -> Option<Entity> {
        self.chooses_by(world, Hand::OfTheKeys)
    }

    pub(super) fn chooses_by(&mut self, world: &mut World, hand: Hand) -> Option<Entity> {
        if self.carried.is_some() {
            self.is_set_down(self.over);

            return None;
        }

        self.rests.is_hushed = true;

        let over = self
            .over
            .and_then(|over| self.reachable(over))
            .filter(|over| self.is_a_button(over))?
            .of;

        if self.typing.as_ref().is_some_and(|typing| typing.of == over) {
            return self.is_done_typing();
        }

        if world
            .get::<Drags>(over)
            .is_some_and(|drags| drags.by_choosing)
        {
            self.is_picked_up(world, over, hand);

            return None;
        }

        if self.opens_or_closes(over) {
            return self.has_opened(over).then_some(over);
        }

        self.settles_on(world, over);
        self.closes_once_chosen(world, over);

        if let Some(mut tick) = world.get_mut::<Tick>(over) {
            tick.is_ticked = !tick.is_ticked;
        } else if world.get::<Slider>(over).is_some() {
            return None;
        } else if world.get::<Field>(over).is_some() {
            let before = world
                .get::<Words>(over)
                .map(|words| words.says.clone())
                .unwrap_or_default();

            self.typing = Some(Typing::begun(over, before));

            return None;
        }

        Some(over)
    }

    pub fn presses(&mut self, world: &mut World, at: [f32; 2], chooses: bool) -> Option<Entity> {
        if self.presses_beside_what_is_open(at) || self.keeps_from(at) {
            return None;
        }

        let over = self.points_at(Some(at))?;
        let times = self.pressed.map_or(1, |before| {
            let is_again = before.of == over
                && before.since <= PRESSED_AGAIN_WITHIN
                && apart(before.at, at) <= PRESSED_AGAIN_AS_NEAR_AS;

            if is_again {
                before.times % PRESSES_THAT_DIFFER + 1
            } else {
                1
            }
        });

        self.pressed = Some(Pressed {
            of: over,
            at,
            since: Duration::ZERO,
            times,
            has_moved: false,
            grips: [0; 2],
        });
        self.held = Some(Held {
            of: over,
            by_the_keys: false,
        });

        if world.get::<Drags>(over).is_some() {
            self.dragging = Some(over);
            self.rests.is_hushed = true;

            return None;
        }

        if world.get::<Slider>(over).is_some() {
            self.dragging = Some(over);

            return self.drags(world, at);
        }

        if self.typed_in() == Some(over) {
            self.breaks_off_what_is_composed();
        } else {
            let chosen = self.chooses(world);

            if self.typed_in() != Some(over) {
                return chosen;
            }
        }

        self.dragging = Some(over);
        self.presses_into_the_text(world, at, chooses);

        None
    }

    pub fn is_pressed_twice(&self, of: Entity) -> bool {
        self.pressed
            .is_some_and(|pressed| pressed.of == of && pressed.times == 2)
    }

    pub fn hears_the_second_button_of(&self, of: Entity) -> bool {
        self.carried.is_none() && self.buttons.iter().any(|button| button.of == of)
    }

    pub fn presses_by_the_second_button(&self, at: [f32; 2]) -> Option<Entity> {
        if self.carried.is_some() {
            return None;
        }

        self.buttons
            .iter()
            .rev()
            .find(|button| self.laid.is_at(button, at))
            .map(|button| button.of)
    }

    pub(super) fn page(&mut self, world: &World, of: Entity) -> Option<Page> {
        let block = self.reachable(of)?.block;
        let field = world.get::<Field>(of)?;

        let (worn, _) = Worn::by(world, of, self.sees);
        let words = worn.over_any(world.get::<Words>(of));

        let written = Written::of(field, words.as_ref(), None);
        let penned = self.laid.penned(
            &mut self.pen.as_mut()?.faces,
            (block, &written),
            self.typing.as_ref(),
        );

        let places = written.lines(&penned.shaped, penned.at);

        let high = penned.shaped.rows.first().map_or(1.0, |row| row.high);
        let rows_shown = (self.laid.inside(block).size[1] / high) as usize;

        Some(Page {
            written,
            rows_shown,
            places,
        })
    }

    fn word_under(world: &World, of: Entity, at: usize) -> [usize; 2] {
        let says = world.get::<Words>(of).map_or("", |words| &words.says);
        let is_secret = world.get::<Field>(of).is_some_and(|field| field.is_secret);

        if is_secret {
            return [0, says.len()];
        }

        let word = word_at(says, at);

        [word.start, word.end]
    }

    fn presses_into_the_text(&mut self, world: &World, at: [f32; 2], chooses: bool) {
        let Some(of) = self.typed_in() else {
            return;
        };
        let Some(Page {
            places, written, ..
        }) = self.page(world, of)
        else {
            return;
        };
        let (Some(typing), Some(pressed)) = (&mut self.typing, &mut self.pressed) else {
            return;
        };

        let nearest = places.nearest_to(at);

        pressed.grips = match pressed.times {
            1 => [nearest; 2],
            2 => Self::word_under(world, of, places.letter_under(at)),
            _ => [0, written.letters_end()],
        };

        let [from, to] = pressed.grips;

        typing.caret = if pressed.times == 1 {
            typing.caret.goes(nearest, chooses)
        } else {
            Caret { at: to, from }
        };

        if chooses && pressed.times == 1 {
            pressed.grips = [typing.caret.from; 2];
        }
    }

    fn drags_through_the_text(&mut self, world: &World, at: [f32; 2]) {
        let Some(mut pressed) = self.pressed else {
            return;
        };

        pressed.has_moved |= apart(pressed.at, at) > MOVED_FARTHER_THAN;
        self.pressed = Some(pressed);

        if !pressed.has_moved {
            return;
        }

        let Some(Page { places, .. }) = self.page(world, pressed.of) else {
            return;
        };
        let nearest = places.nearest_to(at);

        let [starts, ends] = if pressed.times == 1 {
            [nearest; 2]
        } else {
            Self::word_under(world, pressed.of, places.letter_under(at))
        };
        let [from, to] = pressed.grips;

        if let Some(typing) = &mut self.typing {
            typing.caret = if starts < from {
                Caret {
                    at: starts,
                    from: to,
                }
            } else {
                Caret {
                    at: ends.max(to),
                    from,
                }
            };
        }
    }

    pub fn drags(&mut self, world: &mut World, at: [f32; 2]) -> Option<Entity> {
        if self.barred.is_some() {
            self.drags_the_bar(world, at);

            return None;
        }

        if self.carried.is_some() {
            self.points_at(Some(at));

            return None;
        }

        let of = self.dragging?;

        if world.get::<Drags>(of).is_some() {
            if self
                .pressed
                .is_some_and(|pressed| apart(pressed.at, at) > PICKED_UP_FARTHER_THAN)
            {
                self.is_picked_up(world, of, Hand::OfThePointer { at, is_held: true });
            }

            return None;
        }

        if self.typed_in() == Some(of) {
            self.drags_through_the_text(world, at);

            return None;
        }

        let block = self.reachable(of)?.block;
        let Does::Slide(shown) = &self.laid.shown[block].does else {
            return None;
        };

        let inside = self.laid.inside(block);
        let mirrors = self.laid.mirrors[block];

        let knob = self.laid.scales[block]
            .track(shown, &inside, mirrors)
            .knob
            .size[0];

        let along = (at[0] - inside.at[0] - knob / 2.0) / (inside.size[0] - knob).max(1.0);
        let share = if mirrors { 1.0 - along } else { along };

        let mut slider = world.get_mut::<Slider>(of)?;

        let to = slider.at_a_share(share);

        if slider.at == to {
            return None;
        }

        slider.at = to;

        Some(of)
    }

    pub fn lets_go(&mut self, world: &mut World) -> Option<Entity> {
        self.held = self.held.filter(|held| held.by_the_keys);

        if self.barred.take().is_some() {
            return None;
        }

        if self.is_carried_by_a_held_pointer() {
            self.is_set_down(self.over);

            return None;
        }

        let dragged = self.dragging.take()?;

        if world.get::<Drags>(dragged).is_none() || !self.is_there(dragged) {
            return None;
        }

        let at = self.pressed?.at;

        self.over = Some(dragged);

        self.chooses_by(world, Hand::OfThePointer { at, is_held: false })
    }

    fn breaks_off_what_is_composed(&mut self) {
        if let Some(typing) = &mut self.typing
            && typing.composed.take().is_some()
        {
            self.breaks_off = true;
        }
    }

    pub fn is_done_typing(&mut self) -> Option<Entity> {
        self.breaks_off_what_is_composed();

        self.typing.take().map(|typing| typing.of)
    }

    fn goes(
        &mut self,
        world: &World,
        caret: Caret,
        toward: Toward,
        chooses: bool,
    ) -> Option<Caret> {
        let Page {
            written,
            rows_shown,
            places,
        } = self.page(world, self.typed_in()?)?;
        let says = world
            .get::<Words>(self.typed_in()?)
            .map_or("", |words| &words.says);

        let goes_along = self.typing.as_mut()?.goes_along.take();
        let chosen = caret.chosen();
        let ends_across = |leftmost: bool| {
            let [start, end] = [chosen.start, chosen.end];

            let [first, last] = [start, end].map(|said| places.at(said));

            let is_in_order = if first.row == last.row {
                first.x <= last.x
            } else {
                !places.runs_left_at(start)
            };

            if is_in_order == leftmost { start } else { end }
        };
        let only_lets_go = !chooses && !chosen.is_empty();

        let to = match toward {
            Toward::Left if only_lets_go => ends_across(true),
            Toward::Right if only_lets_go => ends_across(false),
            Toward::Left => places.left_of(caret.at),
            Toward::Right => places.right_of(caret.at),
            Toward::First => 0,
            Toward::Last => says.len(),
            Toward::Start => places.ends_of_the_row(caret.at)[0],
            Toward::End => places.ends_of_the_row(caret.at)[1],

            Toward::Up | Toward::Down | Toward::PageUp | Toward::PageDown => {
                let along = goes_along.unwrap_or_else(|| places.x_of(caret.at));
                let a_page = rows_shown.saturating_sub(1).max(1) as isize;

                let (rows, end) = match toward {
                    Toward::Up => (-1, 0),
                    Toward::Down => (1, says.len()),
                    Toward::PageUp => (-a_page, 0),
                    _ => (a_page, says.len()),
                };

                self.typing.as_mut()?.goes_along = Some(along);

                places.rows_on(caret.at, rows, along).unwrap_or(end)
            }

            Toward::WordLeft if written.is_secret => 0,
            Toward::WordRight if written.is_secret => says.len(),

            Toward::WordLeft | Toward::WordRight => {
                if (toward == Toward::WordLeft) == places.runs_left_at(caret.at) {
                    word_after(says, caret.at)
                } else {
                    word_before(says, caret.at)
                }
            }
        };

        Some(caret.goes(to, chooses))
    }

    pub fn what_is_typed<'a>(&self, world: &'a World) -> Option<(&'a str, Caret)> {
        let typing = self.typing.as_ref()?;
        let says = world
            .get::<Words>(typing.of)
            .map_or("", |words| &words.says);

        Some((says, typing.caret.held_in(says)))
    }

    pub fn is_over_a_field(&self, world: &World, at: [f32; 2]) -> bool {
        self.buttons
            .iter()
            .rev()
            .find(|button| self.laid.is_at(button, at))
            .is_some_and(|button| world.get::<Field>(button.of).is_some())
    }

    pub fn take_what_is_selected(&mut self, world: &World) -> Option<String> {
        if self.is_dragged() {
            return None;
        }

        let typing = self.typing.as_mut()?;
        let is_secret = world
            .get::<Field>(typing.of)
            .is_none_or(|field| field.is_secret);
        let says = world
            .get::<Words>(typing.of)
            .map_or("", |words| &words.says);

        let chosen = typing.caret.held_in(says).chosen();

        if is_secret || chosen.is_empty() {
            typing.offered = None;

            return None;
        }

        let selected = &says[chosen];

        if typing.offered.as_deref() == Some(selected) {
            return None;
        }

        typing.offered = Some(selected.to_owned());
        typing.offered.clone()
    }

    fn pastes_at(&mut self, world: &mut World, at: [f32; 2], says: &str) -> Option<Entity> {
        let over = self
            .points_at(Some(at))
            .filter(|over| world.get::<Field>(*over).is_some())?;

        let done = if self.typed_in() == Some(over) {
            None
        } else {
            let done = self.is_done_typing();

            self.chooses(world);

            done
        };

        let nearest = self.page(world, over)?.places.nearest_to(at);

        self.typing.as_mut()?.caret = Caret::standing(nearest);
        self.types(world, Stroke::Writes(says.to_owned()));

        done
    }

    pub fn types(&mut self, world: &mut World, stroke: Stroke) -> Option<Entity> {
        if let Stroke::PastesAt { at, says } = &stroke {
            return self.pastes_at(world, *at, says);
        }

        if self.typed_in().is_none() && self.is_open() {
            return self.is_typed_where_it_is_open(world, stroke);
        }

        let of = self.typed_in()?;
        let Some(field) = world.get::<Field>(of).cloned() else {
            return self.is_done_typing();
        };

        if world.get::<Words>(of).is_none() {
            world.entity_mut(of).insert(Words::default());
        }

        let is_of_the_input_method = matches!(
            stroke,
            Stroke::Composes { .. } | Stroke::Writes(_) | Stroke::TakesBack { .. }
        );

        if !is_of_the_input_method {
            self.breaks_off_what_is_composed();
        }

        let mut words = world.get_mut::<Words>(of)?;
        let typing = self.typing.as_mut()?;

        typing.caret = typing.caret.held_in(&words.says);
        typing.is_looked_through = false;

        if !matches!(stroke, Stroke::Goes { .. }) {
            typing.goes_along = None;
        }

        let is_of_lines = field.shows_lines() > 1;
        let kept = |says: &str| {
            if is_of_lines {
                in_lines(says)
            } else {
                on_one_line(says)
            }
        };
        let caret = typing.caret;
        let chosen = caret.chosen();
        let all = words.says.len();
        let most = field.holds();

        match stroke {
            Stroke::Letter(letter) => {
                let letter = kept(letter.encode_utf8(&mut [0; 4]));

                if !letter.is_empty() {
                    typing.caret = put_in(&mut words.says, caret, &letter, most);
                }
            }

            Stroke::Writes(says) => {
                typing.composed = None;
                typing.caret = put_in(&mut words.says, caret, &kept(&says), most);
            }

            Stroke::PastesAt { .. }
            | Stroke::AsksOf { .. }
            | Stroke::PressesTwice { .. }
            | Stroke::PressesSecond { .. } => {}

            Stroke::Composes {
                says,
                caret: within,
            } => {
                typing.composed = Composed::of(&says, within);

                if typing.composed.is_some() {
                    typing.caret = put_in(&mut words.says, caret, "", most);
                }
            }

            Stroke::TakesBack { before, after } => {
                typing.caret = take_back(&mut words.says, caret, [before, after]);
            }

            Stroke::Takes(taken) => {
                let says = &words.says;
                let from = match taken {
                    _ if !chosen.is_empty() => caret.from,
                    Taken::WordBack if field.is_secret => 0,
                    Taken::WordAhead if field.is_secret => all,
                    Taken::Back => before(says, caret.at),
                    Taken::Ahead => after(says, caret.at),
                    Taken::WordBack => word_before(says, caret.at),
                    Taken::WordAhead => word_after(says, caret.at),
                };
                let taken = Caret { at: caret.at, from };

                typing.caret = put_in(&mut words.says, taken, "", most);
            }

            Stroke::ChoosesAll => typing.caret = Caret { at: all, from: 0 },

            Stroke::Copies | Stroke::Cuts if field.is_secret || chosen.is_empty() => {}

            Stroke::Copies => self.copied = Some(words.says[chosen].to_owned()),

            Stroke::Cuts => {
                self.copied = Some(words.says[chosen].to_owned());
                typing.caret = put_in(&mut words.says, caret, "", most);
            }

            Stroke::Goes { toward, chooses } => {
                let to = self.goes(world, caret, toward, chooses)?;

                self.typing.as_mut()?.caret = to;
            }

            Stroke::Breaks if is_of_lines => {
                typing.caret = put_in(&mut words.says, caret, "\n", most);
            }

            Stroke::Breaks | Stroke::Done => return self.is_done_typing(),

            Stroke::GivesUp => {
                words.says.clone_from(&typing.before);
                self.typing = None;
            }
        }

        None
    }
}
