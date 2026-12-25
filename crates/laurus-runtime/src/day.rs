use std::collections::BTreeSet;

use bevy_ecs::{
    change_detection::DetectChangesMut,
    component::Component,
    system::{Query, Res},
};
use laurus_scene::{Day, Part, Sky};

use crate::{game::STEP, net::Net};

#[derive(Clone, Debug, Default, Component)]
pub struct SkySetByLanes(pub BTreeSet<String>);

pub fn day_goes_on(net: Option<Res<'_, Net>>, mut days: Query<'_, '_, &mut Day>) {
    if net.is_some_and(|net| net.is_joined()) {
        return;
    }

    for mut day in &mut days {
        let mut next = day.clone();

        next.goes_on(STEP.as_secs_f64());
        day.set_if_neq(next);
    }
}

pub fn led_sky(sky: &Sky, day: Option<&Day>, set_by_lanes: Option<&SkySetByLanes>) -> Sky {
    let mut led = sky.led_by_the_day(day);

    for field in set_by_lanes.into_iter().flat_map(|set| &set.0) {
        if let Some(value) = sky.get(field) {
            led.set(field, &value).ok();
        }
    }

    led
}

#[cfg(test)]
mod tests;
