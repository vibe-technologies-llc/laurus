use std::{mem, time::Duration};

use bevy_ecs::{
    change_detection::DetectChangesMut,
    entity::Entity,
    hierarchy::{ChildOf, Children},
    world::World,
};
use laurus_scene::Clock;
use rayon::prelude::*;

use super::{
    BelowParts, Gait, Landing, Latecomers, Mark, Motion, Over, Posture, Repertoire, Rigs, Space,
    State, Value, Way, below_each, how_it_walks, marks_of_its_clips,
    matched::{Paced, Strides},
    posture::{Foreseen, Looks, SECONDS_THAT_ARE_ROUNDING},
    wears_what_it_is_asked_for, whose_gaits,
};
use crate::game::STEP;

const FEWEST_LOOKED_AT_TOGETHER: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Due {
    AlreadyOpen,
    WithinTheStep,
}

fn parts_below(world: &World, whose: Entity) -> impl Iterator<Item = BelowParts<'_>> {
    let children = world.get::<Children>(whose);

    children
        .into_iter()
        .flat_map(|children| children.iter())
        .filter_map(|child| {
            let child = world.get_entity(*child).ok()?;

            Some((
                child.get::<ChildOf>()?,
                child.get::<Gait>(),
                child.get::<Space>(),
                child.get::<Repertoire>(),
                child.get::<State>(),
                child.get::<Way>(),
                child.get::<Value>().map(|value| (child.id(), value)),
                child.get::<Mark>(),
                child.get::<Landing>(),
            ))
        })
}

fn whose(world: &World, entity: Entity) -> Entity {
    whose_gaits(
        entity,
        world.get::<ChildOf>(entity),
        world.get::<Over>(entity).is_some(),
    )
}

#[derive(Clone, Debug)]
struct Going {
    to: f64,
    passed: Duration,
    ahead: f64,
    looks: Looks,
    foreseen: Option<Foreseen>,
}

fn goes(world: &mut World, entity: Entity, motion: &Motion, going: &Going) -> Option<Motion> {
    let whose = whose(world, entity);
    let mut posture = world
        .get_mut::<Posture>(entity)
        .map(|mut posture| mem::take(&mut *posture.bypass_change_detection()))?;

    let foreseen = going.foreseen.as_ref();
    let walked = foreseen.map_or_else(|| how_it_walks(world, whose), |foreseen| foreseen.walked);
    let steered = foreseen.map_or([motion.along, motion.across], |foreseen| foreseen.steered);
    let walked = walked.map(|walked| (whose, walked)).into_iter().collect();
    let mut below = below_each(parts_below(world, whose), &walked)
        .remove(&whose)
        .unwrap_or_default();

    if let Some(foreseen) = foreseen {
        for (of, value) in &mut below.values {
            if let Some((_, before)) = foreseen.values.iter().find(|(before, _)| before == of) {
                *value = before;
            }
        }
    }

    let of_its_clips = marks_of_its_clips(world.resource::<Rigs>(), &posture, Some(motion));

    let below = below.with_marks(of_its_clips);

    let (gone, strides) = world
        .get::<Strides>(whose)
        .map_or(&[][..], Strides::so_far)
        .split_at_checked(posture.strides_gone())
        .unwrap_or_default();

    let paced = Paced {
        strides,
        stride_before: gone.last(),
        each: STEP.as_secs_f32(),
        ahead: going.ahead as f32 * STEP.as_secs_f32(),
        shown_at: Some(going.to),
    };

    let (moved, fired) =
        posture.goes_to_a_step(motion, steered, going.passed, going.looks, &below, paced);

    if let Some(mut there) = world.get_mut::<Posture>(entity) {
        *there.bypass_change_detection() = posture;
    }

    for fired in fired {
        if let Some(mut value) = world.get_mut::<Value>(fired) {
            value.set = false;
        }
    }

    Some(moved)
}

fn is_moved_to(world: &mut World, entity: Entity, moved: Option<Motion>) {
    if let Some(moved) = moved
        && let Some(mut motion) = world.get_mut::<Motion>(entity)
    {
        motion.set_if_neq(moved);
    }
}

