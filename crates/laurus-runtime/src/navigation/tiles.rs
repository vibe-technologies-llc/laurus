use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hash, Hasher},
    iter,
    sync::Arc,
};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::{Or, With, Without},
    resource::Resource,
    system::{Query, Res, ResMut, SystemParam},
};
use glam::DVec3;
use laurus_navigation::{
    Able, Climbed, Footing as Number, Free, Grip, Hanging, METRES_OF_A_TILE, Mesh, Seen, Shape,
    Stride, Tile, TileAt,
};
use laurus_physics::{Body, Felt, Grove, Past, Physics, Stood, Walker};
use laurus_scene::{Place, Standing, truly_standing};

use super::{
    agents::Navigates,
    costs::Costs,
    crossings::{Crossings, Placed, ROPE, kept_from},
    footings::{Beneath, Footings, Numbers, Underfoot},
    lifts::Shafts,
    passage::lays_about_passages,
    promised::Promised,
    resting::{RestingRopes, grip_of},
};

pub const REACH_OF_AN_AGENT: f64 = 48.0;

const KEPT_WITHIN_TIMES: f64 = 1.25;
const STEPS_TO_GATHER_A_TILE: u64 = 6;
const STEPS_TO_LAY_A_TILE: u64 = 3;
const TRIANGLES_LAID_IN_A_STEP: u64 = 10_000;
const MOST_BEGUN_IN_A_STEP: usize = 16;
const MOST_LOOKED_AT_IN_A_STEP: usize = 32;
const HIGHEST: f64 = 1.0e7;
const CENTIMETRES: f64 = 100.0;
const PAST_THE_BORDER: f64 = 0.1;
const SHARE_OF_A_BODY_THAT_PASSES_BY_A_ROPE: f64 = 0.9;
const METRES_OFF_A_ROPE: f64 = 0.05;
const METRES_ABOVE_A_LEDGE_ONE_LEAPS_FROM: f64 = 0.3;
const NEARLY: f64 = 1e-3;
const MOST_TEXTS_SAID_TO_BE_MISREAD: usize = 256;

#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Kind {
    stride: [i64; 4],
    leaves_the_ground: bool,
    seen: Seen,
    passes: String,
}

enum Making {
    Gathered(Arc<Promised<Vec<Shape>>>),
    Laid(Arc<Promised<Tile>>),
}

struct Building {
    due: u64,
    signed: u64,
    beneath: Option<Arc<Beneath>>,
    making: Making,
}

struct Grown {
    mesh: Mesh,
    kept: BTreeMap<TileAt, u64>,
    building: BTreeMap<TileAt, Building>,
    looked_at: usize,
    placed: BTreeMap<Entity, Placed>,
    ropes: BTreeMap<u64, Hanging>,
    numbers: Numbers,
    of_kinds: BTreeSet<TileAt>,
    kinds_laid: u64,
}

#[derive(Default, Resource)]
pub struct Navigation {
    grown: BTreeMap<Kind, Grown>,
    placed: BTreeMap<Entity, Placed>,
    steps: u64,
    looked_at_from: Option<DVec3>,
    seen: Seen,
    misread: BTreeSet<String>,
    shafts: Shafts,
}

type Agents<'a> = (
    Entity,
    &'a Walker,
    &'a Navigates,
    &'a Place,
    Option<&'a ChildOf>,
);

type WhatMoves<'w, 's> = Query<'w, 's, (), Or<(With<Walker>, With<Body>)>>;

fn able(walker: &Walker, navigates: &Navigates) -> Able {
    let anyone = Able::default();

    Able {
        climbs: navigates.climbs,
        drops: f64::from(navigates.drops),
        leaps: f64::from(navigates.leaps),
        falls: anyone.falls * f64::from(walker.gravity),
        runs: f64::from(navigates.runs.max(navigates.speed)),
        vaults: f64::from(walker.vaults),
        ..anyone
    }
}

impl Kind {
    fn of(seen: Seen, walker: &Walker, navigates: &Navigates) -> Self {
        let in_centimetres = |metres: f32| (f64::from(metres) * CENTIMETRES).round() as i64;

        Self {
            stride: [
                in_centimetres(walker.width / 2.0),
                in_centimetres(walker.height),
                in_centimetres(walker.step),
                in_centimetres(walker.slope),
            ],
            leaves_the_ground: able(walker, navigates).leaves_the_ground(),
            seen,
            passes: walker.passes.clone(),
        }
    }

