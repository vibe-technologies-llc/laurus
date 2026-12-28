mod bringing;
mod detail;
mod lying;
#[cfg(test)]
mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    mem, panic,
    path::PathBuf,
    sync::{Arc, mpsc::Receiver},
    thread::{Builder, JoinHandle},
    time::Duration,
};

use bevy_ecs::{entity::Entity, hierarchy::Children, query::Without, world::World as Entities};
use glam::{DVec3, Vec3};
use laurus_asset::{
    Covering, Ground, Heights, Library, MOST_LAID_OVER, Side, Sides, TileId, Wanted,
};
use laurus_core::span;
use laurus_physics::{Cast, Forms, LaidForm, Solid, Sounds, Surface, Surfaced};
use laurus_render::{Material, MeshId, ParcelId, Placing, Stillness, World};
use laurus_scene::{EvenAtRest, Ground as Cover, Id, Road, Standing, Terrain};

#[cfg(test)]
pub(crate) use crate::terrains::bringing::dressed_cover;
pub use crate::terrains::{
    bringing::{Shaped, pictures_of},
    lying::{Spread as TerrainSpread, alike as covers_alike},
};
use crate::{
    error::{Error, Result},
    hands::{IN_ITS_TIME, SOON},
    meanings::as_meant,
    navigation::{Covers, Land},
    regions::Afar,
    roots::Roots,
    sprites::tinted,
    terrains::{
        bringing::{
            BARE, Bringer, Brought, Cutting, Grounded, Laid, Need, Regrounding, Reshaped,
            Reshaping, TILES_CUT_AT_ONCE, Tiles, covering_of,
        },
        detail::{Cut, SeenFrom},
        lying::{Lies, Spread, Theirs, Ways, alike, all_that_lead},
    },
    watch::Watcher,
};

