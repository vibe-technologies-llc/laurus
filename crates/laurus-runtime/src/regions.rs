mod asked;
mod edited;
mod going;
mod room;

use std::{
    collections::{BTreeMap, BTreeSet, HashSet, VecDeque},
    iter, mem,
    ops::Bound,
    panic,
    sync::Arc,
    thread::{Builder, JoinHandle},
    time::{Duration, Instant},
};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    hierarchy::{ChildOf, Children},
    resource::Resource,
    world::{Mut, World},
};
use glam::DVec3;
use laurus_core::span;
use laurus_physics::{Body, Cast, Forms, Solid, Walker};
use laurus_scene::{
    EvenAtRest, Id, Known, MadeFrom, Model, Moulding, Part, Parts, Place, Region as Reaches,
    Registry, Row, Scene, Standing, Strewn, Terrain, Unfolded, truly_standing,
};
use laurus_script::{Said, Script, Telling, Told};
use toml::Table;

pub use self::{
    asked::{VERBS, Wish},
    room::{Most, Room},
};
use self::{
    going::{Going, Way},
    room::{Wanted, Weighed},
};
use crate::{
    companions::where_companions_are,
    cutscenes::Rollings,
    error::{Error, Result},
    game::Seat,
    hidden::{is_far_from_all, is_near_again},
    net::holds_what_was_told,
    prefabs::PrefabFiles,
    saves::{self, Heard},
    sighting,
};

const TIMES_ITS_REACH_WHERE_IT_GOES: f64 = 1.1;
const LOOKED_AT_IN_A_FRAME: usize = 256;
const SPENT_ON_A_FRAME: Duration = Duration::from_micros(1500);
const BRINGS_A_REGION: &str = "laurus-region";
const CAME: &str = "came";
const SHARE_OF_ITS_REACH_ABOUT_IT: f64 = 0.25;
const WHAT_ACTS: [&str; 3] = [Script::NAME, Body::NAME, Walker::NAME];

#[derive(Clone, Copy, Debug, Default, PartialEq, Resource)]
pub enum LooksFrom {
    #[default]
    WhoIsWatched,
    WhoIsWatchedOr(DVec3),
    Here(DVec3),
}

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct AlsoLooked(pub Vec<DVec3>);

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct LooksBeside(pub Vec<DVec3>);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Component)]
pub struct Afar;

#[derive(Clone, Debug, Default, Resource)]
pub struct Faded(BTreeMap<Id, bool>);

#[derive(Default, Resource)]
pub struct Regions {
    all: BTreeMap<Id, Region>,
    left: BTreeMap<Id, Arc<Table>>,
    files: Option<PrefabFiles>,
    coming: Option<Coming>,
    awake: BTreeSet<Id>,
    looked_up_to: Option<Id>,
    going: Going,
    weighed: Weighed,
    called_anew: Heard,
    wishes: BTreeMap<Id, Wish>,
    comes_back_watching: Option<Id>,
    told_of_no_room: BTreeSet<Id>,
}

#[derive(Default)]
struct Region {
    folded: Scene,
    flat: Arc<Scene>,
    names: BTreeSet<String>,
    spreads: f64,
    stands: Stands,
    cannot_come: bool,
    is_out_of_date: bool,
    goes_since: Option<u64>,
}

pub struct Following<'a> {
    pub missing: &'a BTreeSet<String>,
    pub passed: Duration,
    pub room: Room<'a>,
}

pub struct Here {
    pub id: Id,
    pub flat: Arc<Scene>,
    pub contents: Vec<Entity>,
}

#[derive(Default)]
enum Stands {
    #[default]
    Away,
    Entering(Entering),
    Here,
    Leaving(Vec<Entity>),
}

struct Entering {
    rest: VecDeque<Scene>,
    acts: Vec<(Id, Parts)>,
    forms: Vec<(String, Cast)>,
    regions: BTreeMap<Id, Scene>,
}

struct Coming {
    region: Id,
    reading: JoinHandle<Come>,
}

struct Come {
    files: PrefabFiles,
    read: Result<Read>,
}

struct Read {
    flat: Scene,
    stands: Scene,
    regions: BTreeMap<Id, Scene>,
    called_anew: Heard,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Away {
    Near,
    Neither,
    Far,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct HowFar {
    away: Away,
    order: f64,
    is_stood_in: bool,
    is_asked: bool,
}

pub struct Anew {
    flats: BTreeMap<Id, Scene>,
    folded: BTreeMap<Id, Scene>,
}

pub fn where_it_truly_is(world: &World, entity: Entity) -> DVec3 {
    truly_standing(
        entity,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    )
    .at
}

pub fn from_where_one_looks(world: &World) -> Option<DVec3> {
    let watches = sighting::eyes_of(world);
    let who_is_watched = watches.map(|eyes| where_it_truly_is(world, eyes));

    let looks = match *world.resource::<LooksFrom>() {
        LooksFrom::WhoIsWatched => who_is_watched,
        LooksFrom::WhoIsWatchedOr(at) => Some(who_is_watched.unwrap_or(at)),
        LooksFrom::Here(at) => return Some(at),
    };

    world.resource::<Rollings>().films_from.or(looks)
}

pub fn from_all_one_looks(world: &World) -> impl Iterator<Item = DVec3> + '_ {
    let beside = &world.resource::<LooksBeside>().0;

    let left_behind = world
        .resource::<Seat>()
        .watches
        .filter(|eyes| sighting::eyes_of(world) != Some(*eyes))
        .map(|eyes| where_it_truly_is(world, eyes));

    from_where_one_looks(world)
        .into_iter()
        .flat_map(move |from| {
            iter::once(from)
                .chain(left_behind)
                .chain(beside.iter().copied())
                .chain(where_companions_are(world))
        })
}

fn where_others_look_from(world: &World) -> impl Iterator<Item = DVec3> + '_ {
    let joined = &world.resource::<AlsoLooked>().0;
    let beside = &world.resource::<LooksBeside>().0;