    pub(super) fn passes(&self) -> &str {
        &self.passes
    }

    fn stride(&self) -> Stride {
        let [radius, height, step, slope] = self.stride.map(|of| of as f64 / CENTIMETRES);

        Stride {
            radius,
            height,
            step,
            slope,
            leaves_the_ground: self.leaves_the_ground,
            seen: self.seen,
        }
    }
}

fn built(at: TileAt, stride: &Stride, shapes: &[Shape], beneath: Option<Arc<Beneath>>) -> Tile {
    let laid = match beneath.map(Beneath::felt) {
        Some(felt) => Tile::built_over(at, stride, shapes, Some(&|laid| felt.at(laid))),
        None => Tile::built(at, stride, shapes),
    };

    laid.unwrap_or_else(|failed| {
        tracing::warn!(%at, %failed, "a tile could not be laid; nothing is walked there");

        Tile::built(at, stride, &[]).unwrap_or_default()
    })
}

fn steps_to_lay(shapes: &[Shape]) -> u64 {
    let pieces: usize = shapes
        .iter()
        .map(|shape| shape.triangles.len() + shape.filled_with.len())
        .sum();

    STEPS_TO_LAY_A_TILE + pieces as u64 / TRIANGLES_LAID_IN_A_STEP
}

pub(super) fn seen_in(physics: &Physics) -> Seen {
    match physics.plane() {
        None => Seen::InDepth,
        Some(plane) if plane.falls => Seen::FromTheSide,
        Some(_) => Seen::FromAbove,
    }
}

fn shaped(felt: Felt) -> Shape {
    Shape {
        triangles: felt.triangles,
        filled_with: felt.filled_with,
        is_filled: felt.is_filled,
        is_climbed: felt.is_climbed,
        is_passed_from_below: felt.is_a_platform,
        is_in_front: felt.is_in_front,
        is_loose: felt.is_loose,
    }
}

struct Around<'a> {
    physics: &'a Physics,
    footings: &'a Footings,
    passes: &'a str,
}

impl Around<'_> {
    const fn past(&self) -> Past<'_> {
        Past {
            one: None,
            others: &[],
            layers: self.passes,
        }
    }
}

struct Room<'a> {
    physics: &'a Physics,
    stride: Stride,
    grip: Grip,
    is_past: &'a dyn Fn(Entity) -> bool,
}

impl Room<'_> {
    fn is_free_between(&self, from: DVec3, to: DVec3) -> bool {
        let along = to - from;
        let across = 2.0 * self.stride.radius * SHARE_OF_A_BODY_THAT_PASSES_BY_A_ROPE;
        let far = along.length();

        self.physics
            .room_past(from, along.as_vec3(), [far, across], self.is_past)
            >= far - NEARLY
    }

    fn is_free_about(&self, climbed: &Climbed) -> Free {
        let Climbed { rope, low, high } = climbed;
        let Stride {
            radius,
            height,
            step,
            ..
        } = self.stride;

        let at = |height: f64| rope.from.with_y(height);
        let toward = rope.aside(*high).normalize_or_zero();
        let off_it = DVec3::new(toward.x, 0.0, toward.y) * (radius + METRES_OFF_A_ROPE);

        let highest = (high.y + METRES_ABOVE_A_LEDGE_ONE_LEAPS_FROM)
            .min(rope.highest_feet(&self.grip))
            .max(high.y);
        let lowest = low.y.max(rope.lowest().y - self.grip.hands);

        let is_free_beside = |off_it: DVec3| {
            self.is_free_between(
                at(lowest + radius + step) + off_it,
                at(highest + height - radius) + off_it,
            )
        };
        let is_free_over = |end: DVec3, feet: f64| {
            [feet + radius + step, feet + height - radius]
                .into_iter()
                .all(|height| self.is_free_between(at(height), end.with_y(height)))
        };

        let is_reached = is_free_over(*high, highest)
            && (rope.aside(*low).length() <= self.grip.reach || is_free_over(*low, lowest));

        if !is_reached || !is_free_beside(-off_it) {
            Free::No
        } else if is_free_beside(off_it) {
            Free::BothWays
        } else {
            Free::OnlyUp
        }
    }
}

impl Grown {
    fn new(stride: Stride) -> Self {
        Self {
            mesh: Mesh::new(stride),
            kept: BTreeMap::new(),
            building: BTreeMap::new(),
            looked_at: 0,
            placed: BTreeMap::new(),
            ropes: BTreeMap::new(),
            numbers: Numbers::new(),
            of_kinds: BTreeSet::new(),
            kinds_laid: 0,
        }
    }

