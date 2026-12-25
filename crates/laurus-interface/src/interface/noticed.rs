use bevy_ecs::{
    change_detection::{ContiguousRef, DetectChanges},
    component::Component,
    entity::{Entity, EntityHashMap},
    hierarchy::ChildOf,
    query::{Or, QueryData, QueryState, With},
    system::{Query, Res, SystemState},
    world::{Ref, World, WorldId},
};
use laurus_scene::{EvenAtRest, Id, Known, MadeFrom, Order, Rows, Spelt};

use super::is_shown_by_itself;
use crate::{
    emphasis::Emphasised,
    parts::{
        Alternative, Aside, Bar, Button, Choice, Drags, Eyepiece, Field, Label, Panel, Picture,
        Scrolls, Slider, Style, TakesIn, Tick, Wears, Words,
    },
};

type Part<T> = Option<Ref<'static, T>>;

type Watched = (
    Entity,
    (
        Part<Panel>,
        Part<Words>,
        Part<Picture>,
        Part<Eyepiece>,
        Part<Bar>,
        Part<Style>,
        Part<Choice>,
    ),
    (
        Part<Id>,
        Part<Order>,
        Part<MadeFrom>,
        Part<ChildOf>,
        Part<Wears>,
        Part<Spelt>,
        Part<Emphasised>,
    ),
    (
        Part<Button>,
        Part<Label>,
        Part<Tick>,
        Part<Slider>,
        Part<Field>,
        Part<Scrolls>,
        Part<Alternative>,
        Part<Aside>,
        Part<Drags>,
        Part<TakesIn>,
    ),
);

type AnyThatCounts = (
    Or<(
        With<Panel>,
        With<Words>,
        With<Picture>,
        With<Eyepiece>,
        With<Bar>,
        With<Style>,
        With<Choice>,
    )>,
    EvenAtRest,
);

pub(super) type Parts<'w, 's> = <Watched as QueryData>::Item<'w, 's>;

type Asked = (
    Query<'static, 'static, Watched, AnyThatCounts>,
    Option<Res<'static, Known>>,
);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Made {
    parts: u32,
    is_shown: bool,
    is_a_style: bool,
    is_a_choice: bool,
}

struct Alike {
    made: Made,
    entities: Vec<Entity>,
}

#[derive(Default)]
struct Taking<'w> {
    parts: u32,
    asked: u32,
    changed: Vec<Rows<'w>>,
}

pub(super) struct Notices {
    of: WorldId,
    asked: SystemState<Asked>,
    each: QueryState<Watched, AnyThatCounts>,
    alike: Vec<Alike>,
    knows_ids: bool,
}

#[derive(Debug, Default, PartialEq, Eq)]
pub(super) struct Noticed {
    pub changed: Vec<Entity>,
    pub gone: Vec<Entity>,
    pub a_style: bool,
    pub a_choice: bool,
    pub who_is_known: bool,
}

impl Made {
    const fn is_a_block(self) -> bool {
        self.is_shown && !self.is_a_style
    }
}

impl<'w> Taking<'w> {
    fn has<T: Component>(&mut self, parts: Option<ContiguousRef<'w, T>>) -> bool {
        let bit = 1 << self.asked;

        self.asked += 1;

        let Some(parts) = parts else {
            return false;
        };

        self.parts |= bit;
        self.changed.extend(Rows::changed_in_any(parts));

        true
    }
}

impl Noticed {
    fn notes(&mut self, of: Entity, before: Option<Made>, now: Option<Made>) {
        for made in before.iter().chain(&now) {
            self.a_style |= made.is_a_style;
            self.a_choice |= made.is_a_choice;
        }

        if now.is_some_and(Made::is_a_block) {
            self.changed.push(of);
        } else if before.is_some_and(Made::is_a_block) {
            self.gone.push(of);
        }
    }
}

impl Notices {
    pub fn new(world: &mut World) -> Self {
        Self {
            of: world.id(),
            asked: SystemState::new(world),
            each: QueryState::new(world),
            alike: Vec::new(),
            knows_ids: false,
        }
    }

    pub fn is_of(&self, world: &World) -> bool {
        self.of == world.id()
    }

