use std::{mem, time::Duration};

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashMap},
    resource::Resource,
    world::World,
};
use laurus_asset::Gone;
use laurus_scene::{Clock, Place};

use super::{
    gone_along,
    parts::Motion,
    posture::{Posture, SECONDS_AN_END_IS_MISSED_BY_IN_ROUNDING},
    turned_about_the_upright,
};
use crate::game::STEP;

#[derive(Clone, Copy, Debug, Component)]
pub struct LedByAnAct;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SetAt {
    pub steps: u64,
    pub ago: f64,
}

#[derive(Default, Resource)]
pub struct Latecomers(pub EntityHashMap<SetAt>);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Acted<'a> {
    pub clip: &'a str,
    pub from: f32,
    pub pace: f32,
    pub loops: bool,
    pub for_seconds: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct HasActed {
    pub seconds: f32,
    pub has_ended: bool,
    pub has_carried: bool,
    pub gone: Gone,
}

pub(super) fn how_late_each_is(world: &mut World) -> EntityHashMap<Duration> {
    let Some(mut late) = world.get_resource_mut::<Latecomers>() else {
        return EntityHashMap::default();
    };
    let late = mem::take(&mut late.0);
    let clock = world.resource::<Clock>();

    let steps_since = |steps: u64| clock.steps.saturating_sub(steps + 1) as f64;

    late.into_iter()
        .map(|(of, set)| {
            let steps = steps_since(set.steps) + f64::from(clock.share_of_a_step);

            (of, STEP.mul_f64(steps) + Duration::from_secs_f64(set.ago))
        })
        .collect()
}

pub fn carried(place: &Place, gone: Gone) -> Place {
    let along = gone_along(place, gone.along);

    if gone.turned == 0.0 {
        along
    } else {
        turned_about_the_upright(&along, gone.turned)
    }
}

fn whole_rounds(seconds: f32, lasts: f32, is_backwards: bool) -> f32 {
    if is_backwards {
        ((seconds - SECONDS_AN_END_IS_MISSED_BY_IN_ROUNDING) / lasts).ceil() - 1.0
    } else {
        ((seconds + SECONDS_AN_END_IS_MISSED_BY_IN_ROUNDING) / lasts).floor()
    }
}

pub fn has_acted(world: &World, of: Entity, acted: &Acted<'_>) -> Option<HasActed> {
    let motion = world.get::<Motion>(of)?;
    let rig = world.get::<Posture>(of)?.moves();

    let clip = rig.clip_named(acted.clip)?;
    let lasts = rig.clips[clip].seconds;
    let begins_at_its_end = acted.pace < 0.0 && acted.from == 0.0;

    let from = if begins_at_its_end { lasts } else { acted.from };
    let to = from + (f64::from(acted.pace) * acted.for_seconds) as f32;

    let rounds = |seconds: f32| {
        if acted.loops && lasts > 0.0 {
            whole_rounds(seconds, lasts, acted.pace < 0.0)
        } else {
            0.0
        }
    };
    let within = |seconds: f32| (seconds - rounds(seconds) * lasts).clamp(0.0, lasts);

    let has_ended =
        !acted.loops && ((acted.pace > 0.0 && to >= lasts) || (acted.pace < 0.0 && to <= 0.0));
    let joint = rig.joint_named(&motion.carries);

    let gone = |joint: usize, seconds: f32| {
        let gone = |seconds: f32| rig.has_gone(joint, clip, seconds).unwrap_or_default();

        gone(lasts)
            .rounds(rounds(seconds) as i32)
            .then(gone(within(seconds)))
    };

    Some(HasActed {
        seconds: within(to),
        has_ended,
        has_carried: joint.is_some(),
        gone: joint.map_or_else(Gone::default, |joint| {
            gone(joint, from).back().then(gone(joint, to))
        }),
    })
}
