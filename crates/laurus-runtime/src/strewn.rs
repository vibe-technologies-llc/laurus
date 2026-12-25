mod boxes;
mod bringing;

use std::{
    collections::{BTreeMap, BTreeSet},
    mem, panic,
    path::PathBuf,
    sync::{Arc, mpsc::Receiver},
    thread::{Builder, JoinHandle},
    time::Duration,
};

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    query::{With, Without},
    world::World as Entities,
};
use glam::{Vec2, Vec3};
use laurus_asset::{Area, Ground, Heights, Library, PatchId, Sowing, Wanted};
use laurus_core::span;
use laurus_physics::{Grows, Solid, Stature, Stem, Thicket};
use laurus_render::{BedId, Crowd, Detail, Details, ParcelId, World};
use laurus_scene::{EvenAtRest, Moulding, Row, Standing, Strewn};

use crate::{
    error::{Error, Result},
    hands::IN_ITS_TIME,
    hidden::is_in_sight,
    regions::Afar,
    roots::Roots,
    strewn::{
        boxes::Boxes,
        bringing::{
            Bringer, Brought, Need, OfTriangles, Patch, Resowing, Resown, Sapling, sowing_of,
        },
    },
    terrains::{Shaped, Sight, Terrains},
    watch::Watcher,
};

const BRINGS_WHAT_IS_STREWN: &str = "laurus-strewn";
const PIXELS_HIGH_WHEN_THINNED: f32 = 20.0;
const TRIANGLES_A_SQUARE_PIXEL: f32 = 0.5;
const WIDENS_TO: f32 = 4.0;
const SOWN_AT_ONCE: usize = 64;
const KEPT_WHILE_UNSEEN: Duration = Duration::from_secs(8);
const BITS_OF_A_PLACE: u32 = 12;
const BITS_OF_A_MESH: u32 = 4;

#[derive(Clone)]
struct Asked {
    strewn: Strewn,
    painted_written: u32,
    ground: Arc<Ground>,
}

struct Dress {
    details: Vec<OfTriangles>,
    metres: f32,
    stature: Stature,
    parcel: ParcelId,
    written: u32,
}

struct Sown {
    bed: Option<(BedId, ParcelId)>,
    unseen: Duration,
    is_outgrown: bool,
}

struct Growing {
    ground: Arc<Ground>,
    sowing: Arc<Sowing>,
}

struct Field {
    asked: Asked,
    sowing: Arc<Sowing>,
    grows: Arc<dyn Grows>,
    number: u64,
    sown: BTreeMap<PatchId, Sown>,
    near: Vec<PatchId>,
    lacks: Vec<PatchId>,
    is_followed: bool,
}

#[derive(Default)]
struct Held {
    stands: Option<Field>,
    next: Option<Field>,
    given_up: Option<Asked>,
}

struct Coming {
    thread: JoinHandle<Result<Brought>>,
    waited: Waited,
}

enum Waited {
    Model { file: String, written: u32 },
    Sowing { entity: Entity, asked: Asked },
    Resown { entity: Entity, asked: Asked },
    Patches { number: u64 },
}

struct Stands {
    entity: Entity,
    asked: Asked,
    standing: Standing,
}

pub struct Strewing {
    bringer: Arc<Bringer>,
    wanted: Wanted,
    boxes: Boxes,
    held: BTreeMap<Entity, Held>,
    dresses: BTreeMap<String, Dress>,
    statures: BTreeMap<String, Stature>,
    written: BTreeMap<String, u32>,
    shaped: Shaped,
    missing: BTreeSet<String>,
    coming: Option<Coming>,
    sent_for_last: Option<Entity>,
    written_again: Receiver<String>,
    fields_made: u64,
}

impl Strewing {
    pub fn least_bytes_of(&self, file: &str, world: &World) -> u64 {
        self.dresses
            .get(file)
            .map_or(0, |dress| world.least_bytes_of(dress.parcel))
    }
}

impl PartialEq for Asked {
    fn eq(&self, other: &Self) -> bool {
        self.strewn == other.strewn
            && self.painted_written == other.painted_written
            && Arc::ptr_eq(&self.ground, &other.ground)
    }
}

