use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    sync::Arc,
};

use bevy_ecs::{
    change_detection::{DetectChangesMut, Mut},
    entity::Entity,
    query::With,
    resource::Resource,
    system::{Query, Res},
    world::World as Everything,
};
use laurus_core::span;
use laurus_physics::Moving;
use laurus_scene::{
    self as scene, BeforeAndAfter, Between, EvenAtRest, Id, Known, Parts, Place, Registry,
    Unfolded, Unled, Whole, Written, whole_is_led,
};

use super::Stage;
use crate::{
    error::{Error, Result},
    game::Game,
    net::holds_what_was_told,
    prefabs::PrefabFiles,
    regions::{Regions, with_the_regions},
};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changed {
    pub entities: BTreeSet<Id>,
    pub whole: bool,
    pub called_anew: Vec<[Id; 2]>,
    pub kept: BTreeSet<Id>,
    pub keeps_the_whole: bool,
}

#[derive(Default)]
pub(crate) struct Owed {
    entities: BTreeMap<Id, Option<Written>>,
    whole: Option<Parts>,
    called_anew: Vec<[Id; 2]>,
    rewritten: BTreeSet<Id>,
    out_of_date: BTreeSet<Id>,
    has_just_changed: bool,
    unled: Vec<Unled>,
}

#[derive(Default, Resource)]
pub(crate) struct HeldByHand(BTreeMap<Id, Place>);

struct Leading<'a> {
    written: &'a scene::Scene,
    began: &'a mut Unfolded,
    owed: &'a mut Owed,
    registry: &'a Registry,
}

impl Changed {
    pub fn touches(&mut self, ids: impl IntoIterator<Item = Id>, is_kept: bool) {
        for id in ids {
            if !is_kept {
                self.kept.remove(&id);
            } else if !self.entities.contains(&id) {
                self.kept.insert(id.clone());
            }

            self.entities.insert(id);
        }
    }

    pub const fn touches_the_whole(&mut self, is_kept: bool) {
        self.keeps_the_whole = is_kept && (self.keeps_the_whole || !self.whole);
        self.whole = true;
    }
}

impl From<BTreeSet<Id>> for Changed {
    fn from(entities: BTreeSet<Id>) -> Self {
        Self {
            entities,
            ..Self::default()
        }
    }
}

fn called_anew(id: &Id, [from, to]: &[Id; 2]) -> Option<Id> {
    (id == from || id.is_in(from))
        .then(|| id.moved(from, to))
        .flatten()
}

fn outermost(id: &Id) -> Id {
    id.around().last().unwrap_or_else(|| id.clone())
}

fn those_in<'a>(
    scene: &'a scene::Scene,
    outer: &'a Id,
) -> impl Iterator<Item = (&'a Id, &'a Written)> {
    scene
        .entities
        .range(outer..)
        .take_while(|(id, _)| id.as_str().starts_with(outer.as_str()))
        .filter(move |(id, _)| id.is_in(outer))
}

impl Owed {
    fn takes(&mut self, id: &Id, [before, after]: BeforeAndAfter, is_kept: bool) {
        self.rewritten.insert(id.clone());

        if !is_kept {
            self.entities.entry(id.clone()).or_insert(before);

            return;
        }

        if let Some(Some(owed)) = self.entities.get_mut(id)
            && let (Some(before), Some(after)) = (before, after)
        {
            owed.takes_up(&before, &after);
        }
    }

    fn has_something_to_lead(&self) -> bool {
        !self.rewritten.is_empty() || self.whole.is_some()
    }
}

