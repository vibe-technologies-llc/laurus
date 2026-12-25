use std::mem;

use bevy_ecs::{
    entity::{Entity, EntityHashMap},
    world::World,
};
use glam::DVec3;
use laurus_navigation::Hanging;
use laurus_physics::{
    Dangle, Dangles, Grasp, Plane, Walker, Walking, hands_on_a_rope, would_be_a_body,
};
use laurus_script::{Call, Gives, Refusal, Said, Takes, Verb};

use super::{
    slung::{as_it_hangs_now, begins_to_hang_as_said, ropes_to_climb},
    spans::{Held, Span, hangs_from_its_own_place, longest_by_itself, spans_of},
};
use crate::{cloths::it_and_all_above, motion::stands_now};

const METRES_ABOUT_A_ROPE_SOMEONE_IS_LOOKED_FOR: f64 = 3.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Hands {
    pub by: Entity,
    pub metres: f64,
    pub at: DVec3,
    pub goes: DVec3,
}

impl Hands {
    pub fn grasp(&self, span: &Span) -> Option<Grasp> {
        span.is_climbed().then_some(Grasp {
            share: self.metres / span.metres,
            at: self.at,
            goes: self.goes,
        })
    }
}

impl Span {
    pub fn is_climbed(&self) -> bool {
        self.link == 0 && self.of_the_link[0] == 0.0 && self.from.is_some() && self.to.is_none()
    }
}

pub fn carried_by(world: &World, entity: Entity) -> Option<Entity> {
    it_and_all_above(world, entity)
        .find(|entity| would_be_a_body(world, *entity) || world.get::<Walker>(*entity).is_some())
}

pub fn who_holds_which(world: &mut World) -> EntityHashMap<Hands> {
    let mut walkers = world.query::<(Entity, &Walker, &Walking)>();
    let is_in_a_plane = Plane::of_the_world(world).is_some();

    let held: Vec<_> = walkers
        .iter(world)
        .filter_map(|(by, walker, walking)| {
            let on = walking.on_a_rope()?;

            Some((by, walker.clone(), on, walking.goes()))
        })
        .collect();

    held.into_iter()
        .map(|(by, walker, on, goes)| {
            let feet = stands_now(world, by).at;
            let feet = if is_in_a_plane {
                feet.with_z(0.0)
            } else {
                feet
            };

            let hands = Hands {
                by,
                metres: on.metres,
                at: hands_on_a_rope(&walker, feet, on.into, is_in_a_plane),
                goes,
            };

            (on.rope, hands)
        })
        .collect()
}

fn span_to_be_climbed(world: &World, rope: Entity) -> Option<(Held, Span)> {
    let span = spans_of(world, rope, |entity| stands_now(world, entity))
        .into_iter()
        .next()
        .filter(Span::is_climbed)?;

    Some((span.from?, span))
}

pub fn hangs_to_be_climbed(world: &World, rope: Entity) -> Option<Hanging> {
    let (from, span) = span_to_be_climbed(world, rope)?;

    Some(Hanging {
        from: from.at,
        metres: span.metres,
    })
}

fn is_near(hands: &[DVec3], from: DVec3, metres: f64) -> bool {
    let reach = metres + METRES_ABOUT_A_ROPE_SOMEONE_IS_LOOKED_FOR;

    hands
        .iter()
        .any(|at| at.distance_squared(from) <= reach * reach)
}

fn dangles_now(world: &mut World, rope: Entity, hands: &[DVec3]) -> Option<Dangle> {
    let own = hangs_from_its_own_place(world, rope);

    if own.is_some_and(|own| !is_near(hands, own.at, longest_by_itself(world, rope))) {
        return None;
    }

    let (from, span) = span_to_be_climbed(world, rope)?;

    if !is_near(hands, from.at, span.metres) {
        return None;
    }

    let way = as_it_hangs_now(world, rope)
        .into_iter()
        .next()
        .unwrap_or_else(|| vec![(0.0, from.at), (1.0, span.hangs().at(1.0))])
        .into_iter()
        .map(|(share, at)| (share * span.metres, at))
        .collect();

    Some(Dangle {
        from: from.at,
        metres: span.metres,
        borne_by: carried_by(world, from.by),
        way,
    })
}

pub fn ropes_to_climb_are_known(world: &mut World) {
    let climbed = ropes_to_climb(world);
    let plane = Plane::of_the_world(world);
    let is_in_a_plane = plane.is_some();
    let falls = !plane.is_some_and(Plane::is_seen_from_above);

    if climbed.is_empty() || !falls {
        let mut dangles = world.resource_mut::<Dangles>();

        if !dangles.0.is_empty() {
            dangles.0.clear();
        }

        return;
    }

    let mut walkers = world.query::<(Entity, &Walker)>();

    let hands: Vec<DVec3> = walkers
        .iter(world)
        .map(|(entity, walker)| {
            let hands = hands_on_a_rope(walker, stands_now(world, entity).at, DVec3::ZERO, true);

            if is_in_a_plane {
                hands.with_z(0.0)
            } else {
                hands
            }
        })
        .collect();

    for rope in &climbed {
        begins_to_hang_as_said(world, *rope);
    }

    let mut dangles = mem::take(&mut *world.resource_mut::<Dangles>());

    dangles.0.clear();
    dangles.0.extend(
        climbed
            .into_iter()
            .filter_map(|rope| Some((rope, dangles_now(world, rope, &hands)?))),
    );
    world.insert_resource(dangles);
}

fn rope_held_by(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let on = world
        .get::<Walking>(call.entity(0)?)
        .and_then(Walking::on_a_rope);

    Ok(on
        .filter(|on| world.get_entity(on.rope).is_ok())
        .map_or(Said::Nothing, |on| Said::Entity(on.rope)))
}

pub const VERB: Verb = Verb {
    name: "rope_held_by",
    takes: &[("walker", Takes::Entity)],
    gives: Gives::OrNothing(&Gives::Entity),
    refuses: &[],
    says: "The cable a walker hangs from and climbs, or () of one who holds none.",
    example: "let rope = rope_held_by(me);\n\nif rope != () {\n    print(\"it swings\");\n}",
    does: rope_held_by,
};
