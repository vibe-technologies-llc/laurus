use std::{collections::BTreeMap, mem};

pub mod slabs;

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::ChildOf,
    lifecycle::RemovedComponents,
    query::{Has, With, Without},
    system::{Query, SystemState},
    world::{Ref, World as Entities, WorldId},
};
use laurus_physics::{Body, Breaks, Cloth, Shard, Soft, Softened, Walker};
use laurus_render::{Lamp, Placing, Placings, Stillness};
use laurus_scene::{
    Figure, FlatShape, Id, Model, River, Rows, Sprite, Standing, Static, Terrain, Tide, Tilemap,
    Water,
};

use crate::{
    along::Shown,
    breaking::flat::Asunder,
    cloths::Draped,
    figures::CutOut,
    hidden::OutOfSight,
    meanings::{Coloured, Meant, as_meant, as_meant_with},
    models::{Dressing, Guise, Models, broken::LookedThrough},
    motion::Posture,
    parallax::Layers,
    placed::slabs::{Slabs, Stands},
    rivers::Rivers,
    shapes::Shapes,
    sprites::{Followed, METRES_A_LAYER, Sprites},
    terrains::Terrains,
    water::Waters,
};

const DEEPEST_HANGING: usize = 64;

type Showing<'a> = (
    Entity,
    (&'a Model, Option<&'a Meant<Model>>),
    &'a Standing,
    Option<&'a Posture>,
    Option<&'a Static>,
    (Dressing<'a>, Option<&'a Draped>, Option<&'a Figure>),
);
type MayStandOtherwise = (
    Entity,
    (Ref<'static, Model>, Option<Ref<'static, Meant<Model>>>),
    Ref<'static, Standing>,
    Option<Ref<'static, Posture>>,
    Option<Ref<'static, Static>>,
    (Option<Ref<'static, Cloth>>, Option<Ref<'static, Soft>>),
    (
        Option<Ref<'static, Breaks>>,
        Option<Ref<'static, LookedThrough>>,
    ),
    Option<Ref<'static, Shard>>,
    (Option<Ref<'static, Draped>>, Option<Ref<'static, Figure>>),
);
type Sheets<'a> = (
    &'a Terrains,
    &'a Waters,
    &'a Rivers,
    &'a [(Entity, Placing)],
);
type Shows = (With<Model>, With<Standing>, Without<OutOfSight>);
type Carries = (Has<Body>, Has<Walker>, Has<Softened>);
type Hanging<'w, 's> = Query<'w, 's, (Option<&'static ChildOf>, Carries)>;
type Asked = (
    Query<'static, 'static, MayStandOtherwise, Without<OutOfSight>>,
    Query<'static, 'static, Entity, Shows>,
    Hanging<'static, 'static>,
    RemovedComponents<'static, 'static, Meant<Model>>,
);

enum StandOtherwise {
    All,
    These(Vec<Entity>),
}

struct Asking {
    of: WorldId,
    asked: SystemState<Asked>,
    changes_of_the_models: u64,
}

struct InThePlane<P: Component> {
    slots: EntityHashMap<Vec<u32>>,
    among: EntityHashMap<f64>,
    followed: Option<Followed<P>>,
    changes: u64,
}

pub struct LaidFlat<'a> {
    pub sprites: &'a Sprites,
    pub shapes: &'a Shapes,
    pub is_flat: bool,
}

#[derive(Default)]
pub struct Placed {
    placings: Placings,
    asking: Option<Asking>,
    models: EntityHashMap<Vec<u32>>,
    figures_among: EntityHashMap<f64>,
    slabs: Slabs,
    is_flat: bool,
    lit: BTreeMap<Entity, Vec<Lamp>>,
    sheets: BTreeMap<Entity, Vec<u32>>,
    along: BTreeMap<(Entity, u64), (u64, Vec<u32>)>,
    sprites: InThePlane<Sprite>,
    shapes: InThePlane<FlatShape>,
    flat: BTreeMap<(Entity, u32), Vec<u32>>,
    told_it_moves: EntityHashSet,
}