impl Asked {
    fn is_sown_as(&self, other: &Self, shaped: &Shaped) -> bool {
        let wherever_painted = |strewn: &Strewn| Strewn {
            painted: String::new(),
            ..strewn.clone()
        };
        let painted = &self.strewn.painted;
        let is_known = painted.is_empty()
            || shaped.contains_key(painted)
            || (*painted == other.strewn.painted && self.painted_written == other.painted_written);

        is_known
            && wherever_painted(&self.strewn) == wherever_painted(&other.strewn)
            && self.ground.lay() == other.ground.lay()
            && self.ground.heights().is_as_large_as(other.ground.heights())
    }
}

impl Grows for Growing {
    fn largest(&self) -> f32 {
        self.sowing.largest()
    }

    fn around(&self) -> [Vec3; 2] {
        self.ground.around(self.ground.whole())
    }

    fn grown_between(&self, least: Vec2, most: Vec2) -> Vec<Stem> {
        self.ground
            .grown_between(&self.sowing, least, most)
            .iter()
            .map(|grown| Stem {
                at: grown.at,
                turned: grown.turned(),
                size: grown.size,
                model: 0,
            })
            .collect()
    }
}

fn stands_on(entities: &Entities, entity: Entity, strewn: &Strewn) -> Option<Standing> {
    if strewn.size.is_none() {
        let hangs_from = entities.get::<ChildOf>(entity)?;

        return entities.get::<Standing>(hangs_from.parent()).copied();
    }

    let (bottom, _) = strewn.box_about(entities.get::<Standing>(entity)?)?;

    Some(bottom)
}

fn number_of(patch: PatchId, mesh: usize) -> u64 {
    let place = (1 << BITS_OF_A_PLACE) - 1;
    let patch =
        (patch.level << BITS_OF_A_PLACE | patch.x & place) << BITS_OF_A_PLACE | patch.z & place;

    u64::from(patch << BITS_OF_A_MESH | mesh as u32 & ((1 << BITS_OF_A_MESH) - 1))
}

fn away_from([least, most]: [Vec3; 2], at: Vec3) -> f32 {
    at.distance(at.clamp(least, most))
}

impl Dress {
    fn metres_at_which_one_does(&self, triangles: usize, angle_of_a_pixel: f32) -> f32 {
        let pixels_high = (triangles as f32 / TRIANGLES_A_SQUARE_PIXEL).sqrt();

        self.metres / (pixels_high * angle_of_a_pixel).max(f32::MIN_POSITIVE)
    }

    fn worn(&self, material: usize, angle_of_a_pixel: f32) -> Details {
        Details::of(
            self.details[0].meshes[material],
            self.details[1..].iter().map(|coarser| Detail {
                mesh: coarser.meshes[material],
                from: self.metres_at_which_one_does(coarser.triangles, angle_of_a_pixel),
            }),
        )
    }
}

impl Field {
    fn metres_of_one(&self, dress: &Dress, standing: &Standing) -> f32 {
        let [smallest, largest] = self.sowing.sizes;

        dress.metres * (smallest + largest) * 0.5 * standing.scale()
    }

    fn all_within(&self, dress: &Dress, standing: &Standing, angle_of_a_pixel: f32) -> f32 {
        self.metres_of_one(dress, standing)
            / (PIXELS_HIGH_WHEN_THINNED * angle_of_a_pixel.max(f32::MIN_POSITIVE))
    }

