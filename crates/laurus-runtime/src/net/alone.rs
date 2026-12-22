use std::{
    collections::{BTreeMap, BTreeSet},
    iter, mem,
};

use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::{ChildOf, Children},
    world::World,
};
use glam::DVec3;
use laurus_interface::{are_of_the_interface, is_of_the_interface};
use laurus_physics::{Seating, Walker};
use laurus_scene::{Decal, Id, Known, MadeFrom, Name, Part, Place, Registry, Seen, Written};
use laurus_script::{Deed, WhatScriptsWrote};

use crate::{
    decals::{number_left_as, unused_by_a_mark},
    motion::Grip,
    net::{
        following::{hangs_from, is_put},
        unconfirmed::MILLISECONDS_THE_HOST_IS_GIVEN_TO_SAY_THE_SAME,
    },
    prefabs::{number_brought_as, unused},
};

#[derive(Clone, Debug, PartialEq, Eq)]
enum Likeness {
    Brought {
        file: String,
    },
    Mark {
        picture: String,
        relief: String,
        finish: String,
    },
}

#[derive(Clone, Debug)]
struct Origin {
    like: Likeness,
    under: Option<Id>,
    at: DVec3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Fate {
    Stands,
    TakenAway,
    KeptAsTheirs,
}

#[derive(Debug)]
struct Made {
    entity: Entity,
    last_at: f64,
    origin: Option<Origin>,
    fate: Fate,
}

#[derive(Debug)]
struct Came {
    at: f64,
    origin: Origin,
}

#[derive(Debug)]
struct Changed<T> {
    last_at: f64,
    told_then: Option<T>,
    is_settled: bool,
}

#[derive(Debug, Default)]
pub struct Alone {
    made: BTreeMap<Id, Made>,
    gone: BTreeMap<Id, f64>,
    came: BTreeMap<Id, Came>,
    hung: EntityHashMap<Changed<Option<Id>>>,
    named: EntityHashMap<Changed<Option<String>>>,
}

fn is_due(since: f64, at: f64) -> bool {
    at - since >= MILLISECONDS_THE_HOST_IS_GIVEN_TO_SAY_THE_SAME
}

fn is_of(id: &Id, top: &Id) -> bool {
    id == top || id.is_in(top)
}

fn known(world: &World, id: &Id) -> Option<Entity> {
    world.resource::<Known>().entity(id)
}

fn upward(world: &World, entity: Entity) -> impl Iterator<Item = Entity> {
    iter::successors(Some(entity), |entity| {
        world.get::<ChildOf>(*entity).map(ChildOf::parent)
    })
}

fn told_upward<'a>(seen: &'a Seen, id: &'a Id) -> impl Iterator<Item = &'a Id> {
    iter::successors(Some(id), |id| seen.written(id)?.parent.as_ref()).take(seen.len() + 1)
}

fn named_from(world: &World, top: Entity) -> Vec<(Entity, Id)> {
    let mut left = vec![top];
    let mut found = Vec::new();

    while let Some(entity) = left.pop() {
        left.extend(world.get::<Children>(entity).into_iter().flatten());

        if let Some(id) = world.get::<Id>(entity) {
            found.push((entity, id.clone()));
        }
    }

    found
}

fn shows_on_the_screen(world: &World, entity: Entity) -> bool {
    upward(world, entity)
        .filter_map(|entity| world.get_entity(entity).ok())
        .any(is_of_the_interface)
}

fn holds_only_what_shows_on_the_screen(
    (world, registry): (&World, &Registry),
    entity: Entity,
) -> bool {
    let holds_more = world.get_entity(entity).is_ok_and(|entity| {
        registry
            .parts()
            .any(|part| part.name != Place::NAME && part.is_in(entity))
    });
    let mut below = world
        .get::<Children>(entity)
        .into_iter()
        .flatten()
        .peekable();

    shows_on_the_screen(world, entity)
        || !holds_more
            && below.peek().is_some()
            && below.all(|child| holds_only_what_shows_on_the_screen((world, registry), *child))
}

fn is_told_for_the_screen(seen: &Seen, id: &Id) -> bool {
    told_upward(seen, id)
        .filter_map(|id| seen.written(id))
        .any(|written| are_of_the_interface(&written.parts))
}

fn is_a_seat(world: &World, id: Option<&Id>) -> bool {
    id.and_then(|id| known(world, id))
        .is_some_and(|entity| world.get::<Seating>(entity).is_some())
}

fn number_counted_by_each(id: &Id) -> Option<u64> {
    number_brought_as(id).or_else(|| number_left_as(id))
}

fn is_counted_by_each(id: &Id) -> bool {
    number_counted_by_each(id).is_some()
}

fn unused_instead_of(world: &mut World, id: &Id) -> Option<Id> {
    if number_left_as(id).is_some() {
        unused_by_a_mark(world)
    } else {
        unused(world)
    }
}

impl Likeness {
    fn of(file: Option<&String>, mark: Option<&Decal>) -> Option<Self> {
        let brought = file.map(|file| Self::Brought { file: file.clone() });

        brought.or_else(|| {
            mark.filter(|decal| decal.laid > 0).map(|decal| Self::Mark {
                picture: decal.picture.clone(),
                relief: decal.relief.clone(),
                finish: decal.finish.clone(),
            })
        })
    }
}

impl Origin {
    fn of(world: &World, entity: Entity) -> Option<Self> {
        let file = world.get::<MadeFrom>(entity).map(|from| &from.0);

        Some(Self {
            like: Likeness::of(file, world.get::<Decal>(entity))?,
            under: hangs_from(world, entity),
            at: world.get::<Place>(entity)?.at.into(),
        })
    }