    joined
        .iter()
        .chain(beside)
        .copied()
        .chain(where_companions_are(world))
}

fn is_under(world: &World, entity: Entity, above: Entity) -> bool {
    let mut under = Some(entity);

    while let Some(entity) = under {
        if entity == above {
            return true;
        }

        under = world.get::<ChildOf>(entity).map(ChildOf::parent);
    }

    false
}

fn read(
    files: &mut PrefabFiles,
    region: &Id,
    folded: &Scene,
    left: Option<&Table>,
    registry: &Registry,
) -> Result<Read> {
    let Unfolded {
        scene,
        regions,
        called_anew,
        ..
    } = files.region(region, folded, registry)?;

    let stands = match left {
        None => scene.clone(),

        Some(left) => saves::changes_in(left, registry)
            .and_then(|changes| changes.made_to(scene.clone()))
            .map_err(|source| Error::Spawning { source })?,
    };

    Ok(Read {
        flat: scene.plainly(registry),
        stands,
        regions,
        called_anew,
    })
}

fn names_in(scene: &Scene) -> BTreeSet<String> {
    scene
        .entities
        .values()
        .flat_map(|written| {
            let in_a_row = written.part::<Row>().unwrap_or_default();
            let moulded = written.part::<Moulding>().unwrap_or_default();

            [
                written.part::<Model>().map(|model| model.file),
                written.part::<Strewn>().map(|strewn| strewn.model),
                written.part::<Terrain>().map(|terrain| terrain.heights),
            ]
            .into_iter()
            .flatten()
            .chain(in_a_row.files().map(str::to_owned))
            .chain(moulded.files().map(str::to_owned))
            .collect::<Vec<_>>()
        })
        .filter(|file| !file.is_empty())
        .collect()
}

fn spread_of(scene: &Scene, around: &Id) -> f64 {
    let mut places = vec![(around, Standing::default())];
    let mut spread = 0.0_f64;
    let children = scene.children();

    while let Some((id, under)) = places.pop() {
        spread = spread.max(under.at.length());

        for child in children.get(&Some(id)).into_iter().flatten() {
            let place = scene.entities[*child].part::<Place>().unwrap_or_default();

            places.push((child, under.with(&place)));
        }
    }

    spread
}

fn in_subtrees(scene: Scene, around: &Id) -> VecDeque<Scene> {
    let outermost = |id: &Id| {
        let mut outermost = id.clone();

        while let Some(parent) = scene.entities[&outermost]
            .parent
            .as_ref()
            .filter(|parent| *parent != around && scene.entities.contains_key(*parent))
        {
            outermost = parent.clone();
        }

        outermost
    };
    let mut subtrees: BTreeMap<Id, Scene> = BTreeMap::new();

    for (id, written) in &scene.entities {
        if id != around {
            subtrees
                .entry(outermost(id))
                .or_default()
                .entities
                .insert(id.clone(), written.clone());
        }
    }

    subtrees.into_values().collect()
}

impl Entering {
    fn of(read: Read, around: &Id) -> (Scene, Self) {
        let Read {
            flat,
            mut stands,
            regions,
            ..
        } = read;

        let forms = stands
            .entities
            .values()
            .flat_map(|written| {
                let solid = written.part::<Solid>();
                let cast = solid.as_ref().and_then(Solid::cast);
                let along = written
                    .part::<Row>()
                    .zip(solid.as_ref().map(Solid::cast_along));

                let itself = cast.and_then(|cast| match written.part::<Terrain>() {
                    Some(terrain) => Some((terrain.heights, Cast::Mesh)),
                    None => Some((written.part::<Model>()?.file, cast)),
                });

                let in_a_row = along
                    .into_iter()
                    .flat_map(|(row, cast)| row.files().map(|file| (file.to_owned(), cast)));

                let at_the_ends = written
                    .part::<Moulding>()
                    .zip(solid.as_ref().map(Solid::cast_along))
                    .into_iter()
                    .flat_map(|(moulding, cast)| {
                        [moulding.first, moulding.last].map(|file| (file, cast))
                    });

                itself
                    .into_iter()
                    .chain(in_a_row)
                    .chain(at_the_ends)
                    .collect::<Vec<_>>()
            })
            .filter(|(file, _)| !file.is_empty())
            .collect();
        let acts = stands
            .entities
            .iter_mut()
            .filter(|(id, _)| *id != around)
            .filter_map(|(id, written)| {
                let acts: Parts = WHAT_ACTS
                    .into_iter()
                    .filter_map(|name| written.parts.remove_entry(name))
                    .collect();

                (!acts.is_empty()).then(|| (id.clone(), acts))
            })
            .collect();

        let entering = Self {
            rest: in_subtrees(stands, around),
            acts,
            forms,
            regions,
        };

        (flat, entering)
    }