    fn bounds(&self, at: TileAt) -> (DVec3, DVec3) {
        let reach = self.mesh.stride().reach_past_a_tile() + PAST_THE_BORDER;
        let least = at.least();

        (
            DVec3::new(least.x - reach, -HIGHEST, least.y - reach),
            DVec3::new(
                least.x + METRES_OF_A_TILE + reach,
                HIGHEST,
                least.y + METRES_OF_A_TILE + reach,
            ),
        )
    }

    fn solids_between(&self, at: TileAt) -> (DVec3, DVec3) {
        let (least, most) = self.bounds(at);

        match self.mesh.stride().seen {
            Seen::InDepth => (least, most),

            Seen::FromTheSide => (
                DVec3::new(least.x, -HIGHEST, -HIGHEST),
                DVec3::new(most.x, HIGHEST, HIGHEST),
            ),

            Seen::FromAbove => (
                DVec3::new(least.x, -most.z, -HIGHEST),
                DVec3::new(most.x, -least.z, HIGHEST),
            ),
        }
    }

    fn goes_around_what_lies(&self) -> bool {
        self.mesh.stride().seen != Seen::FromTheSide
    }

    fn is_in_a_doorway(&self, leaf: [DVec3; 8]) -> bool {
        let Stride { radius, seen, .. } = *self.mesh.stride();
        let leaf = leaf.map(|corner| seen.laid(corner));

        self.placed
            .values()
            .any(|placed| placed.is_barred_by(leaf, radius))
    }

    fn walls_beside(&self, at: TileAt) -> Vec<Shape> {
        let (least, most) = self.bounds(at);
        let seen = self.mesh.stride().seen;

        self.placed
            .values()
            .filter_map(|placed| placed.wall_between(least, most))
            .map(|wall| Shape {
                triangles: wall
                    .triangles
                    .iter()
                    .map(|corners| corners.map(|corner| seen.stood_up(corner)))
                    .collect(),
                ..wall
            })
            .collect()
    }

    fn heeds(&mut self, kinds: &BTreeSet<String>) {
        for kind in kinds {
            if self.numbers.contains_key(kind) {
                continue;
            }

            let Some(number) = Number::numbered(self.numbers.len() + 1) else {
                tracing::warn!(
                    kind,
                    most = Number::MOST,
                    "more kinds of ground than can be told apart"
                );

                return;
            };

            self.numbers.insert(kind.clone(), number);
        }
    }

    fn beneath(&self, footings: &Footings, at: TileAt) -> Option<Beneath> {
        let (least, most) = self.bounds(at);

        footings.between(&self.numbers, least, most)
    }

    fn signed(&self, world: &Around<'_>, at: TileAt, beneath: Option<&Beneath>) -> u64 {
        let Around { physics, .. } = world;
        let past = world.past();
        let (least, most) = self.solids_between(at);
        let mut hasher = DefaultHasher::new();

        physics.still_as_it_was(least, most, past).hash(&mut hasher);

        if self.goes_around_what_lies() {
            physics
                .lying_as_it_did([least, most], past, |leaf| self.is_in_a_doorway(leaf))
                .hash(&mut hasher);
        }

        for wall in self.walls_beside(at) {
            for corner in wall.triangles.iter().flatten() {
                corner.to_array().map(f64::to_bits).hash(&mut hasher);
            }
        }

        if let Some(beneath) = beneath {
            beneath.sign(&mut hasher);
        }

        hasher.finish()
    }

    fn begin(&mut self, at: TileAt, world: &Around<'_>, step: u64) {
        let Around { physics, .. } = world;
        let (least, most) = self.solids_between(at);
        let past = world.past();

        let walls = self.walls_beside(at);
        let mut stands = physics.still_between(least, most, past);

        if self.goes_around_what_lies() {
            stands.extend(
                physics.lying_between([least, most], past, |leaf| self.is_in_a_doorway(leaf)),
            );
        }

        let groves = physics.groves_between(least, most, past);
        let beneath = self.beneath(world.footings, at);
        let signed = self.signed(world, at, beneath.as_ref());

        let gathered = Promised::to("gather what a tile is made of", move || {
            stands
                .iter()
                .filter_map(Stood::felt)
                .chain(groves.iter().flat_map(Grove::felt))
                .map(shaped)
                .chain(walls)
                .collect()
        });

        self.building.insert(
            at,
            Building {
                due: step + STEPS_TO_GATHER_A_TILE,
                signed,
                beneath: beneath.map(Arc::new),
                making: Making::Gathered(gathered),
            },
        );
    }

