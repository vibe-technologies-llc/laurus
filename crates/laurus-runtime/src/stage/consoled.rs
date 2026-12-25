use std::mem;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, query::With, world::World};
use glam::{DVec3, Vec3};
use laurus_core::{Asking, Reading};
use laurus_physics::{Past, Physics};
use laurus_platform::{Event, Key, Writing};
use laurus_render::{Area, Gpu, Overlay, View};
use laurus_scene::{Id, Known, Standing};

use super::Stage;
use crate::{
    choices,
    console::{Lines, Typed, what_helps},
    error::Result,
    game::{Bound, Seat},
    interface::{
        Pointing, Strokes,
        console::{Asked, Console},
        writes_at,
    },
    reading::is_asked_of,
};

const FARTHEST_LOOKED_AT: f64 = 1000.0;
const AS_GOOD_AS_LOOKED_AT: f64 = 0.995;

#[derive(Default)]
pub struct Consoled {
    console: Option<Console>,
    is_open: bool,
    is_wished_for: bool,
    chosen: Option<Id>,
}

fn is_the_games_to_hear(event: &Event) -> bool {
    matches!(event, Event::Focused(_) | Event::Resized { .. })
}

impl Stage {
    pub const fn is_its_console_open(&self) -> bool {
        self.consoled.is_open
    }

    pub const fn wishes_for_its_console(&mut self) {
        self.consoled.is_wished_for = true;
    }

    pub fn closes_its_console(&mut self) {
        self.consoled.is_open = false;
        self.consoled.is_wished_for = false;
    }

    pub fn has_chosen(&mut self, chosen: Option<Id>) {
        if self.consoled.chosen == chosen {
            return;
        }

        self.consoled.chosen.clone_from(&chosen);

        if let Some(console) = &mut self.consoled.console
            && chosen.is_some()
        {
            console.is_said_to(chosen);
        }
    }

    fn named_itself_or_above(&self, entity: Entity) -> Option<Id> {
        let world = &self.game.world;
        let mut at = Some(entity);

        while let Some(entity) = at {
            if let Some(id) = world.get::<Id>(entity) {
                return Some(id.clone());
            }

            at = world.get::<ChildOf>(entity).map(ChildOf::parent);
        }

        None
    }

    pub fn is_looked_at(&mut self, from: DVec3, toward: Vec3) -> Option<Id> {
        let one = self.game.world.resource::<Seat>().watches;

        let met = self.game.world.resource::<Physics>().ray(
            from,
            toward,
            FARTHEST_LOOKED_AT,
            Past {
                one,
                others: &[],
                layers: "",
            },
        );

        if let Some(met) = met {
            return self.named_itself_or_above(met.entity);
        }

        let toward = toward.as_dvec3();
        let mut standing = self
            .game
            .world
            .query_filtered::<(Entity, &Id, &Standing), With<Id>>();

        standing
            .iter(&self.game.world)
            .filter(|(entity, ..)| Some(*entity) != one)
            .filter_map(|(_, id, standing)| {
                let along = (standing.at - from).try_normalize()?.dot(toward);

                (along > AS_GOOD_AS_LOOKED_AT).then_some((along, id))
            })
            .max_by(|(one, first), (other, second)| {
                one.total_cmp(other).then_with(|| second.cmp(first))
            })
            .map(|(_, id)| id.clone())
    }

    fn whom_a_line_is_for(&mut self, view: &View) -> Option<Id> {
        let is_there = |id: &Id| self.game.world.resource::<Known>().entity(id).is_some();

        if let Some(chosen) = self.consoled.chosen.clone().filter(is_there) {
            return Some(chosen);
        }

        let looked_at = self.is_looked_at(view.position, view.toward);

        looked_at.or_else(|| {
            let watches = self.game.world.resource::<Seat>().watches?;

            self.named_itself_or_above(watches)
        })
    }

