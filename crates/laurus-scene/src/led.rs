use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, iter,
};

use bevy_ecs::{
    entity::Entity,
    hierarchy::{ChildOf, Children},
    world::{EntityWorldMut, World},
};

use crate::{
    error::{Error, Result},
    form::Form,
    id::{Id, Known},
    order::Order,
    part::{Part as _, Wrong},
    parts::Place,
    registry::{Registered, Registry},
    rewritten::{fields_that_differ, takes_a_field},
    scene::{DEEPEST, MadeFrom, Name, Scene, Unknown, Written},
    standing::{Standing, truly_standing},
    tiles::WrittenTiles,
};

pub type BeforeAndAfter = [Option<Written>; 2];

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Unled {
    WouldHangFromItself { id: Id },
    HangsElsewhere { id: Id },
    LacksWhatItHangsFrom { id: Id },
}

#[derive(Debug, Default)]
pub struct Led {
    pub placed: Vec<Entity>,
    pub unled: Vec<Unled>,
}

impl fmt::Display for Unled {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::WouldHangFromItself { id } => write!(
                formatter,
                "{id} goes on hanging in the game as it does, where it would hang from itself"
            ),

            Self::HangsElsewhere { id } => write!(
                formatter,
                "{id} stays where it is in the game, where it hangs from something else"
            ),

            Self::LacksWhatItHangsFrom { id } => write!(
                formatter,
                "What {id} hangs from is gone from the game, which goes on without the change"
            ),
        }
    }
}

impl Form {
    fn laid_in(&self, field: &str) -> Option<WrittenTiles> {
        self.grids
            .0
            .get(field)
            .cloned()
            .or_else(|| self.table.get(field)?.as_str().map(WrittenTiles::from))
    }

    fn takes_up(&mut self, before: &Self, after: &Self) {
        let laid: BTreeSet<&String> = before.grids.0.keys().chain(after.grids.0.keys()).collect();
        let is_laid_anew = |field: &&&String| {
            let [before, after] = [before, after].map(|form| form.laid_in(field.as_str()));

            !before
                .unwrap_or_default()
                .lies_as(&after.unwrap_or_default())
        };

        for field in laid.iter().filter(is_laid_anew) {
            self.table.remove(field.as_str());
            self.grids
                .0
                .insert((*field).clone(), after.laid_in(field).unwrap_or_default());
        }

        for field in fields_that_differ(&before.table, &after.table) {
            if !laid.contains(field) {
                takes_a_field(&mut self.table, &after.table, field);
                self.grids.0.remove(field);
            }
        }
    }
}

fn takes_up_a_part(
    entity: &mut EntityWorldMut<'_>,
    part: &Registered,
    [before, after]: [Option<Form>; 2],
) -> std::result::Result<(), Wrong> {
    let Some(after) = after else {
        if part.is_in(entity.as_readonly()) {
            part.take_from(entity);
        }

        return Ok(());
    };

    let becomes = match (part.form(entity.as_readonly()), before) {
        (Some(mut now), Some(before)) => {
            now.takes_up(&before, &after);
            now
        }

        _ => after,
    };

    if part.is_as_told(entity.as_readonly(), &becomes.table, Some(&becomes.grids)) {
        return Ok(());
    }

    part.put_form(entity, &becomes)
}

fn parts_that_differ<'a>(before: &'a Written, after: &'a Written) -> BTreeSet<&'a String> {
    before
        .parts
        .keys()
        .chain(after.parts.keys())
        .filter(|name| before.form(name) != after.form(name))
        .collect()
}

fn takes_up_what_is_unknown(entity: &mut EntityWorldMut<'_>, name: &str, after: &Written) {
    let mut unknown = entity.take::<Unknown>().unwrap_or(Unknown(BTreeMap::new()));

    match after.parts.get(name) {
        Some(table) => unknown.0.insert(name.to_owned(), table.clone()),
        None => unknown.0.remove(name),
    };

    if !unknown.0.is_empty() {
        entity.insert(unknown);
    }
}

