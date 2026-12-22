use std::collections::BTreeSet;

use bevy_ecs::{entity::Entity, resource::Resource, world::World};
use laurus_input::Player;
use laurus_physics::{Driving, Hands, Vehicle};

use crate::{
    driving::{
        METRES_A_SEAT_IS_REACHED_FROM, nearest_free_seat, seat_of, sits_down, stands_up,
        vehicle_above, vehicle_driven_by,
    },
    net::{
        input::{Does, Gets, Stepped},
        leading::{Led, StepsOfEach, person_of, walks_by_themselves},
    },
};

const METRES_A_SEAT_MAY_HAVE_GONE_ON_BY: f64 = 1.5;
const METRES_A_SECOND_IT_IS_SAFE_TO_STAND_UP_AT: f32 = 0.5;

#[derive(Debug, Default, Resource)]
pub struct LeftSitting(BTreeSet<Player>);

fn gets_in_or_out(world: &mut World, person: Entity, gets: Gets) {
    match gets {
        Gets::In if walks_by_themselves(world, person) => {
            let reach = METRES_A_SEAT_IS_REACHED_FROM + METRES_A_SEAT_MAY_HAVE_GONE_ON_BY;

            if let Some(seat) = nearest_free_seat(world, person, reach) {
                sits_down(world, person, seat);
            }
        }

        Gets::In => {}

        Gets::Out => {
            stands_up(world, person);
        }
    }
}

fn is_driven_by(world: &mut World, person: Entity, steps: &[Stepped]) {
    let Some(vehicle) = vehicle_driven_by(world, person) else {
        return;
    };
    let Some(last) = steps.last() else {
        return;
    };

    let pulled = |step: &Stepped| match step.does {
        Does::Drives(levers) => levers.hands(),
        Does::Nothing | Does::Walks(_) | Does::Flies(_) => Hands::default(),
    };
    let hands = Hands {
        shifts: steps.iter().map(|step| pulled(step).shifts).sum(),
        ..pulled(last)
    };

    let mut vehicle = world.entity_mut(vehicle);

    let shifted_by = vehicle.get::<Vehicle>().cloned();

    if let Some(mut driving) = vehicle.get_mut::<Driving>() {
        driving.is_handled(&hands, shifted_by.as_ref());
    }
}

fn is_brought_to_rest_and_left(world: &mut World, person: Entity) -> bool {
    let Some(vehicle) = seat_of(world, person).and_then(|seat| vehicle_above(world, seat)) else {
        stands_up(world, person);

        return true;
    };

    let drives = vehicle_driven_by(world, person).is_some();

    let Some(mut driving) = world.get_mut::<Driving>(vehicle) else {
        stands_up(world, person);

        return true;
    };

    if drives {
        driving.is_brought_to_rest();
    }

    let is_slow = driving.speed.abs() < METRES_A_SECOND_IT_IS_SAFE_TO_STAND_UP_AT;

    if is_slow {
        stands_up(world, person);
    }

    is_slow
}

pub fn who_is_left_is_set_down(world: &mut World, player: Player) {
    let is_seated = person_of(world, player).is_some_and(|person| seat_of(world, person).is_some());

    if is_seated && world.resource::<Led>().own.is_none() {
        world.resource_mut::<LeftSitting>().0.insert(player);
    }
}

fn who_was_left_is_brought_to_rest(world: &mut World, steps: &StepsOfEach) {
    let left = world.resource::<LeftSitting>().0.clone();

    for player in left {
        let is_back = steps.iter().any(|(plays, _)| *plays == player);
        let is_done = is_back
            || person_of(world, player)
                .is_none_or(|person| is_brought_to_rest_and_left(world, person));

        if is_done {
            world.resource_mut::<LeftSitting>().0.remove(&player);
        }
    }
}

pub fn who_joined_rides(world: &mut World) {
    if world.resource::<Led>().own.is_some() {
        return;
    }

    let steps = std::mem::take(&mut world.resource_mut::<Led>().steps);

    for (player, steps) in &steps {
        let Some(person) = person_of(world, *player) else {
            continue;
        };

        for gets in steps.iter().filter_map(|step| step.gets) {
            gets_in_or_out(world, person, gets);
        }

        is_driven_by(world, person, steps);
    }

    who_was_left_is_brought_to_rest(world, &steps);
    world.resource_mut::<Led>().steps = steps;
}
