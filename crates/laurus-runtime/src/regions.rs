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
    change_detection::DetectChangesMut,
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
    Id, Known, MadeFrom, Model, Part, Parts, Place, Region as Reaches, Registry, Scene, Standing,
    Terrain, Unfolded, truly_standing,
};
use laurus_script::{Said, Script, Telling, Told};
use toml::Table;

use crate::{
    cutscenes::Rollings,
    error::{Error, Result},
    game::Seat,
    net::Net,
    prefabs::PrefabFiles,
    saves,
};

const TIMES_ITS_REACH_WHERE_IT_GOES: f64 = 1.1;
const LOOKED_AT_IN_A_FRAME: usize = 256;
const SPENT_ON_A_FRAME: Duration = Duration::from_micros(1500);
const BRINGS_A_REGION: &str = "laurus-region";
const CAME: &str = "came";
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
}

struct Region {
    folded: Scene,
    flat: Arc<Scene>,
    stands: Stands,
    cannot_come: bool,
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
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Away {
    Near(f64),
    Neither,
    Far,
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
    let watches = world.resource::<Seat>().watches;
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

    from_where_one_looks(world)
        .into_iter()
        .flat_map(|from| iter::once(from).chain(beside.iter().copied()))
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
    let Unfolded { scene, regions, .. } = files.region(region, folded, registry)?;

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
    })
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
        } = read;

        let forms = stands
            .entities
            .values()
            .filter_map(|written| {
                let cast = written.part::<Solid>()?.cast()?;

                match written.part::<Terrain>() {
                    Some(terrain) => Some((terrain.heights, Cast::Mesh)),
                    None => Some((written.part::<Model>()?.file, cast)),
                }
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

    fn know(&mut self, folded: BTreeMap<Id, Scene>) {
        for (id, folded) in folded {
            self.all.insert(
                id,
                Region {
                    folded,
                    flat: Arc::default(),
                    stands: Stands::Away,
                    cannot_come: false,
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

    fn how_far(&self, id: &Id, world: &World, from: DVec3) -> Option<Away> {
        let known = world.resource::<Known>();
        let also_looked = &world.resource::<AlsoLooked>().0;
        let beside = &world.resource::<LooksBeside>().0;

        let away_from = |id: &Id| {
            let root = known.entity(id)?;
            let reach = f64::from(world.get::<Reaches>(root)?.reach);
            let stands = where_it_truly_is(world, root);
            let away = also_looked
                .iter()
                .chain(beside)
                .map(|also| also.distance(stands))
                .fold(from.distance(stands), f64::min);

            Some((root, reach, away))
        };
        let is_far = |away: f64, reach: f64| away > reach * TIMES_ITS_REACH_WHERE_IT_GOES;

        let (root, reach, away) = away_from(id)?;
        let watches = world.resource::<Seat>().watches;
        let goes_with_what_it_is_in = || {
            id.around()
                .filter(|outer| self.all.contains_key(outer))
                .filter_map(|outer| away_from(&outer))
                .any(|(_, reach, away)| is_far(away, reach))
        };

        Some(if watches.is_some_and(|eyes| is_under(world, eyes, root)) {
            Away::Near(0.0)
        } else if is_far(away, reach) || goes_with_what_it_is_in() {
            Away::Far
        } else if away <= reach {
            Away::Near(away)
        } else {
            Away::Neither
        })
    }

    fn how_far_all_are(&self, world: &World, from: DVec3) -> BTreeMap<Id, Away> {
        self.all
            .keys()
            .filter_map(|id| Some((id.clone(), self.how_far(id, world, from)?)))
            .collect()
    }

    fn looks_further_around(&mut self, world: &World, from: DVec3) -> BTreeMap<Id, Away> {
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
                self.left.remove(&id);

                continue;
            }

            let (Some(region), Some(away)) = (self.all.get(&id), self.how_far(&id, world, from))
            else {
                continue;
            };

            if !matches!(region.stands, Stands::Away) || matches!(away, Away::Near(_)) {
                self.awake.insert(id.clone());
                how_far.insert(id, away);
            }
        }

        how_far
    }

    fn nearest_to_come(&self, how_far: &BTreeMap<Id, Away>) -> Option<Id> {
        let may_come = |id: &Id| {
            self.all
                .get(id)
                .is_some_and(|region| matches!(region.stands, Stands::Away) && !region.cannot_come)
        };

        how_far
            .iter()
            .filter_map(|(id, how_far)| match how_far {
                Away::Near(away) => Some((*away, id)),
                Away::Neither | Away::Far => None,
            })
            .filter(|(_, id)| may_come(id))
            .min_by(|(one, _), (other, _)| one.total_cmp(other))
            .map(|(_, id)| id.clone())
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

    fn arrives(&mut self, coming: Coming) {
        let Coming {
            region: id,
            reading,
        } = coming;
        let come = reading
            .join()
            .unwrap_or_else(|panicked| panic::resume_unwind(panicked));

        let Some(region) = self.all.get_mut(&id) else {
            return;
        };

        match come.read {
            Ok(read) => {
                let itself: BTreeSet<String> = region
                    .folded
                    .entities
                    .get(&id)
                    .and_then(|written| written.from.clone())
                    .into_iter()
                    .collect();
                let (flat, entering) = Entering::of(read, &id);

                self.files = Some(come.files.without(&itself));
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
        self.left.insert(id.clone(), Arc::new(left));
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

    pub fn follow(&mut self, world: &mut World, missing: &BTreeSet<String>) {
        let is_told_instead = world
            .get_resource::<Net>()
            .is_some_and(Net::holds_what_was_told);

        if self.all.is_empty() || is_told_instead {
            return;
        }

        if let Some(coming) = self.coming.take_if(|coming| coming.reading.is_finished()) {
            self.arrives(coming);
        }

        let who_joined = world.resource::<AlsoLooked>().0.first().copied();
        let Some(from) = from_where_one_looks(world).or(who_joined) else {
            return;
        };
        let how_far = self.looks_further_around(world, from);
        let ids: Vec<Id> = how_far
            .iter()
            .filter(|(id, away)| match self.all[*id].stands {
                Stands::Away => false,
                Stands::Here => **away == Away::Far,
                Stands::Entering(_) | Stands::Leaving(_) => true,
            })
            .map(|(id, _)| id.clone())
            .collect();
        let until = Instant::now() + SPENT_ON_A_FRAME;

        for id in &ids {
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

                Stands::Here if !self.holds_another(id) => {
                    self.leaves(id, world);

                    break;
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
                self.arrives(coming);
            }

            let ids: Vec<Id> = self.all.keys().cloned().collect();

            for id in &ids {
                while self.enters_further(id, world) {}
            }

            let Some(next) = self.nearest_to_come(&self.how_far_all_are(world, from)) else {
                return;
            };

            self.send_for(next, world);
        }
    }

    pub fn are_settled(&self, world: &World) -> bool {
        let Some(from) = from_where_one_looks(world) else {
            return true;
        };

        self.coming.is_none()
            && self
                .nearest_to_come(&self.how_far_all_are(world, from))
                .is_none()
            && self
                .all
                .values()
                .all(|region| matches!(region.stands, Stands::Away | Stands::Here))
    }

    pub fn follow_with_no_picture(&mut self, world: &mut World) {
        self.follow(world, &BTreeSet::new());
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
            let region = self.all.entry(id.clone()).or_insert_with(|| Region {
                folded: Scene::default(),
                flat: Arc::default(),
                stands: Stands::Away,
                cannot_come: false,
            });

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

    let mut all = world.query::<(&Id, Entity, &Reaches, &MadeFrom)>();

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

fn comes_near(world: &mut World, entity: Entity) {
    let mut entity = world.entity_mut(entity);

    if entity.take::<Afar>().is_some()
        && let Some(mut standing) = entity.get_mut::<Standing>()
    {
        standing.set_changed();
    }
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
                world.entity_mut(*child).insert(Afar);
            } else {
                comes_near(world, *child);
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
                entity.insert((Reaches { reach }, MadeFrom("a.toml".to_owned())));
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
}