fn is_carried(hanging: &Hanging<'_, '_>, entity: Entity) -> bool {
    let mut at = Some(entity);

    for _ in 0..DEEPEST_HANGING {
        let Some((parent, (has_a_body, walks, is_soft))) =
            at.and_then(|entity| hanging.get(entity).ok())
        else {
            return false;
        };

        if has_a_body || walks || is_soft {
            return true;
        }

        at = parent.map(ChildOf::parent);
    }

    false
}

impl<P: Component> Default for InThePlane<P> {
    fn default() -> Self {
        Self {
            slots: EntityHashMap::default(),
            among: EntityHashMap::default(),
            followed: None,
            changes: 0,
        }
    }
}

impl<P: Component> InThePlane<P> {
    fn takes_what_stands_otherwise_among(&mut self, among: &EntityHashMap<f64>) -> Vec<Entity> {
        let stands_otherwise = self
            .among
            .iter()
            .filter(|(entity, _)| !among.contains_key(*entity))
            .chain(
                among
                    .iter()
                    .filter(|(entity, nearer)| self.among.get(*entity) != Some(nearer)),
            )
            .map(|(entity, _)| *entity)
            .filter(|entity| self.slots.contains_key(entity))
            .collect();

        self.among.clone_from(among);
        stands_otherwise
    }

