use bevy_ecs::{
    component::Component, entity::Entity, hierarchy::ChildOf, query::With, world::World,
};
use laurus_asset::InLevels as _;
use laurus_physics::{Body, Breaks, Shard, Solid, jolted};
use laurus_script::{Hook, any_script_answers};

use super::{Due, WearsWhatBreaks, felt_until_now, strikes::Strikes};
use crate::models::broken::Cut;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Component)]
pub struct BreaksFurther(pub bool);

struct Lies {
    whole: Entity,
    number: u32,
    piece: Entity,
    is_cut_further: bool,
}

fn breaks_further(world: &mut World, due: &Due) -> bool {
    if let Some(BreaksFurther(breaks)) = world.get(due.struck_at) {
        return *breaks;
    }

    let breaks = match due.cut(world) {
        Some(Cut::Into(chips)) => !chips.pieces_of(due.number as usize).is_empty(),
        Some(Cut::NotAtAll) => false,
        None => return true,
    };

    world
        .entity_mut(due.struck_at)
        .insert(BreaksFurther(breaks));

    breaks
}

fn all_that_lies_loose(world: &mut World) -> Vec<Lies> {
    let mut loose = world
        .query_filtered::<(Entity, &Shard, &ChildOf), (WearsWhatBreaks, With<Solid>, With<Body>)>();

    let mut loose: Vec<Lies> = loose
        .iter(world)
        .filter(|(_, shard, _)| shard.loose_since.is_some())
        .map(|(piece, shard, above)| Lies {
            whole: above.parent(),
            number: shard.number,
            piece,
            is_cut_further: shard.further > 0,
        })
        .collect();

    loose.sort_unstable_by_key(|lies| (lies.whole, lies.number, lies.piece));
    loose
}

pub fn what_lies_loose_due(world: &mut World) -> (Vec<Due>, Vec<Strikes>) {
    let is_heard = any_script_answers(world, Hook::Told);

    let mut due = Vec::new();
    let mut strikes = Vec::new();

    for lies in all_that_lies_loose(world) {
        let Some((further_over, tells_over)) = world
            .get::<Breaks>(lies.whole)
            .map(|breaks| (breaks.further_over, f64::from(breaks.tells_over)))
        else {
            continue;
        };

        let mut would_break = Due {
            whole: lies.whole,
            struck_at: lies.piece,
            number: lies.number,
            is_a_loose_piece: true,
            since: 0,
            felt: None,
        };

        let breaks = lies.is_cut_further && breaks_further(world, &would_break);
        let tells = is_heard && tells_over > 0.0;

        if !breaks && !tells {
            continue;
        }

        let jolted = jolted(world, lies.piece);

        if let Some(pressed) =
            jolted.filter(|pressed| tells && pressed.blow.impulse.length() >= tells_over)
        {
            strikes.extend(Strikes::of(world, &would_break, &pressed));
        }

        if breaks
            && let Some((since, felt)) =
                felt_until_now(world, lies.piece, (f64::from(further_over), jolted), None)
        {
            would_break.since = since;
            would_break.felt = Some(felt);
            due.push(would_break);
        }
    }

    (due, strikes)
}