fn goes_to(world: &mut World, entity: Entity, (to, ahead): (f64, f64), foreseen: Option<Foreseen>) {
    let there = world
        .get::<Posture>(entity)
        .zip(world.get::<Motion>(entity).cloned());
    let Some((posture, motion)) = there.filter(|(posture, motion)| posture.is_led_through(motion))
    else {
        return;
    };

    let going = Going {
        to,
        ahead,
        passed: posture.until(to) + rounding_of(foreseen.as_ref()),
        looks: if foreseen.is_some() {
            Looks::AtWhatEndsAlone
        } else {
            Looks::AsAStepEnds
        },
        foreseen,
    };

    let moved = goes(world, entity, &motion, &going);

    is_moved_to(world, entity, moved);
}

fn rounding_of(foreseen: Option<&Foreseen>) -> Duration {
    foreseen.map_or(Duration::ZERO, |_| {
        Duration::from_secs_f32(SECONDS_THAT_ARE_ROUNDING)
    })
}

fn is_followed_by_another(world: &mut World, entity: Entity, to: f64) {
    let there = world
        .get::<Posture>(entity)
        .zip(world.get::<Motion>(entity).cloned());
    let Some((posture, motion)) = there else {
        return;
    };

    let going = Going {
        to,
        ahead: 0.0,
        passed: posture.until(to),
        looks: Looks::AsItBegins,
        foreseen: None,
    };

    let moved = goes(world, entity, &motion, &going);

    is_moved_to(world, entity, moved);
}

fn is_sent(world: &mut World, entity: Entity, (to, ahead): (f64, f64), foreseen: Option<Foreseen>) {
    let there = world
        .get::<Posture>(entity)
        .zip(world.get::<Motion>(entity).cloned());
    let Some((posture, asked)) = there else {
        return;
    };

    let was = posture.obeyed().clone();
    let until_it_is_sent = Going {
        to,
        ahead,
        passed: posture.until(to) + rounding_of(foreseen.as_ref()),
        looks: posture.looks_as_it_is_sent(&was),
        foreseen,
    };

    let Some(led) = goes(world, entity, &was, &until_it_is_sent) else {
        return;
    };

    let asked = Motion {
        seconds: if asked.seconds.total_cmp(&was.seconds).is_eq() {
            led.seconds
        } else {
            asked.seconds
        },
        state: if asked.state == was.state {
            led.state
        } else {
            asked.state
        },
        ..asked
    };

    wears_what_it_is_asked_for(world, entity, &asked);

    let Some(posture) = world.get::<Posture>(entity) else {
        return;
    };
    let as_it_is_sent = Going {
        to,
        ahead: 0.0,
        passed: Duration::ZERO,
        looks: posture.looks_as_it_is_sent(&asked),
        foreseen: None,
    };

    let moved = goes(world, entity, &asked, &as_it_is_sent);

    is_moved_to(world, entity, moved);
}

fn who_is_sent_elsewhere(world: &mut World) -> Vec<Entity> {
    let mut moving = world.query::<(Entity, &Motion, &Posture)>();
    let late = world.get_resource::<Latecomers>();

    moving
        .iter(world)
        .filter(|(entity, motion, posture)| {
            posture.is_sent_elsewhere(motion)
                && late.is_none_or(|late| !late.0.contains_key(entity))
        })
        .map(|(entity, ..)| entity)
        .collect()
}

fn who_is_followed_by_another(world: &mut World, step: f64) -> Vec<Entity> {
    let mut moving = world.query::<(Entity, &Motion, &Posture)>();
    let late = world.get_resource::<Latecomers>();

    moving
        .iter(world)
        .filter(|(entity, motion, posture)| {
            posture.is_followed_by_another_before(motion, step)
                && late.is_none_or(|late| !late.0.contains_key(entity))
        })
        .map(|(entity, ..)| entity)
        .collect()
}

