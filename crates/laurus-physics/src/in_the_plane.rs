use std::f64::consts::TAU;

use bevy_ecs::{entity::Entity, world::World};
use glam::{DVec2, DVec3};
use laurus_scene::{FlatShape, Standing, Tilemap};

use crate::{
    bulk::{Bulk, Contour, bulk_of},
    hanging::Hanging as _,
    outline::Outline,
    parts::{Solid, Walker},
};

const CORNERS_OF_A_ROUND: usize = 48;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct InThePlane {
    pub solid: Vec<[DVec2; 2]>,
    pub one_way: Vec<[DVec2; 2]>,
}

impl InThePlane {
    pub fn is_empty(&self) -> bool {
        self.solid.is_empty() && self.one_way.is_empty()
    }
}

fn stands(standing: &Standing, sides: Vec<[DVec2; 2]>) -> Vec<[DVec2; 2]> {
    sides
        .into_iter()
        .map(|side| side.map(|corner| standing.point(corner.extend(0.0).as_vec3()).truncate()))
        .collect()
}

fn corners_of(bulk: &Bulk) -> Vec<DVec2> {
    let round = |middle: DVec3, radius: f64| {
        (0..CORNERS_OF_A_ROUND).map(move |corner| {
            let turn = TAU * corner as f64 / CORNERS_OF_A_ROUND as f64;

            (middle, DVec2::new(turn.cos(), turn.sin()) * radius)
        })
    };
    let ends = |half: f64| [DVec3::Y * half, DVec3::Y * -half];
    let at = |local: DVec3| (bulk.at + bulk.turned * local).truncate();

    match &bulk.contour {
        Contour::Box { half } => (0..8)
            .map(|corner| {
                let side = |axis: usize| if corner >> axis & 1 == 0 { -1.0 } else { 1.0 };

                at(DVec3::new(side(0), side(1), side(2)) * *half)
            })
            .collect(),

        Contour::Ball { round: radius } => round(bulk.at, *radius)
            .map(|(middle, aside)| middle.truncate() + aside)
            .collect(),

        Contour::Capsule {
            half,
            round: radius,
        }
        | Contour::Cylinder {
            half,
            round: radius,
        } => ends(*half)
            .into_iter()
            .flat_map(|end| round(bulk.at + bulk.turned * end, *radius))
            .map(|(middle, aside)| middle.truncate() + aside)
            .collect(),

        Contour::Edges(edges) => edges.iter().flatten().map(|corner| at(*corner)).collect(),
    }
}

fn turns_left(from: DVec2, through: DVec2, to: DVec2) -> bool {
    (through - from).perp_dot(to - from) > 0.0
}

fn around(mut corners: Vec<DVec2>) -> Vec<[DVec2; 2]> {
    corners.sort_by(|one, other| one.x.total_cmp(&other.x).then(one.y.total_cmp(&other.y)));
    corners.dedup();

    let half = |corners: &mut dyn Iterator<Item = DVec2>| {
        let mut chain: Vec<DVec2> = Vec::new();

        for corner in corners {
            while let [.., from, through] = chain[..]
                && !turns_left(from, through, corner)
            {
                chain.pop();
            }

            chain.push(corner);
        }

        chain.pop();
        chain
    };
    let mut hull = half(&mut corners.iter().copied());

    hull.extend(half(&mut corners.iter().rev().copied()));

    (0..hull.len())
        .map(|at| [hull[at], hull[(at + 1) % hull.len()]])
        .collect()
}

fn outlined(world: &World, entity: Entity, solid: &Solid) -> Option<InThePlane> {
    solid.cast()?;

    let outline = world.get::<Tilemap>(entity).map_or_else(
        || Outline::of_a_shape(world.get::<FlatShape>(entity)?),
        Outline::of_tiles,
    )?;
    let standing = world.standing(entity);

    let [sides, one_way] = outline.borne().map(|sides| stands(&standing, sides));

    let sides = if solid.is_hollow() {
        sides
    } else {
        around(sides.into_iter().map(|[from, _]| from).collect())
    };

    Some(InThePlane {
        solid: sides,
        one_way,
    })
}

pub fn in_the_plane(world: &World, entity: Entity) -> Option<InThePlane> {
    let solid = Solid::of(world, entity);

    if solid.is_some_and(|solid| solid.lets_through)
        || (solid.is_none() && world.get::<Walker>(entity).is_none())
    {
        return None;
    }

    let found = solid
        .and_then(|solid| outlined(world, entity, solid))
        .unwrap_or_else(|| InThePlane {
            solid: bulk_of(world, entity).map_or_else(Vec::new, |bulk| around(corners_of(&bulk))),
            one_way: Vec::new(),
        });

    let found = match solid {
        Some(solid) if solid.is_a_platform => InThePlane {
            solid: Vec::new(),
            one_way: found.solid.into_iter().chain(found.one_way).collect(),
        },
        _ => found,
    };

    Some(found).filter(|found| !found.is_empty())
}