impl Leading<'_> {
    fn is_a_region(&self, id: &Id) -> bool {
        self.written
            .entities
            .get(id)
            .is_some_and(Written::is_a_region)
    }

    fn region_around(&self, regions: &Regions, id: &Id) -> Option<Id> {
        id.around()
            .find(|around| regions.has(around) || self.is_a_region(around))
    }

    fn calls_them_anew(&mut self, world: &mut Everything, regions: &Regions) {
        for called in mem::take(&mut self.owed.called_anew) {
            let known = world.resource::<Known>();
            let is_taken = known.entity(&called[1]).is_some();
            let is_a_region =
                regions.has(&called[0]) || !regions.that_are_in(&called[0]).is_empty();
            let sits_in_a_region = self.region_around(regions, &called[0]).is_some();

            if is_taken || is_a_region || sits_in_a_region {
                continue;
            }

            let named: Vec<(Id, Id)> = self
                .owed
                .entities
                .keys()
                .filter_map(|id| Some((id.clone(), called_anew(id, &called)?)))
                .collect();

            for (from, to) in named {
                let before = self.owed.entities.remove(&from).flatten();

                if let Some(entity) = world.resource::<Known>().entity(&from) {
                    world.entity_mut(entity).insert(to.clone());
                }

                self.owed.entities.insert(to, before);
            }

            for before in self.owed.entities.values_mut().flatten() {
                for said in [&mut before.parent, &mut before.order] {
                    if let Some(anew) = said.as_ref().and_then(|said| called_anew(said, &called)) {
                        *said = Some(anew);
                    }
                }
            }
        }
    }

    fn regions_come_and_go(&mut self, world: &Everything, regions: &mut Regions) {
        let rewritten: Vec<Id> = self.owed.rewritten.iter().cloned().collect();

        for id in &rewritten {
            let is_there = world.resource::<Known>().entity(id).is_some();

            match (regions.has(id), self.is_a_region(id)) {
                (false, true) if !self.is_away(regions, id) => {
                    if is_there {
                        self.becomes_a_region(regions, id);
                    } else {
                        regions.is_made(id);
                    }
                }

                (true, false) if !self.written.entities.contains_key(id) => {
                    regions.is_taken_away(id);
                }

                (true, false) if !regions.is_on_its_way_around(id) => {
                    self.is_a_region_no_more(world, regions, id);
                }

                _ => {}
            }
        }
    }

    fn is_away(&self, regions: &Regions, id: &Id) -> bool {
        self.region_around(regions, id)
            .is_some_and(|region| !regions.is_here(&region))
    }

    fn becomes_a_region(&mut self, regions: &mut Regions, id: &Id) {
        let inner = regions.that_are_in(id);
        let holds = |inside: &Id| !inner.iter().any(|region| inside.is_in(region));

        let contents = those_in(self.written, id)
            .filter(|(inside, _)| holds(inside))
            .map(|(inside, written)| (inside.clone(), written.clone()))
            .chain([(id.clone(), self.written.entities[id].clone())])
            .collect();

        self.began
            .scene
            .entities
            .retain(|inside, _| !inside.is_in(id));
        regions.is_made_of_what_is_here(
            id,
            scene::Scene {
                entities: contents,
                ..scene::Scene::default()
            },
            self.registry,
        );
    }

    fn is_a_region_no_more(&mut self, world: &Everything, regions: &mut Regions, id: &Id) {
        let written = self.written;

        regions.is_one_no_more(id);

        for (inside, _) in those_in(written, id) {
            if world.resource::<Known>().entity(inside).is_none() {
                self.owed.entities.insert(inside.clone(), None);
            }

            self.owed.rewritten.insert(inside.clone());
        }
    }

    fn is_noted(&mut self, regions: &mut Regions, id: &Id) {
        let written = self.written.entities.get(id);

        regions.is_written_anew(id, written, self.registry);

        if self.region_around(regions, id).is_none() {
            match written {
                Some(written) => {
                    self.began
                        .scene
                        .entities
                        .insert(id.clone(), written.clone());
                }

                None => {
                    self.began.scene.entities.remove(id);
                }
            }
        }

        if regions.has(id) || self.region_around(regions, id).is_some() {
            self.owed.out_of_date.insert(outermost(id));
        }
    }

    fn leads(&mut self, world: &mut Everything, regions: &mut Regions) -> Result<()> {
        self.calls_them_anew(world, regions);
        self.regions_come_and_go(world, regions);

        let ready: Vec<Id> = self
            .owed
            .rewritten
            .iter()
            .filter(|id| !regions.is_on_its_way_around(id))
            .cloned()
            .collect();
        let mut changes = BTreeMap::new();
        let mut went = Ok(());

        for id in &ready {
            self.owed.rewritten.remove(id);
            self.is_noted(regions, id);

            let Some(before) = self.owed.entities.remove(id) else {
                continue;
            };
            let sides = [before, self.written.entities.get(id).cloned()];

            match self.region_around(regions, id) {
                Some(region) if !regions.is_here(&region) => {
                    let took = regions.takes_up_what_is_away(&region, (id, &sides), self.registry);

                    went = went.and(took);
                }

                _ => {
                    changes.insert(id.clone(), sides);
                }
            }
        }

        let led = scene::led(world, self.registry, &changes, self.written)
            .map_err(|source| Error::Spawning { source })?;

        for entity in led.placed {
            stands_there_from_now_on(world, entity);
        }

        self.owed.unled.extend(led.unled);
        self.leads_the_whole(world)?;

        went
    }

    fn leads_the_whole(&mut self, world: &mut Everything) -> Result<()> {
        let Some(before) = self.owed.whole.take() else {
            return Ok(());
        };
        let mut wholes = world.query_filtered::<Entity, With<Whole>>();

        let whole = wholes.iter(world).next();
        let whole = whole.unwrap_or_else(|| world.spawn(Whole).id());
        let [before, after] = [before, self.written.whole.clone()].map(|parts| Written {
            parts,
            ..Written::default()
        });

        whole_is_led(&mut world.entity_mut(whole), self.registry, &before, &after)
            .map_err(|source| Error::Spawning { source })
    }
}

