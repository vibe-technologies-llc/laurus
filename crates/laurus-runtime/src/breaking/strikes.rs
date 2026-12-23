use std::iter;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use glam::DVec3;
use laurus_physics::{Pressed, Shard, weighs};
use laurus_scene::Id;
use laurus_script::{Hook, Said, Telling, Told, script_answers};

use super::Due;

const MOST_STRIKES_TOLD_IN_A_STEP: usize = 16;
const STRIKES: &str = "strikes";
const STRUCK: &str = "struck";

pub struct Strikes {
    thing: Entity,
    number: u32,
    other: Option<Entity>,
    at: DVec3,
    hard: f64,
    kilograms: f64,
    hear_of_it: Vec<(Entity, &'static str)>,
}

fn who_hears(
    world: &World,
    from: Entity,
    what: &'static str,
) -> impl Iterator<Item = (Entity, &'static str)> {
    iter::successors(Some(from), |entity| {
        world.get::<ChildOf>(*entity).map(ChildOf::parent)
    })
    .filter(|entity| script_answers(world, *entity, Hook::Told))
    .map(move |entity| (entity, what))
}

impl Strikes {
    pub fn of(world: &World, piece: &Due, pressed: &Pressed) -> Option<Self> {
        let other = pressed.hardest_by.map(|other| {
            world
                .get::<Shard>(other)
                .and_then(|_| world.get::<ChildOf>(other))
                .map_or(other, ChildOf::parent)
        });

        let hear_of_it: Vec<(Entity, &'static str)> = who_hears(world, piece.whole, STRIKES)
            .chain(
                other
                    .into_iter()
                    .flat_map(|other| who_hears(world, other, STRUCK)),
            )
            .collect();

        (!hear_of_it.is_empty()).then(|| Self {
            thing: piece.whole,
            number: piece.number,
            other,
            at: pressed.blow.at,
            hard: pressed.blow.impulse.length(),
            kilograms: weighs(world, piece.struck_at).unwrap_or_default(),
            hear_of_it,
        })
    }

    fn said(&self) -> Said {
        Said::Table(
            [
                ("thing", Said::Entity(self.thing)),
                ("other", self.other.map_or(Said::Nothing, Said::Entity)),
                ("at", Said::Vector(self.at)),
                ("hard", Said::Number(self.hard)),
                ("kilograms", Said::Number(self.kilograms)),
            ]
            .map(|(name, said)| (name.to_owned(), said))
            .into(),
        )
    }
}

pub fn are_told(world: &mut World, mut strikes: Vec<Strikes>) {
    if strikes.is_empty() {
        return;
    }

    strikes.sort_by_cached_key(|strikes| {
        (
            world.get::<Id>(strikes.thing).cloned(),
            strikes.thing,
            strikes.number,
        )
    });
    strikes.sort_by(|one, other| other.hard.total_cmp(&one.hard));
    strikes.truncate(MOST_STRIKES_TOLD_IN_A_STEP);

    let telling: Vec<Telling> = strikes
        .iter()
        .flat_map(|strikes| {
            strikes.hear_of_it.iter().map(|(to, what)| Telling {
                to: *to,
                what: (*what).to_owned(),
                with_it: strikes.said(),
            })
        })
        .collect();

    world.resource_mut::<Told>().0.extend(telling);
}