    pub fn opens_its_console_as_wished(&mut self, gpu: &Gpu, view: &View) -> bool {
        let is_wished_for = mem::take(&mut self.consoled.is_wished_for);

        if !is_wished_for
            || self.consoled.is_open
            || !self.is_being_made
            || self.is_still()
            || self.stands_still().is_some()
        {
            return false;
        }

        let to = self.whom_a_line_is_for(view);
        let mut console = self.consoled.console.take().unwrap_or_else(|| {
            Console::new(
                self.screen_for_settings(gpu),
                self.game.scripting(),
                Typed::by_this_person(&self.settings),
            )
        });

        console.opens((&self.game.world.resource::<Bound>().0, self.caps()), to);
        self.consoled.console = Some(console);
        self.consoled.is_open = true;

        true
    }

    fn console(&mut self) -> Option<&mut Console> {
        self.consoled
            .console
            .as_mut()
            .filter(|_| self.consoled.is_open)
    }

    pub fn its_console_hears(
        &mut self,
        events: &[Event],
        world_in: Area,
        spells: &dyn Fn(Key) -> Option<char>,
    ) -> Option<Vec<Event>> {
        let larger = self.times_words_are_larger();
        let asked = self.console()?.hears(events, (world_in, larger), spells);

        for asked in asked {
            match asked {
                Asked::Nothing => {}
                Asked::Closes => self.consoled.is_open = false,
                Asked::Runs(line) => self.game.world.resource_mut::<Lines>().asks(line),
            }
        }

        Some(
            events
                .iter()
                .filter(|event| is_the_games_to_hear(event))
                .cloned()
                .collect(),
        )
    }

    pub(super) fn its_console_is_answered(&mut self) {
        let answers = self.game.world.resource_mut::<Lines>().take_answers();
        let speech = self.speech_as_asked();

        if let Some(console) = &mut self.consoled.console {
            for answer in &answers {
                console.is_answered(answer, &speech);
            }
        }
    }

    pub(super) fn shows_its_console(&mut self, world_in: Area, view: &View) -> Result<()> {
        if !self.consoled.is_open {
            return Ok(());
        }

        let speech = self.speech_as_asked();
        let Some(console) = &mut self.consoled.console else {
            return Ok(());
        };

        if let Some((says, caret)) = console.wants_help_with() {
            let to = console.to().cloned();
            let helped = what_helps(
                &mut self.game.world,
                console.scripting(),
                (&says, caret),
                to.as_ref(),
            );

            console.is_helped((says, caret), helped);
        }

        console.shows((world_in, view), &speech)
    }

    pub(super) fn overlay_of_its_console(&self) -> Option<Overlay<'_>> {
        self.consoled
            .console
            .as_ref()
            .filter(|_| self.consoled.is_open)
            .map(Console::overlay)
    }

    pub(super) fn is_told_with_its_console(&self, reading: &mut Reading) {
        if let Some(console) = &self.consoled.console
            && self.consoled.is_open
        {
            console.is_told_with(reading);
        }
    }

    pub(crate) fn is_asked(&mut self, asking: &Asking) {
        let is_of_the_console = self
            .console()
            .is_some_and(|console| console.is_asked(asking));

        if !is_of_the_console {
            is_asked_of(&mut self.game.world, asking.clone());
        }
    }

    pub(crate) fn writes_at(&mut self, world_in: Area) -> Option<Writing> {
        if let Some(console) = self.console() {
            return console.writes_at(world_in);
        }

        writes_at(&mut self.game.world, world_in)
    }

    pub(crate) fn typed_into(&mut self) -> &mut World {
        if self.consoled.is_open
            && let Some(console) = &mut self.consoled.console
        {
            return console.world();
        }

        &mut self.game.world
    }

    pub(crate) fn takes_what_was_pasted_into_its_console(&mut self) {
        if let Some(console) = self.console() {
            console.takes_its_strokes();
        }
    }

    pub(crate) fn lets_the_game_go(&mut self) {
        let world = &mut self.game.world;

        choices::gives_up_listening(world);

        let mut pointing = world.resource_mut::<Pointing>();

        pointing.at = None;
        pointing.has_moved = true;
        world.resource_mut::<Bound>().0.let_go();
        world.resource_mut::<Strokes>().lets_go();
    }
}

#[cfg(test)]
mod tests;