    fn told(written: &Written) -> Option<Self> {
        Some(Self {
            like: Likeness::of(written.from.as_ref(), written.part::<Decal>().as_ref())?,
            under: written.parent.clone(),
            at: written.part::<Place>()?.at.into(),
        })
    }

    fn nearest<'a>(&self, among: impl Iterator<Item = (&'a Id, &'a Self)>) -> Option<Id> {
        among
            .filter(|(_, other)| other.like == self.like)
            .min_by(|(one, first), (other, second)| {
                let hangs_apart = |origin: &Self| origin.under != self.under;
                let off = |origin: &Self| origin.at.distance_squared(self.at);

                hangs_apart(first)
                    .cmp(&hangs_apart(second))
                    .then(off(first).total_cmp(&off(second)))
                    .then(number_counted_by_each(one).cmp(&number_counted_by_each(other)))
            })
            .map(|(id, _)| id.clone())
    }
}

impl<T: PartialEq> Changed<T> {
    fn is_told(&mut self, told: T, is_as_told: bool) {
        let is_said_anew = self.told_then.as_ref().is_some_and(|then| *then != told);

        self.is_settled |= is_said_anew || is_as_told;
        self.told_then = Some(told);
    }
}

fn is_changed<T>(
    all: &mut EntityHashMap<Changed<T>>,
    (entity, at): (Entity, f64),
    told: Option<T>,
    is_as_told: bool,
) {
    if is_as_told && !all.contains_key(&entity) {
        return;
    }

    let changed = all.entry(entity).or_insert(Changed {
        last_at: at,
        told_then: told,
        is_settled: false,
    });

    changed.last_at = at;
    changed.is_settled = is_as_told;
}

fn hangs_as(world: &World, entity: Entity, written: &Written) -> bool {
    let told = written.parent.as_ref().map(|above| known(world, above));
    let here = world
        .get::<ChildOf>(entity)
        .map(|above| Some(above.parent()));

    told == here
}

fn is_named_as(world: &World, entity: Entity, written: &Written) -> bool {
    world.get::<Name>(entity).map(|name| &name.0) == written.name.as_ref()
}

impl Alone {
    pub fn keeps_where_it_hangs(&self, entity: Entity) -> bool {
        self.hung
            .get(&entity)
            .is_some_and(|changed| !changed.is_settled)
    }

    pub fn keeps_its_name(&self, entity: Entity) -> bool {
        self.named
            .get(&entity)
            .is_some_and(|changed| !changed.is_settled)
    }

