use std::{collections::BTreeMap, mem};

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    query::{With, Without},
    system::{Query, SystemState},
    world::{Ref, World as Entities, WorldId},
};
use laurus_render::{Lamp, Placing, Placings};
use laurus_scene::{Model, Standing, Terrain, Water};

use crate::{
    changed::Rows, models::Models, motion::Posture, regions::Afar, terrains::Terrains,
    water::Waters,
};

type Showing<'a> = (Entity, &'a Model, &'a Standing, Option<&'a Posture>);
type MayStandOtherwise = (
    Entity,
    Ref<'static, Model>,
    Ref<'static, Standing>,
    Option<Ref<'static, Posture>>,
);
type Shows = (With<Model>, With<Standing>, Without<Afar>);
type Asked = (
    Query<'static, 'static, MayStandOtherwise, Without<Afar>>,
    Query<'static, 'static, Entity, Shows>,
);

struct Asking {
    of: WorldId,
    asked: SystemState<Asked>,
    changes_of_the_models: u64,
}

#[derive(Default)]
pub struct Placed {
    placings: Placings,
    asking: Option<Asking>,
    models: EntityHashMap<Vec<u32>>,
    lit: BTreeMap<Entity, Vec<Lamp>>,
    sheets: BTreeMap<Entity, Vec<u32>>,
}

impl Placed {
    pub const fn placings(&self) -> &Placings {
        &self.placings
    }

    pub fn lamps(&self) -> impl Iterator<Item = Lamp> {
        self.lit.values().flatten().copied()
    }

    pub fn slots_of(&self, entity: Entity) -> impl Iterator<Item = u32> {
        let of_a_model = self.models.get(&entity);

        of_a_model
            .into_iter()
            .chain(self.sheets.get(&entity))
            .flatten()
            .copied()
    }

    pub fn follow(
        &mut self,
        entities: &mut Entities,
        models: &Models,
        (terrains, waters): (&Terrains, &Waters),
    ) {
        let of = entities.id();

        if self.asking.as_ref().is_some_and(|asking| asking.of != of) {
            *self = Self::default();
        }

        self.follow_the_models(entities, models);
        self.follow_the_sheets(entities, terrains, waters);
    }

    fn follow_the_models(&mut self, entities: &mut Entities, models: &Models) {
        let changes = models.changes();

        let mut asking = self.asking.take().unwrap_or_else(|| Asking {
            of: entities.id(),
            asked: SystemState::new(entities),
            changes_of_the_models: changes,
        });

        let are_dressed_otherwise = asking.changes_of_the_models != changes;

        asking.changes_of_the_models = changes;

        let (may_stand_otherwise, showing) = asking
            .asked
            .get(entities)
            .expect("queries that only read a world");
        let all_that_show = showing.iter().len();

        for (entities, dressed, standing, postures) in may_stand_otherwise
            .contiguous_iter()
            .expect("parts stand in tables")
        {
            let (dressed, are_dressed) = Rows::changed_among(dressed);
            let (standing, have_moved) = Rows::changed_among(standing);
            let (postures, are_bent) = postures.map(Rows::changed_among).unzip();

            let changed = [are_dressed, have_moved, are_bent.flatten()];

            if changed.iter().all(Option::is_none) {
                continue;
            }

            let stands_otherwise = (0..entities.len())
                .filter(|row| changed.iter().flatten().any(|rows| rows.is_changed(*row)));

            for row in stands_otherwise {
                let posture = postures.map(|postures| &postures[row]);

                self.shows(
                    (entities[row], &dressed[row], &standing[row], posture),
                    models,
                );
            }
        }

        if self.models.len() != all_that_show {
            let gone: Vec<Entity> = self
                .models
                .keys()
                .filter(|entity| !showing.contains(**entity))
                .copied()
                .collect();

            for entity in gone {
                self.is_gone(entity);
            }
        }

        if are_dressed_otherwise {
            let mut all = entities.query_filtered::<Showing<'_>, Without<Afar>>();

            for one in all.iter(entities) {
                self.shows(one, models);
            }
        }

        self.asking = Some(asking);
    }

    fn shows(&mut self, (entity, model, standing, posture): Showing<'_>, models: &Models) {
        let slots = self.models.entry(entity).or_default();
        let Some(held) = models.worn_by(model) else {
            self.placings.stand_as(slots, []);
            self.lit.remove(&entity);

            return;
        };

        self.placings.stand_as(
            slots,
            held.stood(entity.index_u32(), &model.file, standing, posture),
        );

        let lamps: Vec<Lamp> = held.lit(model, standing, posture).collect();

        if lamps.is_empty() {
            self.lit.remove(&entity);
        } else {
            self.lit.insert(entity, lamps);
        }
    }

    fn is_gone(&mut self, entity: Entity) {
        if let Some(mut slots) = self.models.remove(&entity) {
            self.placings.stand_as(&mut slots, []);
        }

        self.lit.remove(&entity);
    }

    fn follow_the_sheets(&mut self, entities: &mut Entities, terrains: &Terrains, waters: &Waters) {
        let mut standing_terrains =
            entities.query_filtered::<(Entity, &Standing), (With<Terrain>, Without<Afar>)>();
        let mut standing_waters =
            entities.query_filtered::<(Entity, &Standing), (With<Water>, Without<Afar>)>();

        let mut stood = mem::take(&mut self.sheets);

        let mut stands = |entity: Entity, placings: &mut dyn Iterator<Item = Placing>| {
            let mut slots = stood.remove(&entity).unwrap_or_default();

            self.placings.stand_as(&mut slots, placings);
            self.sheets.entry(entity).or_default().extend(slots);
        };

        for (entity, standing) in standing_terrains.iter(entities) {
            stands(entity, &mut terrains.stood(entity, standing));
        }

        for (entity, standing) in standing_waters.iter(entities) {
            stands(entity, &mut waters.stood(entity, standing).into_iter());
        }

        for mut slots in stood.into_values() {
            self.placings.stand_as(&mut slots, []);
        }
    }
}
