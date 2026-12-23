use glam::{DVec2, DVec3};
use laurus_navigation::{Able, Error, Mesh, Stride, TileAt};

use crate::shapes::{boxed, floor, laid, stair, tiles};

const RADIUS: f64 = 0.25;
const NEARLY: f64 = 1.03;

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

fn around_a_wall() -> Mesh {
    let mut shapes = vec![floor(32.0)];

    shapes.push(boxed([10.0, 0.0, 2.0], [12.0, 2.0, 20.0]));

    laid(Stride::default(), &shapes, &tiles(2))
}

#[test]
fn a_way_goes_around_a_wall_as_short_as_it_can() {
    let mesh = around_a_wall();
    let (from, to) = (DVec3::new(4.0, 0.0, 12.0), DVec3::new(20.0, 0.0, 12.0));
    let corners = [
        DVec2::new(10.0 - RADIUS, 20.0 + RADIUS),
        DVec2::new(12.0 + RADIUS, 20.0 + RADIUS),
    ];

    let way = mesh.way(from, to).expect("a way");

    let shortest = flat(from).distance(corners[0])
        + corners[0].distance(corners[1])
        + corners[1].distance(flat(to));
    let is_in_the_wall = |at: DVec2| at.x > 10.0 && at.x < 12.0 && at.y > 2.0 && at.y < 20.0;

    assert!(way.reaches);
    assert!(
        way.length() <= shortest * NEARLY,
        "{} {shortest}",
        way.length()
    );
    assert!(
        way.length() >= shortest / NEARLY,
        "{} {shortest}",
        way.length()
    );
    assert!(
        way.points.windows(2).all(|pair| {
            (0..=20).all(|share| {
                let at = flat(pair[0].lerp(pair[1], f64::from(share) / 20.0));

                !is_in_the_wall(at)
            })
        }),
        "{:?}",
        way.points
    );
}

#[test]
fn a_way_climbs_the_stair_to_what_it_alone_reaches() {
    let mut shapes = vec![floor(32.0)];

    shapes.extend(stair([22.0, 0.0, 15.0], 5, 0.2, 1.0, 3.0));
    shapes.push(boxed([20.0, 0.0, 20.0], [28.0, 1.0, 28.0]));

    let mesh = laid(Stride::default(), &shapes, &tiles(2));
    let (from, to) = (DVec3::new(23.5, 0.0, 10.0), DVec3::new(23.5, 1.0, 24.0));

    let way = mesh.way(from, to).expect("a way");
    let ends = *way.points.last().expect("an end");
    let climbs = way
        .points
        .windows(2)
        .all(|pair| pair[1].y >= pair[0].y - 0.1);
    let crosses_the_stair = way.points.windows(2).all(|pair| {
        (pair[0].z > 20.0 && pair[1].z > 20.0) || (pair[0].x > 22.0 && pair[0].x < 25.0)
    });

    assert!((ends.y - 1.0).abs() < 0.2, "{ends}");
    assert!(climbs && crosses_the_stair, "{:?}", way.points);
    assert!(
        way.length() <= from.distance(to) * NEARLY,
        "{}",
        way.length()
    );
}

#[test]
fn tiles_are_joined_at_their_edges() {
    let mesh = laid(Stride::default(), &[floor(48.0)], &tiles(3));
    let (from, to) = (DVec3::new(2.0, 0.0, 3.0), DVec3::new(45.0, 0.0, 41.0));

    let way = mesh.way(from, to).expect("a way");

    assert!(way.tiles().len() >= 5, "{:?}", way.tiles());
    assert!(
        way.length() <= from.distance(to) * 1.001,
        "{}",
        way.length()
    );
}

#[test]
fn a_way_over_a_tile_lifted_away_is_refused_and_one_short_of_it_says_so() {
    let row = [0, 1, 2].map(|x| TileAt { x, z: 0 });
    let mut shapes = vec![boxed([-1.0, -1.0, -1.0], [49.0, 0.0, 15.0])];

    shapes.push(boxed([-1.0, -1.0, 15.0], [49.0, 3.0, 17.0]));

    let mut mesh = laid(Stride::default(), &shapes, &row);
    let (from, to) = (DVec3::new(2.0, 0.0, 8.0), DVec3::new(45.0, 0.0, 8.0));

    assert!(mesh.way(from, to).is_ok());

    mesh.lift(row[1]);

    let toward = mesh
        .way_toward(&Able::default(), from, to, 4096)
        .expect("part of a way");

    assert!(matches!(
        mesh.way(from, to),
        Err(Error::OffTheMesh { .. }) | Err(Error::NoWay { .. })
    ));
    assert!(!toward.reaches);
    assert!(
        toward
            .points
            .last()
            .is_some_and(|end| end.x < 16.01 && end.x > 15.0),
        "{:?}",
        toward.points
    );

    let (_, beyond) = mesh.nearest(to).expect("the far tile is still laid");

    assert!(matches!(mesh.way(from, beyond), Err(Error::NoWay { .. })));
}

#[test]
fn a_way_from_the_air_is_refused() {
    let mesh = laid(Stride::default(), &[floor(16.0)], &tiles(1));

    assert!(matches!(
        mesh.way(DVec3::new(8.0, 5.0, 8.0), DVec3::new(2.0, 0.0, 2.0)),
        Err(Error::OffTheMesh { .. })
    ));
}

#[test]
fn a_way_begun_beside_the_edge_of_a_tile_never_sets_out_away_from_where_it_leads() {
    let wall = |ends: [f64; 2], half: f64| boxed([ends[0], 0.0, -half], [ends[1], 0.8, half]);
    let around: Vec<TileAt> = (-2..=1)
        .flat_map(|x| (-2..=1).map(move |z| TileAt { x, z }))
        .collect();
    let goal = DVec3::new(0.0, 0.0, 9.0);

    for ends in [[-4.5, 4.0], [-5.0, 5.1], [-4.0, 4.5]] {
        for half in [0.5, 0.9] {
            let shapes = [
                boxed([-20.0, -1.0, -20.0], [20.0, 0.0, 20.0]),
                wall(ends, half),
            ];
            let mesh = laid(Stride::default(), &shapes, &around);

            for x in [-0.02, -0.005, 0.0, 0.001, 0.02] {
                let start = DVec3::new(x, 0.0, -9.0);
                let way = mesh.way(start, goal).expect("a way");

                assert!(way.points[1].z > -2.0, "{ends:?} {x}: {:?}", way.points);
            }
        }
    }
}
