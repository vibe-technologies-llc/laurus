use std::collections::{BTreeMap, BTreeSet};

use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use laurus_physics::{Blow, Body, Moving};
use laurus_scene::EvenAtRest;

use super::{
    AboutToBreak, Due,
    through::{Through, joules_of},
    waiting::Felt,
};

#[derive(Default)]
pub struct GivenBack {
    given: BTreeMap<Entity, Given>,
    broke: BTreeSet<Entity>,
    pieces_that_broke: BTreeSet<Entity>,
}

#[derive(Default)]
struct Given {
    lost: DVec3,
    gets_back: DVec3,
    joules_taken: f64,
}

impl Given {
    fn goes_on_from(&self, velocity: DVec3) -> DVec3 {
        let fastest = velocity.length().max((velocity + self.lost).length());

        (velocity + self.gets_back).clamp_length_max(fastest)
    }
}

impl GivenBack {
    pub fn is_given(&mut self, felt: &Felt, through: &Through) {
        for striker in &felt.strikers {
            let lost = striker.impulse / striker.kilograms;
            let gets_back = lost * through.given_back;

            let had = joules_of(striker, striker.came_at());
            let has = joules_of(striker, striker.velocity + gets_back);
            let given = self.given.entry(striker.entity).or_default();

            given.lost += lost;
            given.gets_back += gets_back;
            given.joules_taken += (had - has).max(0.0);
        }
    }

    pub fn broke(&mut self, what: Entity, is_a_loose_piece: bool) {
        self.broke.insert(what);

        if is_a_loose_piece {
            self.pieces_that_broke.insert(what);
        }
    }

    pub fn has_had_its_share(&self, piece: Entity, felt: Felt, kilograms: f64) -> (Felt, f64) {
        let handed_on: f64 = felt
            .strikers
            .iter()
            .map(|striker| (-striker.joules_lost()).max(0.0))
            .sum();

        let Some(given) = self.given.get(&piece) else {
            return (felt, handed_on);
        };
        let felt = Felt {
            blow: Blow {
                impulse: felt.blow.impulse + given.gets_back * kilograms,
                ..felt.blow
            },
            ..felt
        };

        (felt, handed_on + given.joules_taken)
    }

    pub fn forgets_who_broke(&self, due: &mut Due) {
        let broke = if due.is_a_loose_piece {
            &self.broke
        } else {
            &self.pieces_that_broke
        };

        if let Some(felt) = &mut due.felt {
            felt.forgets(broke);
        }
    }

    pub fn waits_without_who_broke(&self, world: &mut World) {
        if self.pieces_that_broke.is_empty() {
            return;
        }

        let mut waiting = world.query_filtered::<&mut AboutToBreak, EvenAtRest>();

        for mut waiting in waiting.iter_mut(world) {
            waiting.forgets(&self.pieces_that_broke);
        }
    }

    pub fn goes_on(self, world: &mut World) {
        for (striker, given) in self.given {
            let is_loose = world
                .get::<Body>(striker)
                .is_some_and(|body| !body.is_led());

            if let Some(mut moving) = world.get_mut::<Moving>(striker).filter(|_| is_loose) {
                moving.velocity = given.goes_on_from(moving.velocity.as_dvec3()).as_vec3();
            }
        }
    }
}