    fn has_what_it_stands_on(&self, world: &World, missing: &BTreeSet<String>) -> bool {
        let forms = world.resource::<Forms>();

        self.forms
            .iter()
            .all(|(file, cast)| forms.has(file, *cast) || missing.contains(file))
    }
}

fn spawned(world: &mut World, scene: &Scene) {
    let spawned = world.resource_scope(|world, registry: Mut<'_, Registry>| {
        scene.entities_spawned(world, &registry)
    });

    if let Err(error) = spawned {
        tracing::error!(
            error = &error as &dyn std::error::Error,
            "something in a region is left out"
        );
    }
}

fn begins_to_act(world: &mut World, acts: &[(Id, Parts)]) {
    world.resource_scope(|world, registry: Mut<'_, Registry>| {
        for (id, parts) in acts {
            let Some(entity) = world.resource::<Known>().entity(id) else {
                continue;
            };

            for (name, table) in parts {
                let put = registry
                    .part(name)
                    .map(|part| part.put(&mut world.entity_mut(entity), table));

                if let Some(Err(error)) = put {
                    tracing::error!(
                        error = &error as &dyn std::error::Error,
                        %id,
                        "a part of something in a region is left out"
                    );
                }
            }
        }
    });
}

impl Regions {
    pub fn of(
        folded: BTreeMap<Id, Scene>,
        left: BTreeMap<Id, Arc<Table>>,
        files: PrefabFiles,
    ) -> Self {
        let mut regions = Self {
            left,
            files: Some(files),
            ..Self::default()
        };

        regions.know(folded);
        regions
    }

    #[must_use]
    pub fn having_heard(self, called_anew: Heard) -> Self {
        Self {
            called_anew,
            ..self
        }
    }

    pub fn hears(&mut self, mut called_anew: Heard) {
        self.called_anew.append(&mut called_anew);
    }

    pub const fn heard(&self) -> &Heard {
        &self.called_anew
    }

    fn know(&mut self, folded: BTreeMap<Id, Scene>) {
        for (id, folded) in folded {
            self.all.insert(
                id,
                Region {
                    folded,
                    ..Region::default()
                },
            );
        }
    }

    pub fn keep_one_called(&self, id: &Id) -> bool {
        self.left.values().any(|left| saves::speaks_of(left, id))
    }

    pub fn forget(&mut self, files: &BTreeSet<String>) {
        self.files = self.files.take().map(|held| held.without(files));

        for region in self.all.values_mut() {
            region.cannot_come = false;
        }
    }

    fn how_far(&self, id: &Id, world: &World, way: &Way) -> Option<HowFar> {
        let known = world.resource::<Known>();

        let away_from = |id: &Id| {
            let root = known.entity(id)?;
            let region = world.get::<Reaches>(root)?;
            let reach = f64::from(region.reach);
            let is_shut = self.is_shut_by_script(id, &region.comes);
            let stands = where_it_truly_is(world, root);
            let others = where_others_look_from(world)
                .map(|other| other.distance(stands))
                .fold(f64::INFINITY, f64::min);

            let stood_away = way.from.distance(stands).min(others);
            let passes = way.passes(stands).min(others);

            Some((reach, [stood_away, passes], is_shut))
        };
        let is_far = |away: f64, reach: f64| away > reach * TIMES_ITS_REACH_WHERE_IT_GOES;

        let (reach, [stood_away, passes], is_shut) = away_from(id)?;
        let holds_who_plays = self.holds_who_plays(id, world);
        let goes_with_what_it_is_in = || {
            id.around()
                .filter(|outer| self.all.contains_key(outer))
                .filter_map(|outer| Some((away_from(&outer)?, outer)))
                .any(|((reach, [_, passes], is_shut), outer)| {
                    if is_shut {
                        !self.holds_who_plays(&outer, world)
                    } else {
                        !self.is_brought_by_script(&outer) && is_far(passes, reach)
                    }
                })
        };
        let spreads = self.all.get(id).map_or(0.0, |region| region.spreads);

        let about_it = (spreads + reach * SHARE_OF_ITS_REACH_ABOUT_IT).min(reach);

        let is_brought = self.is_brought_by_script(id);
        let away = if holds_who_plays {
            Away::Near
        } else if is_shut || goes_with_what_it_is_in() {
            Away::Far
        } else if is_brought {
            Away::Near
        } else if is_far(passes, reach) {
            Away::Far
        } else if passes <= reach {
            Away::Near
        } else {
            Away::Neither
        };

        Some(HowFar {
            away,
            order: if holds_who_plays {
                0.0
            } else {
                f64::midpoint(stood_away, passes)
            },
            is_stood_in: holds_who_plays || stood_away <= about_it,
            is_asked: is_brought && away == Away::Near,
        })
    }

