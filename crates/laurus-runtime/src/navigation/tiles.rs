use std::{
    collections::{BTreeMap, BTreeSet},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::{With, Without},
    resource::Resource,
    system::{Query, Res, ResMut, SystemParam},
};
use glam::DVec3;
use laurus_core::span;
use laurus_navigation::{METRES_OF_A_TILE, Mesh, Shape, Stride, Tile, TileAt};
use laurus_physics::{Felt, Past, Physics, Walker};
use laurus_scene::{Clock, Place, truly_standing};
use parking_lot::{Condvar, Mutex};

use super::agents::Navigates;

pub const REACH_OF_AN_AGENT: f64 = 48.0;

const KEPT_WITHIN_TIMES: f64 = 1.25;
const STEPS_TO_LAY_A_TILE: u64 = 3;
const MOST_BEGUN_IN_A_STEP: usize = 16;
const MOST_LOOKED_AT_IN_A_STEP: usize = 32;
const HIGHEST: f64 = 1.0e7;
const CENTIMETRES: f64 = 100.0;
const PAST_THE_BORDER: f64 = 0.1;

#[derive(Clone, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Kind {
    stride: [i64; 4],
    passes: String,
}

struct Job {
    at: TileAt,
    stride: Stride,
    shapes: Vec<Shape>,
    is_taken: AtomicBool,
    made: Mutex<Option<Tile>>,
    done: Condvar,
}

struct Building {
    due: u64,
    signed: u64,
    job: Arc<Job>,
}

struct Grown {
    mesh: Mesh,
    kept: BTreeMap<TileAt, u64>,
    building: BTreeMap<TileAt, Building>,
    looked_at: usize,
}

#[derive(Default, Resource)]
pub struct Navigation {
    grown: BTreeMap<Kind, Grown>,
}

type Agents<'a> = (Entity, &'a Walker, &'a Place, Option<&'a ChildOf>);

impl Kind {
    pub fn of(walker: &Walker) -> Self {
        let in_centimetres = |metres: f32| (f64::from(metres) * CENTIMETRES).round() as i64;

        Self {
            stride: [
                in_centimetres(walker.width / 2.0),
                in_centimetres(walker.height),
                in_centimetres(walker.step),
                in_centimetres(walker.slope),
            ],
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
        }
    }
}

impl Job {
    fn build(&self) -> Tile {
        Tile::built(self.at, &self.stride, &self.shapes).unwrap_or_else(|failed| {
            tracing::warn!(at = %self.at, %failed, "a tile could not be laid; nothing is walked there");

            Tile::built(self.at, &self.stride, &[]).unwrap_or_default()
        })
    }

    fn is_taken_up(&self) {
        if self.is_taken.swap(true, Ordering::AcqRel) {
            return;
        }

        let tile = self.build();

        *self.made.lock() = Some(tile);
        self.done.notify_all();
    }

    fn taken(&self) -> Tile {
        if !self.is_taken.swap(true, Ordering::AcqRel) {
            return self.build();
        }

        let mut made = self.made.lock();

        loop {
            if let Some(tile) = made.take() {
                return tile;
            }

            self.done.wait(&mut made);
        }
    }
}

fn shaped(felt: Felt) -> Shape {
    Shape {
        triangles: felt.triangles,
        is_filled: felt.is_filled,
    }
}

impl Grown {
    fn new(stride: Stride) -> Self {
        Self {
            mesh: Mesh::new(stride),
            kept: BTreeMap::new(),
            building: BTreeMap::new(),
            looked_at: 0,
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

    fn begin(&mut self, at: TileAt, physics: &Physics, passes: &str, step: u64) {
        let (least, most) = self.bounds(at);
        let past = Past {
            one: None,
            layers: passes,
        };

        let job = Arc::new(Job {
            at,
            stride: *self.mesh.stride(),
            shapes: physics
                .still_felt(least, most, past)
                .into_iter()
                .map(shaped)
                .collect(),
            is_taken: AtomicBool::new(false),
            made: Mutex::new(None),
            done: Condvar::new(),
        });
        let building = Building {
            due: step + STEPS_TO_LAY_A_TILE,
            signed: physics.still_as_it_was(least, most, past),
            job: Arc::clone(&job),
        };

        rayon::spawn(move || {
            let _lays = span("lay a tile to walk on");

            job.is_taken_up();
        });
        self.building.insert(at, building);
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
                self.mesh.lay(building.job.taken());
                self.kept.insert(tile, building.signed);
            }
        }

        let wanted: BTreeSet<(i64, TileAt)> = near
            .iter()
            .flat_map(|at| TileAt::within(*at, REACH_OF_AN_AGENT))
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
            let (least, most) = self.bounds(tile);

            let signed = physics.still_as_it_was(
                least,
                most,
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
    pub fn mesh_of(&self, kind: &Kind) -> Option<&Mesh> {
        self.grown.get(kind).map(|grown| &grown.mesh)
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
    clock: Res<'_, Clock>,
    physics: Res<'_, Physics>,
    mut navigation: ResMut<'_, Navigation>,
    agents: Query<'_, '_, Agents<'_>, With<Navigates>>,
    lineage: Lineage<'_, '_>,
) {
    let mut near: BTreeMap<Kind, Vec<DVec3>> = BTreeMap::new();

    let mut agents: Vec<_> = agents.iter().collect();

    agents.sort_by_key(|(entity, ..)| *entity);

    for (entity, walker, place, parent) in agents {
        near.entry(Kind::of(walker))
            .or_default()
            .push(lineage.feet_of(entity, place, parent));
    }

    navigation.grown.retain(|kind, _| near.contains_key(kind));

    for (kind, near) in near {
        navigation
            .grown
            .entry(kind.clone())
            .or_insert_with(|| Grown::new(kind.stride()))
            .follow(&physics, &kind.passes, &near, clock.steps);
    }
}