fn who_has_something_to_look_at<Look: Send>(
    world: &mut World,
    looks: impl Fn(&World, Entity, &Motion, &Posture) -> Option<Look> + Sync,
) -> Vec<(Entity, Look)> {
    let moving = world.query::<(Entity, &Motion, &Posture)>();
    let world = &*world;
    let late = world.get_resource::<Latecomers>();

    let awaiting: Vec<_> = moving
        .iter_manual(world)
        .filter(|(entity, motion, posture)| {
            posture.awaits_something(motion) && late.is_none_or(|late| !late.0.contains_key(entity))
        })
        .collect();

    awaiting
        .into_par_iter()
        .with_min_len(FEWEST_LOOKED_AT_TOGETHER)
        .filter_map(|(entity, motion, posture)| {
            looks(world, entity, motion, posture).map(|look| (entity, look))
        })
        .collect()
}

fn has_a_way_open(world: &World, entity: Entity, motion: &Motion, posture: &Posture) -> bool {
    posture.has_a_way_open(world, whose(world, entity), motion)
}

fn is_foreseen(world: &mut World, entity: Entity) {
    let whose = whose(world, entity);
    let values = parts_below(world, whose)
        .filter_map(|(.., value, _, _)| value)
        .map(|(entity, value)| (entity, value.clone()))
        .collect();

    let foreseen = Foreseen {
        values,
        walked: how_it_walks(world, whose),
        steered: world
            .get::<Motion>(entity)
            .map_or([0.0; 2], |motion| [motion.along, motion.across]),
    };

    if let Some(mut posture) = world.get_mut::<Posture>(entity) {
        posture.bypass_change_detection().foresees(foreseen);
    }
}

pub fn ways_were_opened(world: &mut World) {
    let begun = world.resource::<Clock>().steps as f64;
    let step = begun + 1.0;

    for entity in who_is_sent_elsewhere(world) {
        let to = world
            .get::<Posture>(entity)
            .map_or(begun, |posture| posture.stands_at_or_after(begun));

        is_sent(world, entity, (to, to - begun), None);
    }

    let due = who_has_something_to_look_at(world, |world, entity, motion, posture| {
        if !posture.is_yet_to_be_looked_at() && has_a_way_open(world, entity, motion, posture) {
            Some(Due::AlreadyOpen)
        } else {
            posture
                .comes_by_something_before(motion, step)
                .then_some(Due::WithinTheStep)
        }
    });

    for (entity, _) in due.iter().filter(|(_, due)| *due == Due::AlreadyOpen) {
        let to = world
            .get::<Posture>(*entity)
            .map_or(begun, |posture| posture.stands_at_or_after(begun));

        goes_to(world, *entity, (to, to - begun), None);
    }

    for (entity, due) in due {
        let comes_by_something = due == Due::WithinTheStep
            || world
                .get::<Posture>(entity)
                .zip(world.get::<Motion>(entity))
                .is_some_and(|(posture, motion)| {
                    posture.awaits_something(motion)
                        && posture.comes_by_something_before(motion, step)
                });

        if comes_by_something {
            is_foreseen(world, entity);
        }
    }
}

pub fn a_step_opens_ways(world: &mut World) {
    let step = (world.resource::<Clock>().steps + 1) as f64;
    let mut moving = world.query::<(Entity, &mut Posture)>();
    let mut foreseen = Vec::new();

    for (entity, mut posture) in moving.iter_mut(world) {
        if posture.is_marked_before_a_step() {
            let posture = posture.bypass_change_detection();

            posture.has_been_looked_at();
            foreseen.extend(posture.what_was_foreseen().map(|seen| (entity, seen)));
        }
    }

    let sent = who_is_sent_elsewhere(world);

    for entity in &sent {
        let foreseen = foreseen
            .iter()
            .position(|(of, _)| of == entity)
            .map(|at| foreseen.remove(at).1);

        is_sent(world, *entity, (step, 0.0), foreseen);
    }

    for (entity, foreseen) in foreseen {
        goes_to(world, entity, (step, 0.0), Some(foreseen));
    }

    for entity in who_is_followed_by_another(world, step) {
        is_followed_by_another(world, entity, step);
    }

    let open = who_has_something_to_look_at(world, |world, entity, motion, posture| {
        has_a_way_open(world, entity, motion, posture).then_some(())
    });

    for (entity, ()) in open {
        if !sent.contains(&entity) {
            goes_to(world, entity, (step, 0.0), None);
        }
    }
}
