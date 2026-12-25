use std::collections::BTreeMap;

use bevy_ecs::{
    entity::Entity,
    query::With,
    resource::Resource,
    world::{Mut, World},
};
use glam::DVec3;
use laurus_navigation::{Grip, Hanging};
use laurus_physics::{
    METRES_UNDER_ITS_END_ONE_STOPS, Plane, Walker, hands_on_a_rope, reach_to_a_rope,
};
use laurus_scene::Clock;

use super::agents::Navigates;
use crate::cables::{hangs_to_be_climbed, ropes_to_climb};

const MOST_LOOKED_AT_IN_A_STEP: usize = 4;
const STEPS_IT_HANGS_FROM_ONE_PLACE: u64 = 30;
const METRES_IT_MAY_CREEP: f64 = 0.05;

#[derive(Clone, Copy, Debug)]
struct Rest {
    hanging: Hanging,
    since: u64,
}

#[derive(Debug, Default, Resource)]
pub struct RestingRopes {
    of: BTreeMap<Entity, Rest>,
    looked_at: usize,
    step: u64,
}

pub(super) fn grip_of([radius, height]: [f64; 2]) -> Grip {
    let walker = Walker {
        width: 2.0 * radius as f32,
        height: height as f32,
        ..Walker::default()
    };

    Grip {
        hands: hands_on_a_rope(&walker, DVec3::ZERO, DVec3::ZERO, true).y,
        reach: reach_to_a_rope(&walker),
        under_its_end: METRES_UNDER_ITS_END_ONE_STOPS,
    }
}

impl RestingRopes {
    pub(super) fn now(&self) -> BTreeMap<u64, Hanging> {
        self.of
            .iter()
            .filter(|(_, rest)| self.step >= rest.since + STEPS_IT_HANGS_FROM_ONE_PLACE)
            .map(|(rope, rest)| (rope.to_bits(), rest.hanging))
            .collect()
    }

    fn is_seen_to_hang(&mut self, rope: Entity, hanging: Option<Hanging>) {
        let Some(hanging) = hanging else {
            self.of.remove(&rope);

            return;
        };
        let is_as_it_was = self.of.get(&rope).is_some_and(|rest| {
            rest.hanging.from.distance(hanging.from) <= METRES_IT_MAY_CREEP
                && (rest.hanging.metres - hanging.metres).abs() <= METRES_IT_MAY_CREEP
        });

        if !is_as_it_was {
            let since = self.step;

            self.of.insert(rope, Rest { hanging, since });
        }
    }
}

pub fn ropes_at_rest_are_known(world: &mut World) {
    let is_led = |world: &mut World| {
        world
            .query_filtered::<(), With<Navigates>>()
            .iter(world)
            .next()
            .is_some()
    };

    let mut climbed = if Plane::of_the_world(world).is_none() && is_led(world) {
        ropes_to_climb(world)
    } else {
        Vec::new()
    };

    climbed.sort_unstable();

    if climbed.is_empty() && world.resource::<RestingRopes>().of.is_empty() {
        return;
    }

    let step = world.resource::<Clock>().steps;

    world.resource_scope(|world, mut resting: Mut<'_, RestingRopes>| {
        resting.step = step;
        resting
            .of
            .retain(|rope, _| climbed.binary_search(rope).is_ok());

        let looks = climbed.len().min(MOST_LOOKED_AT_IN_A_STEP);

        for look in 0..looks {
            let rope = climbed[(resting.looked_at + look) % climbed.len()];
            let hanging = hangs_to_be_climbed(world, rope);

            resting.is_seen_to_hang(rope, hanging);
        }

        resting.looked_at = (resting.looked_at + looks) % climbed.len().max(1);
    });
}