fn takes_up(
    entity: &mut EntityWorldMut<'_>,
    (registry, named): (&Registry, &str),
    before: &Written,
    after: &Written,
    is_led: impl Fn(&str) -> bool,
) -> Result<()> {
    for name in parts_that_differ(before, after) {
        if !is_led(name) {
            continue;
        }

        let Some(part) = registry.part(name) else {
            takes_up_what_is_unknown(entity, name, after);

            continue;
        };

        takes_up_a_part(entity, part, [before.form(name), after.form(name)]).map_err(|source| {
            Error::Wrong {
                entity: named.to_owned(),
                part: part.name,
                source,
            }
        })?;
    }

    if before.name != after.name {
        match &after.name {
            Some(name) => entity.insert(Name(name.clone())),
            None => entity.remove::<Name>(),
        };
    }

    if before.order != after.order {
        match &after.order {
            Some(order) => entity.insert(Order(order.clone())),
            None => entity.remove::<Order>(),
        };
    }

    if before.from != after.from {
        match &after.from {
            Some(from) => entity.insert(MadeFrom(from.clone())),
            None => entity.remove::<MadeFrom>(),
        };
    }

    Ok(())
}

pub fn whole_is_led(
    entity: &mut EntityWorldMut<'_>,
    registry: &Registry,
    before: &Written,
    after: &Written,
) -> Result<()> {
    takes_up(entity, (registry, "scene"), before, after, |_| true)
}

fn known(world: &World, id: &Id) -> Option<Entity> {
    world.resource::<Known>().entity(id)
}

fn hangs_from(world: &World, entity: Entity) -> Option<Entity> {
    world.get::<ChildOf>(entity).map(ChildOf::parent)
}

fn nearest_there(world: &World, parent: &Id) -> Option<Entity> {
    known(world, parent).or_else(|| parent.around().find_map(|around| known(world, &around)))
}

fn is_to_be_there(
    world: &World,
    changes: &BTreeMap<Id, BeforeAndAfter>,
    (id, written): (&Id, &Written),
) -> bool {
    let mut made = BTreeSet::from([id]);
    let mut above = written.parent.as_ref();

    while let Some(parent) = above {
        if nearest_there(world, parent).is_some() {
            return true;
        }

        let Some([None, Some(written)]) = changes.get(parent) else {
            return false;
        };

        if !made.insert(parent) {
            return false;
        }

        above = written.parent.as_ref();
    }

    true
}

fn is_hung(world: &mut World, entity: Entity, from: Option<Entity>) {
    match from {
        Some(from) => world.entity_mut(entity).insert(ChildOf(from)),
        None => world.entity_mut(entity).remove::<ChildOf>(),
    };
}

fn is_above(world: &World, above: Entity, entity: Entity) -> bool {
    iter::successors(Some(entity), |entity| hangs_from(world, *entity)).any(|one| one == above)
}

struct Hanging {
    id: Id,
    entity: Entity,
    hung_from: Option<Entity>,
    hangs_from: Option<Entity>,
    stays_at: Option<Standing>,
}

fn stands_in_the_world(world: &World, entity: Entity) -> Standing {
    truly_standing(
        entity,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| hangs_from(world, entity),
    )
}

fn stands_as_written<'a>(id: &'a Id, of: impl Fn(&Id) -> Option<&'a Written>) -> Place {
    let places: Vec<Place> = iter::successors(Some(id), |id| of(id)?.parent.as_ref())
        .take(DEEPEST)
        .filter_map(|id| of(id)?.part())
        .collect();
    let stands = places
        .iter()
        .rev()
        .fold(Standing::default(), |under, place| under.with(place));

    Standing::default().place_of(&stands)
}

fn stays_where_it_stands(
    world: &World,
    (id, entity): (&Id, Entity),
    changes: &BTreeMap<Id, BeforeAndAfter>,
    written: &Scene,
) -> Option<Standing> {
    changes.get(id)?[0].as_ref()?;

    let before = stands_as_written(id, |id| {
        changes
            .get(id)
            .map_or_else(|| written.entities.get(id), |[before, _]| before.as_ref())
    });
    let after = stands_as_written(id, |id| written.entities.get(id));
    let stands = stands_in_the_world(world, entity);

    let is_as_before = !after.is_seen_to_differ_from(&before);
    let has_moved_in_the_world =
        before.is_seen_to_differ_from(&Standing::default().place_of(&stands));

    (is_as_before && has_moved_in_the_world).then_some(stands)
}