    fn follow(&mut self, dress: &Dress, standing: &Standing, sights: &[Sight], passed: Duration) {
        let ground = &self.asked.ground;
        let scale = standing.scale().max(f32::MIN_POSITIVE);
        let top = ground.top_of(&self.sowing);
        let seen: Vec<(Vec3, f32)> = sights
            .iter()
            .map(|sight| {
                let from = (sight.at - standing.at).as_vec3() / (scale * scale);

                (
                    standing.turned.transpose() * from,
                    self.all_within(dress, standing, sight.angle_of_a_pixel),
                )
            })
            .collect();

        self.near.clear();

        for level in (0..=top).rev() {
            let mut near: BTreeMap<PatchId, f32> = BTreeMap::new();

            for (from, all_within) in &seen {
                let within = if level == top {
                    f32::INFINITY
                } else {
                    all_within / scale * (2_u32 << level) as f32
                };
                let reach = within.min(ground.size().max_element() * 2.0 + from.length());

                for patch in ground.patches_near(&self.sowing, level, *from, reach) {
                    let away = away_from(ground.around_patch(&self.sowing, patch), *from);

                    if away < within {
                        near.entry(patch)
                            .and_modify(|nearest| *nearest = nearest.min(away))
                            .or_insert(away);
                    }
                }
            }

            let mut near: Vec<(f32, PatchId)> = near
                .into_iter()
                .map(|(patch, away)| (away, patch))
                .collect();

            near.sort_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(&other.1)));
            self.near.extend(near.into_iter().map(|(_, patch)| patch));
        }

        for sown in self.sown.values_mut() {
            sown.unseen += passed;
        }

        self.lacks.clear();

        for patch in &self.near {
            match self.sown.get_mut(patch) {
                Some(sown) if !sown.is_outgrown => sown.unseen = Duration::ZERO,

                Some(sown) => {
                    sown.unseen = Duration::ZERO;
                    self.lacks.push(*patch);
                }

                None => self.lacks.push(*patch),
            }
        }

        self.is_followed = true;
    }

    fn holds(&mut self, patches: Vec<(PatchId, Sown)>, world: &mut World) {
        for (patch, sown) in patches {
            if let Some(before) = self.sown.insert(patch, sown) {
                before.goes(world);
            }
        }
    }

    fn resown_to(&self, asked: &Asked, shaped: &Shaped, world: &World) -> Option<Resowing> {
        if !asked.is_sown_as(&self.asked, shaped) {
            return None;
        }

        let painted = match shaped.get(&asked.strewn.painted) {
            Some(painted) => Some(painted),
            None if asked.strewn.painted.is_empty() => None,
            None => self.sowing.grows.painted.as_ref(),
        };

        Some(Resowing {
            number: self.number,
            before: (Arc::clone(&self.asked.ground), Arc::clone(&self.sowing)),
            ground: Arc::clone(&asked.ground),
            sowing: Arc::new(sowing_of(&asked.strewn, painted.cloned())),
            near: self.near.clone(),
            loader: world.loader(),
        })
    }

    fn grows_on(
        &mut self,
        asked: Asked,
        sowing: Arc<Sowing>,
        touched: Option<Area>,
        world: &mut World,
    ) {
        if let Some(touched) = touched {
            let near: BTreeSet<PatchId> = self.near.iter().copied().collect();

            let outgrown = |patch: &PatchId| asked.ground.grows_in(&sowing, *patch, touched);

            for (_, sown) in self
                .sown
                .extract_if(.., |patch, _| !near.contains(patch) && outgrown(patch))
            {
                sown.goes(world);
            }

            for (patch, sown) in &mut self.sown {
                sown.is_outgrown |= outgrown(patch);
            }
        }

        self.grows = Arc::new(Growing {
            ground: Arc::clone(&asked.ground),
            sowing: Arc::clone(&sowing),
        });
        self.asked = asked;
        self.sowing = sowing;
    }

    const fn is_whole(&self) -> bool {
        self.is_followed && self.lacks.is_empty()
    }

    fn lets_go_of_what_is_unseen(&mut self, world: &mut World) {
        for (_, sown) in self
            .sown
            .extract_if(.., |_, sown| sown.unseen >= KEPT_WHILE_UNSEEN)
        {
            sown.goes(world);
        }
    }

    fn goes(self, world: &mut World) {
        for sown in self.sown.into_values() {
            sown.goes(world);
        }
    }

    fn crowds_into(
        &self,
        crowds: &mut Vec<Crowd>,
        dress: &Dress,
        entity: Entity,
        standing: &Standing,
        angle_of_a_pixel: f32,
    ) {
        let worn: Vec<Details> = (0..dress.details[0].meshes.len())
            .map(|material| dress.worn(material, angle_of_a_pixel))
            .collect();
        let all_within = self.all_within(dress, standing, angle_of_a_pixel);
        let beds = self.near.iter().filter_map(|patch| {
            let (bed, _) = self.sown.get(patch)?.bed?;

            Some((*patch, bed))
        });

        for (patch, bed) in beds {
            crowds.extend(worn.iter().enumerate().map(|(material, details)| Crowd {
                whose: u64::from(entity.index_u32()) << 32 | number_of(patch, material),
                bed,
                details: *details,
                turned: standing.turned,
                at: standing.at,
                all_within,
                widens_to: WIDENS_TO,
                bows: self.asked.strewn.sways,
                yields: self.asked.strewn.yields,
            }));
        }
    }
}