const KEPT_WHILE_UNSEEN: Duration = Duration::from_secs(8);
const CALM_AFTER_A_STROKE: Duration = Duration::from_secs(1);
const BRINGS_A_TERRAIN: &str = "laurus-terrain";
const HIGHEST_LEVEL_OF_A_TILE: u32 = 28;
const BITS_OF_A_PLACE: u32 = 14;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sight {
    pub at: DVec3,
    pub angle_of_a_pixel: f32,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Asked {
    terrain: Terrain,
    covers: Vec<Cover>,
    lies: Lies,
    written: BTreeMap<String, u32>,
}

struct Tiled {
    mesh: MeshId,
    parcel: ParcelId,
    unseen: Duration,
}

struct ShapeToCome {
    asked: Asked,
    grounded: Grounded,
    stale: BTreeSet<TileId>,
    tiles: BTreeMap<TileId, Tiled>,
}

struct State {
    asked: Asked,
    raw: Arc<Heights>,
    own: Arc<Heights>,
    holes: Option<Arc<Heights>>,
    numbers: [u64; 3],
    ground: Arc<Ground>,
    laid: Laid,
    covers: Option<ParcelId>,
    materials: Vec<Material>,
    tiles: BTreeMap<TileId, Tiled>,
    to_come: Option<ShapeToCome>,
    seen: Vec<SeenFrom>,
    cut: Cut,
    number: u64,
}

#[derive(Default)]
struct Held {
    stands: Option<State>,
    next: Option<State>,
    given_up: Option<Asked>,
    felt: Option<Felt>,
}

#[derive(Clone)]
struct Felt {
    heights: Arc<Heights>,
    holes: Option<Arc<Heights>>,
}

#[derive(Clone)]
struct Underfoot {
    kinds: Arc<[String]>,
    surfaces: Arc<[Surface]>,
}

impl Underfoot {
    fn taken_out_of(covers: &mut [Cover]) -> Self {
        let kinds = covers
            .iter_mut()
            .map(|cover| mem::take(&mut cover.kind).trim().to_owned())
            .collect();
        let surfaces = covers
            .iter_mut()
            .map(|cover| {
                cover.means.clear();

                Surface {
                    friction: cover.friction.take(),
                    bounce: cover.bounce.take(),
                    sounds: cover.sounds_like.take().map(|name| Sounds::named(&name)),
                }
            })
            .collect();

        Self { kinds, surfaces }
    }

    fn says_kinds(&self) -> bool {
        self.kinds.iter().any(|kind| !kind.is_empty())
    }

    fn says_surfaces(&self) -> bool {
        self.surfaces
            .iter()
            .any(|surface| *surface != Surface::default())
    }
}

struct Coming {
    thread: JoinHandle<Result<Brought>>,
    need: Waited,
}

enum Waited {
    Form { file: String, written: u32 },
    Laid { entity: Entity, felt: Felt },
    Made { entity: Entity, asked: Asked },
    Reshaped { entity: Entity, asked: Asked },
    Cut,
}

pub struct Terrains {
    bringer: Arc<Bringer>,
    wanted: Wanted,
    held: BTreeMap<Entity, Held>,
    heights: BTreeMap<String, (u32, Arc<Heights>)>,
    shaped: Shaped,
    since_shaped: Duration,
    forms: BTreeMap<String, u32>,
    lacks_a_form: bool,
    underfoot: BTreeMap<Entity, Underfoot>,
    surfaced: BTreeMap<Entity, Standing>,
    written: BTreeMap<String, u32>,
    missing: BTreeSet<String>,
    coming: Option<Coming>,
    forming: Option<Coming>,
    written_again: Receiver<String>,
    states_made: u64,
    things_numbered: u64,
    ways: Ways,
    keeps_what_went_beside: bool,
}

impl Asked {
    fn files(&self) -> impl Iterator<Item = &String> {
        self.covers
            .iter()
            .flat_map(|cover| [&cover.colour, &cover.relief, &cover.rough, &cover.painted])
            .chain([&self.terrain.heights, &self.terrain.holes])
            .filter(|file| !file.is_empty())
    }

    fn is_dressed_as(&self, other: &Self, shaped: &Shaped) -> bool {
        let wherever_painted = |cover: &Cover| Cover {
            painted: String::new(),
            ..cover.clone()
        };
        let wherever_open = |terrain: &Terrain| Terrain {
            holes: String::new(),
            ..terrain.clone()
        };
        let is_known = |one: &String, other: &String| {
            one == other || one.is_empty() || shaped.contains_key(one)
        };

        let are_alike = |(one, other): (&Cover, &Cover)| {
            wherever_painted(one) == wherever_painted(other)
                && is_known(&one.painted, &other.painted)
        };
        let of_others = |asked: &Self| -> BTreeMap<String, u32> {
            asked
                .written
                .iter()
                .filter(|(file, _)| !shaped.contains_key(*file))
                .filter(|(file, _)| self.files().any(|asked| asked == *file))
                .map(|(file, written)| (file.clone(), *written))
                .collect()
        };

        wherever_open(&self.terrain) == wherever_open(&other.terrain)
            && is_known(&self.terrain.holes, &other.terrain.holes)
            && self.lies.aside == other.lies.aside
            && self.lies.dressed.len() == other.lies.dressed.len()
            && self.covers.len() == other.covers.len()
            && self.covers.iter().zip(&other.covers).all(are_alike)
            && of_others(self) == of_others(other)
    }

    fn differs_in_tint_alone(&self, other: &Self) -> bool {
        self.terrain == other.terrain
            && self.lies == other.lies
            && self.written == other.written
            && covers_differ_in_tint_alone(&self.covers, &other.covers)
    }
}

fn covers_differ_in_tint_alone(one: &[Cover], other: &[Cover]) -> bool {
    let untinted = |cover: &Cover| Cover {
        tint: [0.0; 3],
        means: String::new(),
        ..cover.clone()
    };

    one.len() == other.len()
        && one
            .iter()
            .zip(other)
            .all(|(one, other)| untinted(one) == untinted(other))
}

fn number_of(tile: TileId) -> u64 {
    u64::from(tile.level << HIGHEST_LEVEL_OF_A_TILE | tile.x << BITS_OF_A_PLACE | tile.z)
}

pub(crate) fn covers_of(entities: &Entities, terrain: Entity) -> Vec<Cover> {
    let mut covers: Vec<(Cover, Option<&Id>)> = entities
        .get::<Children>(terrain)
        .into_iter()
        .flatten()
        .filter(|child| entities.get::<Road>(**child).is_none())
        .filter_map(|child| {
            let cover = as_meant(entities, *child, entities.get::<Cover>(*child)?).into_owned();

            Some((cover, entities.get::<Id>(*child)))
        })
        .collect();

    covers.sort_by_key(|(cover, id)| (cover.over, *id));

    if covers.is_empty() {
        return vec![Cover {
            tint: BARE,
            ..Cover::default()
        }];
    }

    covers.into_iter().map(|(cover, _)| cover).collect()
}

fn taken_in(tiles: Tiles, world: &mut World) -> laurus_render::Result<Vec<(TileId, Tiled)>> {
    let (cut, parcels): (Vec<(TileId, MeshId)>, Vec<_>) = tiles
        .into_iter()
        .map(|(tile, mesh, parcel)| ((tile, mesh), parcel))
        .unzip();

    let held = |((tile, mesh), parcel)| {
        let unseen = Duration::ZERO;

        (
            tile,
            Tiled {
                mesh,
                parcel,
                unseen,
            },
        )
    };

    Ok(cut
        .into_iter()
        .zip(world.take_in_all(parcels)?)
        .map(held)
        .collect())
}

fn are_let_go(tiles: Vec<(TileId, Tiled)>, world: &mut World) {
    for (_, tiled) in tiles {
        world.let_go(tiled.parcel);
    }
}

fn are_the_same(one: Option<&Arc<Heights>>, other: Option<&Arc<Heights>>) -> bool {
    match (one, other) {
        (Some(one), Some(other)) => Arc::ptr_eq(one, other),
        (one, other) => one.is_none() && other.is_none(),
    }
}

impl Felt {
    fn of(ground: &Ground) -> Self {
        Self {
            heights: Arc::clone(ground.heights()),
            holes: ground.holes().cloned(),
        }
    }

    fn is_of(&self, ground: &Ground) -> bool {
        Arc::ptr_eq(&self.heights, ground.heights())
            && are_the_same(self.holes.as_ref(), ground.holes())
    }
}

impl ShapeToCome {
    fn lacks(&self, cut: &Cut, whole: TileId) -> Vec<TileId> {
        cut.drawn
            .iter()
            .chain([&whole])
            .filter(|tile| self.stale.contains(tile) && !self.tiles.contains_key(tile))
            .filter(|tile| !self.grounded.ground.is_all_open(**tile))
            .copied()
            .collect()
    }
}

impl State {
    fn last_asked(&self) -> &Asked {
        self.to_come
            .as_ref()
            .map_or(&self.asked, |to_come| &to_come.asked)
    }

    fn is_cut(&mut self) {
        let held = self.tiles.keys().copied().collect();

        self.cut = Cut::through(&self.ground, &self.seen, &held);
    }

    fn lacks(&self) -> Option<(&Arc<Ground>, Vec<TileId>)> {
        let (ground, tiles) = match &self.to_come {
            Some(to_come) => (
                &to_come.grounded.ground,
                to_come.lacks(&self.cut, self.ground.whole()),
            ),

            None => {
                let wanted = self.cut.wanted.iter().take(TILES_CUT_AT_ONCE);

                (&self.ground, wanted.copied().collect())
            }
        };

        (!tiles.is_empty()).then_some((ground, tiles))
    }

    fn takes_the_shape_to_come(&mut self, world: &mut World, numbered: &mut u64) {
        let whole = self.ground.whole();
        let cut = &self.cut;

        let Some(shape) = self
            .to_come
            .take_if(|to_come| to_come.lacks(cut, whole).is_empty())
        else {
            return;
        };

        for (_, tiled) in self
            .tiles
            .extract_if(.., |tile, _| shape.stale.contains(tile))
        {
            world.let_go(tiled.parcel);
        }

        for (tile, tiled) in shape.tiles {
            if let Some(before) = self.tiles.insert(tile, tiled) {
                world.let_go(before.parcel);
            }
        }

        self.stands_on(shape.asked, shape.grounded, numbered);
        self.is_cut();
    }

    fn stands_on(&mut self, asked: Asked, grounded: Grounded, numbered: &mut u64) {
        let Grounded {
            raw,
            own,
            holes,
            ground,
        } = grounded;

        let are_as_before = [
            Arc::ptr_eq(&self.own, &own),
            Arc::ptr_eq(self.ground.relief(), ground.relief()),
            are_the_same(self.holes.as_ref(), holes.as_ref()),
        ];

        for (number, is_as_before) in self.numbers.iter_mut().zip(are_as_before) {
            if !is_as_before {
                *numbered += 1;
                *number = *numbered;
            }
        }

        self.asked = asked;
        self.raw = raw;
        self.own = own;
        self.holes = holes;
        self.ground = ground;
    }

    fn regrounded_to(&self, asked: &Asked, shaped: &Shaped) -> Option<Regrounding> {
        if !asked.is_dressed_as(&self.asked, shaped) {
            return None;
        }

        let raw = shaped.get(&asked.terrain.heights).unwrap_or(&self.raw);

        let holes = match shaped.get(&asked.terrain.holes) {
            Some(holes) => Some(holes),
            None if asked.terrain.holes.is_empty() => None,
            None => self.holes.as_ref(),
        };
        let do_fit = holes.is_none_or(|holes| holes.is_as_large_as(raw));

        if !raw.is_as_large_as(&self.raw) || !do_fit {
            return None;
        }

        let crosses_as_before = asked.lies.roads == self.asked.lies.roads
            && asked.lies.dressed == self.asked.lies.dressed;
        let own = (crosses_as_before && Arc::ptr_eq(raw, &self.raw)).then(|| Arc::clone(&self.own));

        let not_along_a_road = asked.covers.len() - asked.lies.dressed.len();

        let coverings: Vec<Covering> = asked
            .covers
            .iter()
            .enumerate()
            .skip(1)
            .take(MOST_LAID_OVER)
            .zip(self.ground.coverings())
            .map(|((index, cover), before)| {
                let painted = match shaped.get(&cover.painted) {
                    _ if index >= not_along_a_road => before.painted.as_ref(),
                    Some(painted) => Some(painted),
                    None if cover.painted.is_empty() => None,
                    None => before.painted.as_ref(),
                };

                covering_of(cover, painted.cloned())
            })
            .collect();

        Some(Regrounding {
            before: Arc::clone(&self.ground),
            raw: Arc::clone(raw),
            own,
            holes: holes.cloned(),
            lies: asked.lies.clone(),
            coverings,
        })
    }

    fn reshaped_to(&self, asked: &Asked, shaped: &Shaped, world: &World) -> Option<Reshaping> {
        Some(Reshaping {
            number: self.number,
            changes: self.regrounded_to(asked, shaped)?,
            laid: self.laid.clone(),
            seen: self.seen.clone(),
            held: self.tiles.keys().copied().collect(),
            drawn: self.cut.drawn.clone(),
            loader: world.loader(),
        })
    }

    fn follow(&mut self, standing: &Standing, sights: &[Sight], passed: Duration) {
        let scale = standing.scale().max(f32::MIN_POSITIVE);

        self.seen.clear();
        self.seen.extend(sights.iter().map(|sight| {
            let from = (sight.at - standing.at).as_vec3() / scale;

            SeenFrom {
                at: standing.turned.transpose() * from / scale,
                angle_of_a_pixel: sight.angle_of_a_pixel,
            }
        }));
        self.is_cut();

        for tiled in self.tiles.values_mut() {
            tiled.unseen += passed;
        }

        for tile in self.cut.drawn.iter().chain([&self.ground.whole()]) {
            if let Some(tiled) = self.tiles.get_mut(tile) {
                tiled.unseen = Duration::ZERO;
            }
        }
    }

    fn lets_go_of_what_is_unseen(&mut self, world: &mut World) {
        for (_, tiled) in self
            .tiles
            .extract_if(.., |_, tiled| tiled.unseen >= KEPT_WHILE_UNSEEN)
        {
            world.let_go(tiled.parcel);
        }
    }

    fn recolours_to(&mut self, asked: &Asked, world: &mut World) -> bool {
        if !self.last_asked().differs_in_tint_alone(asked) {
            return false;
        }

        if let Some(covers) = self.covers {
            for (material, cover) in self.materials.iter_mut().zip(&asked.covers) {
                material.colour.factor = tinted(cover.tint, material.colours_in);
            }

            if let Err(error) = world.redress(covers, &self.materials) {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "the covers of a terrain could not be coloured anew"
                );

                return false;
            }
        }

        self.asked.covers.clone_from(&asked.covers);

        if let Some(to_come) = &mut self.to_come {
            to_come.asked.covers.clone_from(&asked.covers);
        }

        true
    }

    fn goes(self, world: &mut World) {
        let to_come = self.to_come.into_iter().flat_map(|shape| shape.tiles);

        for (_, tiled) in self.tiles.into_iter().chain(to_come) {
            world.let_go(tiled.parcel);
        }

        if let Some(covers) = self.covers {
            world.let_go(covers);
        }
    }
}