    fn how_far_all_are(&self, world: &World, way: &Way) -> BTreeMap<Id, HowFar> {
        self.all
            .keys()
            .filter_map(|id| Some((id.clone(), self.how_far(id, world, way)?)))
            .collect()
    }

    fn counts_with_what_it_holds(&self, id: &Id, how_far: &BTreeMap<Id, HowFar>) -> HowFar {
        let inner = how_far
            .iter()
            .filter(|(inner, _)| inner.is_in(id))
            .filter(|(inner, _)| {
                self.all
                    .get(*inner)
                    .is_some_and(|region| !matches!(region.stands, Stands::Away))
            })
            .map(|(_, inner)| *inner);

        inner.fold(how_far[id], |counts, inner| HowFar {
            away: counts.away,
            order: counts.order.min(inner.order),
            is_stood_in: counts.is_stood_in || inner.is_stood_in,
            is_asked: counts.is_asked || inner.is_asked,
        })
    }

    fn shuts_out_what_has_no_room(&mut self, how_far: &BTreeMap<Id, HowFar>, room: &Room<'_>) {
        let mut weighed = mem::take(&mut self.weighed);

        weighed.weighs(self.all.values().flat_map(|region| &region.names), room);

        let wanted = how_far
            .iter()
            .filter_map(|(id, how)| {
                let region = self.all.get(id)?;
                let is_here = matches!(region.stands, Stands::Here | Stands::Entering(_));
                let counts = self.counts_with_what_it_holds(id, how_far);

                (is_here || how.away == Away::Near).then_some(Wanted {
                    id,
                    away: counts.order,
                    is_here,
                    is_stood_in: counts.is_stood_in,
                    is_asked: counts.is_asked,
                    names: &region.names,
                })
            })
            .collect();

        weighed.shuts_out(wanted);
        self.weighed = weighed;
        self.says_who_waits_for_room();
    }

    fn says_who_waits_for_room(&mut self) {
        let shut_out: BTreeSet<Id> = self
            .wishes
            .iter()
            .filter(|(id, wish)| **wish == Wish::Brought && self.weighed.shuts(id))
            .map(|(id, _)| id.clone())
            .collect();

        for id in shut_out.difference(&self.told_of_no_room) {
            tracing::warn!(
                region = %id,
                "a region a script asked for waits, as there is no room for it"
            );
        }

        self.told_of_no_room = shut_out;
    }

    fn is_in_one_that_is_not_here(&self, id: &Id) -> bool {
        id.around().any(|outer| {
            self.all
                .get(&outer)
                .is_some_and(|outer| !matches!(outer.stands, Stands::Here))
        })
    }

    fn looks_further_around(&mut self, world: &World, way: &Way) -> BTreeMap<Id, HowFar> {
        let next: Vec<Id> = match &self.looked_up_to {
            Some(last) => self
                .all
                .range((Bound::Excluded(last), Bound::Unbounded))
                .map(|(id, _)| id.clone())
                .take(LOOKED_AT_IN_A_FRAME)
                .collect(),

            None => self
                .all
                .keys()
                .take(LOOKED_AT_IN_A_FRAME)
                .cloned()
                .collect(),
        };

        self.looked_up_to = (next.len() == LOOKED_AT_IN_A_FRAME)
            .then(|| next.last().cloned())
            .flatten();
        self.awake.extend(next);

        let mut how_far = BTreeMap::new();

        for id in mem::take(&mut self.awake) {
            if world.resource::<Known>().entity(&id).is_none() {
                self.all.remove(&id);

                if !self.is_in_one_that_is_not_here(&id) {
                    self.left.remove(&id);
                }

                continue;
            }

            let (Some(region), Some(how)) = (self.all.get(&id), self.how_far(&id, world, way))
            else {
                continue;
            };

            if !matches!(region.stands, Stands::Away) || how.away == Away::Near {
                self.awake.insert(id.clone());
                how_far.insert(id, how);
            }
        }

        how_far
    }

    fn nearest_to_come(&self, how_far: &BTreeMap<Id, HowFar>) -> Option<Id> {
        let may_come = |id: &Id| {
            self.all.get(id).is_some_and(|region| {
                matches!(region.stands, Stands::Away)
                    && !region.cannot_come
                    && !region.is_out_of_date
            }) && !self.weighed.shuts(id)
                && !id.around().any(|outer| {
                    self.all
                        .get(&outer)
                        .is_some_and(|outer| outer.goes_since.is_some())
                })
        };

        how_far
            .iter()
            .filter(|(id, how)| how.away == Away::Near && may_come(id))
            .min_by(|(_, one), (_, other)| {
                other
                    .is_asked
                    .cmp(&one.is_asked)
                    .then_with(|| one.order.total_cmp(&other.order))
            })
            .map(|(id, _)| id.clone())
    }

