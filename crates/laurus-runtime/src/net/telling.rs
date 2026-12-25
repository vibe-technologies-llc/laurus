use std::{collections::BTreeMap, mem, sync::Arc};

use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::{ChildOf, Children},
    world::World,
};
use glam::DVec3;
use laurus_net::LARGEST_MESSAGE;
use laurus_physics::{Body, Soft, Walker, Walking};
use laurus_scene::{
    self as scene, Kind, MOST_BLOCKS_LAID_AT_ONCE, Mirror, Mirrored, Part, Parts, Place, Region,
    Registry, Room, Standing, Telling, Wire, Written,
};

use crate::{
    motion::goes_with_a_joint,
    net::moves::{Gone, Move},
};

pub const REACH: f32 = 200.0;
const TIMES_ITS_REACH_WHERE_IT_GOES: f64 = 1.1;
const BYTES_OF_A_PIECE: usize = 48 * 1024;
const BLOCKS_OF_A_PIECE: usize = MOST_BLOCKS_LAID_AT_ONCE / 4;
const LARGEST_OF_ONE: usize = LARGEST_MESSAGE - BYTES_OF_A_PIECE - 1024;

scene::part! {
    "shared" => Shared says "How near who joined a game must be to be told of it over the network, with all that hangs from it." {
        within: f32 = REACH, Kind::number(0.0, 1e6, "m"), "How near a player must be for it to be told to them, in metres.";
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Governs {
    ItselfWithin(f64),
    WhatIsInItWithin(f64),
}

impl Governs {
    const fn reach(self) -> f64 {
        match self {
            Self::ItselfWithin(reach) | Self::WhatIsInItWithin(reach) => reach,
        }
    }
}

#[derive(Default)]
pub struct Teller {
    mirror: Mirror,
    governed: EntityHashMap<Governs>,
}

#[derive(Default)]
pub struct Stir {
    changed: Vec<Entity>,
    gone: Vec<Entity>,
    governed_anew: Vec<Entity>,
}

#[derive(Clone)]
struct Told {
    number: u32,
    written: Arc<Written>,
    place: Option<Place>,
    strays: bool,
    is_cut_short: bool,
}

#[derive(Default)]
pub struct ToldTo {
    whole: Parts,
    told: EntityHashMap<Told>,
    near: EntityHashMap<bool>,
    pending: EntityHashSet,
    too_large: EntityHashSet,
    has_begun: bool,
    pub has_heard_it_all: bool,
}

pub struct Piece {
    pub bytes: Vec<u8>,
    blocks: usize,
    whole: Option<Parts>,
    told: Vec<(Entity, Option<Told>)>,
}

#[derive(Default)]
pub struct ToTell {
    pub pieces: Vec<Piece>,
    pub is_all_there_is: bool,
    pub moves: Vec<Move>,
}

fn above(world: &World, entity: Entity) -> impl Iterator<Item = Entity> {
    std::iter::successors(Some(entity), |entity| {
        world.get::<ChildOf>(*entity).map(ChildOf::parent)
    })
}

fn governs(world: &World, entity: Entity) -> Option<Governs> {
    let entity = world.get_entity(entity).ok()?;

    if let Some(shared) = entity.get::<Shared>() {
        return Some(Governs::ItselfWithin(shared.within.into()));
    }

    let goes_about = entity.contains::<Walker>()
        || entity.contains::<Soft>()
        || entity.get::<Body>().is_some_and(|body| !body.is_led());

    if goes_about {
        return Some(Governs::ItselfWithin(REACH.into()));
    }

    entity
        .get::<Region>()
        .map(|region| Governs::WhatIsInItWithin(region.reach.into()))
}

fn far_from(world: &World, entity: Entity, from: &[DVec3]) -> f64 {
    let Some(stands) = world.get::<Standing>(entity) else {
        return 0.0;
    };

    from.iter()
        .map(|from| from.distance(stands.at))
        .min_by(f64::total_cmp)
        .unwrap_or(0.0)
}

fn all_below(world: &World, entity: Entity, into: &mut EntityHashSet) {
    let mut left = vec![entity];

    while let Some(entity) = left.pop() {
        if into.insert(entity) {
            left.extend(world.get::<Children>(entity).into_iter().flatten());
        }
    }
}

fn says_the_same_place(one: &Written, other: &Written) -> bool {
    one.parts.get(Place::NAME) == other.parts.get(Place::NAME)
}

fn differs_beside_its_place(before: &Written, now: &Written) -> bool {
    let beside = |written: &Written| {
        (
            written.name.clone(),
            written.parent.clone(),
            written.order.clone(),
            written.from.clone(),
        )
    };

    beside(before) != beside(now)
        || before.grids != now.grids
        || !before
            .parts
            .iter()
            .filter(|(name, _)| *name != Place::NAME)
            .eq(now.parts.iter().filter(|(name, _)| *name != Place::NAME))
}

impl Told {
    fn of(held: &Mirrored) -> Self {
        Self {
            number: held.number,
            written: Arc::clone(&held.written),
            place: held.place.clone(),
            strays: false,
            is_cut_short: false,
        }
    }

    fn beside_its_place(&self, now: &Written) -> Self {
        let mut written = now.clone();

        if let Some(place) = self.written.parts.get(Place::NAME) {
            written.parts.insert(Place::NAME.to_owned(), place.clone());
        }

        Self {
            written: Arc::new(written),
            strays: true,
            is_cut_short: false,
            ..self.clone()
        }
    }

    fn cut_short_at(self, told: Option<Written>) -> Self {
        match told {
            Some(told) => Self {
                written: Arc::new(told),
                is_cut_short: true,
                ..self
            },
            None => self,
        }
    }

    fn is_seen_to_be_elsewhere(&self, held: &Mirrored) -> bool {
        match (&self.place, &held.place) {
            (Some(told), Some(now)) => now.is_seen_to_differ_from(told),
            (told, now) => told.is_some() != now.is_some(),
        }
    }
}

impl Teller {
    pub fn looks(&mut self, world: &mut World) -> Stir {
        let stirred = self.mirror.follows(world);
        let gone: Vec<Entity> = stirred.gone.iter().map(|(entity, _)| *entity).collect();
        let mut governed_anew = Vec::new();

        for entity in &gone {
            self.governed.remove(entity);
        }

        for entity in &stirred.changed {
            let governs = governs(world, *entity);
            let was = match governs {
                Some(governs) => self.governed.insert(*entity, governs),
                None => self.governed.remove(entity),
            };

            if was != governs {
                governed_anew.push(*entity);
            }
        }

        Stir {
            changed: stirred.changed,
            gone,
            governed_anew,
        }
    }

    pub fn number_of(&self, entity: Entity) -> Option<u32> {
        self.mirror.of(entity).map(|held| held.number)
    }

    fn is_shown(&self, world: &World, entity: Entity, to: &ToldTo) -> bool {
        above(world, entity).enumerate().all(|(up, above)| {
            if to.too_large.contains(&above) {
                return false;
            }

            match self.governed.get(&above) {
                Some(Governs::WhatIsInItWithin(_)) if up == 0 => true,
                Some(_) => to.near.get(&above).copied().unwrap_or(true),
                None => true,
            }
        })
    }

    fn waits_until_nearer(&self, world: &World, entity: Entity, from: &[DVec3]) -> bool {
        let is_governed = || above(world, entity).any(|above| self.governed.contains_key(&above));
        let has_a_place = || above(world, entity).any(|above| world.get::<Place>(above).is_some());

        far_from(world, entity, from) > f64::from(REACH) && has_a_place() && !is_governed()
    }

    fn comes_near_or_goes(&self, world: &World, to: &mut ToldTo, from: &[DVec3]) -> Vec<Entity> {
        to.near
            .retain(|entity, _| self.governed.contains_key(entity));

        self.governed
            .iter()
            .filter_map(|(entity, governs)| {
                let was_near = to.near.get(entity).copied();
                let reach = match was_near {
                    Some(true) => governs.reach() * TIMES_ITS_REACH_WHERE_IT_GOES,
                    Some(false) | None => governs.reach(),
                };
                let is_near = far_from(world, *entity, from) <= reach;

                to.near.insert(*entity, is_near);

                (was_near != Some(is_near)).then_some(*entity)
            })
            .collect()
    }

    fn looked_at(
        &self,
        world: &World,
        stir: &Stir,
        to: &mut ToldTo,
        from: &[DVec3],
    ) -> EntityHashSet {
        let mut looked_at = mem::take(&mut to.pending);
        let turned = self.comes_near_or_goes(world, to, from);

        if !mem::replace(&mut to.has_begun, true) {
            return self.mirror.entities().collect();
        }

        looked_at.extend(stir.changed.iter().chain(&stir.gone));

        for entity in turned.into_iter().chain(stir.governed_anew.iter().copied()) {
            let mut below = EntityHashSet::new();

            all_below(world, entity, &mut below);
            looked_at.extend(below);
        }

        for entity in &stir.changed {
            let hangs_from_another = to.told.get(entity).is_some_and(|told| {
                self.mirror
                    .of(*entity)
                    .is_some_and(|held| held.written.parent != told.written.parent)
            });

            if hangs_from_another {
                let mut below = EntityHashSet::new();

                all_below(world, *entity, &mut below);
                looked_at.extend(below);
            }
        }

        looked_at
    }

    pub fn to_tell(
        &self,
        world: &World,
        registry: &Registry,
        stir: &Stir,
        to: &mut ToldTo,
        from: &[DVec3],
        room: usize,
    ) -> ToTell {
        let looked_at = self.looked_at(world, stir, to, from);
        let mut batch = Batch::with_room(registry, room);
        let mut moves = Vec::new();
        let mut going = Vec::new();
        let mut strays = Vec::new();
        let mut in_order: BTreeMap<(usize, u32), (Entity, &Mirrored)> = BTreeMap::new();

        if to.whole != *self.mirror.whole() {
            batch.tells_the_whole(&to.whole, self.mirror.whole());
        }

        for entity in looked_at {
            let shown = self
                .mirror
                .of(entity)
                .filter(|_| self.is_shown(world, entity, to));

            if let Some(told) = to.told.get(&entity)
                && shown.is_none_or(|held| held.number != told.number)
            {
                going.push((entity, told.number));
            }

            if let Some(held) = shown {
                in_order.insert((above(world, entity).count(), held.number), (entity, held));
            }
        }

        for (entity, held) in in_order.into_values() {
            let before = to
                .told
                .get(&entity)
                .filter(|told| told.number == held.number);

            let Some(told) = before else {
                if batch.is_full() {
                    to.pending.insert(entity);

                    continue;
                }

                if !batch.comes(entity, held) {
                    to.too_large.insert(entity);
                    tracing::warn!(id = %held.id, "an entity is larger than a message and is not told");
                }

                continue;
            };

            if goes_with_a_joint(world, entity) {
                if !differs_beside_its_place(&told.written, &held.written) {
                    continue;
                }

                if batch.is_full() {
                    to.pending.insert(entity);
                } else {
                    batch.changes(entity, told, Told::of(held));
                }

                continue;
            }

            let is_as_told = told.written == held.written;

            if is_as_told && !told.strays && !self.mirror.is_moving(held) {
                continue;
            }

            if !told.is_cut_short && self.waits_until_nearer(world, entity, from) {
                to.pending.insert(entity);

                continue;
            }

            let differs_beside = differs_beside_its_place(&told.written, &held.written);

            if let Some(place) = &held.place
                && told.place.is_some()
                && self.mirror.is_moving(held)
            {
                moves.push(Move {
                    number: held.number,
                    place: place.clone(),
                    walks: world.get::<Walking>(entity).map(|walking| {
                        Gone::of(walking, |rope| {
                            to.number_told(rope).and_then(|_| self.number_of(rope))
                        })
                    }),
                });
                to.pending.insert(entity);

                if differs_beside && !batch.is_full() {
                    batch.changes(entity, told, told.beside_its_place(&held.written));
                }

                strays.push(entity);

                continue;
            }

            if !told.strays && !differs_beside && !told.is_seen_to_be_elsewhere(held) {
                to.pending.insert(entity);

                continue;
            }

            if batch.is_full() {
                to.pending.insert(entity);

                continue;
            }

            let now = batch.changes(entity, told, Told::of(held));

            if told.strays
                && differs_beside
                && says_the_same_place(&told.written, &held.written)
                && let Some(now) = now
            {
                batch.changes(entity, &now, now.clone());
            }
        }

        for entity in strays {
            if let Some(told) = to.told.get_mut(&entity) {
                told.strays = true;
            }
        }

        if batch.is_full() {
            to.pending.extend(going.drain(..).map(|(entity, _)| entity));
        }

        moves.sort_by_key(|one| one.number);

        ToTell {
            is_all_there_is: !batch.has_cut_any_short && !batch.is_full(),
            pieces: batch.ended(going),
            moves,
        }
    }
}

struct Batch<'a> {
    wire: Wire<'a>,
    done: Vec<Piece>,
    piece: Piece,
    came: EntityHashSet,
    has_cut_any_short: bool,
    room: usize,
    bytes_done: usize,
}

impl Piece {
    const fn empty() -> Self {
        Self {
            bytes: Vec::new(),
            blocks: 0,
            whole: None,
            told: Vec::new(),
        }
    }
}

impl<'a> Batch<'a> {
    fn with_room(registry: &'a Registry, room: usize) -> Self {
        Self {
            wire: Wire::of(registry),
            done: Vec::new(),
            piece: Piece::empty(),
            came: EntityHashSet::new(),
            has_cut_any_short: false,
            room,
            bytes_done: 0,
        }
    }

    const fn is_full(&self) -> bool {
        self.bytes_done + self.piece.bytes.len() >= self.room
    }

    fn is_cut_where_full(&mut self) {
        if self.piece.bytes.len() > BYTES_OF_A_PIECE || self.piece.blocks > BLOCKS_OF_A_PIECE {
            self.bytes_done += self.piece.bytes.len();
            self.done
                .push(mem::replace(&mut self.piece, Piece::empty()));
        }
    }

    fn tells_the_whole(&mut self, before: &Parts, after: &Parts) {
        self.wire
            .packed(Telling::Whole { before, after }, &mut self.piece.bytes);
        self.piece.whole = Some(after.clone());
        self.is_cut_where_full();
    }

    fn tells(&mut self, entity: Entity, telling: Telling<'_>, told: Told) -> Option<Told> {
        let before = self.piece.bytes.len();
        let mut room = Room {
            bytes: BYTES_OF_A_PIECE,
            blocks: BLOCKS_OF_A_PIECE,
        };

        let cut_short = self
            .wire
            .packed_within(telling, &mut room, &mut self.piece.bytes);

        if self.piece.bytes.len() - before > LARGEST_OF_ONE {
            self.piece.bytes.truncate(before);

            return None;
        }

        let told = told.cut_short_at(cut_short);

        self.has_cut_any_short |= told.is_cut_short;
        self.piece.blocks += BLOCKS_OF_A_PIECE - room.blocks;
        self.piece.told.push((entity, Some(told.clone())));
        self.is_cut_where_full();

        Some(told)
    }

    fn comes(&mut self, entity: Entity, held: &Mirrored) -> bool {
        self.came.insert(entity);
        self.tells(
            entity,
            Telling::Comes {
                number: held.number,
                id: &held.id,
                written: &held.written,
            },
            Told::of(held),
        )
        .is_some()
    }

    fn changes(&mut self, entity: Entity, told: &Told, now: Told) -> Option<Told> {
        let after = Arc::clone(&now.written);
        let is_told = self.tells(
            entity,
            Telling::Changes {
                number: told.number,
                before: &told.written,
                after: &after,
            },
            now,
        );

        if is_told.is_none() {
            tracing::warn!(
                number = told.number,
                "what changed of an entity is larger than a message and is not told"
            );
        }

        is_told
    }

    fn ended(mut self, going: Vec<(Entity, u32)>) -> Vec<Piece> {
        for (entity, number) in going {
            self.wire
                .packed(Telling::Goes { number }, &mut self.piece.bytes);

            if !self.came.contains(&entity) {
                self.piece.told.push((entity, None));
            }
        }

        if !self.piece.bytes.is_empty() {
            self.done.push(self.piece);
        }

        self.done
    }
}

impl ToldTo {
    pub fn number_told(&self, entity: Entity) -> Option<u32> {
        self.told.get(&entity).map(|told| told.number)
    }

    pub fn was_told(&mut self, piece: Piece) {
        if let Some(whole) = piece.whole {
            self.whole = whole;
        }

        for (entity, told) in piece.told {
            match told {
                Some(told) => {
                    if told.is_cut_short {
                        self.pending.insert(entity);
                    }

                    self.told.insert(entity, told);
                }

                None => {
                    self.told.remove(&entity);
                }
            }
        }
    }

    pub fn was_not_told(&mut self, piece: &Piece) {
        self.pending
            .extend(piece.told.iter().map(|(entity, _)| *entity));
    }
}

#[cfg(test)]
mod tests;