    fn goes_on(&mut self, at: TileAt, building: Building, step: u64) {
        match building.making {
            Making::Gathered(gathered) => {
                let shapes = gathered.kept();
                let stride = *self.mesh.stride();

                let beneath = building.beneath.clone();

                let due = step + steps_to_lay(&shapes);
                let laid = Promised::to("lay a tile to walk on", move || {
                    built(at, &stride, &shapes, beneath)
                });

                self.building.insert(
                    at,
                    Building {
                        due,
                        making: Making::Laid(laid),
                        ..building
                    },
                );
            }

            Making::Laid(laid) => {
                let tile = laid.kept();

                let is_of_kinds = tile.footings().any(|number| number != Number::PLAIN);
                let was_of_kinds = self.of_kinds.remove(&at);

                if is_of_kinds {
                    self.of_kinds.insert(at);
                }

                if is_of_kinds || was_of_kinds {
                    self.kinds_laid += 1;
                }

                self.mesh.lay(tile);
                self.kept.insert(at, building.signed);
            }
        }
    }

    fn takes_up(&mut self, placed: &BTreeMap<Entity, Placed>) {
        if self.placed == *placed {
            return;
        }

        for (entity, was) in &self.placed {
            if placed.get(entity) != Some(was) {
                self.mesh.takes_away(entity.to_bits());
            }
        }

        for (entity, now) in placed {
            if !now.is_shut && self.placed.get(entity) != Some(now) {
                self.mesh.places(entity.to_bits(), now.sought);
            }
        }

        self.placed.clone_from(placed);
    }

    fn hangs(&mut self, ropes: &BTreeMap<u64, Hanging>) {
        if self.ropes == *ropes {
            return;
        }

        for rope in self.ropes.keys() {
            if !ropes.contains_key(rope) {
                self.mesh.takes_down(*rope);
            }
        }

        for (rope, hanging) in ropes {
            if self.ropes.get(rope) != Some(hanging) {
                self.mesh.hangs(*rope, *hanging);
            }
        }

        self.ropes.clone_from(ropes);
    }

    fn links_ropes(&mut self, physics: &Physics, is_past: &dyn Fn(Entity) -> bool) {
        let stride = *self.mesh.stride();
        let room = Room {
            physics,
            stride,
            grip: grip_of([stride.radius, stride.height]),
            is_past,
        };

        self.mesh
            .ropes_are_linked(&room.grip, &|climbed| room.is_free_about(climbed));
    }

    fn follow(&mut self, world: &Around<'_>, near: &[DVec3], step: u64) {
        let nearest = |tile: TileAt| {
            near.iter()
                .map(|at| tile.distance_to(*at))
                .fold(f64::INFINITY, f64::min)
        };

        let gone: Vec<TileAt> = self
            .kept
            .keys()
            .chain(self.building.keys())
            .copied()
            .filter(|tile| nearest(*tile) > REACH_OF_AN_AGENT * KEPT_WITHIN_TIMES)
            .collect();

        for tile in gone {
            self.kept.remove(&tile);
            self.building.remove(&tile);
            self.of_kinds.remove(&tile);
            self.mesh.lift(tile);
        }

        let due: Vec<TileAt> = self
            .building
            .iter()
            .filter(|(_, building)| building.due <= step)
            .map(|(tile, _)| *tile)
            .collect();

        for tile in due {
            if let Some(building) = self.building.remove(&tile) {
                self.goes_on(tile, building, step);
            }
        }

        let wanted: BTreeSet<(i64, TileAt)> = near
            .iter()
            .flat_map(|at| TileAt::within(*at, REACH_OF_AN_AGENT))
            .filter(|tile| self.mesh.stride().seen.is_laid_at(*tile))
            .filter(|tile| !self.kept.contains_key(tile) && !self.building.contains_key(tile))
            .map(|tile| ((nearest(tile) * CENTIMETRES) as i64, tile))
            .collect();

        for (_, tile) in wanted.into_iter().take(MOST_BEGUN_IN_A_STEP) {
            self.begin(tile, world, step);
        }

        let kept: Vec<TileAt> = self.kept.keys().copied().collect();
        let looked_at = kept.len().min(MOST_LOOKED_AT_IN_A_STEP);

        for index in 0..looked_at {
            let tile = kept[(self.looked_at + index) % kept.len()];
            let beneath = self.beneath(world.footings, tile);

            let signed = self.signed(world, tile, beneath.as_ref());

            if self.kept.get(&tile) != Some(&signed) && !self.building.contains_key(&tile) {
                self.begin(tile, world, step);
            }
        }

        self.looked_at = (self.looked_at + looked_at) % kept.len().max(1);
    }
}

