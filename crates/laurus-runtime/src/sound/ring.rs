use std::f64::consts::FRAC_PI_6;

use bevy_ecs::{entity::Entity, world::World};
use glam::{DVec3, FloatExt};
use laurus_scene::{Id, Kind, Standing};

use crate::{acoustics::Room, hidden::is_hidden_or_at_rest};

pub const SHAPES: [&str; 2] = ["box", "ball"];

laurus_scene::part! {
    "ring" => Ring says "A box or ball within which what the ears hear rings longer, shorter or not at all. It changes the ring the solids give and cannot make one where they give none, as under an open sky. Of several that hold the ears, the smallest has the last word." {
        shape: String = SHAPES[0].to_owned(), Kind::OneOf(&SHAPES), "Whether it is a box or a ball.";
        size: [f64; 3] = [4.0; 3], Kind::Size, "How wide, high and deep it is, in metres, about its entity and turned with it.";
        rings: f32 = 1.0, Kind::number(0.0, 10.0, "×"), "How many times as long as the solids say it rings; 0 is no ring at all.";
        loud: f32 = 0.0, Kind::number(-60.0, 40.0, "dB"), "How many decibels louder the ring is than the solids make it, or quieter.";
        eases: f32 = 1.0, Kind::number(0.0, 1000.0, "m"), "How many metres within its edge it comes on over.";
    },
    shown: {
        "" [
            shape,
            size,
            rings as "Rings" in 0.0 .. 4.0,
            loud as "Ring volume" in -24.0 .. 12.0,
            eases as "Comes on over" in 0.0 .. 10.0,
        ]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) struct Ringing {
    longer: f32,
    decibels: f32,
    presence: f32,
}

struct Holding {
    volume: f64,
    weight: f32,
    ring: Ring,
}

impl Ringing {
    pub const AS_THE_SOLIDS_SAY: Self = Self {
        longer: 1.0,
        decibels: 0.0,
        presence: 1.0,
    };

    fn gives_way_to(self, ring: &Ring, weight: f32) -> Self {
        let present = if ring.rings > 0.0 { 1.0 } else { 0.0 };

        Self {
            longer: self.longer.lerp(ring.rings, weight),
            decibels: self.decibels.lerp(ring.loud, weight),
            presence: self.presence.lerp(present, weight),
        }
    }

    pub fn of(self, room: Room) -> Room {
        if self == Self::AS_THE_SOLIDS_SAY {
            return room;
        }

        Room {
            rings_for: room.rings_for.scaled(self.longer),
            sent: room.sent * 10.0_f32.powf(self.decibels / 20.0) * self.presence,
            ..room
        }
    }
}

impl Default for Ringing {
    fn default() -> Self {
        Self::AS_THE_SOLIDS_SAY
    }
}

fn depth_and_volume(ring: &Ring, standing: &Standing, ears: DVec3) -> Option<(f64, f64)> {
    let turned = standing.turned.as_dmat3();
    let columns = [turned.x_axis, turned.y_axis, turned.z_axis];
    let half = DVec3::from(ring.size).abs() * 0.5 * DVec3::from(columns.map(DVec3::length));

    if half.min_element() <= 0.0 {
        return None;
    }

    let apart = ears - standing.at;
    let local = DVec3::from(columns.map(|axis| apart.dot(axis.normalize_or_zero())));
    let box_volume = 8.0 * half.element_product();

    let (depth, volume) = if ring.shape == SHAPES[1] {
        let out = (local / half).length();

        ((1.0 - out) * half.min_element(), box_volume * FRAC_PI_6)
    } else {
        ((half - local.abs()).min_element(), box_volume)
    };

    (depth >= 0.0).then_some((depth, volume))
}

pub(crate) fn ringing_at(world: &mut World, ears: DVec3) -> Ringing {
    let mut rings = world.query::<(Entity, &Id, &Ring, &Standing)>();

    let mut holding: Vec<(Entity, Id, Holding)> = rings
        .iter(world)
        .filter_map(|(entity, id, ring, standing)| {
            let (depth, volume) = depth_and_volume(ring, standing, ears)?;
            let weight = if ring.eases > 0.0 {
                (depth / f64::from(ring.eases)).min(1.0) as f32
            } else {
                1.0
            };

            let holding = Holding {
                volume,
                weight,
                ring: ring.clone(),
            };

            Some((entity, id.clone(), holding))
        })
        .collect();

    holding.retain(|(entity, ..)| !is_hidden_or_at_rest(world, *entity));
    holding.sort_by(|(_, one, held), (_, other, holds)| {
        holds
            .volume
            .total_cmp(&held.volume)
            .then_with(|| other.cmp(one))
    });

    holding
        .into_iter()
        .fold(Ringing::AS_THE_SOLIDS_SAY, |ringing, (.., holding)| {
            ringing.gives_way_to(&holding.ring, holding.weight)
        })
}