impl Sown {
    fn goes(self, world: &mut World) {
        if let Some((_, parcel)) = self.bed {
            world.let_go(parcel);
        }
    }
}

fn sown_into(
    patches: Vec<Patch>,
    world: &mut World,
) -> laurus_render::Result<Vec<(PatchId, Sown)>> {
    let mut beds = Vec::new();
    let mut parcels = Vec::new();
    let mut bare = Vec::new();

    for Patch { id, bed } in patches {
        match bed {
            Some((bed, parcel)) => {
                beds.push((id, bed));
                parcels.push(parcel);
            }

            None => bare.push((id, None)),
        }
    }

    let parcels = world.take_in_all(parcels)?;

    Ok(beds
        .into_iter()
        .zip(parcels)
        .map(|((id, bed), parcel)| (id, Some((bed, parcel))))
        .chain(bare)
        .map(|(id, bed)| {
            let sown = Sown {
                bed,
                unseen: Duration::ZERO,
                is_outgrown: false,
            };

            (id, sown)
        })
        .collect())
}

fn are_let_go(patches: Vec<(PatchId, Sown)>, world: &mut World) {
    for (_, sown) in patches {
        sown.goes(world);
    }
}

impl Held {
    fn fields(&mut self) -> impl Iterator<Item = &mut Field> {
        self.stands.iter_mut().chain(&mut self.next)
    }

    fn is_asked(&self, asked: &Asked) -> bool {
        self.next
            .as_ref()
            .or(self.stands.as_ref())
            .map(|field| &field.asked)
            .into_iter()
            .chain(&self.given_up)
            .any(|known| known == asked)
    }

    fn seen(&self) -> Option<&Field> {
        self.stands.as_ref().or(self.next.as_ref())
    }

    fn goes(self, world: &mut World) {
        for field in self.stands.into_iter().chain(self.next) {
            field.goes(world);
        }
    }
}

impl Strewing {
    pub fn kept_in(library: PathBuf, roots: Roots, watcher: &Watcher, wanted: Wanted) -> Self {
        let (eye, written_again) = watcher.eye();

        Self {
            bringer: Arc::new(Bringer {
                library: Library::in_folder(library).while_it_is(wanted.clone()),
                roots,
                eye,
            }),
            wanted,
            boxes: Boxes::default(),
            held: BTreeMap::new(),
            dresses: BTreeMap::new(),
            statures: BTreeMap::new(),
            written: BTreeMap::new(),
            shaped: Shaped::new(),
            missing: BTreeSet::new(),
            coming: None,
            sent_for_last: None,
            written_again,
            fields_made: 0,
        }
    }

    pub const fn missing(&self) -> &BTreeSet<String> {
        &self.missing
    }

    pub fn is_bringing(&self) -> Option<&str> {
        match &self.coming.as_ref()?.waited {
            Waited::Model { file, .. } => Some(file),
            Waited::Sowing { .. } | Waited::Resown { .. } | Waited::Patches { .. } => None,
        }
    }

    pub fn shapes(&mut self, file: &str, heights: Arc<Heights>) {
        *self.written.entry(file.to_owned()).or_default() += 1;
        self.shaped.insert(file.to_owned(), heights);
    }

    pub fn picture(&self, file: &str) -> Option<Arc<Heights>> {
        self.held
            .values()
            .flat_map(|held| held.next.iter().chain(&held.stands))
            .find(|field| field.asked.strewn.painted == file)
            .and_then(|field| field.sowing.grows.painted.clone())
    }

    fn how_often_written(&self, file: &str) -> u32 {
        self.written.get(file).copied().unwrap_or(0)
    }

    fn asked(&self, entities: &mut Entities, terrains: &Terrains) -> Vec<Stands> {
        let mut strewn =
            entities.query_filtered::<(Entity, &Strewn), (Without<Afar>, EvenAtRest)>();

        strewn
            .iter(entities)
            .filter(|(_, strewn)| !strewn.model.is_empty())
            .filter_map(|(entity, strewn)| {
                let ground = if strewn.size.is_some() {
                    self.boxes.ground_of(entity)
                } else {
                    terrains.ground_of(entities.get::<ChildOf>(entity)?.parent())
                };

                Some(Stands {
                    entity,
                    asked: Asked {
                        strewn: strewn.clone(),
                        painted_written: self.how_often_written(&strewn.painted),
                        ground: Arc::clone(ground?),
                    },
                    standing: stands_on(entities, entity, strewn)?,
                })
            })
            .collect()
    }