impl Navigation {
    pub fn seen(&self) -> Seen {
        self.seen
    }

    pub fn kind_of(&self, walker: &Walker, navigates: &Navigates) -> Kind {
        Kind::of(self.seen, walker, navigates)
    }

    pub fn mesh_of(&self, kind: &Kind) -> Option<&Mesh> {
        self.grown.get(kind).map(|grown| &grown.mesh)
    }

    pub(super) fn able(&self, kind: &Kind, walker: &Walker, navigates: &Navigates) -> Able {
        let mut able = Able {
            keeps_from: kept_from(&self.placed, &walker.layer).collect(),
            ..able(walker, navigates)
        };

        if navigates.costs.is_empty() {
            return able;
        }

        let (costs, _) = Costs::read(&navigates.costs);

        able.ropes = costs
            .iter()
            .find(|(kind, _)| *kind == ROPE)
            .map_or(able.ropes, |(_, toll)| toll);

        if let Some(grown) = self.grown.get(kind) {
            for (kind, toll) in costs.iter() {
                if let Some(number) = grown.numbers.get(kind) {
                    able.tolls.costs(*number, toll);
                }
            }
        }

        able
    }

    pub(super) const fn shafts(&self) -> &Shafts {
        &self.shafts
    }

    pub(super) fn kinds_laid(&self, kind: &Kind) -> u64 {
        self.grown.get(kind).map_or(0, |grown| grown.kinds_laid)
    }

    fn kinds_heeded_by(&mut self, navigates: &Navigates) -> Vec<String> {
        if navigates.costs.is_empty() {
            return Vec::new();
        }

        let (costs, misread) = Costs::read(&navigates.costs);

        let is_to_be_told = !misread.is_empty()
            && self.misread.len() < MOST_TEXTS_SAID_TO_BE_MISREAD
            && self.misread.insert(navigates.costs.clone());

        if is_to_be_told {
            for why in misread {
                tracing::warn!(%why, "what ground costs a walker makes no sense in part, and the rest holds");
            }
        }

        costs.iter().map(|(kind, _)| kind.to_owned()).collect()
    }

    pub(super) fn has_seen_to(&self, kind: &Kind, at: DVec3) -> bool {
        self.grown
            .get(kind)
            .is_some_and(|grown| grown.kept.contains_key(&TileAt::of(self.seen.laid(at))))
    }

    pub(super) const fn is_looked_at_from(&mut self, from: DVec3) {
        self.looked_at_from = Some(from);
    }

    pub(super) fn is_whole(&self) -> bool {
        self.grown
            .values()
            .all(|grown| grown.building.is_empty() && !grown.kept.is_empty())
    }

    pub fn meshes(&self) -> impl Iterator<Item = &Mesh> {
        self.grown.values().map(|grown| &grown.mesh)
    }

    pub(super) fn meshes_and_kinds(&self) -> impl Iterator<Item = (&Mesh, &Numbers)> {
        self.grown
            .values()
            .map(|grown| (&grown.mesh, &grown.numbers))
    }

    pub fn laid(&self) -> BTreeSet<TileAt> {
        self.meshes()
            .flat_map(|mesh| mesh.tiles().map(Tile::at))
            .collect()
    }
}

#[derive(SystemParam)]
pub struct Lineage<'w, 's> {
    places: Query<'w, 's, &'static Place, Without<Navigates>>,
    above: Query<'w, 's, &'static ChildOf>,
}

impl Lineage<'_, '_> {
    pub(super) fn all_above(&self, parent: Option<&ChildOf>) -> impl Iterator<Item = Entity> {
        iter::successors(parent.map(ChildOf::parent), |entity| {
            self.above.get(*entity).ok().map(ChildOf::parent)
        })
    }