    fn send_for(&mut self, id: Id, world: &World) {
        let (Some(region), Some(files)) = (self.all.get_mut(&id), &self.files) else {
            return;
        };

        let mut files = files.clone();
        let folded = region.folded.clone();
        let left = self.left.get(&id).cloned();
        let registry = world.resource::<Registry>().clone();
        let wanted = id.clone();

        let reading = Builder::new()
            .name(BRINGS_A_REGION.to_owned())
            .spawn(move || {
                let _brings = span("bring a region");
                let read = read(&mut files, &wanted, &folded, left.as_deref(), &registry);

                Come { files, read }
            });

        match reading {
            Ok(reading) => {
                self.coming = Some(Coming {
                    region: id,
                    reading,
                });
            }

            Err(error) => {
                region.cannot_come = true;

                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "a region cannot be brought in"
                );
            }
        }
    }

    fn arrives(&mut self, coming: Coming, world: &World) {
        let Coming {
            region: id,
            reading,
        } = coming;
        let come = reading
            .join()
            .unwrap_or_else(|panicked| panic::resume_unwind(panicked));
        let is_called_off = self.is_called_off(&id, world);

        let Some(region) = self.all.get_mut(&id) else {
            return;
        };

        match come.read {
            Ok(mut read) => {
                self.called_anew.append(&mut read.called_anew);

                let itself: BTreeSet<String> = region
                    .folded
                    .entities
                    .get(&id)
                    .and_then(|written| written.from.clone())
                    .into_iter()
                    .collect();

                self.files = Some(come.files.without(&itself));

                if is_called_off {
                    return;
                }

                let (flat, entering) = Entering::of(read, &id);

                region.names = names_in(&flat);
                region.spreads = spread_of(&flat, &id);
                region.flat = Arc::new(flat);
                region.stands = Stands::Entering(entering);
            }

            Err(error) => {
                region.cannot_come = true;

                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    region = %id,
                    "a region cannot be brought in"
                );
            }
        }
    }

    fn enters_further(&mut self, id: &Id, world: &mut World) -> bool {
        let Some(Region {
            stands: Stands::Entering(entering),
            ..
        }) = self.all.get_mut(id)
        else {
            return false;
        };

        let Some(next) = entering.rest.pop_front() else {
            return false;
        };

        spawned(world, &next);

        if entering.rest.is_empty() {
            let inner = mem::take(&mut entering.regions);

            self.know(inner);
        }

        true
    }

    fn is_all_here(&mut self, id: &Id, world: &mut World) {
        let Some(region) = self.all.get_mut(id) else {
            return;
        };

        region.goes_since = None;

        if let Stands::Entering(entering) = mem::replace(&mut region.stands, Stands::Here) {
            begins_to_act(world, &entering.acts);
            self.know(entering.regions);
        }

        if let Some(left) = self.left.remove(id) {
            saves::comes_back_in(world, &left);
        }

        if let Some(root) = world.resource::<Known>().entity(id) {
            world.resource_mut::<Told>().0.push(Telling {
                to: root,
                what: CAME.to_owned(),
                with_it: Said::Nothing,
            });
        }
    }

    fn contents(&self, id: &Id, world: &World) -> Vec<Entity> {
        let known = world.resource::<Known>();
        let others: HashSet<Entity> = self
            .all
            .keys()
            .filter(|other| *other != id)
            .filter_map(|other| known.entity(other))
            .collect();

        let mut contents = Vec::new();
        let mut left: Vec<Entity> = known.entity(id).into_iter().collect();

        while let Some(entity) = left.pop() {
            if others.contains(&entity) {
                continue;
            }

            for child in world.get::<Children>(entity).into_iter().flatten() {
                contents.push(*child);
                left.push(*child);
            }
        }

        contents
    }

    fn leaves(&mut self, id: &Id, world: &mut World) {
        saves::names_what_has_none(world, self);

        let contents = self.contents(id, world);
        let Some(region) = self.all.get_mut(id) else {
            return;
        };

        let began = mem::take(&mut region.flat);
        let left = saves::section_of(world, &without(Arc::unwrap_or_clone(began), id), &contents);
        let goes = world
            .resource::<Known>()
            .entity(id)
            .and_then(|root| world.get::<Children>(root))
            .map(|children| children.iter().copied().collect())
            .unwrap_or_default();

        region.stands = Stands::Leaving(goes);
        region.goes_since = None;
        self.left.insert(id.clone(), Arc::new(left));
        self.all.retain(|other, _| !other.is_in(id));
    }

    fn is_given_up(&mut self, id: &Id, world: &World) {
        let goes = world
            .resource::<Known>()
            .entity(id)
            .and_then(|root| world.get::<Children>(root))
            .map(|children| children.iter().copied().collect())
            .unwrap_or_default();

        let Some(region) = self.all.get_mut(id) else {
            return;
        };

        region.flat = Arc::default();
        region.stands = Stands::Leaving(goes);
        self.all.retain(|other, _| !other.is_in(id));
    }

    fn leaves_further(&mut self, id: &Id, world: &mut World) -> bool {
        let Some(region) = self.all.get_mut(id) else {
            return false;
        };
        let Stands::Leaving(left) = &mut region.stands else {
            return false;
        };

        if let Some(entity) = left.pop() {
            world.despawn(entity);
        } else {
            region.stands = Stands::Away;
        }

        true
    }

    fn holds_another(&self, id: &Id) -> bool {
        self.all
            .iter()
            .any(|(other, region)| other.is_in(id) && !matches!(region.stands, Stands::Away))
    }

    pub fn follow(&mut self, world: &mut World, following: &Following<'_>) {
        let Following {
            missing,
            passed,
            room,
        } = following;

        let is_told_instead = holds_what_was_told(world);

        if self.all.is_empty() || is_told_instead {
            return;
        }

        if let Some(coming) = self.coming.take_if(|coming| coming.reading.is_finished()) {
            self.arrives(coming, world);
        }

        let who_joined = world.resource::<AlsoLooked>().0.first().copied();
        let Some(from) = from_where_one_looks(world).or(who_joined) else {
            return;
        };

        self.going.is_at(from, *passed);

        let how_far = self.looks_further_around(world, &self.going.from(from));

        if self.weighed.is_due(*passed) {
            self.shuts_out_what_has_no_room(&how_far, room);
        }

        let ids: Vec<Id> = how_far
            .iter()
            .filter(|(id, how)| match self.all[*id].stands {
                Stands::Away => false,

                Stands::Here => {
                    self.all[*id].goes_since.is_some()
                        || how.away == Away::Far
                        || self.weighed.shuts(id)
                }

                Stands::Entering(_) | Stands::Leaving(_) => true,
            })
            .map(|(id, _)| id.clone())
            .collect();
        let until = Instant::now() + SPENT_ON_A_FRAME;

        for id in &ids {
            let is_entering = matches!(
                self.all.get(id).map(|region| &region.stands),
                Some(Stands::Entering(_))
            );

            if is_entering && self.is_called_off(id, world) {
                self.is_given_up(id, world);
            }

            while Instant::now() < until
                && (self.enters_further(id, world) || self.leaves_further(id, world))
            {}
        }

        for id in &ids {
            let Some(region) = self.all.get(id) else {
                continue;
            };

            match &region.stands {
                Stands::Entering(entering)
                    if entering.rest.is_empty()
                        && entering.has_what_it_stands_on(world, missing) =>
                {
                    self.is_all_here(id, world);

                    break;
                }

                Stands::Here if self.holds_who_plays(id, world) => {
                    if let Some(region) = self.all.get_mut(id) {
                        region.goes_since = None;
                    }
                }

                Stands::Here if !self.holds_another(id) => {
                    if self.has_heard_that_it_goes(id, world) {
                        self.leaves(id, world);

                        break;
                    }
                }

                _ => {}
            }
        }

        if self.coming.is_none()
            && let Some(id) = self.nearest_to_come(&how_far)
        {
            self.send_for(id, world);
        }
    }

    pub fn bring_in_at_once(&mut self, world: &mut World) {
        let Some(from) = from_where_one_looks(world) else {
            return;
        };

        loop {
            let coming = self.coming.take();

            if let Some(coming) = coming {
                self.arrives(coming, world);
            }

            let ids: Vec<Id> = self.all.keys().cloned().collect();

            for id in &ids {
                while self.enters_further(id, world) {}
            }

            let Some(next) =
                self.nearest_to_come(&self.how_far_all_are(world, &Way::standing(from)))
            else {
                self.comes_back_watching = None;

                return;
            };

            self.send_for(next, world);
        }
    }

    pub fn how_many_are_shut_out(&self) -> usize {
        self.weighed.how_many_are_shut_out()
    }

    pub fn are_settled(&self, world: &World) -> bool {
        let Some(from) = from_where_one_looks(world) else {
            return true;
        };

        self.coming.is_none()
            && self
                .nearest_to_come(&self.how_far_all_are(world, &Way::standing(from)))
                .is_none()
            && self
                .all
                .values()
                .all(|region| matches!(region.stands, Stands::Away | Stands::Here))
    }

    pub fn follow_with_no_picture(&mut self, world: &mut World) {
        self.follow(
            world,
            &Following {
                missing: &BTreeSet::new(),
                passed: Duration::ZERO,
                room: Room::ANY,
            },
        );
        self.settle(world);
    }

    pub fn settle(&mut self, world: &mut World) {
        let ids: Vec<Id> = self.all.keys().cloned().collect();

        for id in &ids {
            while self.enters_further(id, world) || self.leaves_further(id, world) {}

            if matches!(
                self.all.get(id).map(|region| &region.stands),
                Some(Stands::Entering(_))
            ) {
                self.is_all_here(id, world);
            }
        }
    }

    pub fn left(&self) -> BTreeMap<Id, Arc<Table>> {
        self.left.clone()
    }

    pub fn here(&self, world: &World) -> Vec<Here> {
        self.all
            .iter()
            .filter(|(_, region)| matches!(region.stands, Stands::Here))
            .map(|(id, region)| Here {
                id: id.clone(),
                flat: Arc::clone(&region.flat),
                contents: self.contents(id, world),
            })
            .collect()
    }

    pub fn with_what_is_here(&self, began: &Scene) -> Scene {
        together(
            began,
            self.all
                .iter()
                .filter(|(_, region)| matches!(region.stands, Stands::Here))
                .map(|(id, region)| (id, &*region.flat)),
        )
    }

    pub fn anew(&mut self, folded: BTreeMap<Id, Scene>, registry: &Registry) -> Result<Anew> {
        let mut anew = Anew {
            flats: BTreeMap::new(),
            folded,
        };
        let here: Vec<Id> = self
            .all
            .iter()
            .filter(|(_, region)| matches!(region.stands, Stands::Here))
            .map(|(id, _)| id.clone())
            .collect();

        for id in here {
            let (Some(folded), Some(files)) = (anew.folded.get(&id), &mut self.files) else {
                continue;
            };

            let Unfolded { scene, regions, .. } = files.region(&id, folded, registry)?;

            anew.flats.insert(id, scene.plainly(registry));
            anew.folded.extend(regions);
        }

        Ok(anew)
    }

    pub fn are_as_written(&mut self, anew: Anew) {
        let Anew { mut flats, folded } = anew;

        self.all.retain(|id, _| folded.contains_key(id));

        for (id, folded) in folded {
            let region = self.all.entry(id.clone()).or_default();

            region.folded = folded;

            if let Some(flat) = flats.remove(&id) {
                region.flat = Arc::new(flat);
            }
        }
    }
}