    pub fn follow(
        &mut self,
        entities: &mut Entities,
        terrains: &Terrains,
        world: &mut World,
        sights: &[Sight],
        passed: Duration,
    ) {
        while let Ok(file) = self.written_again.try_recv() {
            if self.shaped.contains_key(&file) {
                continue;
            }

            tracing::info!(file, "something strewn about was written again");
            self.missing.remove(&file);
            *self.written.entry(file).or_default() += 1;
        }

        if let Some(coming) = self.coming.take_if(|coming| coming.thread.is_finished()) {
            self.arrived(coming, world);
        }

        let asked = self.asked(entities, terrains);

        self.lets_go_of_what_is_gone(&asked, world);

        let needs: Vec<(Entity, (Need, Waited))> = asked
            .into_iter()
            .filter_map(|stands| {
                let entity = stands.entity;

                Some((entity, self.follows_one(stands, world, sights, passed)?))
            })
            .collect();

        self.can_be_felt(entities);

        let had_its_turn = |entity: Entity| Some(entity) <= self.sent_for_last;
        let next = needs
            .into_iter()
            .min_by_key(|(entity, _)| (had_its_turn(*entity), *entity));

        if let (None, Some((entity, (need, waited)))) = (&self.coming, next) {
            self.sent_for_last = Some(entity);
            self.send_for(need, waited);
        }
    }

    pub fn sounds_its_boxes(&mut self, entities: &mut Entities, stands_still: bool, waits: bool) {
        self.boxes.follow(entities, stands_still, waits);
    }

    fn can_be_felt(&self, entities: &mut Entities) {
        let no_longer_there: Vec<Entity> = entities
            .query_filtered::<Entity, (With<Thicket>, Without<Row>, Without<Moulding>)>()
            .iter(entities)
            .filter(|entity| !self.held.contains_key(entity))
            .collect();

        for entity in no_longer_there {
            entities.entity_mut(entity).remove::<(Thicket, Stature)>();
        }

        for (entity, held) in &self.held {
            let Some(Field { grows, asked, .. }) = held.seen() else {
                continue;
            };
            let stature = self
                .dresses
                .get(&asked.strewn.model)
                .map(|dress| dress.stature)
                .or_else(|| self.statures.get(&asked.strewn.model).copied());
            let Ok(mut entity) = entities.get_entity_mut(*entity) else {
                continue;
            };

            if !entity
                .get::<Thicket>()
                .is_some_and(|thicket| thicket.is_of(grows))
            {
                entity.insert(Thicket(Arc::clone(grows)));
            }

            if let Some(stature) = stature
                && entity.get::<Stature>() != Some(&stature)
            {
                entity.insert(stature);
            }
        }
    }

    fn follows_one(
        &mut self,
        stands: Stands,
        world: &mut World,
        sights: &[Sight],
        passed: Duration,
    ) -> Option<(Need, Waited)> {
        let Stands {
            entity,
            asked,
            standing,
        } = stands;

        let file = asked.strewn.model.clone();
        let written = self.how_often_written(&file);
        let dress = self.dresses.get(&file);
        let is_outdated = dress.is_none_or(|dress| dress.written != written);

        if is_outdated && !self.missing.contains(&file) {
            let need = Need::Model {
                file: file.clone(),
                loader: Box::new(world.loader()),
            };

            return Some((need, Waited::Model { file, written }));
        }

        let dress = dress?;
        let held = self.held.entry(entity).or_default();

        for field in held.fields() {
            field.follow(dress, &standing, sights, passed);
            field.lets_go_of_what_is_unseen(world);
        }

        if held.next.as_ref().is_some_and(Field::is_whole)
            && let Some(before) = mem::replace(&mut held.stands, held.next.take())
        {
            before.goes(world);
        }

        if !held.is_asked(&asked) {
            let resowing = held
                .next
                .as_ref()
                .or(held.stands.as_ref())
                .and_then(|field| field.resown_to(&asked, &self.shaped, world));

            if let Some(resowing) = resowing {
                let need = Need::Resown(Box::new(resowing));

                return Some((need, Waited::Resown { entity, asked }));
            }

            let need = Need::Sowing {
                strewn: Box::new(asked.strewn.clone()),
                shaped: self.shaped.clone(),
            };

            return Some((need, Waited::Sowing { entity, asked }));
        }

        let field = held
            .next
            .as_ref()
            .or(held.stands.as_ref())
            .filter(|field| !field.lacks.is_empty())?;
        let patches = field.lacks.iter().take(SOWN_AT_ONCE);

        let need = Need::Patches {
            number: field.number,
            ground: Arc::clone(&field.asked.ground),
            sowing: Arc::clone(&field.sowing),
            patches: patches.map(|patch| (*patch, world.loader())).collect(),
        };

        Some((
            need,
            Waited::Patches {
                number: field.number,
            },
        ))
    }

