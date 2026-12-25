use bevy_ecs::{entity::Entity, world::World};
use laurus_physics::Weighing;
use laurus_scene::{EvenAtRest, Id, Known};
use toml::{Table, Value};

const MOST_THAT_PRESS_ON_ONE: usize = 4096;
const HEAVIEST: f64 = 1e12;

pub fn taken(world: &mut World) -> Vec<(Entity, Vec<(Entity, f64)>)> {
    let mut weighed = world.query_filtered::<(Entity, &Weighing), EvenAtRest>();

    weighed
        .iter(world)
        .map(|(entity, weighing)| (entity, weighing.kept().collect()))
        .collect()
}

pub fn written(pressed: &[(Entity, f64)], names: &dyn Fn(Entity) -> Option<Id>) -> Value {
    let by: Table = pressed
        .iter()
        .filter_map(|(source, kilograms)| {
            Some((names(*source)?.to_string(), Value::Float(*kilograms)))
        })
        .collect();

    Value::Table(by)
}

pub fn read(value: &Value, known: &Known) -> Option<Weighing> {
    let by = value
        .as_table()
        .filter(|by| by.len() <= MOST_THAT_PRESS_ON_ONE)?;

    let pressed = by.iter().filter_map(|(id, kilograms)| {
        let kilograms = kilograms
            .as_float()
            .filter(|kilograms| (0.0..=HEAVIEST).contains(kilograms))?;

        Some((known.entity(&Id::new(id)?)?, kilograms))
    });

    Some(Weighing::resumed(pressed))
}

#[cfg(test)]
mod tests {
    use laurus_scene::Known;
    use toml::Table;

    use super::read;

    #[test]
    fn what_was_weighed_is_read_and_what_cannot_be_is_left_out() {
        let known = Known::default();
        let by_who_is_gone: Table = "crate = 4.0".parse().expect("toml");
        let broken: Table = "crate = nan".parse().expect("toml");

        assert!(read(&by_who_is_gone.into(), &known).is_some());
        assert!(read(&broken.into(), &known).is_some_and(|read| read.kilograms() == 0.0));
        assert!(read(&4.into(), &known).is_none());
    }
}