    fn follow(
        &mut self,
        entities: &mut Entities,
        placings: &mut Placings,
        (changes, among): (u64, &EntityHashMap<f64>),
        stood: impl Fn(Entity, (&P, Option<Asunder>), (&Standing, &Layers)) -> Vec<Placing>,
    ) where
        P: Coloured,
    {
        let anew = self.changes != changes;

        self.changes = changes;

        let turned = self
            .followed
            .get_or_insert_with(|| Followed::new(entities))
            .follow(entities, anew);

        for entity in turned.gone {
            if let Some(mut slots) = self.slots.remove(&entity) {
                placings.stand_as(&mut slots, []);
            }
        }

        let stands_otherwise = self.takes_what_stands_otherwise_among(among);

        for entity in turned.changed.into_iter().chain(stands_otherwise) {
            let mut stood = entities
                .get::<P>(entity)
                .zip(entities.get::<Standing>(entity))
                .map(|(part, standing)| {
                    stood(
                        entity,
                        (
                            &as_meant(entities, entity, part),
                            Asunder::of(entities, entity),
                        ),
                        (standing, entities.resource::<Layers>()),
                    )
                })
                .unwrap_or_default();

            if let Some(nearer) = among.get(&entity) {
                for placing in &mut stood {
                    placing.at.z = *nearer;
                }
            }

            placings.stand_as(self.slots.entry(entity).or_default(), stood);
        }
    }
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
            .chain(self.sprites.slots.get(&entity))
            .chain(self.shapes.slots.get(&entity))
            .chain(
                self.along
                    .range((entity, 0)..=(entity, u64::MAX))
                    .map(|(_, (_, slots))| slots),
            )
            .chain(
                self.flat
                    .range((entity, 0)..=(entity, u32::MAX))
                    .map(|(_, slots)| slots),
            )
            .flatten()
            .copied()
    }

    pub fn follow(
        &mut self,
        entities: &mut Entities,
        models: &Models,
        (terrains, waters, rivers, screens): Sheets<'_>,
        LaidFlat {
            sprites,
            shapes,
            is_flat,
        }: LaidFlat<'_>,
    ) {
        let of = entities.id();

        if self.asking.as_ref().is_some_and(|asking| asking.of != of) {
            *self = Self::default();
        }

        let stand_otherwise = self.figures_that_stand_otherwise(sprites.among(), is_flat);

        for entity in entities.resource_mut::<Layers>().come_round() {
            self.is_taken_away(entity);
        }

        self.follow_the_models(entities, models, stand_otherwise);
        self.part_the_figures(entities, models);
        self.follow_the_sheets(entities, (terrains, waters, rivers, screens));
        self.sprites.follow(
            entities,
            &mut self.placings,
            (sprites.changes(), sprites.among()),
            |entity, sprite, standing| sprites.sprite_stood(entity, sprite, standing),
        );
        self.shapes.follow(
            entities,
            &mut self.placings,
            (shapes.changes(), sprites.among()),
            |entity, shape, standing| shapes.stood(entity, shape, standing),
        );
        self.follow_the_tilemaps(entities, sprites);
    }

    pub fn turn_the_sprites(&mut self, entities: &Entities, turned: &[Entity], sprites: &Sprites) {
        for &entity in turned {
            let Some((sprite, standing)) = entities
                .get::<Sprite>(entity)
                .zip(entities.get::<Standing>(entity))
            else {
                continue;
            };

            let stood = sprites.sprite_turned(
                entity,
                (
                    &as_meant(entities, entity, sprite),
                    Asunder::of(entities, entity),
                ),
                (standing, entities.resource::<Layers>()),
            );
            let slots = self.sprites.slots.entry(entity).or_default();

            self.placings.stand_as(slots, stood);
        }
    }

    pub fn follow_what_is_laid_along<'a>(
        &mut self,
        laid: impl Iterator<Item = ((Entity, u64), &'a Shown)>,
    ) {
        let mut before = mem::take(&mut self.along);

        for (of, shown) in laid {
            let mut stood = before.remove(&of);

            if stood
                .as_ref()
                .is_none_or(|(changed, _)| *changed != shown.changed)
            {
                let (changed, slots) = stood.get_or_insert_default();

                *changed = shown.changed;
                self.placings
                    .stand_as(slots, shown.placings.iter().cloned());
            }

            self.along.extend(stood.map(|stood| (of, stood)));
        }

        for (_, mut slots) in before.into_values() {
            self.placings.stand_as(&mut slots, []);
        }
    }

    fn figures_that_stand_otherwise(
        &mut self,
        among: &EntityHashMap<f64>,
        is_flat: bool,
    ) -> StandOtherwise {
        if mem::replace(&mut self.is_flat, is_flat) != is_flat {
            self.figures_among.clone_from(among);

            return StandOtherwise::All;
        }

        let moved = |entity: &&Entity| self.figures_among.get(*entity) != among.get(*entity);
        let otherwise = self
            .figures_among
            .keys()
            .filter(|entity| !among.contains_key(*entity))
            .chain(among.keys().filter(moved))
            .filter(|entity| self.models.contains_key(*entity))
            .copied()
            .collect();

        self.figures_among.clone_from(among);

        StandOtherwise::These(otherwise)
    }

    fn follow_the_models(
        &mut self,
        entities: &mut Entities,
        models: &Models,
        stand_otherwise: StandOtherwise,
    ) {
        let changes = models.changes();

        let mut asking = self.asking.take().unwrap_or_else(|| Asking {
            of: entities.id(),
            asked: SystemState::new(entities),
            changes_of_the_models: changes,
        });

        let are_dressed_otherwise = asking.changes_of_the_models != changes;

        asking.changes_of_the_models = changes;

        let (may_stand_otherwise, showing, hanging, mut gone_meant) = asking
            .asked
            .get_mut(entities)
            .expect("queries that only read a world");
        let all_that_show = showing.iter().len();

        for (
            entities,
            (dressed, meant),
            standing,
            postures,
            statics,
            (cloths, softs),
            (breaking, looked_through),
            shards,
            (draped, figures),
        ) in may_stand_otherwise
            .contiguous_iter()
            .expect("parts stand in tables")
        {
            let (dressed, are_dressed) = Rows::changed_among(dressed);
            let (meant, are_meant) = meant.map(Rows::changed_among).unzip();
            let (standing, have_moved) = Rows::changed_among(standing);
            let (postures, are_bent) = postures.map(Rows::changed_among).unzip();
            let (statics, are_stilled) = statics.map(Rows::changed_among).unzip();
            let (cloths, are_woven) = cloths.map(Rows::changed_among).unzip();
            let (softs, are_soft) = softs.map(Rows::changed_among).unzip();
            let (breaking, are_to_break) = breaking.map(Rows::changed_among).unzip();
            let (looked_through, are_looked_through) =
                looked_through.map(Rows::changed_among).unzip();
            let (shards, are_shards) = shards.map(Rows::changed_among).unzip();
            let (draped, are_draped) = draped.map(Rows::changed_among).unzip();
            let (figures, are_figured) = figures.map(Rows::changed_among).unzip();

            let changed = [
                are_dressed,
                are_meant.flatten(),
                have_moved,
                are_bent.flatten(),
                are_stilled.flatten(),
                are_woven.flatten(),
                are_soft.flatten(),
                are_to_break.flatten(),
                are_looked_through.flatten(),
                are_shards.flatten(),
                are_draped.flatten(),
                are_figured.flatten(),
            ];

            if changed.iter().all(Option::is_none) {
                continue;
            }

            let stands_otherwise = (0..entities.len())
                .filter(|row| changed.iter().flatten().any(|rows| rows.is_changed(*row)));

            for row in stands_otherwise {
                let posture = postures.map(|postures| &postures[row]);
                let still = statics.map(|statics| &statics[row]);
                let hangs = (
                    (
                        (
                            cloths.map(|cloths| &cloths[row]),
                            softs.map(|softs| &softs[row]),
                        ),
                        (
                            breaking.map(|breaking| &breaking[row]),
                            looked_through.map(|through| &through[row]),
                        ),
                        shards.map(|shards| &shards[row]),
                    ),
                    draped.map(|draped| &draped[row]),
                    figures.map(|figures| &figures[row]),
                );

                self.shows(
                    (
                        entities[row],
                        (&dressed[row], meant.map(|meant| &meant[row])),
                        &standing[row],
                        posture,
                        still,
                        hangs,
                    ),
                    &hanging,
                    models,
                );
            }
        }

        let gone_meant: Vec<Entity> = gone_meant.read().collect();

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

        let these = match stand_otherwise {
            StandOtherwise::All => None,

            StandOtherwise::These(mut these) => (!are_dressed_otherwise).then(|| {
                these.extend(gone_meant);
                these
            }),
        };

        if these.as_ref().is_none_or(|these| !these.is_empty()) {
            self.shows_again(entities, models, these);
        }

        self.asking = Some(asking);
    }

    fn shows_again(
        &mut self,
        entities: &mut Entities,
        models: &Models,
        these: Option<Vec<Entity>>,
    ) {
        let mut all = entities.query_filtered::<Showing<'_>, Without<OutOfSight>>();

        let mut hanging = SystemState::<Hanging<'static, 'static>>::new(entities);

        let hanging = hanging
            .get(entities)
            .expect("a query that only reads a world");

        match these {
            None => {
                for one in all.iter(entities) {
                    self.shows(one, &hanging, models);
                }
            }

            Some(these) => {
                for one in these
                    .into_iter()
                    .filter_map(|entity| all.get(entities, entity).ok())
                {
                    self.shows(one, &hanging, models);
                }
            }
        }
    }

    fn part_the_figures(&mut self, entities: &mut Entities, models: &Models) {
        let changed = self
            .slabs
            .part(|entity| entities.get::<Id>(entity).cloned());

        if !changed.is_empty() {
            self.shows_again(entities, models, Some(changed));
        }
    }

    fn is_taken_away(&mut self, entity: Entity) {
        if let Some(slots) = self.models.get_mut(&entity) {
            self.placings.stand_as(slots, []);
        }
    }

    fn stillness_of(
        &mut self,
        entity: Entity,
        (posture, still): (Option<&Posture>, Option<&Static>),
        hanging: &Hanging<'_, '_>,
    ) -> Stillness {
        let moves = posture.is_some() || is_carried(hanging, entity);

        if !moves {
            return still.map_or(Stillness::Stands, |_| Stillness::Still);
        }

        if still.is_some() && self.told_it_moves.insert(entity) {
            tracing::warn!(
                ?entity,
                "something said to be static is posed or hangs from a body, so it is lit as what moves"
            );
        }

        Stillness::Moves
    }

    fn shows(
        &mut self,
        (entity, (model, meant), standing, posture, still, (dressing, draped, part)): Showing<'_>,
        hanging: &Hanging<'_, '_>,
        models: &Models,
    ) {
        let model = as_meant_with(model, meant);
        let stillness = self.stillness_of(entity, (posture, still), hanging);
        let (.., shard) = dressing;
        let shard = shard.map(|shard| shard.number);

        let slots = self.models.entry(entity).or_default();
        let Some(held) = models.worn_by(&model, Guise::of(dressing)) else {
            self.placings.stand_as(slots, []);
            self.lit.remove(&entity);
            self.slabs.forgets(entity);

            return;
        };

        let whose = entity.index_u32();
        let among = self.figures_among.get(&entity).copied();
        let pieces = held.pieces();

        match held.reach(shard) {
            Some(reach) if self.is_flat && among.is_none() && pieces > 0 => {
                let layer = part.map_or(0, |part| part.layer);
                let base = standing.at.z + f64::from(layer) * METRES_A_LAYER;

                self.slabs
                    .stands(entity, Stands::of(reach, standing, base, pieces));
            }

            _ => self.slabs.forgets(entity),
        }

        let cut_out = CutOut {
            part,
            among,
            is_flat: self.is_flat,
            slab: self.slabs.of(entity),
        };

        match draped.and_then(|draped| held.hung(whose, &model, draped)) {
            Some(hung) => self.placings.stand_as(slots, hung),

            None => self.placings.stand_as(
                slots,
                held.stood(
                    whose,
                    &model,
                    standing,
                    posture,
                    (stillness, shard, cut_out),
                ),
            ),
        }

        let lamps: Vec<Lamp> = held
            .lit(&model, standing, posture)
            .filter(|_| shard.is_none())
            .collect();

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
        self.slabs.forgets(entity);
    }

    fn follow_the_tilemaps(&mut self, entities: &mut Entities, sprites: &Sprites) {
        let mut standing_tilemaps =
            entities.query_filtered::<(Entity, &Standing), (With<Tilemap>, Without<OutOfSight>)>();

        let seconds = entities
            .get_resource::<Tide>()
            .map_or(0.0, |tide| tide.shown);
        let mut stood = mem::take(&mut self.flat);

        for (entity, standing) in standing_tilemaps.iter(entities) {
            let stands = (standing, entities.resource::<Layers>());

            for (number, placings) in sprites.tilemap_stood_again(entity, stands, seconds) {
                let mut slots = stood.remove(&(entity, number)).unwrap_or_default();

                self.placings.stand_as(&mut slots, placings);
                self.flat.insert((entity, number), slots);
            }
        }

        for mut slots in stood.into_values() {
            self.placings.stand_as(&mut slots, []);
        }
    }

    fn follow_the_sheets(
        &mut self,
        entities: &mut Entities,
        (terrains, waters, rivers, screens): Sheets<'_>,
    ) {
        let mut standing_terrains =
            entities.query_filtered::<(Entity, &Standing), (With<Terrain>, Without<OutOfSight>)>();
        let mut standing_waters =
            entities.query_filtered::<(Entity, &Standing), (With<Water>, Without<OutOfSight>)>();

        let mut standing_rivers =
            entities.query_filtered::<Entity, (With<River>, Without<OutOfSight>)>();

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

        for (entity, placings) in waters.stood_in_rooms() {
            stands(entity, &mut placings.into_iter());
        }

        for entity in standing_rivers.iter(entities) {
            stands(entity, &mut rivers.stood(entity));
        }

        for (entity, placing) in screens {
            stands(*entity, &mut [placing.clone()].into_iter());
        }

        for mut slots in stood.into_values() {
            self.placings.stand_as(&mut slots, []);
        }
    }
}

#[cfg(test)]
mod tests;