fn are_hung_anew(
    world: &mut World,
    changes: &BTreeMap<Id, BeforeAndAfter>,
    written: &Scene,
) -> (Vec<Unled>, BTreeSet<Id>) {
    let mut unled = Vec::new();
    let mut stay_put = BTreeSet::new();

    let anew: Vec<Hanging> = changes
        .iter()
        .filter_map(|(id, [before, after])| {
            let after = after.as_ref()?;
            let before = before.as_ref().and_then(|before| before.parent.as_ref());

            if before == after.parent.as_ref() {
                return None;
            }

            let entity = known(world, id)?;
            let from = after
                .parent
                .as_ref()
                .and_then(|parent| nearest_there(world, parent));

            if from.is_none() && after.parent.is_some() {
                unled.push(Unled::LacksWhatItHangsFrom { id: id.clone() });

                return None;
            }

            let hanging = Hanging {
                id: id.clone(),
                entity,
                hung_from: hangs_from(world, entity),
                hangs_from: from,
                stays_at: stays_where_it_stands(world, (id, entity), changes, written),
            };

            (hanging.hung_from != from).then_some(hanging)
        })
        .collect();

    for hanging in &anew {
        is_hung(world, hanging.entity, None);
    }

    for hanging in anew {
        let Hanging {
            id,
            entity,
            hung_from,
            hangs_from,
            stays_at,
        } = hanging;
        let may_hang =
            |from: Option<Entity>| from.is_none_or(|from| !is_above(world, entity, from));

        let hangs_as_said = may_hang(hangs_from);
        let from = if hangs_as_said {
            hangs_from
        } else {
            hung_from.filter(|from| may_hang(Some(*from)))
        };

        if from.is_some() {
            is_hung(world, entity, from);
        }

        if !hangs_as_said {
            unled.push(Unled::WouldHangFromItself { id });
        } else if let Some(stands) = stays_at {
            let under =
                from.map_or_else(Standing::default, |from| stands_in_the_world(world, from));

            world.entity_mut(entity).insert(under.place_of(&stands));
            stay_put.insert(id);
        }
    }

    (unled, stay_put)
}

pub fn hangs_as_written(world: &World, entity: Entity, after: &Written) -> bool {
    let from = after
        .parent
        .as_ref()
        .and_then(|parent| nearest_there(world, parent));

    hangs_from(world, entity) == from
}

fn lets_go_of_what_stays(world: &mut World, going: Entity, stays: impl Fn(&Id) -> bool) {
    let mut reached = vec![going];
    let mut left = Vec::new();

    while let Some(entity) = reached.pop() {
        for child in world.get::<Children>(entity).into_iter().flatten() {
            if world.get::<Id>(*child).is_some_and(&stays) {
                left.push(*child);
            } else {
                reached.push(*child);
            }
        }
    }

    for entity in left {
        let stands = stands_in_the_world(world, entity);

        world
            .entity_mut(entity)
            .insert(Standing::default().place_of(&stands))
            .remove::<ChildOf>();
    }
}

pub fn led(
    world: &mut World,
    registry: &Registry,
    changes: &BTreeMap<Id, BeforeAndAfter>,
    written: &Scene,
) -> Result<Led> {
    let nothing = Written::default();

    let made: Vec<(&Id, &Written)> = changes
        .iter()
        .filter_map(|(id, sides)| match sides {
            [None, Some(after)] if known(world, id).is_none() => Some((id, after)),
            _ => None,
        })
        .collect();
    let (to_make, left_out): (Vec<_>, Vec<_>) = made
        .into_iter()
        .partition(|made| is_to_be_there(world, changes, *made));

    for (id, _) in to_make {
        world.spawn((id.clone(), Standing::default()));
    }

    let mut led = Led {
        unled: left_out
            .into_iter()
            .map(|(id, _)| Unled::LacksWhatItHangsFrom { id: id.clone() })
            .collect(),
        ..Led::default()
    };

    let (unhung, stay_put) = are_hung_anew(world, changes, written);

    led.unled.extend(unhung);

    let mut went = Ok(());

    for (id, [before, after]) in changes {
        let (Some(after), Some(entity)) = (after, known(world, id)) else {
            continue;
        };
        let before = before.as_ref().unwrap_or(&nothing);

        let is_placed =
            before.parts.get(Place::NAME) != after.parts.get(Place::NAME) && !stay_put.contains(id);
        let may_be_placed = !is_placed || hangs_as_written(world, entity, after);

        let took = takes_up(
            &mut world.entity_mut(entity),
            (registry, id.as_str()),
            before,
            after,
            |part| part != Place::NAME || (is_placed && may_be_placed),
        );

        if !may_be_placed {
            led.unled.push(Unled::HangsElsewhere { id: id.clone() });
        } else if is_placed {
            led.placed.push(entity);
        }

        went = went.and(took);
    }

    for (id, sides) in changes {
        if matches!(sides, [Some(_), None])
            && let Some(entity) = known(world, id)
        {
            lets_go_of_what_stays(world, entity, |id| written.entities.contains_key(id));
            world.despawn(entity);
        }
    }

    went.map(|()| led)
}

#[cfg(test)]
mod tests;