impl Anew {
    pub fn with_what_is_here(&self, began: &Scene) -> Scene {
        together(began, self.flats.iter())
    }
}

fn together<'a>(began: &Scene, flats: impl Iterator<Item = (&'a Id, &'a Scene)>) -> Scene {
    let mut together = began.clone();

    for (id, flat) in flats {
        together.entities.extend(
            flat.entities
                .iter()
                .filter(|(inner, _)| *inner != id)
                .map(|(inner, written)| (inner.clone(), written.clone())),
        );
    }

    together
}

fn without(mut scene: Scene, id: &Id) -> Scene {
    scene.entities.remove(id);
    scene
}

pub fn with_the_regions<T>(
    world: &mut World,
    follows: impl FnOnce(&mut Regions, &mut World) -> T,
) -> T {
    world.resource_scope(|world, mut regions: Mut<'_, Regions>| follows(&mut regions, world))
}

pub fn far_regions_fade(world: &mut World) {
    let from: Vec<DVec3> = from_all_one_looks(world).collect();

    if from.is_empty() {
        return;
    }

    let mut all = world.query_filtered::<(&Id, Entity, &Reaches, &MadeFrom), EvenAtRest>();

    let reaches: BTreeMap<Id, (Entity, f64)> = all
        .iter(world)
        .map(|(id, entity, region, _)| (id.clone(), (entity, f64::from(region.reach))))
        .collect();
    let mut before = mem::take(&mut *world.resource_mut::<Faded>()).0;
    let mut faded = BTreeMap::new();

    for (id, (root, reach)) in reaches {
        let was_far = before.get(&id).copied();
        let goes_at = match was_far {
            Some(false) => reach * TIMES_ITS_REACH_WHERE_IT_GOES,
            Some(true) | None => reach,
        };

        let goes_with_what_it_is_in = id.around().any(|outer| faded.get(&outer) == Some(&true));
        let stands = where_it_truly_is(world, root);

        let is_far =
            goes_with_what_it_is_in || from.iter().all(|from| stands.distance(*from) > goes_at);

        if was_far != Some(is_far) {
            fades(world, root, is_far);
            before.retain(|inner, _| !inner.is_in(&id));
        }

        faded.insert(id, is_far);
    }

    world.resource_mut::<Faded>().0 = faded;
}

fn fades(world: &mut World, root: Entity, is_far: bool) {
    let mut left = vec![root];

    while let Some(entity) = left.pop() {
        let children: Vec<Entity> = world
            .get::<Children>(entity)
            .into_iter()
            .flat_map(|children| children.iter())
            .copied()
            .collect();

        for child in &children {
            if is_far {
                is_far_from_all(world, *child);
            } else {
                is_near_again(world, *child);
            }
        }

        left.extend(children);
    }
}

#[cfg(test)]
mod tests {
    use laurus_scene::{MadeFrom, Place};

    use super::*;
    use crate::game::Game;

    fn near_and_far_of(game: &mut Game) -> Vec<(String, bool)> {
        let mut all = game.world.query::<(&Id, Option<&Afar>)>();

        let mut all: Vec<(String, bool)> = all
            .iter(&game.world)
            .map(|(id, afar)| (id.to_string(), afar.is_some()))
            .collect();

        all.sort();
        all
    }

    #[test]
    fn what_stands_in_a_region_one_is_far_from_fades_while_it_is_edited_and_the_region_does_not() {
        let mut game = Game::default();

        let mut stands = |id: &str, across: f64, reach: Option<f32>, inside: Option<Entity>| {
            let mut entity = game.world.spawn((
                Id::new(id).expect("an id"),
                Place {
                    at: [across, 0.0, 0.0],
                    ..Place::default()
                },
            ));

            if let Some(reach) = reach {
                entity.insert((
                    Reaches {
                        reach,
                        ..Reaches::default()
                    },
                    MadeFrom("a.toml".to_owned()),
                ));
            }

            if let Some(inside) = inside {
                entity.insert(ChildOf(inside));
            }

            entity.id()
        };

        let town = stands("town", 100.0, Some(50.0), None);
        let yard = stands("town/yard", 60.0, Some(500.0), Some(town));

        stands("town/well", 0.0, None, Some(town));
        stands("town/yard/hen", 0.0, None, Some(yard));

        let mut from = |across: f64| {
            game.world
                .insert_resource(LooksFrom::Here(DVec3::new(across, 0.0, 0.0)));
            far_regions_fade(&mut game.world);

            near_and_far_of(&mut game)
                .into_iter()
                .filter_map(|(id, is_far)| is_far.then_some(id))
                .collect::<Vec<_>>()
        };

        assert_eq!(from(0.0), ["town/well", "town/yard", "town/yard/hen"]);
        assert_eq!(from(60.0), Vec::<String>::new());
        assert_eq!(from(47.0), Vec::<String>::new());
        assert_eq!(from(44.0), ["town/well", "town/yard", "town/yard/hen"]);
        assert_eq!(from(60.0), Vec::<String>::new());
    }

    #[test]
    fn a_region_ahead_comes_before_one_behind_that_is_as_near_and_from_further_off() {
        let mut game = Game::default();

        for (id, across) in [("a-behind", -40.0), ("z-ahead", 40.0), ("z-further", 90.0)] {
            game.world.spawn((
                Id::new(id).expect("an id"),
                Place {
                    at: [across, 0.0, 0.0],
                    ..Place::default()
                },
                Reaches {
                    reach: 50.0,
                    ..Reaches::default()
                },
                MadeFrom("a.toml".to_owned()),
            ));
        }

        let mut regions = Regions::default();

        regions.know(
            ["a-behind", "z-ahead", "z-further"]
                .map(|id| (Id::new(id).expect("an id"), Scene::default()))
                .into(),
        );

        let comes_in_turn = |way: &Way| {
            let mut left = regions.how_far_all_are(&game.world, way);
            let mut came = Vec::new();

            while let Some(next) = regions.nearest_to_come(&left) {
                left.remove(&next);
                came.push(next.to_string());
            }

            came
        };

        assert_eq!(
            comes_in_turn(&Way::standing(DVec3::ZERO)),
            ["a-behind", "z-ahead"]
        );
        assert_eq!(
            comes_in_turn(&Way {
                from: DVec3::ZERO,
                ahead: DVec3::X * 60.0
            }),
            ["z-ahead", "a-behind", "z-further"]
        );
    }

    #[test]
    fn what_a_script_asked_for_comes_before_what_nearness_brings() {
        let mut game = Game::default();

        for (name, across) in [("a-near", 10.0), ("z-asked", 900.0)] {
            game.world.spawn((
                Id::new(name).expect("an id"),
                Place {
                    at: [across, 0.0, 0.0],
                    ..Place::default()
                },
                Reaches {
                    reach: 50.0,
                    ..Reaches::default()
                },
                MadeFrom("a.toml".to_owned()),
            ));
        }

        let mut regions = Regions::default();

        regions.know(
            ["a-near", "z-asked"]
                .map(|id| (Id::new(id).expect("an id"), Scene::default()))
                .into(),
        );
        regions.is_asked(Id::new("z-asked").expect("an id"), Some(Wish::Brought));

        let how_far = regions.how_far_all_are(&game.world, &Way::standing(DVec3::ZERO));

        assert_eq!(
            regions.nearest_to_come(&how_far).map(|id| id.to_string()),
            Some("z-asked".to_owned())
        );
    }

    #[test]
    fn what_was_kept_of_an_inner_region_outlasts_its_outer_one_being_away() {
        let mut game = Game::default();
        let [outer, inner, gone] =
            ["village", "village/cellar", "gone"].map(|id| Id::new(id).expect("an id"));

        game.world.spawn((
            outer.clone(),
            Place::default(),
            Reaches::default(),
            MadeFrom("a.toml".to_owned()),
        ));

        let kept_as_the_outer_one_stands = |stands: Stands| {
            let mut regions = Regions::default();
            let each = [&outer, &inner, &gone].map(|id| (id.clone(), Scene::default()));

            regions.know(each.into());
            regions.all.get_mut(&outer).expect("a region").stands = stands;
            regions.left = [&inner, &gone]
                .map(|id| (id.clone(), Arc::default()))
                .into();
            regions.looks_further_around(&game.world, &Way::standing(DVec3::ZERO));

            regions.left.keys().cloned().collect::<Vec<Id>>()
        };

        assert_eq!(
            kept_as_the_outer_one_stands(Stands::Away),
            std::slice::from_ref(&inner)
        );
        assert_eq!(kept_as_the_outer_one_stands(Stands::Here), []);
    }
}
