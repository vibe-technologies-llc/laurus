use glam::{DVec2, DVec3};

use crate::{
    filling::Shape,
    link::{By, End, Sought},
    stride::Stride,
    tile::TileAt,
};

const STEEPEST_LEAN_OF_A_FACE: f64 = 0.35;
const FACES_ALIKE: f64 = 0.95;
const LEAST_SHARE_OF_THE_WIDEST_FACE: f64 = 0.4;
const MOST_FACES: usize = 8;
const FOOT_FOUND_WITHIN: f64 = 0.45;
const TOP_FOUND_WITHIN: f64 = 0.6;
const HANGS_OFF_THE_GROUND_BY: f64 = 0.8;
const STANDS_OUT_ABOVE_THE_TOP_BY: f64 = 1.2;
const CELLS_OFF_ITS_FACE: f64 = 2.0;

#[derive(Clone, Copy)]
struct Face {
    toward: DVec2,
    wide: f64,
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

fn faces_of(shape: &Shape, middle: DVec3) -> Vec<Face> {
    let mut faces: Vec<Face> = Vec::new();

    for [a, b, c] in &shape.triangles {
        let across = (*b - *a).cross(*c - *a);
        let twice = across.length();

        let facing = across / twice.max(f64::MIN_POSITIVE);

        if facing.y.abs() > STEEPEST_LEAN_OF_A_FACE {
            continue;
        }

        let Some(toward) = flat(facing).try_normalize() else {
            continue;
        };
        let outward = flat((*a + *b + *c) / 3.0 - middle).dot(toward);

        let toward = if outward < 0.0 { -toward } else { toward };

        match faces
            .iter_mut()
            .find(|face| face.toward.dot(toward) > FACES_ALIKE)
        {
            Some(face) => face.wide += twice,

            None => faces.push(Face {
                toward,
                wide: twice,
            }),
        }
    }

    let widest = faces.iter().map(|face| face.wide).fold(0.0, f64::max);

    faces.retain(|face| face.wide >= widest * LEAST_SHARE_OF_THE_WIDEST_FACE);
    faces.sort_by(|one, other| {
        other
            .wide
            .total_cmp(&one.wide)
            .then(one.toward.x.total_cmp(&other.toward.x))
            .then(one.toward.y.total_cmp(&other.toward.y))
    });
    faces.truncate(MOST_FACES);
    faces
}

pub(crate) fn ladder_of(shape: &Shape, at: TileAt, stride: &Stride) -> Vec<Sought> {
    let corners = || shape.triangles.iter().flatten().copied();
    let least = corners().fold(DVec3::INFINITY, DVec3::min);
    let most = corners().fold(DVec3::NEG_INFINITY, DVec3::max);

    let middle = least.midpoint(most);

    let is_one = shape.is_climbed
        && middle.is_finite()
        && most.y - least.y > stride.step
        && TileAt::of(middle) == at;

    if !is_one {
        return Vec::new();
    }

    let off = stride.radius + CELLS_OFF_ITS_FACE * stride.cells().across;
    let reaches = |toward: DVec2| {
        corners()
            .map(|corner| flat(corner - middle).dot(toward))
            .fold(0.0, f64::max)
    };

    let beside = |toward: DVec2, height: f64| {
        let out = toward * (reaches(toward) + off);

        DVec3::new(middle.x + out.x, height, middle.z + out.y)
    };

    faces_of(shape, middle)
        .into_iter()
        .map(|Face { toward, .. }| Sought {
            from: End {
                at: beside(toward, least.y),
                across: FOOT_FOUND_WITHIN,
                below: HANGS_OFF_THE_GROUND_BY,
                above: (most.y - least.y) / 2.0,
            },
            to: End {
                at: beside(-toward, most.y),
                across: TOP_FOUND_WITHIN,
                below: STANDS_OUT_ABOVE_THE_TOP_BY.min((most.y - least.y) / 2.0),
                above: stride.step,
            },
            by: By::Climb,
            over: most.y - least.y,
            costs: 0.0,
            goes_back: true,
            in_front_at: None,
        })
        .collect()
}