    pub fn parts_of<'w, 's>(&'s self, world: &'w World, of: Entity) -> Option<Parts<'w, 's>> {
        self.each
            .get_manual(world, of)
            .ok()
            .filter(|_| world.get_entity(of).is_ok_and(is_shown_by_itself))
    }

    pub fn bytes(&self) -> usize {
        self.alike
            .iter()
            .map(|alike| size_of_val(&alike.entities[..]))
            .sum()
    }

    pub fn blocks(&self) -> impl Iterator<Item = Entity> {
        self.alike
            .iter()
            .filter(|alike| alike.made.is_a_block())
            .flat_map(|alike| alike.entities.iter().copied())
    }

    pub fn count_of_blocks(&self) -> usize {
        self.alike
            .iter()
            .filter(|alike| alike.made.is_a_block())
            .map(|alike| alike.entities.len())
            .sum()
    }

    pub fn looks(&mut self, world: &World) -> Noticed {
        let (parts, known) = self
            .asked
            .get(world)
            .expect("queries that only read a world");

        self.each.update_archetypes(world);

        let mut noticed = Noticed {
            who_is_known: known.is_some() != self.knows_ids
                || known.as_ref().is_some_and(DetectChanges::is_changed),
            ..Noticed::default()
        };
        let mut stand_otherwise: Option<(usize, Vec<Alike>)> = None;
        let mut count = 0;

        self.knows_ids = known.is_some();

        let tables = parts.contiguous_iter().expect("parts stand in tables");

        for (at, (entities, shown, of_the_scene, beside)) in tables.enumerate() {
            let (panel, words, picture, eye, bar, style, choice) = shown;
            let (id, order, made_from, above, wears, spelt, emphasised) = of_the_scene;
            let (button, label, tick, slider, field, scrolls, option, aside, drags, takes) = beside;

            let mut taking = Taking::default();

            let is_shown = [
                taking.has(panel),
                taking.has(words),
                taking.has(picture),
                taking.has(eye),
                taking.has(bar),
            ]
            .contains(&true);
            let is_a_style = taking.has(style);
            let is_a_choice = taking.has(choice);

            taking.has(id);
            taking.has(order);
            taking.has(made_from);
            taking.has(above);
            taking.has(wears);
            taking.has(spelt);
            taking.has(emphasised);
            taking.has(button);
            taking.has(label);
            taking.has(tick);
            taking.has(slider);
            taking.has(field);
            taking.has(scrolls);
            taking.has(option);
            taking.has(aside);
            taking.has(drags);
            taking.has(takes);

            let made = Made {
                parts: taking.parts,
                is_shown,
                is_a_style,
                is_a_choice,
            };

            count = at + 1;

            if !taking.changed.is_empty() {
                for (row, of) in entities.iter().enumerate() {
                    if taking.changed.iter().any(|rows| rows.is_changed(row)) {
                        noticed.notes(*of, Some(made), Some(made));
                    }
                }
            }

            let stands_as_before = self
                .alike
                .get(at)
                .is_some_and(|before| before.made == made && before.entities == entities);

            if stand_otherwise.is_none() && stands_as_before {
                continue;
            }

            let (_, now) = stand_otherwise.get_or_insert_with(|| (at, Vec::new()));

            now.push(Alike {
                made,
                entities: entities.to_vec(),
            });
        }

        if stand_otherwise.is_none() && count < self.alike.len() {
            stand_otherwise = Some((count, Vec::new()));
        }

        if let Some((from, now)) = stand_otherwise {
            self.stand_otherwise(from, now, &mut noticed);
        }

        noticed
    }

    fn stand_otherwise(&mut self, from: usize, now: Vec<Alike>, noticed: &mut Noticed) {
        let mut before: EntityHashMap<Made> = self
            .alike
            .drain(from..)
            .flat_map(|alike| {
                alike
                    .entities
                    .into_iter()
                    .map(move |entity| (entity, alike.made))
            })
            .collect();

        for alike in &now {
            for entity in &alike.entities {
                let was = before.remove(entity);

                if was != Some(alike.made) {
                    noticed.notes(*entity, was, Some(alike.made));
                }
            }
        }

        for (entity, was) in before {
            noticed.notes(entity, Some(was), None);
        }

        self.alike.extend(now);
    }
}
