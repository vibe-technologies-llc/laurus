use bevy_ecs::{
    component::Component,
    entity::Entity,
    schedule::{IntoScheduleConfigs as _, ScheduleConfigs},
    system::ScheduleSystem,
    world::World,
};
use laurus_physics::{
    Basin, Basins, Gauge, Opening, basins_are_sounded, gauges_crossed, water_over, water_runs,
};
use laurus_scene::Part;
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};

use crate::{
    jolts::where_it_truly_stands, ragdolls::is_told_from_elsewhere, systems::Tells as _,
    verbs::tells_it_and_all_above,
};

pub fn water_goes_on() -> ScheduleConfigs<ScheduleSystem> {
    (
        who_is_told_of_the_water.told(),
        basins_are_sounded.told(),
        water_runs.told(),
        gauges_tell.told(),
    )
        .chain()
}

fn who_is_told_of_the_water(world: &mut World) {
    let is_told = is_told_from_elsewhere(world);

    world.resource_mut::<Basins>().are_told_of(is_told);
}

fn gauges_tell(world: &mut World) {
    if is_told_from_elsewhere(world) {
        return;
    }

    for (gauge, is_under) in gauges_crossed(world) {
        let tells = world.get::<Gauge>(gauge).map(|gauge| {
            if is_under {
                gauge.rises.clone()
            } else {
                gauge.falls.clone()
            }
        });

        tells_it_and_all_above(world, gauge, &tells.unwrap_or_default());
    }
}

fn one_with<T: Component + Part>(world: &World, call: &Call<'_>) -> Result<Entity, Refusal> {
    let entity = call.entity(0)?;
    let found = world.get_entity(entity).map_err(|_| Refusal::Gone)?;

    if found.contains::<T>() {
        Ok(entity)
    } else {
        Err(Refusal::Without { part: T::NAME })
    }
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "water_level",
        takes: &[("basin", Takes::Entity)],
        gives: Gives::OrNothing(&Gives::Number),
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "The height in the world at which the water of a basin stands, or nothing where it is dry; how much there is of it is its part's `holds`, to be read and set.",
        example: "try {\n    let level = water_level(find(\"cellar\"));\n} catch (refused) {\n    print(refused);\n}",
        does: |world, call| {
            let basin = one_with::<Basin>(world, call)?;
            let level = world
                .resource::<Basins>()
                .of(basin)
                .filter(|room| !room.is_dry())
                .map(|room| room.level());

            Ok(level.map_or(Said::Nothing, Said::Number))
        },
    },
    Verb {
        name: "water_over",
        takes: &[("at", Takes::VectorOrEntity)],
        gives: Gives::OrNothing(&Gives::Number),
        refuses: &[Refuses::Gone],
        says: "How many metres of water stand over a place or an entity, of a basin, a sea or a river, whichever is the highest, or nothing where it is in the air: whether a flame, a mind or a machine is under water.",
        example: "if water_over(find(\"lamp\")) != () {\n    print(\"the lamp is under water\");\n}",
        does: |world, call| {
            let at = match call.said(0) {
                Said::Vector(at) => Some(*at).filter(|at| at.is_finite()),
                _ => Some(where_it_truly_stands(world, call.entity(0)?)?),
            }
            .ok_or_else(|| call.refusal(0, Takes::VectorOrEntity))?;

            Ok(water_over(world, at).map_or(Said::Nothing, Said::Number))
        },
    },
    Verb {
        name: "water_through",
        takes: &[("opening", Takes::Entity)],
        gives: Gives::Number,
        refuses: &[Refuses::Gone, Refuses::Without],
        says: "How many cubic metres of water a second run through an opening now, out of what it opens from, below nothing where they run back into it, and 0 where none do.",
        example: "try {\n    let runs = water_through(find(\"door\"));\n} catch (refused) {\n    print(refused);\n}",
        does: |world, call| {
            let opening = one_with::<Opening>(world, call)?;
            let runs = world
                .resource::<Basins>()
                .runs_through(opening)
                .map_or(0.0, |ran| ran.cubic_metres_a_second);

            Ok(Said::Number(runs))
        },
    },
];

#[cfg(test)]
pub mod tests;
