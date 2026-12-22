mod bringing;
mod detail;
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
use laurus_asset::{Covering, Ground, Heights, Library, MOST_LAID_OVER, TileId, Wanted};
use laurus_core::span;
use laurus_physics::{Cast, Forms, Solid};
use laurus_render::{MeshId, ParcelId, Placing, Stillness, World};
use laurus_scene::{Ground as Cover, Id, Standing, Terrain};

pub use crate::terrains::bringing::{Shaped, pictures_of};
use crate::{
    error::{Error, Result},
    hands::{IN_ITS_TIME, SOON},
    regions::Afar,
    roots::Roots,
    terrains::{
        bringing::{
            Bringer, Brought, Cutting, Laid, Need, Reshaped, Reshaping, TILES_CUT_AT_ONCE, Tiles,
            covering_of,
        },
        detail::{Cut, SeenFrom},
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
    written: BTreeMap<String, u32>,
}

struct Tiled {
    mesh: MeshId,
    parcel: ParcelId,
    unseen: Duration,
}

struct ShapeToCome {
    asked: Asked,
    ground: Arc<Ground>,
    stale: BTreeSet<TileId>,
    tiles: BTreeMap<TileId, Tiled>,
}

struct State {
    asked: Asked,
    ground: Arc<Ground>,
    laid: Laid,
    covers: ParcelId,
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
}

struct Coming {
    thread: JoinHandle<Result<Brought>>,
    need: Waited,
}

enum Waited {
    Form { file: String, written: u32 },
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
    written: BTreeMap<String, u32>,
    missing: BTreeSet<String>,
    coming: Option<Coming>,
    forming: Option<Coming>,
    written_again: Receiver<String>,
    states_made: u64,
}

impl Asked {
    fn files(&self) -> impl Iterator<Item = &String> {
        self.covers
            .iter()
            .flat_map(|cover| [&cover.colour, &cover.relief, &cover.rough, &cover.painted])
            .chain([&self.terrain.heights])
            .filter(|file| !file.is_empty())
    }

    fn is_dressed_as(&self, other: &Self, shaped: &Shaped) -> bool {
        let wherever_painted = |cover: &Cover| Cover {
            painted: String::new(),
            ..cover.clone()
        };
        let are_alike = |(one, other): (&Cover, &Cover)| {
            wherever_painted(one) == wherever_painted(other)
                && (one.painted == other.painted
                    || one.painted.is_empty()
                    || shaped.contains_key(&one.painted))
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

        self.terrain == other.terrain
            && self.covers.len() == other.covers.len()
            && self.covers.iter().zip(&other.covers).all(are_alike)
            && of_others(self) == of_others(other)
    }
}

fn number_of(tile: TileId) -> u64 {
    u64::from(tile.level << HIGHEST_LEVEL_OF_A_TILE | tile.x << BITS_OF_A_PLACE | tile.z)
}

fn covers_of(entities: &Entities, terrain: Entity) -> Vec<Cover> {
    let mut covers: Vec<(&Cover, Option<&Id>)> = entities
        .get::<Children>(terrain)
        .into_iter()
        .flatten()
        .filter_map(|child| Some((entities.get::<Cover>(*child)?, entities.get::<Id>(*child))))
        .collect();

    covers.sort_by_key(|(cover, id)| (cover.over, *id));
    covers.into_iter().map(|(cover, _)| cover.clone()).collect()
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

impl ShapeToCome {
    fn lacks(&self, cut: &Cut, whole: TileId) -> Vec<TileId> {
        cut.drawn
            .iter()
            .chain([&whole])
            .filter(|tile| self.stale.contains(tile) && !self.tiles.contains_key(tile))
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
                &to_come.ground,
                to_come.lacks(&self.cut, self.ground.whole()),
            ),

            None => {
                let wanted = self.cut.wanted.iter().take(TILES_CUT_AT_ONCE);

                (&self.ground, wanted.copied().collect())
            }
        };

        (!tiles.is_empty()).then_some((ground, tiles))
    }

    fn takes_the_shape_to_come(&mut self, world: &mut World) {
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

        self.asked = shape.asked;
        self.ground = shape.ground;
        self.is_cut();
    }

    fn reshaped_to(&self, asked: &Asked, shaped: &Shaped, world: &World) -> Option<Reshaping> {
        if !asked.is_dressed_as(&self.asked, shaped) {
            return None;
        }

        let heights = shaped
            .get(&asked.terrain.heights)
            .unwrap_or_else(|| self.ground.heights());

        if !heights.is_as_large_as(self.ground.heights()) {
            return None;
        }

        let coverings: Vec<Covering> = asked
            .covers
            .iter()
            .skip(1)
            .take(MOST_LAID_OVER)
            .zip(self.ground.coverings())
            .map(|(cover, before)| {
                let painted = match shaped.get(&cover.painted) {
                    Some(painted) => Some(painted),
                    None if cover.painted.is_empty() => None,
                    None => before.painted.as_ref(),
                };

                covering_of(cover, painted.cloned())
            })
            .collect();

        Some(Reshaping {
            number: self.number,
            before: Arc::clone(&self.ground),
            heights: Arc::clone(heights),
            coverings,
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

    fn goes(self, world: &mut World) {
        let to_come = self.to_come.into_iter().flat_map(|shape| shape.tiles);

        for (_, tiled) in self.tiles.into_iter().chain(to_come) {
            world.let_go(tiled.parcel);
        }

        world.let_go(self.covers);
    }
}

impl Held {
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
                    .chain([state.covers])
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
            written: BTreeMap::new(),
            missing: BTreeSet::new(),
            coming: None,
            forming: None,
            written_again,
            states_made: 0,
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
                Waited::Reshaped { .. } | Waited::Cut => None,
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

        self.shaped
            .get(file)
            .or_else(|| self.heights.get(file).map(|(_, heights)| heights))
            .or_else(painted)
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

    fn asked(&self, entities: &mut Entities) -> Vec<(Entity, Asked, bool)> {
        let mut standing =
            entities.query_filtered::<(Entity, &Terrain, Option<&Solid>), Without<Afar>>();

        let terrains: Vec<(Entity, Terrain, bool)> = standing
            .iter(entities)
            .filter(|(_, terrain, _)| !terrain.heights.is_empty())
            .map(|(entity, terrain, solid)| (entity, terrain.clone(), solid.is_some_and(is_felt)))
            .collect();

        terrains
            .into_iter()
            .map(|(entity, terrain, is_solid)| {
                let mut asked = Asked {
                    covers: covers_of(entities, entity),
                    terrain,
                    written: BTreeMap::new(),
                };

                asked.written = asked
                    .files()
                    .filter_map(|file| Some((file.clone(), *self.written.get(file)?)))
                    .collect();

                (entity, asked, is_solid)
            })
            .collect()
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

        let mut needs = Vec::new();

        for (entity, asked, _) in asked {
            let standing = entities
                .get::<Standing>(entity)
                .copied()
                .unwrap_or_default();
            let held = self.held.entry(entity).or_default();

            for state in held.states() {
                state.follow(&standing, sights, passed);
                state.takes_the_shape_to_come(world);
                state.lets_go_of_what_is_unseen(world);
            }

            if held.next.as_ref().is_some_and(|next| next.cut.is_whole)
                && let Some(before) = mem::replace(&mut held.stands, held.next.take())
            {
                before.goes(world);
            }

            let state = held.next.as_ref().or(held.stands.as_ref());

            if !held.is_asked(&asked) {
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
            asked: asked.clone(),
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
            Waited::Form { .. } => &IN_ITS_TIME,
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

    fn take_in(
        &mut self,
        brought: Brought,
        need: &Waited,
        entities: &mut Entities,
        world: &mut World,
    ) -> Result<()> {
        let render = |source| Error::Render { source };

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

            (Brought::Made(made), Waited::Made { entity, asked }) => {
                let file = &asked.terrain.heights;
                let written = asked.written.get(file).copied().unwrap_or(0);
                let covers = world.take_in(made.parcel).map_err(render)?;
                let laid = Laid::of(world, covers, &made.covers).map_err(render)?;

                if self.how_often_written(file) == written {
                    self.heights.insert(file.clone(), (written, made.heights));
                }

                self.states_made += 1;

                let state = State {
                    asked: asked.clone(),
                    ground: made.ground,
                    laid,
                    covers,
                    tiles: BTreeMap::new(),
                    to_come: None,
                    seen: Vec::new(),
                    cut: Cut::default(),
                    number: self.states_made,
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
                    ground,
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
                            ground,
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