fn stands_there_from_now_on(world: &mut Everything, entity: Entity) {
    let Some(place) = world.get::<Place>(entity).cloned() else {
        return;
    };
    let mut stand = world
        .query_filtered::<(&mut Place, Option<&mut Between>, Option<&mut Moving>), EvenAtRest>();

    if let Ok(stands) = stand.get_mut(world, entity) {
        stands_at(stands, &place);
    }
}

fn stands_at(
    (mut stands, between, moving): (
        Mut<'_, Place>,
        Option<Mut<'_, Between>>,
        Option<Mut<'_, Moving>>,
    ),
    place: &Place,
) {
    stands.set_if_neq(place.clone());

    if let Some(mut between) = between
        && between.before != *place
    {
        between.before.clone_from(place);
    }

    if let Some(mut moving) = moving {
        moving.set_if_neq(Moving::default());
    }
}

impl Owed {
    pub fn notes(
        &mut self,
        before: &mut scene::Scene,
        (written, changed): (&scene::Scene, &Changed),
    ) {
        for id in &changed.entities {
            let after = written.entities.get(id).cloned();
            let before = match &after {
                Some(after) => before.entities.insert(id.clone(), after.clone()),
                None => before.entities.remove(id),
            };

            self.takes(id, [before, after], changed.kept.contains(id));
        }

        if before.called_anew != written.called_anew {
            before.called_anew.clone_from(&written.called_anew);
        }

        if changed.whole {
            let before = mem::replace(&mut before.whole, written.whole.clone());

            if !changed.keeps_the_whole {
                self.whole.get_or_insert(before);
            }
        }

        self.called_anew.extend(changed.called_anew.iter().cloned());
    }

    pub fn is_led_into(
        &mut self,
        world: &mut Everything,
        written: &scene::Scene,
        began: &mut Unfolded,
    ) -> Result<()> {
        let _leads = span("lead a change into the game");
        let registry = world.resource::<Registry>().clone();

        if began.scene.called_anew != written.called_anew {
            began.scene.called_anew.clone_from(&written.called_anew);
        }

        let mut leading = Leading {
            written,
            began,
            owed: self,
            registry: &registry,
        };

        with_the_regions(world, |regions, world| leading.leads(world, regions))
    }

    pub fn take_what_was_not_led(&mut self) -> Vec<Unled> {
        mem::take(&mut self.unled)
    }
}

impl Stage {
    pub fn knows_the_prefabs(&mut self, prefabs: &PrefabFiles) {
        let still = self
            .edited
            .as_mut()
            .and_then(|edited| edited.set_aside.as_mut())
            .unwrap_or(&mut self.game);

        still.world.insert_resource(prefabs.clone());
    }

    pub fn hangs_as_written(&self, id: &Id) -> bool {
        let world = &self.game.world;
        let written = self.written().and_then(|written| written.entities.get(id));

        world
            .resource::<Known>()
            .entity(id)
            .zip(written)
            .is_some_and(|(entity, written)| scene::hangs_as_written(world, entity, written))
    }

    pub fn owes_the_game_a_change(&self) -> bool {
        self.edited
            .as_ref()
            .is_some_and(|edited| edited.owed.has_something_to_lead())
    }