    pub fn follow_until_all_is_here(
        &mut self,
        entities: &mut Entities,
        terrains: &Terrains,
        world: &mut World,
        sights: &[Sight],
    ) {
        self.follow(entities, terrains, world, sights, Duration::ZERO);

        while let Some(coming) = self.coming.take() {
            self.arrived(coming, world);
            self.follow(entities, terrains, world, sights, Duration::ZERO);
        }
    }

    fn lets_go_of_what_is_gone(&mut self, asked: &[Stands], world: &mut World) {
        let stands = |entity: &Entity| asked.iter().any(|stands| stands.entity == *entity);
        let names = |file: &String| {
            asked
                .iter()
                .any(|stands| stands.asked.strewn.model == *file)
        };

        for (_, held) in self.held.extract_if(.., |entity, _| !stands(entity)) {
            held.goes(world);
        }

        for (_, dress) in self.dresses.extract_if(.., |file, _| !names(file)) {
            world.let_go(dress.parcel);
        }

        self.missing.retain(names);
    }

    fn send_for(&mut self, need: Need, waited: Waited) {
        let bringer = Arc::clone(&self.bringer);

        let sent = Builder::new()
            .name(BRINGS_WHAT_IS_STREWN.to_owned())
            .spawn(move || {
                IN_ITS_TIME.do_it(|| {
                    let _brings = span("bring what is strewn");

                    bringer.brings(need)
                })
            })
            .map_err(|source| Error::NoThreadToReadOn { source });

        match sent {
            Ok(thread) => self.coming = Some(Coming { thread, waited }),
            Err(error) => self.leaves_out(waited, &error),
        }
    }

    fn arrived(&mut self, coming: Coming, world: &mut World) {
        let Coming { thread, waited } = coming;

        let taken_in = thread
            .join()
            .unwrap_or_else(|why| panic::resume_unwind(why))
            .and_then(|brought| self.take_in(brought, &waited, world));

        if let Err(error) = taken_in {
            self.leaves_out(waited, &error);
        }
    }

    fn sown(&mut self, asked: Asked, sowing: Sowing) -> Field {
        self.fields_made += 1;

        let sowing = Arc::new(sowing);

        Field {
            grows: Arc::new(Growing {
                ground: Arc::clone(&asked.ground),
                sowing: Arc::clone(&sowing),
            }),
            asked,
            sowing,
            number: self.fields_made,
            sown: BTreeMap::new(),
            near: Vec::new(),
            lacks: Vec::new(),
            is_followed: false,
        }
    }

    fn sows_unseen(&mut self, asked: &Asked) -> Result<Field> {
        let file = &asked.strewn.model;

        if !self.statures.contains_key(file) {
            let stature = self.bringer.stature(file)?;

            self.statures.insert(file.clone(), stature);
        }

        let sowing = self.bringer.sowing(&asked.strewn, &self.shaped)?;

        Ok(self.sown(asked.clone(), sowing))
    }

