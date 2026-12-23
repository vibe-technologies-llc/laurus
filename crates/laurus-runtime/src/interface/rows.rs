use bevy_ecs::{entity::Entity, world::World};
use laurus_core::{Read, ReadId, Reading};
use laurus_interface::{Interface, Words};

pub fn holds_as_many(
    world: &mut World,
    held: &mut Vec<Entity>,
    wanted: usize,
    another: impl Fn(&mut World, usize) -> Entity,
) {
    for one in held.drain(wanted.min(held.len())..) {
        world.despawn(one);
    }

    for index in held.len()..wanted {
        held.push(another(world, index));
    }
}

pub fn says(world: &mut World, of: Entity, words: Words) {
    if world.get::<Words>(of) != Some(&words) {
        world.entity_mut(of).insert(words);
    }
}

pub fn is_one_told_beside(reading: &mut Reading, world: &World, one: Entity, apart_by: u64) {
    let told = world.resource::<Interface>().reads(world, String::new());

    if let Some(one) = told
        .parts
        .into_iter()
        .find(|part| part.id.0 == one.to_bits())
    {
        let id = ReadId(one.id.0 ^ apart_by);

        reading.tops.push(id);
        reading.parts.push(Read { id, ..one });
    }
}

pub fn is_told_beside(reading: &mut Reading, world: &World, apart_by: u64) {
    let apart = |id: &mut ReadId| id.0 ^= apart_by;

    let mut beside = world.resource::<Interface>().reads(world, String::new());

    for part in &mut beside.parts {
        apart(&mut part.id);
        part.holds.iter_mut().for_each(apart);
    }

    beside.tops.iter_mut().for_each(apart);
    reading.parts.extend(beside.parts);
    reading.tops.extend(beside.tops);

    if let Some(mut stands_on) = beside.stands_on {
        apart(&mut stands_on);
        reading.stands_on = Some(stands_on);
    }
}