    pub fn take_what_was_not_led(&mut self) -> Vec<Unled> {
        self.edited
            .as_mut()
            .map(|edited| edited.owed.take_what_was_not_led())
            .unwrap_or_default()
    }

    pub(super) fn leads_what_is_owed(&mut self) -> Result<()> {
        if !self.owes_the_game_a_change()
            || !self.plays_what_is_edited()
            || self.stands_still().is_some()
            || self.keeps_still()
            || self.looks_back()
        {
            return Ok(());
        }

        let Some(edited) = &mut self.edited else {
            return Ok(());
        };
        let world = &mut self.game.world;

        let is_told_instead = holds_what_was_told(world);

        if is_told_instead {
            edited.owed = Owed::default();

            return Ok(());
        }

        let began = Arc::make_mut(&mut self.played.began);
        let led = edited.owed.is_led_into(world, &edited.written, began);

        edited.owed.has_just_changed = true;
        self.is_changed_from_outside();
        self.what_is_held_stands_where_it_was_put();

        led
    }

    pub(super) fn follows_what_was_edited(&mut self) {
        if let Err(error) = self.leads_what_is_owed() {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "the game goes on without what was changed"
            );
        }

        let Some(edited) = &mut self.edited else {
            return;
        };

        if edited.owed.out_of_date.is_empty() || mem::take(&mut edited.owed.has_just_changed) {
            return;
        }

        let outermost = mem::take(&mut edited.owed.out_of_date);

        if let Err(error) = self.folds_its_regions_anew(&outermost) {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "a region comes as it was before it was changed"
            );
        }
    }

    fn folds_its_regions_anew(&mut self, outermost: &BTreeSet<Id>) -> Result<()> {
        let Some(edited) = &self.edited else {
            return Ok(());
        };
        let Some(files) = edited.set_aside.as_ref().map(Game::prefab_files) else {
            return Ok(());
        };
        let registry = self.game.registry().clone();
        let began = Arc::make_mut(&mut self.played.began);
        let mut folded = BTreeMap::new();

        for id in outermost {
            began
                .regions
                .retain(|region, _| region != id && !region.is_in(id));

            let Some(top) = edited.written.entities.get(id) else {
                continue;
            };
            let itself = Written {
                parent: None,
                ..top.clone()
            };
            let entities = those_in(&edited.written, id)
                .map(|(inside, written)| (inside.clone(), written.clone()))
                .chain([(id.clone(), itself)])
                .collect();

            let alone = scene::Scene {
                entities,
                ..scene::Scene::default()
            };

            folded.extend(files.to_play(&alone, &registry)?.regions);
        }

        began.regions.extend(folded.clone());

        with_the_regions(&mut self.game.world, |regions, _| {
            regions.are_folded_anew(folded, &registry)
        })
    }

    pub fn holds_by_hand(&mut self, ids: &BTreeSet<Id>) {
        let plays = self.plays_what_is_edited();
        let world = &mut self.game.world;

        if world.resource::<HeldByHand>().0.keys().eq(ids) {
            return;
        }

        let known = world.resource::<Known>();
        let held = ids
            .iter()
            .filter(|_| plays)
            .filter_map(|id| {
                let place = world.get::<Place>(known.entity(id)?)?;

                Some((id.clone(), place.clone()))
            })
            .collect();

        world.resource_mut::<HeldByHand>().0 = held;
    }

    fn what_is_held_stands_where_it_was_put(&mut self) {
        let world = &mut self.game.world;

        world.resource_scope(|world: &mut Everything, mut held: Mut<'_, HeldByHand>| {
            let known = world.resource::<Known>();

            held.0.retain(|id, place| {
                let stands = known
                    .entity(id)
                    .and_then(|entity| world.get::<Place>(entity));

                if let Some(stands) = stands {
                    place.clone_from(stands);
                }

                stands.is_some()
            });
        });
    }
}

pub(crate) fn what_is_held_stays_in_hand(
    held: Res<'_, HeldByHand>,
    known: Res<'_, Known>,
    mut stand: Query<'_, '_, (&mut Place, Option<&mut Between>, Option<&mut Moving>), EvenAtRest>,
) {
    for (id, place) in &held.0 {
        if let Some(entity) = known.entity(id)
            && let Ok((stands, between, moving)) = stand.get_mut(entity)
        {
            stands_at((stands, between, moving), place);
        }
    }
}
