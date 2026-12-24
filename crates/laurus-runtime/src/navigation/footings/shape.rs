use std::f64::consts::TAU;

use glam::{DVec2, DVec3};
use laurus_scene::{Standing, corners_of};

use super::{BALL, Footing, OUTLINE};

const SIDES_OF_A_BALL: usize = 24;

fn closed(points: Vec<DVec3>) -> Vec<[DVec3; 2]> {
    let next = points.iter().copied().cycle().skip(1);

    points.iter().copied().zip(next).map(Into::into).collect()
}

fn around(half: DVec3, axes: [DVec3; 2]) -> Vec<[DVec3; 2]> {
    let points = (0..SIDES_OF_A_BALL).map(|side| {
        let turn = side as f64 / SIDES_OF_A_BALL as f64 * TAU;

        (axes[0] * turn.cos() + axes[1] * turn.sin()) * half
    });

    closed(points.collect())
}

fn raised(outline: Vec<DVec3>, up: DVec3) -> Vec<[DVec3; 2]> {
    let uprights = outline.iter().map(|corner| [*corner - up, *corner + up]);

    uprights
        .chain(
            [-up, up]
                .into_iter()
                .flat_map(|up| closed(outline.iter().map(|corner| *corner + up).collect())),
        )
        .collect()
}

impl Footing {
    pub fn corners(&self, is_flat: bool) -> Vec<DVec3> {
        let half = DVec3::from(self.size) / 2.0;
        let laid = |corner: DVec2| {
            if is_flat {
                corner.extend(0.0)
            } else {
                DVec3::new(corner.x, 0.0, -corner.y)
            }
        };

        match self.shape.as_str() {
            OUTLINE => corners_of(&self.points)
                .unwrap_or_default()
                .into_iter()
                .map(|corner| laid(corner.as_dvec2()))
                .collect(),

            _ => [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
                .map(|[right, ahead]| laid(DVec2::new(right, ahead)) * half)
                .to_vec(),
        }
    }

    pub fn edges(&self, standing: &Standing, is_flat: bool) -> Vec<[DVec3; 2]> {
        let half = DVec3::from(self.size) / 2.0;
        let turned = standing.turned.as_dmat3();

        let edges = match self.shape.as_str() {
            BALL if is_flat => around(half, [DVec3::X, DVec3::Y]),

            BALL => [
                [DVec3::X, DVec3::Y],
                [DVec3::Y, DVec3::Z],
                [DVec3::Z, DVec3::X],
            ]
            .into_iter()
            .flat_map(|axes| around(half, axes))
            .collect(),

            _ if is_flat => closed(self.corners(true)),
            _ => raised(self.corners(false), DVec3::Y * half.y),
        };

        edges
            .into_iter()
            .map(|ends| ends.map(|end| standing.at + turned * end))
            .collect()
    }

    pub fn reach(&self, is_flat: bool) -> Option<[DVec3; 2]> {
        let up = if is_flat {
            DVec3::ZERO
        } else {
            DVec3::Y * self.size[1] / 2.0
        };
        let corners = self.corners(is_flat);

        Some([
            corners.iter().copied().reduce(DVec3::min)? - up,
            corners.iter().copied().reduce(DVec3::max)? + up,
        ])
    }
}
