use bevy_ecs::{
    query::Without,
    system::{Query, Res},
};
use glam::DVec3;
use laurus_scene::Clock;
use rapier3d_f64::prelude::ColliderHandle;

use crate::{
    limbs::Limp,
    parts::Walker,
    physics::{Embodied, Physics, is_a_piece, wide},
    plane::{Plane, WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE},
    walking::{HOLD_OF_A_SOLE, Walking},
};

type Walkers<'a> = (&'a Walker, &'a mut Walking, &'a Embodied);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Leant {
    impulse: DVec3,
    gives: DVec3,
}

impl Physics {
    fn pieces_lean_on(&self, legs: &[ColliderHandle], kilograms: f64) -> Leant {
        legs.iter()
            .flat_map(|legs| {
                self.world
                    .narrow_phase
                    .contact_pairs_with(*legs)
                    .map(move |pair| (pair, pair.collider1 == *legs))
            })
            .filter(|(pair, _)| pair.has_any_active_contact())
            .filter_map(|(pair, is_first)| {
                let other = if is_first {
                    pair.collider2
                } else {
                    pair.collider1
                };
                let solid = self
                    .world
                    .colliders
                    .get(other)
                    .filter(|solid| is_a_piece(solid.user_data))?;
                let piece = self
                    .world
                    .bodies
                    .get(solid.parent()?)
                    .filter(|body| body.is_dynamic())?;

                let total = wide(pair.total_impulse());
                let on_the_walker = if is_first { -total } else { total };

                Some((on_the_walker, piece.mass()))
            })
            .filter(|(impulse, _)| impulse.is_finite())
            .fold(Leant::default(), |leant, (impulse, piece)| Leant {
                impulse: leant.impulse + impulse,
                gives: leant.gives + impulse / (kilograms + piece),
            })
    }
}

pub fn pieces_lean_on_walkers(
    physics: Res<'_, Physics>,
    clock: Res<'_, Clock>,
    mut walkers: Query<'_, '_, Walkers<'_>, Without<Limp>>,
) {
    let seconds = clock.passed.as_secs_f64();
    let is_seen_from_above = physics.plane.is_some_and(Plane::is_seen_from_above);
    let gravity = if is_seen_from_above {
        WEIGHS_ON_A_PLANE_SEEN_FROM_ABOVE
    } else {
        physics.world.gravity.y.abs()
    };

    for (walker, mut walking, embodied) in &mut walkers {
        let Some(body) = physics
            .world
            .bodies
            .get(embodied.body)
            .filter(|body| body.is_enabled())
        else {
            continue;
        };
        let kilograms = f64::from(walker.kilograms);

        let Leant { impulse, gives } = physics.pieces_lean_on(body.colliders(), kilograms);

        if impulse == DVec3::ZERO {
            continue;
        }

        let across = if is_seen_from_above {
            impulse
        } else {
            impulse.with_y(0.0)
        };
        let soles_hold =
            walking.stands && across.length() <= kilograms * gravity * HOLD_OF_A_SOLE * seconds;

        if !soles_hold {
            walking.steeped.shoved += gives;
        }
    }
}
