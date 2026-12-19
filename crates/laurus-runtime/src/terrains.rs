mod bringing;
mod detail;

use std::{
    collections::{BTreeMap, BTreeSet},
    mem, panic,
    path::{Path, PathBuf},
    sync::{Arc, mpsc::Receiver},
    thread::{Builder, JoinHandle},
    time::Duration,
};

use bevy_ecs::{entity::Entity, hierarchy::Children, query::Without, world::World as Entities};
use glam::{DVec3, Vec3};
use laurus_asset::{Ground, Heights, Library, TileId, Wanted, write_whole};
use laurus_physics::{Cast, Forms, Solid};
use laurus_render::{MeshId, ParcelId, Placing, World};
use laurus_scene::{Ground as Cover, Id, Standing, Terrain};

use crate::{
    error::{Error, Result},
    regions::Afar,
    roots::Roots,
    terrains::{
        bringing::{Bringer, Brought, Cutting, Laid, Need},
        detail::{Cut, SeenFrom},
    },
    watch::Watcher,
};

const TILES_CUT_AT_ONCE: usize = 16;
const KEPT_WHILE_UNSEEN: Duration = Duration::from_secs(8);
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

struct State {
    asked: Asked,
    ground: Arc<Ground>,
    laid: Laid,
    covers: ParcelId,
    tiles: BTreeMap<TileId, Tiled>,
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
    Cut,
}

pub struct Terrains {
    bringer: Arc<Bringer>,
    wanted: Wanted,
    held: BTreeMap<Entity, Held>,
    heights: BTreeMap<String, (u32, Arc<Heights>)>,
    forms: BTreeMap<String, u32>,
    written: BTreeMap<String, u32>,
    missing: BTreeSet<String>,
    coming: Option<Coming>,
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

impl State {
    fn follow(&mut self, standing: &Standing, sight: &Sight, passed: Duration) {
        let scale = standing.scale().max(f32::MIN_POSITIVE);
        let from = (sight.at - standing.at).as_vec3() / scale;

        let seen = SeenFrom {
            at: standing.turned.transpose() * from / scale,
            angle_of_a_pixel: sight.angle_of_a_pixel,
        };
        let held = self.tiles.keys().copied().collect();

        self.cut = Cut::through(&self.ground, &seen, &held);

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
        for tiled in self.tiles.into_values() {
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
            .map(|state| &state.asked)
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
            forms: BTreeMap::new(),
            written: BTreeMap::new(),
            missing: BTreeSet::new(),
            coming: None,
            written_again,
            states_made: 0,
        }
    }

    pub const fn missing(&self) -> &BTreeSet<String> {
        &self.missing
    }