impl Held {
    fn latest(&self) -> Option<&State> {
        self.next.as_ref().or(self.stands.as_ref())
    }

    fn states(&mut self) -> impl Iterator<Item = &mut State> {
        self.stands.iter_mut().chain(&mut self.next)
    }

    fn is_asked(&self, asked: &Asked) -> bool {
        self.next
            .as_ref()
            .or(self.stands.as_ref())
            .map(State::last_asked)
            .into_iter()
            .chain(&self.given_up)
            .any(|known| known == asked)
    }

    fn recolours_to(&mut self, asked: &Asked, world: &mut World) -> bool {
        self.next
            .as_mut()
            .or(self.stands.as_mut())
            .is_some_and(|state| state.recolours_to(asked, world))
    }

    fn goes(self, world: &mut World) {
        for state in self.stands.into_iter().chain(self.next) {
            state.goes(world);
        }
    }
}

impl Terrains {
    pub fn bytes_of_heights(&self) -> u64 {
        self.heights
            .values()
            .map(|(_, heights)| heights.bytes() as u64)
            .sum()
    }

    pub fn least_bytes_of(&self, file: &str, world: &World) -> u64 {
        self.held
            .values()
            .flat_map(|held| held.stands.iter().chain(&held.next))
            .filter(|state| state.asked.terrain.heights == file)
            .flat_map(|state| {
                state
                    .tiles
                    .values()
                    .map(|tiled| tiled.parcel)
                    .chain(state.covers)
            })
            .map(|parcel| world.least_bytes_of(parcel))
            .sum()
    }

