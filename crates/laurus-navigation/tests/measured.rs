use std::time::Instant;

use glam::DVec3;
use laurus_navigation::{Able, Footing, Mesh, Seen, Shape, Stride, Tile, Toll, Underfoot};

use crate::shapes::{boxed, floor, tiles};

const TILES_ACROSS: i32 = 6;
const METRES_ACROSS: f64 = 96.0;

fn a_floor_of_pillars() -> Vec<Shape> {
    let pillars = (0..100).map(|nth| {
        let [x, z] = [nth % 10, nth / 10].map(|at| 5.0 + 9.0 * f64::from(at));

        boxed([x, 0.0, z], [x + 2.0, 2.5, z + 1.0])
    });

    std::iter::once(floor(METRES_ACROSS))
        .chain(pillars)
        .collect()
}

fn millis(of: impl FnOnce()) -> f64 {
    let begun = Instant::now();

    of();
    begun.elapsed().as_secs_f64() * 1e3
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_tile_and_a_way_cost() {
    let shapes = a_floor_of_pillars();

    let of_stripes = |at: DVec3| {
        let nth = ((at.x + at.z) / 6.0).floor() as i64;

        Footing::numbered(nth.rem_euclid(3) as usize).expect("a number that can be laid")
    };
    let kinds: [(&str, Option<Underfoot<'_>>); 2] =
        [("without kinds", None), ("with kinds", Some(&of_stripes))];

    for seen in [Seen::InDepth, Seen::FromAbove, Seen::FromTheSide] {
        let stride = Stride {
            seen,
            ..Stride::default()
        };
        let around: Vec<_> = tiles(TILES_ACROSS)
            .into_iter()
            .filter(|at| seen.is_laid_at(*at))
            .collect();

        for (said, underfoot) in kinds {
            let laying = millis(|| {
                for _ in 0..4 {
                    for at in &around {
                        Tile::built_over(*at, &stride, &shapes, underfoot).expect("a tile");
                    }
                }
            }) / (4 * around.len()) as f64;

            println!("a tile {seen:?} {said}: {laying:.3} ms");
        }
    }

    let ends: Vec<[DVec3; 2]> = (0..200)
        .map(|nth| {
            let along = 0.4 * f64::from(nth) + 1.0;

            [
                DVec3::new(1.0, 0.0, along),
                DVec3::new(METRES_ACROSS - 1.0, 0.0, METRES_ACROSS - along),
            ]
        })
        .collect();

    let mut cart = Able::default();

    for (number, times) in [(1, 0.5), (2, 4.0)] {
        let footing = Footing::numbered(number).expect("a number that can be laid");

        cart.tolls.costs(footing, Toll::Times(times));
    }

    for (said, underfoot) in kinds {
        let stride = Stride::default();
        let mut mesh = Mesh::new(stride);

        for at in tiles(TILES_ACROSS) {
            mesh.lay(Tile::built_over(at, &stride, &shapes, underfoot).expect("a tile"));
        }

        let polygons: usize = mesh.tiles().map(Tile::polygons).sum();

        for (who, able) in [
            ("one it is all alike to", &Able::default()),
            ("a cart", &cart),
        ] {
            let finding = millis(|| {
                for _ in 0..10 {
                    for [from, to] in &ends {
                        mesh.way_of(able, *from, *to).expect("a way");
                    }
                }
            }) / (10 * ends.len()) as f64;

            println!(
                "a way of about a hundred metres {said} for {who}, {polygons} polygons: {finding:.4} ms"
            );
        }
    }
}