    pub fn follow_with_no_picture(&mut self, entities: &mut Entities, terrains: &Terrains) {
        self.boxes.follow(entities, false, true);

        let mut asked = self.asked(entities, terrains);

        asked.retain(|stands| entities.get::<Solid>(stands.entity).is_some());
        self.held
            .retain(|entity, _| asked.iter().any(|stands| stands.entity == *entity));

        for Stands { entity, asked, .. } in asked {
            let is_asked = self
                .held
                .get(&entity)
                .is_some_and(|held| held.is_asked(&asked));

            if is_asked {
                continue;
            }

            let held = match self.sows_unseen(&asked) {
                Ok(field) => Held {
                    stands: Some(field),
                    ..Held::default()
                },

                Err(error) => {
                    tracing::error!(
                        error = &error as &dyn std::error::Error,
                        "what is strewn about is left out"
                    );

                    Held {
                        given_up: Some(asked),
                        ..Held::default()
                    }
                }
            };

            self.held.insert(entity, held);
        }

        self.can_be_felt(entities);
    }

    fn take_in(&mut self, brought: Brought, waited: &Waited, world: &mut World) -> Result<()> {
        let render = |source| Error::Render { source };

        match (brought, waited) {
            (Brought::Model(sapling), Waited::Model { file, written }) => {
                let Sapling {
                    details,
                    metres,
                    stature,
                    parcel,
                } = *sapling;

                let dress = Dress {
                    details,
                    metres,
                    stature,
                    parcel: world.take_in(parcel).map_err(render)?,
                    written: *written,
                };

                if let Some(before) = self.dresses.insert(file.clone(), dress) {
                    world.let_go(before.parcel);
                }
            }

            (Brought::Sowing(sowing), Waited::Sowing { entity, asked }) => {
                let field = self.sown(asked.clone(), sowing);
                let held = self.held.entry(*entity).or_default();

                held.given_up = None;

                if let Some(passed_over) = held.next.replace(field) {
                    passed_over.goes(world);
                }
            }

            (Brought::Patches { number, patches }, Waited::Patches { .. }) => {
                let sown = sown_into(patches, world).map_err(render)?;

                match self.field_numbered(number) {
                    Some(field) => field.holds(sown, world),
                    None => are_let_go(sown, world),
                }
            }

            (
                Brought::Resown(Resown {
                    number,
                    sowing,
                    touched,
                    patches,
                }),
                Waited::Resown { asked, .. },
            ) => {
                let sown = sown_into(patches, world).map_err(render)?;

                match self.field_numbered(number) {
                    Some(field) => {
                        field.grows_on(asked.clone(), sowing, touched, world);
                        field.holds(sown, world);
                    }

                    None => are_let_go(sown, world),
                }
            }

            _ => {}
        }

        Ok(())
    }

    fn field_numbered(&mut self, number: u64) -> Option<&mut Field> {
        self.held
            .values_mut()
            .flat_map(Held::fields)
            .find(|field| field.number == number)
    }

    fn leaves_out(&mut self, waited: Waited, error: &Error) {
        tracing::error!(
            error = error as &dyn std::error::Error,
            "what is strewn about is left as it was"
        );

        match waited {
            Waited::Model { file, .. } => {
                self.missing.insert(file);
            }

            Waited::Sowing { entity, asked } | Waited::Resown { entity, asked } => {
                self.held.entry(entity).or_default().given_up = Some(asked);
            }

            Waited::Patches { number } => {
                let field = self
                    .held
                    .values_mut()
                    .flat_map(Held::fields)
                    .find(|field| field.number == number);

                if let Some(field) = field {
                    let lacking = field.lacks.iter().take(SOWN_AT_ONCE).map(|patch| {
                        (
                            *patch,
                            Sown {
                                bed: None,
                                unseen: Duration::ZERO,
                                is_outgrown: false,
                            },
                        )
                    });

                    field.sown.extend(lacking);
                }
            }
        }
    }

    pub fn stood_into(&self, entities: &Entities, angle_of_a_pixel: f32, crowds: &mut Vec<Crowd>) {
        let seen = self
            .held
            .iter()
            .filter(|(entity, _)| is_in_sight(entities, **entity));

        for (entity, held) in seen {
            let Some(field) = held.seen() else {
                continue;
            };
            let Some(dress) = self.dresses.get(&field.asked.strewn.model) else {
                continue;
            };

            if let Some(standing) = stands_on(entities, *entity, &field.asked.strewn) {
                field.crowds_into(crowds, dress, *entity, &standing, angle_of_a_pixel);
            }
        }
    }
}

impl Drop for Strewing {
    fn drop(&mut self) {
        self.wanted.give_up();

        if let Some(coming) = self.coming.take() {
            coming.thread.join().ok();
        }
    }
}