    pub fn kept_in(library: PathBuf, roots: Roots, watcher: &Watcher, wanted: Wanted) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            bringer: Arc::new(Bringer {
                library: Library::in_folder(library).while_it_is(wanted.clone()),
                roots,
                eye,
            }),
            wanted,
            held: BTreeMap::new(),
            heights: BTreeMap::new(),
            shaped: Shaped::new(),
            since_shaped: CALM_AFTER_A_STROKE,
            forms: BTreeMap::new(),
            lacks_a_form: false,
            underfoot: BTreeMap::new(),
            surfaced: BTreeMap::new(),
            written: BTreeMap::new(),
            missing: BTreeSet::new(),
            coming: None,
            forming: None,
            written_again,
            states_made: 0,
            things_numbered: 0,
            ways: Ways::default(),
            keeps_what_went_beside: false,
        }
    }

    pub const fn missing(&self) -> &BTreeSet<String> {
        &self.missing
    }

    pub fn is_bringing(&self) -> Option<&str> {
        self.coming
            .iter()
            .chain(&self.forming)
            .find_map(|coming| match &coming.need {
                Waited::Form { file, .. } => Some(file.as_str()),
                Waited::Made { asked, .. } => Some(asked.terrain.heights.as_str()),
                Waited::Laid { .. } | Waited::Reshaped { .. } | Waited::Cut => None,
            })
    }

    pub fn shapes(&mut self, file: &str, heights: Arc<Heights>) {
        let written = self.written.entry(file.to_owned()).or_default();

        *written += 1;
        self.heights
            .insert(file.to_owned(), (*written, Arc::clone(&heights)));
        self.shaped.insert(file.to_owned(), heights);
        self.missing.remove(file);
        self.since_shaped = Duration::ZERO;
    }

    pub const fn is_to_be_felt_at_once(&mut self) {
        self.since_shaped = CALM_AFTER_A_STROKE;
    }

    pub const fn lacks_a_form(&self) -> bool {
        self.lacks_a_form
    }

    pub fn picture(&self, file: &str) -> Option<Arc<Heights>> {
        let painted = || {
            let states = self
                .held
                .values()
                .flat_map(|held| held.next.iter().chain(&held.stands));

            states
                .flat_map(|state| {
                    let laid_over = state.asked.covers.iter().skip(1);

                    laid_over.zip(state.ground.coverings())
                })
                .find(|(cover, _)| cover.painted == file)
                .and_then(|(_, covering)| covering.painted.as_ref())
        };

        let open = || {
            self.held
                .values()
                .flat_map(|held| held.next.iter().chain(&held.stands))
                .find(|state| state.asked.terrain.holes == file)
                .and_then(|state| state.holes.as_ref())
        };

        self.shaped
            .get(file)
            .or_else(|| self.heights.get(file).map(|(_, heights)| heights))
            .or_else(painted)
            .or_else(open)
            .cloned()
    }

    pub fn bring_forms_of(
        &mut self,
        written: &laurus_scene::Scene,
        forms: &mut Forms,
    ) -> Result<()> {
        let solid: BTreeSet<String> = written
            .entities
            .values()
            .filter(|entity| entity.part::<Solid>().is_some_and(|solid| is_felt(&solid)))
            .filter_map(|entity| Some(entity.part::<Terrain>()?.heights))
            .filter(|file| !file.is_empty())
            .collect();

        for file in solid {
            let written = self.how_often_written(&file);

            if let Brought::Form { heights, form } = self.bringer.brings(Need::Form {
                file: file.clone(),
                heights: None,
            })? {
                self.heights.insert(file.clone(), (written, heights));
                self.forms.insert(file.clone(), written);
                forms.keep(file, Cast::Mesh, form);
            }
        }

        Ok(())
    }

    fn how_often_written(&self, file: &str) -> u32 {
        self.written.get(file).copied().unwrap_or(0)
    }

    pub const fn keeps_what_went_beside(&mut self, keeps: bool) {
        self.keeps_what_went_beside = keeps;
    }

    fn asked(&mut self, entities: &mut Entities) -> Vec<(Entity, Asked, bool)> {
        let mut standing = entities
            .query_filtered::<(Entity, &Terrain, &Standing, Option<&Solid>), (Without<Afar>, EvenAtRest)>();

        let terrains: Vec<(Entity, Terrain, Standing, bool)> = standing
            .iter(entities)
            .filter(|(_, terrain, ..)| !terrain.heights.is_empty())
            .map(|(entity, terrain, standing, solid)| {
                (
                    entity,
                    terrain.clone(),
                    *standing,
                    solid.is_some_and(is_felt),
                )
            })
            .collect();

        let stands = |entity: &Entity| terrains.iter().any(|(terrain, ..)| terrain == entity);

        self.underfoot.retain(|entity, _| stands(entity));
        self.surfaced.retain(|entity, _| stands(entity));

        if terrains.is_empty() {
            return Vec::new();
        }

        let leads = all_that_lead(entities);

        self.ways.forget_all_but(|entity| {
            terrains.iter().any(|(terrain, ..)| *terrain == entity)
                || leads.iter().any(|leads| leads.whose == entity)
        });

        let mut all: Vec<(Entity, Asked, bool)> = Vec::with_capacity(terrains.len());

        for (entity, terrain, standing, is_solid) in &terrains {
            let spread = self.spread_of(*entity, terrain);
            let mut lies = Lies {
                aside: spread.aside_at(standing),
                ..Lies::default()
            };
            let mut covers = covers_of(entities, *entity);
            let mut along: Vec<(Cover, Vec<usize>)> = Vec::new();
            let mut roads = Vec::new();

            for (index, (road, leads)) in self
                .ways
                .over((*entity, standing, &spread), &leads)
                .into_iter()
                .enumerate()
            {
                roads.push(road);

                let Some(cover) = &leads.cover else {
                    continue;
                };

                match along.iter_mut().find(|(known, _)| known == cover) {
                    Some((_, roads)) => roads.push(index),
                    None => along.push((cover.clone(), vec![index])),
                }
            }

            along.sort_by_key(|(cover, _)| cover.over);

            for (cover, roads) in along {
                covers.push(cover);
                lies.dressed.push(roads);
            }

            lies.roads = roads.into();
            self.underfoot
                .insert(*entity, Underfoot::taken_out_of(&mut covers));

            let mut asked = Asked {
                covers,
                terrain: terrain.clone(),
                lies,
                written: BTreeMap::new(),
            };

            asked.written = asked
                .files()
                .filter_map(|file| Some((file.clone(), *self.written.get(file)?)))
                .collect();
            all.push((*entity, asked, *is_solid));
        }

        let beside: Vec<Sides<Theirs>> = terrains
            .iter()
            .zip(&all)
            .map(|((entity, terrain, standing, _), (_, asked, _))| {
                let lies_on = (*entity, terrain, standing);

                self.all_beside(lies_on, asked, &terrains, &all)
            })
            .collect();

        for ((_, asked, _), beside) in all.iter_mut().zip(beside) {
            asked.lies.beside = beside;
        }

        all
    }

    fn spread_of(&self, entity: Entity, terrain: &Terrain) -> Spread {
        let state = self.held.get(&entity).and_then(Held::latest);

        Spread {
            across: terrain.across,
            samples: state
                .filter(|state| state.asked.terrain.heights == terrain.heights)
                .map(|state| [state.raw.wide(), state.raw.deep()]),
        }
    }

    fn all_beside(
        &self,
        (entity, terrain, standing): (Entity, &Terrain, &Standing),
        asked: &Asked,
        terrains: &[(Entity, Terrain, Standing, bool)],
        all: &[(Entity, Asked, bool)],
    ) -> Sides<Theirs> {
        let spread = self.spread_of(entity, terrain);
        let known = self
            .held
            .get(&entity)
            .and_then(Held::latest)
            .map(|state| &state.last_asked().lies.beside);

        let found: BTreeMap<Side, &(Entity, Terrain, Standing, bool)> = terrains
            .iter()
            .filter(|(other, of, ..)| {
                *other != entity && of.across == terrain.across && of.rises == terrain.rises
            })
            .filter_map(|other| Some((spread.side_of(standing, &other.2)?, other)))
            .collect();

        Sides::from_each(|side| {
            let known = known.and_then(|known| known.of(side));

            let Some((other, of, ..)) = found.get(&side) else {
                return known
                    .filter(|_| self.keeps_what_went_beside)
                    .filter(|theirs| terrains.iter().all(|(entity, ..)| *entity != theirs.whose))
                    .cloned();
            };

            let state = self.held.get(other).and_then(Held::latest)?;
            let is_as_fine = self.spread_of(*other, of).samples == spread.samples;
            let theirs_covers = all
                .iter()
                .find(|(whose, ..)| whose == other)
                .map(|(_, asked, _)| asked.covers.as_slice())
                .filter(|covers| covers_differ_in_tint_alone(covers, &state.asked.covers))
                .unwrap_or(&state.asked.covers);
            let covers = alike(&asked.covers, theirs_covers);

            if let Some(known) = known
                && (known.whose, known.numbers, known.covers) == (*other, state.numbers, covers)
            {
                return Some(known.clone());
            }

            let edge = side.back().toward();

            is_as_fine.then(|| Theirs {
                whose: *other,
                numbers: state.numbers,
                own: Arc::new(state.own.only_at_the_edge(edge)),
                holes: state
                    .holes
                    .as_ref()
                    .map(|holes| Arc::new(holes.only_at_the_edge(edge))),
                relief: Arc::new(state.ground.relief().only_at_the_edge(edge)),
                covers,
            })
        })
    }

    pub fn follow(
        &mut self,
        entities: &mut Entities,
        world: &mut World,
        sights: &[Sight],
        passed: Duration,
    ) {
        self.since_shaped = self.since_shaped.saturating_add(passed);

        while let Ok(file) = self.written_again.try_recv() {
            if self.shaped.contains_key(&file) {
                continue;
            }

            tracing::info!(file, "a picture of a terrain was written again");
            self.missing.remove(&file);
            *self.written.entry(file).or_default() += 1;
        }

        if let Some(coming) = self.coming.take_if(|coming| coming.thread.is_finished()) {
            self.arrived(coming, entities, world);
        }

        if let Some(forming) = self.forming.take_if(|forming| forming.thread.is_finished()) {
            self.arrived(forming, entities, world);
        }

        let asked = self.asked(entities);

        self.lets_go_of_what_is_gone(&asked, world);

        self.lacks_a_form = false;
        self.sends_for_a_form(&asked);
        self.sends_for_what_is_laid_otherwise(&asked, entities);
        self.says_what_lies_underfoot(entities);

        let mut needs = Vec::new();

        for (entity, asked, _) in asked {
            let standing = entities
                .get::<Standing>(entity)
                .copied()
                .unwrap_or_default();
            let held = self.held.entry(entity).or_default();

            for state in held.states() {
                state.follow(&standing, sights, passed);
                state.takes_the_shape_to_come(world, &mut self.things_numbered);
                state.lets_go_of_what_is_unseen(world);
            }

            if held.next.as_ref().is_some_and(|next| next.cut.is_whole)
                && let Some(before) = mem::replace(&mut held.stands, held.next.take())
            {
                before.goes(world);
            }

            if !held.is_asked(&asked) && !held.recolours_to(&asked, world) {
                let state = held.next.as_ref().or(held.stands.as_ref());
                let reshaping =
                    state.and_then(|state| state.reshaped_to(&asked, &self.shaped, world));

                match reshaping {
                    Some(_) if state.is_some_and(|state| state.to_come.is_some()) => {}

                    Some(reshaping) => {
                        needs.push((
                            Need::Reshaped(Box::new(reshaping)),
                            Waited::Reshaped { entity, asked },
                        ));

                        continue;
                    }

                    None => {
                        if let Some(need) = self.made_of(&asked, world) {
                            needs.push((need, Waited::Made { entity, asked }));
                        }

                        continue;
                    }
                }
            }

            let state = held.next.as_ref().or(held.stands.as_ref());

            if let Some(state) = state
                && let Some((ground, tiles)) = state.lacks()
            {
                needs.push((
                    Need::Cut(Cutting {
                        number: state.number,
                        ground: Arc::clone(ground),
                        laid: state.laid.clone(),
                        tiles: tiles
                            .into_iter()
                            .map(|tile| (tile, world.loader()))
                            .collect(),
                    }),
                    Waited::Cut,
                ));
            }
        }

        if let (None, Some((need, waited))) = (&self.coming, needs.into_iter().next()) {
            self.coming = self.sent_for(need, waited);
        }
    }

    fn known_heights(&self, file: &str, written: u32) -> Option<Arc<Heights>> {
        self.heights
            .get(file)
            .filter(|(known, _)| *known == written)
            .map(|(_, heights)| Arc::clone(heights))
    }

    fn made_of(&self, asked: &Asked, world: &World) -> Option<Need> {
        let file = &asked.terrain.heights;
        let written = asked.written.get(file).copied().unwrap_or(0);

        let heights = self.known_heights(file, written);

        let is_being_read = heights.is_none()
            && self.forming.as_ref().is_some_and(
                |forming| matches!(&forming.need, Waited::Form { file: read, .. } if read == file),
            );

        (!is_being_read).then(|| Need::Made {
            asked: Box::new(asked.clone()),
            heights,
            shaped: self.shaped.clone(),
            loader: Box::new(world.loader()),
        })
    }

    fn sends_for_a_form(&mut self, asked: &[(Entity, Asked, bool)]) {
        let lacking = asked
            .iter()
            .filter(|(_, _, is_solid)| *is_solid)
            .map(|(_, asked, _)| &asked.terrain.heights)
            .find(|file| {
                self.forms.get(*file) != Some(&self.how_often_written(file))
                    && !self.missing.contains(*file)
            });

        let Some(file) = lacking else {
            return;
        };

        self.lacks_a_form = true;

        let is_being_shaped =
            self.shaped.contains_key(file) && self.since_shaped < CALM_AFTER_A_STROKE;

        if self.forming.is_none() && !is_being_shaped {
            let written = self.how_often_written(file);
            let need = Need::Form {
                file: file.clone(),
                heights: self.known_heights(file, written),
            };
            let waited = Waited::Form {
                file: file.clone(),
                written,
            };

            self.forming = self.sent_for(need, waited);
        }
    }

    fn sends_for_what_is_laid_otherwise(
        &mut self,
        asked: &[(Entity, Asked, bool)],
        entities: &mut Entities,
    ) {
        let is_alone = asked.len() == 1;

        for (entity, asked, _) in asked.iter().filter(|(.., is_solid)| *is_solid) {
            let held = self.held.get(entity);
            let state = held.and_then(Held::latest);
            let is_given_up = held.is_some_and(|held| held.given_up.as_ref() == Some(asked));

            let Some(state) = state else {
                let is_as_its_file = is_alone
                    && asked.lies.roads.is_empty()
                    && asked.terrain.holes.is_empty()
                    && !self.says_underfoot(*entity);

                self.lacks_a_form |= !(is_given_up || is_as_its_file);

                continue;
            };

            let ground = &state.ground;
            let felt = held.and_then(|held| held.felt.as_ref());
            let is_laid = entities
                .get::<LaidForm>(*entity)
                .is_some_and(|form| form.0.is_some());

            self.lacks_a_form |= !is_given_up && state.asked != *asked;

            if Arc::ptr_eq(ground.heights(), &state.raw) && ground.holes().is_none() {
                if is_laid && let Ok(mut entity) = entities.get_entity_mut(*entity) {
                    entity.insert(LaidForm(None));
                }

                continue;
            }

            if is_laid && felt.is_some_and(|felt| felt.is_of(ground)) {
                continue;
            }

            self.lacks_a_form = true;

            let is_being_shaped = self.since_shaped < CALM_AFTER_A_STROKE
                && [&asked.terrain.heights, &asked.terrain.holes]
                    .iter()
                    .any(|file| self.shaped.contains_key(*file));

            if self.forming.is_none() && !is_being_shaped {
                let need = Need::Laid {
                    ground: Arc::clone(ground),
                };
                let waited = Waited::Laid {
                    entity: *entity,
                    felt: Felt::of(ground),
                };

                self.forming = self.sent_for(need, waited);
            }
        }
    }

    fn says_underfoot(&self, terrain: Entity) -> bool {
        self.underfoot
            .get(&terrain)
            .is_some_and(|underfoot| underfoot.says_kinds() || underfoot.says_surfaces())
    }

    fn says_what_lies_underfoot(&mut self, entities: &mut Entities) {
        for (terrain, underfoot) in &self.underfoot {
            let standing = entities
                .get::<Standing>(*terrain)
                .copied()
                .unwrap_or_default();
            let Ok(mut entity) = entities.get_entity_mut(*terrain) else {
                continue;
            };

            if !underfoot.says_surfaces() {
                entity.remove::<Surfaced>();
                self.surfaced.remove(terrain);
            }

            if !underfoot.says_kinds() && !underfoot.says_surfaces() {
                entity.remove::<Covers>();

                continue;
            }

            let state = self.held.get(terrain).and_then(Held::latest);
            let now = state.and_then(|state| {
                Covers::now(
                    entity.get::<Covers>(),
                    &state.ground,
                    &underfoot.kinds,
                    &underfoot.surfaces,
                )
            });
            let is_covered_anew = now.is_some();

            if let Some(now) = now {
                entity.insert(now);
            }

            if underfoot.says_surfaces()
                && (is_covered_anew
                    || !entity.contains::<Surfaced>()
                    || self.surfaced.get(terrain) != Some(&standing))
                && let Some(covers) = entity.get::<Covers>()
            {
                let land = Land::of(covers, &standing);

                entity.insert(Surfaced(Arc::new(land)));
                self.surfaced.insert(*terrain, standing);
            }
        }
    }

    pub fn follow_until_all_is_here(
        &mut self,
        entities: &mut Entities,
        world: &mut World,
        sights: &[Sight],
    ) {
        self.follow(entities, world, sights, Duration::ZERO);

        while let Some(coming) = self.coming.take().or_else(|| self.forming.take()) {
            self.arrived(coming, entities, world);
            self.follow(entities, world, sights, Duration::ZERO);
        }
    }

    fn lets_go_of_what_is_gone(&mut self, asked: &[(Entity, Asked, bool)], world: &mut World) {
        let stands = |entity: &Entity| asked.iter().any(|(stands, ..)| stands == entity);
        let names = |file: &String| {
            asked
                .iter()
                .any(|(_, asked, _)| asked.terrain.heights == *file)
        };

        for (_, held) in self.held.extract_if(.., |entity, _| !stands(entity)) {
            held.goes(world);
        }

        self.heights.retain(|file, _| names(file));
    }

    fn sent_for(&mut self, need: Need, waited: Waited) -> Option<Coming> {
        let bringer = Arc::clone(&self.bringer);
        let hands = match waited {
            Waited::Form { .. } | Waited::Laid { .. } => &IN_ITS_TIME,
            _ => &SOON,
        };

        let sent = Builder::new()
            .name(BRINGS_A_TERRAIN.to_owned())
            .spawn(move || {
                hands.do_it(|| {
                    let _brings = span("bring the ground");

                    bringer.brings(need)
                })
            })
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => Some(Coming {
                thread,
                need: waited,
            }),

            Err(error) => {
                self.leaves_out(waited, &error);

                None
            }
        }
    }

    fn arrived(&mut self, coming: Coming, entities: &mut Entities, world: &mut World) {
        let Coming { thread, need } = coming;

        let taken_in = thread
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why))
            .and_then(|brought| self.take_in(brought, &need, entities, world));

        if let Err(error) = taken_in {
            self.leaves_out(need, &error);
        }
    }

    fn takes_what_is_felt(&mut self, brought: Brought, need: &Waited, entities: &mut Entities) {
        match (brought, need) {
            (Brought::Form { heights, form }, Waited::Form { file, written }) => {
                if self.how_often_written(file) == *written {
                    self.heights.insert(file.clone(), (*written, heights));
                }

                self.forms.insert(file.clone(), *written);
                entities
                    .resource_mut::<Forms>()
                    .keep(file.clone(), Cast::Mesh, form);
            }

            (Brought::Laid(form), Waited::Laid { entity, felt }) => {
                if let (Some(held), Ok(mut entity)) =
                    (self.held.get_mut(entity), entities.get_entity_mut(*entity))
                {
                    held.felt = Some(felt.clone());
                    entity.insert(LaidForm(Some(form)));
                }
            }

            _ => {}
        }
    }

    fn stood_on(&mut self, asked: Asked, grounded: Grounded) -> State {
        let Grounded {
            raw,
            own,
            holes,
            ground,
        } = grounded;

        self.states_made += 1;
        self.things_numbered += 3;

        State {
            asked,
            raw,
            own,
            holes,
            numbers: [2, 1, 0].map(|before| self.things_numbered - before),
            ground,
            laid: Laid::default(),
            covers: None,
            materials: Vec::new(),
            tiles: BTreeMap::new(),
            to_come: None,
            seen: Vec::new(),
            cut: Cut::default(),
            number: self.states_made,
        }
    }

    fn grounds_unseen(&mut self, entity: Entity, asked: Asked) {
        let file = asked.terrain.heights.clone();
        let written = asked.written.get(&file).copied().unwrap_or(0);

        let known = self.known_heights(&file, written);
        let held = self.held.entry(entity).or_default();

        if let Some(state) = &mut held.stands
            && state.asked.differs_in_tint_alone(&asked)
        {
            state.asked.covers.clone_from(&asked.covers);

            return;
        }

        let regrounding = held
            .stands
            .as_ref()
            .and_then(|state| state.regrounded_to(&asked, &self.shaped));

        if let (Some(state), Some(regrounding)) = (&mut held.stands, regrounding) {
            let (grounded, _) = regrounding.grounded();

            state.stands_on(asked, grounded, &mut self.things_numbered);

            return;
        }

        match self.bringer.grounded(&asked, known, &self.shaped) {
            Ok((grounded, refused)) => {
                self.missing.extend(refused);
                self.heights
                    .insert(file, (written, Arc::clone(&grounded.raw)));

                let state = self.stood_on(asked, grounded);

                self.held.insert(
                    entity,
                    Held {
                        stands: Some(state),
                        ..Held::default()
                    },
                );
            }

            Err(error) => self.leaves_out(Waited::Made { entity, asked }, &error),
        }
    }

    pub fn follow_with_no_picture(&mut self, entities: &mut Entities) {
        self.keeps_what_went_beside = true;

        loop {
            let asked = self.asked(entities);

            self.held
                .retain(|entity, _| asked.iter().any(|(stands, ..)| stands == entity));

            let otherwise: Vec<(Entity, Asked)> = asked
                .iter()
                .filter(|(entity, asked, _)| {
                    !self
                        .held
                        .get(entity)
                        .is_some_and(|held| held.is_asked(asked))
                })
                .map(|(entity, asked, _)| (*entity, asked.clone()))
                .collect();

            if !otherwise.is_empty() {
                for (entity, asked) in otherwise {
                    self.grounds_unseen(entity, asked);
                }

                continue;
            }

            self.sends_for_a_form(&asked);
            self.sends_for_what_is_laid_otherwise(&asked, entities);

            let Some(Coming { thread, need }) = self.forming.take() else {
                self.says_what_lies_underfoot(entities);

                return;
            };

            match thread
                .join()
                .unwrap_or_else(|why| panic::resume_unwind(why))
            {
                Ok(brought) => self.takes_what_is_felt(brought, &need, entities),
                Err(error) => self.leaves_out(need, &error),
            }
        }
    }

    fn take_in(
        &mut self,
        brought: Brought,
        need: &Waited,
        entities: &mut Entities,
        world: &mut World,
    ) -> Result<()> {
        let render = |source| Error::Render { source };

        match (brought, need) {
            (brought @ (Brought::Form { .. } | Brought::Laid(_)), need) => {
                self.takes_what_is_felt(brought, need, entities);
            }

            (Brought::Made(made), Waited::Made { entity, asked }) => {
                let file = &asked.terrain.heights;
                let written = asked.written.get(file).copied().unwrap_or(0);
                let covers = world.take_in(made.parcel).map_err(render)?;
                let laid = Laid::of(world, covers, &made.covers).map_err(render)?;

                if self.how_often_written(file) == written {
                    self.heights
                        .insert(file.clone(), (written, Arc::clone(&made.grounded.raw)));
                }

                self.missing.extend(made.refused);

                let state = State {
                    laid,
                    covers: Some(covers),
                    materials: made.materials,
                    ..self.stood_on(asked.clone(), made.grounded)
                };

                let held = self.held.entry(*entity).or_default();

                held.given_up = None;

                if let Some(passed_over) = held.next.replace(state) {
                    passed_over.goes(world);
                }
            }

            (Brought::Cut { number, tiles }, Waited::Cut) => {
                let tiles = taken_in(tiles, world).map_err(render)?;

                match self.state_numbered(number) {
                    Some(state) => match &mut state.to_come {
                        Some(to_come) => to_come.tiles.extend(tiles),
                        None => state.tiles.extend(tiles),
                    },

                    None => are_let_go(tiles, world),
                }
            }

            (
                Brought::Reshaped(Reshaped {
                    number,
                    grounded,
                    stale,
                    tiles,
                }),
                Waited::Reshaped { asked, .. },
            ) => {
                let tiles = taken_in(tiles, world).map_err(render)?;

                match self.state_numbered(number) {
                    Some(state) => {
                        state.to_come = Some(ShapeToCome {
                            asked: asked.clone(),
                            grounded,
                            stale,
                            tiles: tiles.into_iter().collect(),
                        });
                    }

                    None => are_let_go(tiles, world),
                }
            }

            _ => {}
        }

        Ok(())
    }

    fn state_numbered(&mut self, number: u64) -> Option<&mut State> {
        self.held
            .values_mut()
            .flat_map(Held::states)
            .find(|state| state.number == number)
    }

    fn leaves_out(&mut self, need: Waited, error: &Error) {
        tracing::error!(
            error = error as &dyn std::error::Error,
            "a terrain is left as it was"
        );

        match need {
            Waited::Form { file, .. } => {
                self.missing.insert(file);
            }

            Waited::Made { entity, asked } | Waited::Reshaped { entity, asked } => {
                self.held.entry(entity).or_default().given_up = Some(asked);
            }

            Waited::Laid { .. } => {}

            Waited::Cut => {
                for held in self.held.values_mut() {
                    let state = held.next.as_ref().or(held.stands.as_ref());

                    held.given_up = state.map(|state| state.last_asked().clone());
                }
            }
        }
    }

    pub fn stood<'a>(
        &'a self,
        entity: Entity,
        standing: &'a Standing,
    ) -> impl Iterator<Item = Placing> + use<'a> {
        let state = self
            .held
            .get(&entity)
            .and_then(|held| held.stands.as_ref().or(held.next.as_ref()));

        state.into_iter().flat_map(move |state| {
            state.cut.drawn.iter().filter_map(move |tile| {
                Some(Placing {
                    whose: u64::from(entity.index_u32()) << 32 | number_of(*tile),
                    mesh: state.tiles.get(tile)?.mesh,
                    turned: standing.turned,
                    at: standing.at,
                    pose: None,
                    stillness: Stillness::Stands,
                })
            })
        })
    }

    pub fn ground_of(&self, entity: Entity) -> Option<&Arc<Ground>> {
        self.held
            .get(&entity)?
            .stands
            .as_ref()
            .map(|state| &state.ground)
    }

    pub fn reach_of(&self, entity: Entity) -> Option<[Vec3; 2]> {
        let ground = self.ground_of(entity)?;

        Some(ground.around(ground.whole()))
    }
}

fn is_felt(solid: &Solid) -> bool {
    solid.cast().is_some()
}

impl Drop for Terrains {
    fn drop(&mut self) {
        self.wanted.give_up();

        for coming in self.coming.take().into_iter().chain(self.forming.take()) {
            coming.thread.join().ok();
        }
    }
}
