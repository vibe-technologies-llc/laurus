use glam::DVec3;

use crate::{
    filling::Shape,
    section::{Rows, Side, cut_by_the_plane, filled_in},
    stride::{METRES_OF_A_TILE, Stride},
    tile::TileAt,
};

const METRES_UNDER_THE_GROUND: f64 = 1.0;
const METRES_OVER_A_HEAD: f64 = 0.5;

fn quad(corners: [DVec3; 4]) -> [[DVec3; 3]; 2] {
    let [a, b, c, d] = corners;

    [[a, b, c], [a, c, d]]
}

pub(crate) fn stood_upright(at: TileAt, stride: &Stride, shapes: &[Shape]) -> Vec<Shape> {
    let across = stride.cells().across;
    let least = at.least() - stride.reach_past_a_tile();
    let most = at.least() + METRES_OF_A_TILE + stride.reach_past_a_tile();
    let highest = stride.height + METRES_OVER_A_HEAD;

    let rows = Rows {
        begins: least.x,
        across,
        count: ((most.x - least.x) / across).ceil() as usize,
    };
    let wall = |x: [f64; 2], y: [f64; 2]| {
        let corner = |end: usize, height: f64| DVec3::new(x[end], height, -y[end]);

        quad([
            corner(0, -METRES_UNDER_THE_GROUND),
            corner(1, -METRES_UNDER_THE_GROUND),
            corner(1, highest),
            corner(0, highest),
        ])
    };

    let is_beside = |[from, to]: &Side| {
        let (low, high) = (from.min(*to), from.max(*to));

        low.x <= most.x && high.x >= least.x && low.y <= -least.y && high.y >= -most.y
    };

    let ground = Shape {
        triangles: quad([
            DVec3::new(least.x, 0.0, least.y),
            DVec3::new(least.x, 0.0, most.y),
            DVec3::new(most.x, 0.0, most.y),
            DVec3::new(most.x, 0.0, least.y),
        ])
        .to_vec(),
        ..Shape::default()
    };

    let walls = shapes
        .iter()
        .filter(|shape| !shape.is_in_front)
        .map(|shape| {
            let sides = cut_by_the_plane(&shape.triangles);

            let around = sides
                .iter()
                .filter(|side| is_beside(side))
                .flat_map(|[from, to]| wall([from.x, to.x], [from.y, to.y]));
            let within = filled_in(&sides, &rows, shape.is_filled)
                .into_iter()
                .enumerate()
                .flat_map(|(row, filled)| filled.into_iter().map(move |filled| (row, filled)))
                .filter_map(|(row, filled)| {
                    let x = rows.middle(row);
                    let y = [filled.least.max(-most.y), filled.most.min(-least.y)];

                    (y[0] < y[1]).then(|| wall([x, x], y))
                })
                .flatten();

            Shape {
                triangles: around.chain(within).collect(),
                ..Shape::default()
            }
        });

    std::iter::once(ground).chain(walls).collect()
}