    pub fn hung_elsewhere(&self) -> impl Iterator<Item = Entity> + '_ {
        self.hung
            .keys()
            .copied()
            .filter(|entity| self.keeps_where_it_hangs(*entity))
    }

    pub fn is_given_as_long_from(&mut self, world: &mut World, at: f64) {
        WhatScriptsWrote::keeps_what_the_host_made(world, |made_at| {
            *made_at = at;

            true
        });

        let made = self.made.values_mut().map(|made| &mut made.last_at);
        let came = self.came.values_mut().map(|came| &mut came.at);
        let hung = self.hung.values_mut().map(|changed| &mut changed.last_at);
        let named = self.named.values_mut().map(|changed| &mut changed.last_at);

        for last_at in made
            .chain(self.gone.values_mut())
            .chain(came)
            .chain(hung)
            .chain(named)
        {
            *last_at = at;
        }
    }

    pub fn hears_what_scripts_did(
        &mut self,
        world: &mut World,
        seen: &Seen,
        at: f64,
    ) -> BTreeSet<Id> {
        let mut brought = Vec::new();

        for deed in WhatScriptsWrote::done_since_last_asked(world) {
            match deed {
                Deed::Made(entity) => brought.extend(self.made_here(world, seen, entity, at)),
                Deed::TookAway(id) => self.taken_away(seen, id, at),

                Deed::HungElsewhere(entity) => {
                    if let Some(told) = self.told_of(world, seen, entity) {
                        is_changed(
                            &mut self.hung,
                            (entity, at),
                            told.map(|written| written.parent.clone()),
                            told.is_some_and(|written| hangs_as(world, entity, written)),
                        );
                    }
                }

                Deed::Named(entity) => {
                    if let Some(told) = self.told_of(world, seen, entity) {
                        is_changed(
                            &mut self.named,
                            (entity, at),
                            told.map(|written| written.name.clone()),
                            told.is_some_and(|written| is_named_as(world, entity, written)),
                        );
                    }
                }
            }
        }

        brought
            .into_iter()
            .flat_map(|id| self.takes_the_place_of_the_hosts(world, seen, &id))
            .collect()
    }

    fn told_of<'a>(
        &self,
        world: &World,
        seen: &'a Seen,
        entity: Entity,
    ) -> Option<Option<&'a Written>> {
        let id = world.get::<Id>(entity)?;
        let told = seen.written(id);

        ((told.is_some() || self.made.contains_key(id)) && !shows_on_the_screen(world, entity))
            .then_some(told)
    }

    fn made_here(&mut self, world: &World, seen: &Seen, entity: Entity, at: f64) -> Option<Id> {
        let id = world.get::<Id>(entity)?.clone();

        if seen.written(&id).is_some() {
            self.gone.insert(id, at);

            return None;
        }

        self.made.insert(
            id.clone(),
            Made {
                entity,
                last_at: at,
                origin: Origin::of(world, entity),
                fate: Fate::Stands,
            },
        );

        is_counted_by_each(&id).then_some(id)
    }

    fn taken_away(&mut self, seen: &Seen, id: Id, at: f64) {
        if let Some(made) = self.made.get_mut(&id) {
            made.fate = Fate::TakenAway;
            made.last_at = at;
        } else if seen.written(&id).is_some() && !is_told_for_the_screen(seen, &id) {
            self.gone.insert(id, at);
        }
    }

    fn takes_the_place_of_the_hosts(
        &mut self,
        world: &mut World,
        seen: &Seen,
        mine: &Id,
    ) -> BTreeSet<Id> {
        let mut again = BTreeSet::new();

        let hosts = self
            .made
            .get(mine)
            .and_then(|made| made.origin.as_ref())
            .and_then(|origin| {
                origin.nearest(self.came.iter().map(|(id, came)| (id, &came.origin)))
            });
        let Some(hosts) = hosts else {
            return again;
        };

        self.came.remove(&hosts);

        let mut replaced = Vec::new();

        for (entity, id) in self.called_after(world, mine) {
            let Some(id) = id.moved(mine, &hosts) else {
                continue;
            };
            let Some(there) = known(world, &id) else {
                continue;
            };

            again.extend(named_from(world, there).into_iter().map(|(_, id)| id));

            if let Some(place) = world.get::<Place>(there).cloned() {
                is_put(world, entity, &place);
            }

            if id == hosts {
                hangs(
                    world,
                    entity,
                    world.get::<ChildOf>(there).map(ChildOf::parent),
                );
            }

            replaced.push(there);
        }

        for there in replaced {
            if let Ok(there) = world.get_entity_mut(there) {
                there.despawn();
            }
        }

        self.change_names(world, mine, &hosts);
        again.extend(
            self.called_after(world, &hosts)
                .into_iter()
                .map(|(_, id)| id)
                .filter(|id| seen.written(id).is_some()),
        );
        self.are_the_hosts_too(world, seen, &again);

        again
    }

    fn called_after(&self, world: &World, top: &Id) -> Vec<(Entity, Id)> {
        self.made
            .range(top..)
            .take_while(|(id, _)| id.as_str().starts_with(top.as_str()))
            .filter(|(id, made)| {
                is_of(id, top)
                    && world
                        .get_entity(made.entity)
                        .is_ok_and(|entity| entity.contains::<Id>())
            })
            .map(|(id, made)| (made.entity, id.clone()))
            .collect()
    }

    fn change_names(&mut self, world: &mut World, one: &Id, other: &Id) {
        let changed = |id: &Id| {
            if is_of(id, one) {
                id.moved(one, other)
            } else if is_of(id, other) {
                id.moved(other, one)
            } else {
                None
            }
        };

        let mut called = self.called_after(world, other);

        called.extend(self.called_after(world, one));

        for (entity, id) in called {
            if let Some(id) = changed(&id) {
                world.entity_mut(entity).insert(id);
            }
        }

        self.made = mem::take(&mut self.made)
            .into_iter()
            .map(|(id, made)| (changed(&id).unwrap_or(id), made))
            .collect();
    }

    pub fn takes_the_names_the_host_gave(
        &mut self,
        world: &mut World,
        seen: &Seen,
        changed: &BTreeSet<Id>,
        at: f64,
    ) {
        let new: Vec<&Id> = changed
            .iter()
            .filter(|id| {
                self.made.contains_key(*id)
                    || !self.gone.contains_key(*id) && known(world, id).is_none()
            })
            .collect();

        for id in &new {
            if !self.made.contains_key(*id) && seen.written(id).is_some() {
                WhatScriptsWrote::the_host_made(world, (*id).clone(), at);
            }
        }

        let mut brought: Vec<(u64, &Id, Origin)> = new
            .into_iter()
            .filter_map(|id| {
                Some((
                    number_counted_by_each(id)?,
                    id,
                    Origin::told(seen.written(id)?)?,
                ))
            })
            .collect();

        brought.sort_by_key(|(number, _, _)| *number);

        for (_, id, origin) in brought {
            let mine = origin.nearest(self.made.iter().filter_map(|(id, made)| {
                (made.fate != Fate::KeptAsTheirs && is_counted_by_each(id))
                    .then_some((id, made.origin.as_ref()?))
            }));

            match mine {
                Some(mine) if mine != *id => self.change_names(world, &mine, id),
                Some(_) => {}

                None => {
                    if self.made.contains_key(id)
                        && let Some(aside) = unused_instead_of(world, id)
                    {
                        self.change_names(world, id, &aside);
                    }

                    self.came.insert(id.clone(), Came { at, origin });
                }
            }

            self.are_the_hosts_too(world, seen, &BTreeSet::from([id.clone()]));
        }
    }

    pub fn are_the_hosts_too(&mut self, world: &World, seen: &Seen, told: &BTreeSet<Id>) {
        for id in told {
            let Some(written) = seen.written(id) else {
                self.gone.remove(id);
                self.came.remove(id);

                continue;
            };

            match self.made.remove(id) {
                Some(made) if made.fate == Fate::TakenAway => {
                    self.gone.insert(id.clone(), made.last_at);
                }

                _ if known(world, id).is_some() => {
                    self.gone.remove(id);
                }

                _ => {}
            }

            let Some(entity) = known(world, id) else {
                continue;
            };

            if let Some(hung) = self.hung.get_mut(&entity) {
                hung.is_told(written.parent.clone(), hangs_as(world, entity, written));
            }

            if let Some(named) = self.named.get_mut(&entity) {
                named.is_told(written.name.clone(), is_named_as(world, entity, written));
            }
        }
    }

    pub fn withholds(&mut self, world: &World, seen: &Seen, id: &Id) -> bool {
        if known(world, id).is_some() {
            return false;
        }

        let gone_at = told_upward(seen, id)
            .take_while(|id| known(world, id).is_none())
            .find_map(|id| self.gone.get(id).copied());

        if let Some(at) = gone_at {
            self.gone.entry(id.clone()).or_insert(at);
        }

        gone_at.is_some()
    }

    pub fn comes_back(&mut self, world: &mut World, seen: &Seen, at: f64) -> BTreeSet<Id> {
        self.came.retain(|_, came| !is_due(came.at, at));
        WhatScriptsWrote::keeps_what_the_host_made(world, |made_at| !is_due(*made_at, at));

        let mut due: BTreeSet<Id> = self
            .gone
            .iter()
            .filter(|(_, since)| is_due(**since, at))
            .map(|(id, _)| id.clone())
            .collect();

        loop {
            let waits: Vec<Id> = due
                .iter()
                .filter(|id| {
                    seen.written(id)
                        .and_then(|written| written.parent.as_ref())
                        .is_some_and(|above| {
                            known(world, above).is_none()
                                && !due.contains(above)
                                && self.gone.contains_key(above)
                        })
                })
                .cloned()
                .collect();

            if waits.is_empty() {
                break;
            }

            due.retain(|id| !waits.contains(id));
        }

        for id in &due {
            self.gone.remove(id);
        }

        due.retain(|id| seen.written(id).is_some());
        due
    }

    pub fn hangs_back(
        &mut self,
        world: &mut World,
        seen: &Seen,
        at: f64,
        led: &EntityHashSet,
    ) -> Vec<(Entity, Id)> {
        let gone = &self.gone;
        let mut back = Vec::new();

        self.hung.retain(|entity, hung| {
            let Some(id) = world.get::<Id>(*entity).cloned() else {
                return false;
            };

            if !hung.is_settled && !is_due(hung.last_at, at) {
                return true;
            }

            let Some(written) = seen.written(&id) else {
                return !is_due(hung.last_at, at);
            };
            let waits_for_what_is_gone = written
                .parent
                .as_ref()
                .is_some_and(|above| known(world, above).is_none() && gone.contains_key(above));

            if waits_for_what_is_gone {
                return true;
            }

            let is_put_right_by_the_step = led.contains(entity)
                && world.get::<Walker>(*entity).is_some()
                && (is_a_seat(world, hangs_from(world, *entity).as_ref())
                    || is_a_seat(world, written.parent.as_ref()));

            if !is_put_right_by_the_step {
                back.push((*entity, id));
            }

            false
        });

        back
    }

    pub fn is_hung_back(&mut self, entity: Entity) {
        self.hung.remove(&entity);
    }

    pub fn hangs_back_from_under(
        &mut self,
        world: &World,
        seen: &Seen,
        top: Entity,
    ) -> Vec<(Entity, Id)> {
        let below = named_from(world, top);

        let is_below = |id: &Id| below.iter().any(|(_, one)| one == id);
        let back: Vec<(Entity, Id)> = below
            .iter()
            .filter(|(entity, id)| {
                *entity != top
                    && seen
                        .written(id)
                        .is_some_and(|written| !written.parent.as_ref().is_some_and(is_below))
            })
            .cloned()
            .collect();

        for (entity, _) in &back {
            self.hung.remove(entity);
        }

        back
    }

    pub fn is_named_back(&mut self, world: &mut World, seen: &Seen, at: f64) {
        self.named.retain(|entity, named| {
            if !named.is_settled && !is_due(named.last_at, at) {
                return true;
            }

            let told = world
                .get::<Id>(*entity)
                .and_then(|id| seen.written(id))
                .map(|written| written.name.clone());

            if let (Some(told), Ok(mut entity)) = (told, world.get_entity_mut(*entity)) {
                match told {
                    Some(told) => entity.insert(Name(told)),
                    None => entity.remove::<Name>(),
                };
            }

            false
        });
    }

    fn grips_last_as_long_as_what_they_hold(&mut self, world: &World) {
        let held: Vec<(Id, f64)> = self
            .made
            .values()
            .filter_map(|made| {
                let above = world.get::<ChildOf>(made.entity)?.parent();

                world.get::<Grip>(above)?;

                Some((world.get::<Id>(above)?.clone(), made.last_at))
            })
            .collect();

        for (grip, last_at) in held {
            if let Some(made) = self.made.get_mut(&grip) {
                made.last_at = made.last_at.max(last_at);
            }
        }
    }

    pub fn is_the_hosts_to_make(
        &mut self,
        (world, registry): (&World, &Registry),
        at: f64,
    ) -> Vec<Entity> {
        let mut unmade = Vec::new();

        self.grips_last_as_long_as_what_they_hold(world);
        self.made.retain(|_, made| match made.fate {
            _ if !is_due(made.last_at, at) => true,
            Fate::TakenAway => false,
            Fate::KeptAsTheirs => world.get_entity(made.entity).is_ok(),

            Fate::Stands if holds_only_what_shows_on_the_screen((world, registry), made.entity) => {
                made.fate = Fate::KeptAsTheirs;

                true
            }

            Fate::Stands => {
                unmade.push(made.entity);

                false
            }
        });

        unmade
    }
}

pub fn hangs_below(world: &World, entity: Entity, top: Entity) -> Vec<Entity> {
    let mut between: Vec<Entity> = upward(world, entity).collect();

    match between.iter().position(|above| *above == top) {
        Some(at) => between.truncate(at),
        None => between.clear(),
    }

    between
}

pub fn hangs(world: &mut World, entity: Entity, from: Option<Entity>) {
    let from = from.filter(|from| {
        world.get_entity(*from).is_ok() && upward(world, *from).all(|above| above != entity)
    });

    if world.get_entity(entity).is_err()
        || world.get::<ChildOf>(entity).map(ChildOf::parent) == from
    {
        return;
    }

    let mut entity = world.entity_mut(entity);

    match from {
        Some(from) => entity.insert(ChildOf(from)),
        None => entity.remove::<ChildOf>(),
    };
}
