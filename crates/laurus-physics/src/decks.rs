use glam::DVec3;
use rapier3d_f64::{
    parry::bounding_volume::BoundingVolume,
    prelude::{Collider, Ray},
};

use crate::{
    coming::{Shadow, Span},
    form::vector,
    physics::{Embodied, Physics, wide},
};

const LEAST_ROOM_TO_STAND_IN: f64 = 1.4;
const FELT_PAST_A_SOLID: f64 = 0.1;
const PAST_A_FACE: f64 = 1e-3;
const MOST_FACES_FELT: usize = 64;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Deck {
    pub middle: DVec3,
    pub sides: [DVec3; 2],
    pub velocity: DVec3,
}

struct Layer<'a> {
    lowest: f64,
    highest: f64,
    solid: &'a Collider,
}

fn faces_up_through(solid: &Collider, from: DVec3, up_to: f64) -> Vec<f64> {
    let mut faces = Vec::new();
    let mut y = from.y;

    while faces.len() < MOST_FACES_FELT && y < up_to {
        let up = Ray::new(vector(from.with_y(y)), vector(DVec3::Y));

        let Some(far) = solid
            .shape()
            .cast_ray(solid.position(), &up, up_to - y, false)
        else {
            break;
        };

        faces.push(y + far);
        y += far + PAST_A_FACE;
    }

    faces
}

fn layers_over<'a>(solid: &'a Collider, at: DVec3) -> Vec<Layer<'a>> {
    let around = solid.compute_aabb();

    let from = at.with_y(around.mins.y - FELT_PAST_A_SOLID);
    let faces = faces_up_through(solid, from, around.maxs.y + FELT_PAST_A_SOLID);

    let between = |lowest: f64, highest: f64| Layer {
        lowest,
        highest,
        solid,
    };

    if solid.shape().as_support_map().is_some() {
        faces
            .first()
            .zip(faces.last())
            .map(|(lowest, highest)| between(*lowest, *highest))
            .into_iter()
            .collect()
    } else {
        faces.into_iter().map(|face| between(face, face)).collect()
    }
}

impl Deck {
    fn over(floor: &Layer<'_>, velocity: DVec3) -> Self {
        let [across, along] =
            Shadow::felt(floor.solid, DVec3::Y, |shadow| shadow.across_and_along());
        let half = |side: Span| side.along * side.wide() / 2.0;

        Self {
            middle: (across.middle() + along.middle()).with_y(floor.highest),
            sides: [half(across), half(along)],
            velocity,
        }
    }
}

impl Physics {
    pub fn deck_of(&self, embodied: &Embodied) -> Option<Deck> {
        let body = self.world.bodies.get(embodied.body)?;

        let solids: Vec<&Collider> = body
            .colliders()
            .iter()
            .filter_map(|solid| self.world.colliders.get(*solid))
            .filter(|solid| !solid.is_sensor())
            .collect();
        let around = solids
            .iter()
            .map(|solid| solid.compute_aabb())
            .reduce(|one, other| one.merged(&other))?;

        let mut layers: Vec<Layer<'_>> = solids
            .iter()
            .flat_map(|solid| layers_over(solid, wide(around.center())))
            .collect();

        layers.sort_by(|one, other| one.lowest.total_cmp(&other.lowest));

        let has_room_over = |floor: &Layer<'_>| {
            !layers.iter().any(|other| {
                other.highest > floor.highest + PAST_A_FACE
                    && other.lowest < floor.highest + LEAST_ROOM_TO_STAND_IN
            })
        };
        let floor = layers.iter().find(|floor| has_room_over(floor))?;

        Some(Deck::over(floor, wide(body.linvel())))
    }
}