    pub fn placed_at(&self, parent: Option<&ChildOf>, at: DVec3) -> [f64; 3] {
        let Some(parent) = parent.map(ChildOf::parent) else {
            return at.to_array();
        };
        let above = truly_standing(
            parent,
            |of| self.places.get(of).ok().cloned(),
            |of| self.above.get(of).ok().map(ChildOf::parent),
        );

        above.place_of(&Standing { at, ..above }).at
    }

    pub fn feet_of(&self, entity: Entity, place: &Place, parent: Option<&ChildOf>) -> DVec3 {
        if parent.is_none() {
            return DVec3::from(place.at);
        }

        truly_standing(
            entity,
            |of| {
                if of == entity {
                    Some(place.clone())
                } else {
                    self.places.get(of).ok().cloned()
                }
            },
            |of| self.above.get(of).ok().map(ChildOf::parent),
        )
        .at
    }
}

pub fn tiles_are_laid(
    mut physics: ResMut<'_, Physics>,
    mut navigation: ResMut<'_, Navigation>,
    agents: Query<'_, '_, Agents<'_>, With<Navigates>>,
    crossings: Crossings<'_, '_>,
    (underfoot, mut footings): (Underfoot<'_, '_>, ResMut<'_, Footings>),
    lineage: Lineage<'_, '_>,
    (ropes, moves): (Res<'_, RestingRopes>, WhatMoves<'_, '_>),
) {
    let ropes = ropes.now();
    let is_past = |entity: Entity| moves.contains(entity);
    let seen = seen_in(&physics);
    let mut near: BTreeMap<Kind, Vec<DVec3>> = BTreeMap::new();
    let mut heeded: BTreeMap<Kind, BTreeSet<String>> = BTreeMap::new();

    let mut agents: Vec<_> = agents.iter().collect();

    agents.sort_by_key(|(entity, ..)| *entity);

    for (entity, walker, navigates, place, parent) in agents {
        let kind = Kind::of(seen, walker, navigates);

        let heeds = navigation.kinds_heeded_by(navigates);

        if !heeds.is_empty() {
            heeded.entry(kind.clone()).or_default().extend(heeds);
        }

        near.entry(kind)
            .or_default()
            .push(seen.laid(lineage.feet_of(entity, place, parent)));
    }

    if !heeded.is_empty() || navigation.looked_at_from.is_some() {
        underfoot.is_now(&mut footings, seen);
    }

    if let Some(from) = navigation.looked_at_from {
        if near.is_empty() {
            near.insert(
                Kind::of(seen, &Walker::default(), &Navigates::default()),
                Vec::new(),
            );
        }

        near.values_mut()
            .for_each(|near| near.push(seen.laid(from)));

        for kind in near.keys() {
            let all = footings.kinds().into_iter().map(str::to_owned);

            heeded.entry(kind.clone()).or_default().extend(all);
        }
    }

    navigation.grown.retain(|kind, _| near.contains_key(kind));

    navigation.placed = if near.is_empty() {
        physics.forgets_what_lies();

        BTreeMap::new()
    } else {
        physics.notes_what_lies();

        crossings.now(seen, &physics, &mut navigation.shafts)
    };

    navigation.steps += 1;
    navigation.seen = seen;

    let Navigation {
        grown,
        placed,
        steps,
        ..
    } = &mut *navigation;

    for (kind, mut near) in near {
        lays_about_passages(&mut near, placed);

        let grown = grown
            .entry(kind.clone())
            .or_insert_with(|| Grown::new(kind.stride()));

        if let Some(kinds) = heeded.get(&kind) {
            grown.heeds(kinds);
        }

        let around = Around {
            physics: &physics,
            footings: &footings,
            passes: &kind.passes,
        };

        grown.takes_up(placed);
        grown.hangs(&ropes);
        grown.follow(&around, &near, *steps);
        grown.links_ropes(&physics, &is_past);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_heavy_tile_is_given_more_steps_to_be_laid_than_a_light_one() {
        let of = |triangles: usize| Shape {
            triangles: vec![[DVec3::ZERO; 3]; triangles],
            ..Shape::default()
        };

        assert_eq!(steps_to_lay(&[]), STEPS_TO_LAY_A_TILE);
        assert_eq!(steps_to_lay(&[of(500), of(500)]), STEPS_TO_LAY_A_TILE);
        assert_eq!(
            steps_to_lay(&[of(600_000), of(400_000)]),
            STEPS_TO_LAY_A_TILE + 1_000_000 / TRIANGLES_LAID_IN_A_STEP
        );
    }
}
