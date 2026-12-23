use std::{
    collections::{BTreeMap, BTreeSet},
    hash::{DefaultHasher, Hash, Hasher},
    sync::Arc,
};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::{With, Without},
    resource::Resource,
    system::{Query, ResMut, SystemParam},
};
use glam::DVec3;
use laurus_navigation::{Able, METRES_OF_A_TILE, Mesh, Seen, Shape, Stride, Tile, TileAt};
use laurus_physics::{Felt, Grove, Past, Physics, Stood, Walker};
use laurus_scene::{Place, truly_standing};

use super::{
    agents::Navigates,
    crossings::{Crossings, Placed, kept_from},
    promised::Promised,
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
    making: Making,
}

struct Grown {
    mesh: Mesh,
    kept: BTreeMap<TileAt, u64>,
    building: BTreeMap<TileAt, Building>,
    looked_at: usize,
    placed: BTreeMap<Entity, Placed>,
}

#[derive(Default, Resource)]
pub struct Navigation {
    grown: BTreeMap<Kind, Grown>,
    placed: BTreeMap<Entity, Placed>,
    steps: u64,
    looked_at_from: Option<DVec3>,
    seen: Seen,
}

type Agents<'a> = (
    Entity,
    &'a Walker,
    &'a Navigates,
    &'a Place,
    Option<&'a ChildOf>,
);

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

fn built(at: TileAt, stride: &Stride, shapes: &[Shape]) -> Tile {
    Tile::built(at, stride, shapes).unwrap_or_else(|failed| {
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

fn seen_in(physics: &Physics) -> Seen {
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

impl Grown {
    fn new(stride: Stride) -> Self {
        Self {
            mesh: Mesh::new(stride),
            kept: BTreeMap::new(),
            building: BTreeMap::new(),
            looked_at: 0,
            placed: BTreeMap::new(),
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

    fn doors_beside(&self, at: TileAt) -> Vec<Shape> {
        let (least, most) = self.bounds(at);
        let seen = self.mesh.stride().seen;

        self.placed
            .values()
            .filter_map(|placed| placed.door_between(least, most))
            .map(|door| Shape {
                triangles: door
                    .triangles
                    .iter()
                    .map(|corners| corners.map(|corner| seen.stood_up(corner)))
                    .collect(),
                ..door
            })
            .collect()
    }

    fn signed(&self, physics: &Physics, at: TileAt, past: Past<'_>) -> u64 {
        let (least, most) = self.solids_between(at);
        let mut hasher = DefaultHasher::new();

        physics.still_as_it_was(least, most, past).hash(&mut hasher);

        if self.goes_around_what_lies() {
            physics.lying_as_it_did(least, most, past).hash(&mut hasher);
        }

        for door in self.doors_beside(at) {
            for corner in door.triangles.iter().flatten() {
                corner.to_array().map(f64::to_bits).hash(&mut hasher);
            }
        }

        hasher.finish()
    }

    fn begin(&mut self, at: TileAt, physics: &Physics, passes: &str, step: u64) {
        let (least, most) = self.solids_between(at);
        let past = Past {
            one: None,
            layers: passes,
        };

        let doors = self.doors_beside(at);
        let mut stands = physics.still_between(least, most, past);

        if self.goes_around_what_lies() {
            stands.extend(physics.lying_between(least, most, past));
        }

        let groves = physics.groves_between(least, most, past);
        let signed = self.signed(physics, at, past);

        let gathered = Promised::to("gather what a tile is made of", move || {
            stands
                .iter()
                .filter_map(Stood::felt)
                .chain(groves.iter().flat_map(Grove::felt))
                .map(shaped)
                .chain(doors)
                .collect()
        });

        self.building.insert(
            at,
            Building {
                due: step + STEPS_TO_GATHER_A_TILE,
                signed,
                making: Making::Gathered(gathered),
            },
        );
    }

    fn goes_on(&mut self, at: TileAt, building: Building, step: u64) {
        match building.making {
            Making::Gathered(gathered) => {
                let shapes = gathered.kept();
                let stride = *self.mesh.stride();

                let due = step + steps_to_lay(&shapes);
                let laid =
                    Promised::to("lay a tile to walk on", move || built(at, &stride, &shapes));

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
                self.mesh.lay(laid.kept());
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

    fn follow(&mut self, physics: &Physics, passes: &str, near: &[DVec3], step: u64) {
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
            self.begin(tile, physics, passes, step);
        }

        let kept: Vec<TileAt> = self.kept.keys().copied().collect();
        let looked_at = kept.len().min(MOST_LOOKED_AT_IN_A_STEP);

        for index in 0..looked_at {
            let tile = kept[(self.looked_at + index) % kept.len()];
            let signed = self.signed(
                physics,
                tile,
                Past {
                    one: None,
                    layers: passes,
                },
            );

            if self.kept.get(&tile) != Some(&signed) && !self.building.contains_key(&tile) {
                self.begin(tile, physics, passes, step);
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

    pub(super) fn able(&self, walker: &Walker, navigates: &Navigates) -> Able {
        Able {
            keeps_from: kept_from(&self.placed, &walker.layer).collect(),
            ..able(walker, navigates)
        }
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
    lineage: Lineage<'_, '_>,
) {
    let seen = seen_in(&physics);
    let mut near: BTreeMap<Kind, Vec<DVec3>> = BTreeMap::new();

    let mut agents: Vec<_> = agents.iter().collect();

    agents.sort_by_key(|(entity, ..)| *entity);

    for (entity, walker, navigates, place, parent) in agents {
        near.entry(Kind::of(seen, walker, navigates))
            .or_default()
            .push(seen.laid(lineage.feet_of(entity, place, parent)));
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
    }

    navigation.grown.retain(|kind, _| near.contains_key(kind));

    navigation.placed = if near.is_empty() {
        physics.forgets_what_lies();

        BTreeMap::new()
    } else {
        physics.notes_what_lies();

        crossings.now(seen)
    };

    navigation.steps += 1;
    navigation.seen = seen;

    let Navigation {
        grown,
        placed,
        steps,
        ..
    } = &mut *navigation;

    for (kind, near) in near {
        let grown = grown
            .entry(kind.clone())
            .or_insert_with(|| Grown::new(kind.stride()));

        grown.takes_up(placed);
        grown.follow(&physics, &kind.passes, &near, *steps);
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
