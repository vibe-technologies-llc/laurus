use bevy_ecs::{entity::Entity, world::World};
use glam::DVec3;
use laurus_core::sea::SeaNow;
use laurus_scene::Kind;

use crate::{hanging::Hanging, physics::Physics, swells::sea_now, underway::waters_at};

const RISES: &str = "rises";
const FALLS: &str = "falls";
const FALLS_BELOW_BY: f64 = 2e-3;

laurus_scene::part! {
    "gauge" => Gauge says "Tells its script and those above it as any water rises over the place of its entity and as it falls below." {
        rises: String = RISES.to_owned(), Kind::Text, "What is told as water rises over it; nothing tells nobody.";
        falls: String = FALLS.to_owned(), Kind::Text, "What is told as the water over it falls below; nothing tells nobody.";
        is_under: bool = false, Kind::Flag, "Whether it is under water now.";
    },
    shown: {
        "" [
            rises as "Tells as it rises",
            falls as "Tells as it falls",
        ]
        "Now" folded [
            is_under as "Is under water",
        ]
    }
}

fn metres_over(world: &World, sea: &SeaNow, at: DVec3) -> Option<f64> {
    let physics = world.get_resource::<Physics>()?;
    let flows = waters_at(world, physics, sea, at);

    flows
        .iter()
        .filter(|flow| flow.is_water())
        .filter_map(|flow| flow.stands_over(&flows, at))
        .max_by(f64::total_cmp)
}

pub fn water_over(world: &World, at: DVec3) -> Option<f64> {
    metres_over(world, &sea_now(world), at)
}

pub fn gauges_crossed(world: &mut World) -> Vec<(Entity, bool)> {
    let mut gauges = world.query::<(Entity, &Gauge)>();

    let mut gauges: Vec<(Entity, bool)> = gauges
        .iter(world)
        .map(|(entity, gauge)| (entity, gauge.is_under))
        .collect();

    if gauges.is_empty() {
        return gauges;
    }

    let sea = sea_now(world);

    gauges.sort_unstable();
    gauges.retain_mut(|(entity, is_under)| {
        let at = Hanging::standing(world, *entity).at;
        let at = if *is_under {
            at - DVec3::Y * FALLS_BELOW_BY
        } else {
            at
        };
        let was_under = *is_under;

        *is_under = metres_over(world, &sea, at).is_some();
        *is_under != was_under
    });

    for (entity, is_under) in &gauges {
        if let Some(mut gauge) = world.get_mut::<Gauge>(*entity) {
            gauge.is_under = *is_under;
        }
    }

    gauges
}