    pub fn is_bringing(&self) -> Option<&str> {
        match &self.coming.as_ref()?.need {
            Waited::Form { file, .. } => Some(file),
            Waited::Made { asked, .. } => Some(&asked.terrain.heights),
            Waited::Cut => None,
        }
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

            if let Brought::Form { heights, form } =
                self.bringer.brings(Need::Form { file: file.clone() })?
            {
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
        sight: &Sight,
        passed: Duration,
    ) {
        while let Ok(file) = self.written_again.try_recv() {
            tracing::info!(file, "a picture of a terrain was written again");
            self.missing.remove(&file);
            *self.written.entry(file).or_default() += 1;
        }

        if let Some(coming) = self.coming.take_if(|coming| coming.thread.is_finished()) {
            self.arrived(coming, entities, world);
        }

        let asked = self.asked(entities);

        self.lets_go_of_what_is_gone(&asked, world);

        let mut needs = Vec::new();

        for (entity, asked, is_solid) in asked {
            let file = &asked.terrain.heights;

            if is_solid
                && self.forms.get(file) != Some(&self.how_often_written(file))
                && !self.missing.contains(file)
            {
                needs.push((
                    Need::Form { file: file.clone() },
                    Waited::Form {
                        file: file.clone(),
                        written: self.how_often_written(file),
                    },
                ));
            }

            let standing = entities
                .get::<Standing>(entity)
                .copied()
                .unwrap_or_default();
            let held = self.held.entry(entity).or_default();

            for state in held.states() {
                state.follow(&standing, sight, passed);
                state.lets_go_of_what_is_unseen(world);
            }

            if held.next.as_ref().is_some_and(|next| next.cut.is_whole)
                && let Some(before) = mem::replace(&mut held.stands, held.next.take())
            {
                before.goes(world);
            }

            if !held.is_asked(&asked) {
                needs.push((
                    Need::Made {
                        asked: asked.clone(),
                        heights: self
                            .heights
                            .get(&asked.terrain.heights)
                            .filter(|(written, _)| {
                                *written
                                    == asked
                                        .written
                                        .get(&asked.terrain.heights)
                                        .copied()
                                        .unwrap_or(0)
                            })
                            .map(|(_, heights)| Arc::clone(heights)),
                        loader: Box::new(world.loader()),
                    },
                    Waited::Made { entity, asked },
                ));

                continue;
            }

            let lacking = held
                .next
                .as_ref()
                .or(held.stands.as_ref())
                .filter(|state| !state.cut.wanted.is_empty());

            if let Some(state) = lacking {
                let tiles = state.cut.wanted.iter().take(TILES_CUT_AT_ONCE);

                needs.push((
                    Need::Cut(Cutting {
                        number: state.number,
                        ground: Arc::clone(&state.ground),
                        laid: state.laid.clone(),
                        tiles: tiles.map(|tile| (*tile, world.loader())).collect(),
                    }),
                    Waited::Cut,
                ));
            }
        }

        if let (None, Some((need, waited))) = (&self.coming, needs.into_iter().next()) {
            self.send_for(need, waited);
        }
    }

    pub fn follow_until_all_is_here(
        &mut self,
        entities: &mut Entities,
        world: &mut World,
        sight: &Sight,
    ) {
        self.follow(entities, world, sight, Duration::ZERO);

        while let Some(coming) = self.coming.take() {
            self.arrived(coming, entities, world);
            self.follow(entities, world, sight, Duration::ZERO);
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

    fn send_for(&mut self, need: Need, waited: Waited) {
        let bringer = Arc::clone(&self.bringer);

        let sent = Builder::new()
            .name(BRINGS_A_TERRAIN.to_owned())
            .spawn(move || bringer.brings(need))
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => {
                self.coming = Some(Coming {
                    thread,
                    need: waited,
                });
            }

            Err(error) => self.leaves_out(waited, &error),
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
                self.heights.insert(file.clone(), (*written, heights));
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

                self.heights.insert(file.clone(), (written, made.heights));
                self.states_made += 1;

                let state = State {
                    asked: asked.clone(),
                    ground: made.ground,
                    laid,
                    covers,
                    tiles: BTreeMap::new(),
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
                let (ids, parcels): (Vec<(TileId, MeshId)>, Vec<_>) = tiles
                    .into_iter()
                    .map(|(tile, mesh, parcel)| ((tile, mesh), parcel))
                    .unzip();

                let parcels = world.take_in_all(parcels).map_err(render)?;
                let state = self
                    .held
                    .values_mut()
                    .flat_map(Held::states)
                    .find(|state| state.number == number);

                match state {
                    Some(state) => {
                        let tiles = ids.into_iter().zip(parcels).map(|((tile, mesh), parcel)| {
                            (
                                tile,
                                Tiled {
                                    mesh,
                                    parcel,
                                    unseen: Duration::ZERO,
                                },
                            )
                        });

                        state.tiles.extend(tiles);
                    }

                    None => {
                        for parcel in parcels {
                            world.let_go(parcel);
                        }
                    }
                }
            }

            _ => {}
        }

        Ok(())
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

            Waited::Made { entity, asked } => {
                self.held.entry(entity).or_default().given_up = Some(asked);
            }

            Waited::Cut => {
                for held in self.held.values_mut() {
                    let state = held.next.as_ref().or(held.stands.as_ref());

                    held.given_up = state.map(|state| state.asked.clone());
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

pub fn hills_into(path: &Path, samples: u32, number: u32) -> Result<()> {
    if path.exists() {
        return Err(Error::AlreadyThere {
            path: path.to_owned(),
        });
    }

    write_whole(path, &[&Heights::of_hills(samples, number).as_png()])
        .map_err(|source| Error::Asset { source })
}

fn is_felt(solid: &Solid) -> bool {
    solid.cast().is_some()
}

impl Drop for Terrains {
    fn drop(&mut self) {
        self.wanted.give_up();

        if let Some(coming) = self.coming.take() {
            coming.thread.join().ok();
        }
    }
}
