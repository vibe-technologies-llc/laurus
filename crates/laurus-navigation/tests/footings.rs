use glam::{DVec2, DVec3};
use laurus_navigation::{
    Able, Error, Footing, METRES_OF_A_TILE, Mesh, Seen, Shape, Stride, Tile, TileAt, Toll, Way,
};

use crate::shapes::{boxed, floor, stair, tiles};

const ROAD: usize = 1;
const MUD: usize = 2;
const LAWN: usize = 3;
const ROUNDED_BY: f64 = 0.3;

fn kind(number: usize) -> Footing {
    Footing::numbered(number).expect("a number that can be laid")
}

fn whose(tolls: &[(usize, Toll)]) -> Able {
    let mut able = Able::default();

    for (number, toll) in tolls {
        able.tolls.costs(kind(*number), *toll);
    }

    able
}

fn laid_over(
    stride: Stride,
    shapes: &[Shape],
    around: &[TileAt],
    underfoot: impl Fn(DVec3) -> Footing + Sync,
) -> Mesh {
    let mut mesh = Mesh::new(stride);

    for at in around {
        mesh.lay(Tile::built_over(*at, &stride, shapes, Some(&underfoot)).expect("a tile"));
    }

    mesh
}

fn is_within(at: DVec3, [least, most]: [[f64; 2]; 2]) -> bool {
    (least[0]..most[0]).contains(&at.x) && (least[1]..most[1]).contains(&at.z)
}

fn a_road_around(at: DVec3) -> Footing {
    const ROAD_BY: [[[f64; 2]; 2]; 3] = [
        [[2.0, 2.0], [6.0, 14.0]],
        [[2.0, 10.0], [30.0, 14.0]],
        [[26.0, 2.0], [30.0, 14.0]],
    ];

    if ROAD_BY.iter().any(|part| is_within(at, *part)) {
        kind(ROAD)
    } else {
        Footing::PLAIN
    }
}

fn places_along(way: &Way) -> Vec<DVec3> {
    way.points
        .windows(2)
        .flat_map(|ends| {
            let steps = (ends[0].distance(ends[1]) / 0.05).ceil().max(1.0) as usize;

            (0..=steps)
                .map(|step| ends[0].lerp(ends[1], step as f64 / steps as f64))
                .collect::<Vec<_>>()
        })
        .collect()
}

fn metres_over(way: &Way, is_it: impl Fn(DVec3) -> bool) -> f64 {
    places_along(way)
        .windows(2)
        .filter(|ends| is_it(ends[0].midpoint(ends[1])))
        .map(|ends| ends[0].distance(ends[1]))
        .sum()
}

#[test]
fn who_finds_a_road_cheap_takes_it_though_it_is_longer_and_nobody_else_does() {
    let mesh = laid_over(Stride::default(), &[floor(32.0)], &tiles(2), a_road_around);
    let (from, to) = (DVec3::new(4.0, 0.0, 4.0), DVec3::new(28.0, 0.0, 4.0));

    let cart = whose(&[(ROAD, Toll::Times(0.5))]);
    let by_the_road = mesh.way_of(&cart, from, to).expect("a way");
    let straight = mesh.way(from, to).expect("a way");

    let off_the_road = metres_over(&by_the_road, |at| a_road_around(at) == Footing::PLAIN);

    assert!(straight.length() < 24.1, "{}", straight.length());
    assert!(
        off_the_road < 1.0,
        "{off_the_road} {:?}",
        by_the_road.points
    );
    assert!(by_the_road.length() > 30.0 && by_the_road.length() < 38.0);
    assert!((by_the_road.costs() - by_the_road.length() / 2.0).abs() < 0.5);
}

#[test]
fn who_finds_a_road_dear_goes_beside_it_and_who_never_walks_one_keeps_off_it() {
    let is_road = |at: DVec3| (6.0..26.0).contains(&at.x) && (4.0..9.0).contains(&at.z);
    let mesh = laid_over(Stride::default(), &[floor(32.0)], &tiles(2), |at| {
        kind(if is_road(at) { ROAD } else { LAWN })
    });
    let (from, to) = (DVec3::new(3.0, 0.0, 6.0), DVec3::new(29.0, 0.0, 6.0));

    let straight = mesh.way(from, to).expect("a way");

    assert!(metres_over(&straight, is_road) > 19.0);

    for toll in [Toll::Times(4.0), Toll::Never] {
        let deer = whose(&[(ROAD, toll)]);
        let way = mesh.way_of(&deer, from, to).expect("a way");

        assert!(
            metres_over(&way, |at| is_road(at)
                && (at.z - 4.0).abs().min((at.z - 9.0).abs()) > ROUNDED_BY)
                < 0.1,
            "{toll:?} {:?}",
            way.points
        );
        assert!(way.length() < 27.8, "{toll:?} {}", way.length());
    }
}

#[test]
fn a_way_only_over_dear_ground_is_taken_and_one_over_what_is_never_walked_is_refused() {
    let is_mud = |at: DVec3| (10.0..14.0).contains(&at.x);
    let mesh = laid_over(Stride::default(), &[floor(32.0)], &tiles(2), |at| {
        kind(if is_mud(at) { MUD } else { 0 })
    });
    let (from, to) = (DVec3::new(4.0, 0.0, 8.0), DVec3::new(24.0, 0.0, 8.0));
    let never = whose(&[(MUD, Toll::Never)]);

    let through = mesh
        .way_of(&whose(&[(MUD, Toll::Times(50.0))]), from, to)
        .expect("a way");
    let toward = mesh.way_toward(&never, from, to, 4096).expect("part of it");
    let into = mesh
        .way_toward(&never, from, DVec3::new(12.0, 0.0, 8.0), 4096)
        .expect("part of it");

    assert!(through.length() < 20.1, "{}", through.length());
    assert!(
        (through.costs() - (16.0 + 4.0 * 50.0)).abs() < 12.0,
        "{}",
        through.costs()
    );
    assert!(matches!(
        mesh.way_of(&never, from, to),
        Err(Error::NoWay { .. })
    ));

    for way in [toward, into] {
        let ends = way.points[way.points.len() - 1];

        assert!(!way.reaches);
        assert!((ends.x - 10.0).abs() < ROUNDED_BY, "{ends}");
    }
}

#[test]
fn one_shoved_onto_ground_never_walked_leaves_it_by_the_shortest_and_goes_on() {
    let is_lawn = |at: DVec3| (8.0..24.0).contains(&at.x) && (4.0..20.0).contains(&at.z);
    let mesh = laid_over(Stride::default(), &[floor(32.0)], &tiles(2), |at| {
        kind(if is_lawn(at) { LAWN } else { 0 })
    });
    let keeps_off = whose(&[(LAWN, Toll::Never)]);

    let way = mesh
        .way_of(
            &keeps_off,
            DVec3::new(9.5, 0.0, 12.0),
            DVec3::new(28.0, 0.0, 12.0),
        )
        .expect("a way");

    let over = metres_over(&way, |at| {
        is_lawn(at)
            && (at.x - 8.0)
                .min(24.0 - at.x)
                .min((at.z - 4.0).min(20.0 - at.z))
                > ROUNDED_BY
    });

    assert!(over < 2.2, "{over} {:?}", way.points);
    assert!(way.points[1].x < 8.5, "{:?}", way.points);
}

#[test]
fn borders_of_kinds_meet_across_tiles_and_leave_no_gap_between_them() {
    let along = DVec2::new(0.8, 0.6);
    let past = |at: DVec3| (DVec2::new(at.x, at.z) - DVec2::new(20.0, 24.0)).perp_dot(along);
    let mesh = laid_over(Stride::default(), &[floor(48.0)], &tiles(3), |at| {
        kind(if past(at) > 0.0 { ROAD } else { MUD })
    });
    let [on_the_road, in_the_mud] = [ROAD, MUD].map(|only| {
        let other = if only == ROAD { MUD } else { ROAD };

        whose(&[(other, Toll::Never)])
    });

    for x in 0..190 {
        for z in 0..190 {
            let at = DVec3::new(0.25 * f64::from(x) + 0.3, 0.0, 0.25 * f64::from(z) + 0.3);
            let from_the_border = past(at);
            let stands = [&on_the_road, &in_the_mud].map(|able| mesh.stands_of(able, at));

            assert!(mesh.stands(at), "{at}");

            if from_the_border.abs() > ROUNDED_BY {
                assert_eq!(
                    stands,
                    [from_the_border > 0.0, from_the_border < 0.0],
                    "{at}"
                );
            }
        }
    }

    let beside = |far: f64, off: f64| {
        let at = DVec2::new(20.0, 24.0) + along * far - along.perp() * off;

        DVec3::new(at.x, 0.0, at.y)
    };

    for (able, off) in [(&on_the_road, 0.5), (&in_the_mud, -0.5)] {
        let (from, to) = (beside(-20.0, off), beside(25.0, off));

        let way = mesh.way_of(able, from, to).expect("a way");

        assert!(way.length() < 45.2, "{} {:?}", way.length(), way.points);
        assert!(way.tiles().len() >= 3);
    }
}

#[test]
fn a_patch_of_a_kind_however_small_is_no_hole() {
    for across in [0.3, 0.5, 0.8, 1.5, 4.0] {
        for middle in [[8.3, 7.7], [15.9, 8.2], [16.0, 16.0]] {
            let mesh = laid_over(Stride::default(), &[floor(32.0)], &tiles(2), |at| {
                let is_there = (at.x - middle[0]).abs().max((at.z - middle[1]).abs()) < across;

                kind(if is_there { MUD } else { 0 })
            });
            let at = DVec3::new(middle[0], 0.0, middle[1]);

            assert!(mesh.stands(at), "{across} {middle:?}");
            assert!(
                !mesh.stands_of(&whose(&[(MUD, Toll::Never)]), at),
                "{across} {middle:?}"
            );
            assert!(
                (0..60).all(|step| {
                    let along = f64::from(step) * 0.1 - 3.0;

                    mesh.stands(at + DVec3::new(along, 0.0, along * 0.7))
                }),
                "{across} {middle:?}"
            );
        }
    }
}

#[test]
fn a_tile_all_of_one_plain_kind_is_the_tile_there_was() {
    let mut shapes = vec![floor(16.0), boxed([4.0, 0.0, 5.0], [7.0, 2.0, 6.5])];

    shapes.extend(stair([9.0, 0.0, 3.0], 6, 0.2, 0.5, 3.0));

    for seen in [Seen::InDepth, Seen::FromAbove, Seen::FromTheSide] {
        let stride = Stride {
            seen,
            ..Stride::default()
        };
        let at = TileAt::default();

        let before = Tile::built(at, &stride, &shapes).expect("a tile");
        let after = Tile::built_over(at, &stride, &shapes, Some(&|_| Footing::PLAIN));

        assert!(!before.is_empty());
        assert_eq!(before, after.expect("a tile"));
    }
}

#[test]
fn ground_under_a_bridge_is_of_its_own_kind_and_so_is_the_bridge() {
    let shapes = [floor(16.0), boxed([6.0, 3.0, 0.0], [10.0, 3.3, 16.0])];
    let mesh = laid_over(Stride::default(), &shapes, &tiles(1), |at| {
        kind(if at.y > 2.0 { ROAD } else { MUD })
    });
    let on_the_road = whose(&[(MUD, Toll::Never)]);

    assert!(mesh.stands_of(&on_the_road, DVec3::new(8.0, 3.3, 8.0)));
    assert!(mesh.stands(DVec3::new(8.0, 0.0, 8.0)));
    assert!(!mesh.stands_of(&on_the_road, DVec3::new(8.0, 0.0, 8.0)));
}

fn cheapest_over_a_far_road(along: f64, off: f64, times: f64) -> f64 {
    (0..=2000)
        .map(|step| {
            let aside = along / 2.0 * f64::from(step) / 2000.0;

            2.0 * DVec2::new(aside, off).length() + (along - 2.0 * aside) * times
        })
        .fold(along, f64::min)
}

#[test]
fn a_road_that_costs_next_to_nothing_is_found_far_off_and_left_as_soon_as_it_pays() {
    let is_road = |at: DVec3| at.z > 16.0 && at.z < 20.0;
    let mesh = laid_over(Stride::default(), &[floor(80.0)], &tiles(5), |at| {
        kind(if is_road(at) { ROAD } else { 0 })
    });
    let (from, to) = (DVec3::new(4.0, 0.0, 5.0), DVec3::new(76.0, 0.0, 5.0));

    for times in [0.05, 0.3, 0.6, 0.9] {
        let cart = whose(&[(ROAD, Toll::Times(times))]);
        let way = mesh.way_of(&cart, from, to).expect("a way");
        let cheapest = cheapest_over_a_far_road(72.0, 11.0, times);

        assert!(
            way.costs() <= cheapest * 1.05,
            "{times}: {} {cheapest} {:?}",
            way.costs(),
            way.points
        );
        assert!(way.costs() >= cheapest * 0.97, "{times}: {}", way.costs());
    }
}

#[test]
fn dear_ground_that_must_be_crossed_is_crossed_nearly_straight_across() {
    let is_mud = |at: DVec3| at.z > 12.0 && at.z < 20.0;
    let mesh = laid_over(Stride::default(), &[floor(32.0)], &tiles(2), |at| {
        kind(if is_mud(at) { MUD } else { 0 })
    });
    let (from, to) = (DVec3::new(4.0, 0.0, 4.0), DVec3::new(28.0, 0.0, 28.0));

    let way = mesh
        .way_of(&whose(&[(MUD, Toll::Times(4.0))]), from, to)
        .expect("a way");

    let through = metres_over(&way, is_mud);
    let straight = 4.0 * 8.0 * 2.0_f64.sqrt() + 16.0 * 2.0_f64.sqrt();

    assert!(through < 8.8, "{through} {:?}", way.points);
    assert!(way.costs() < straight - 5.0, "{} {straight}", way.costs());
}

#[test]
fn walkers_seen_from_above_and_from_the_side_heed_kinds_too() {
    let from_above = Stride {
        seen: Seen::FromAbove,
        ..Stride::default()
    };
    let around: Vec<TileAt> = (0..2)
        .flat_map(|x| (0..2).map(move |z| TileAt { x, z }))
        .collect();

    let above = laid_over(from_above, &[], &around, a_road_around);
    let (from, to) = (DVec3::new(4.0, 0.0, 4.0), DVec3::new(28.0, 0.0, 4.0));

    let cart = whose(&[(ROAD, Toll::Times(0.5))]);
    let way = above.way_of(&cart, from, to).expect("a way");

    assert!(metres_over(&way, |at| a_road_around(at) == Footing::PLAIN) < 1.0);

    let from_the_side = Stride {
        seen: Seen::FromTheSide,
        ..Stride::default()
    };
    let ground = [boxed([-2.0, -1.0, -1.0], [40.0, 0.0, 1.0])];
    let is_mud = |at: DVec3| (10.0..18.0).contains(&at.x);

    let side = laid_over(
        from_the_side,
        &ground,
        &[0, 1].map(|x| TileAt { x, z: 0 }),
        |at| kind(if is_mud(at) { MUD } else { 0 }),
    );
    let (from, to) = (DVec3::new(2.0, 0.0, 0.0), DVec3::new(30.0, 0.0, 0.0));

    let through = side
        .way_of(&whose(&[(MUD, Toll::Times(3.0))]), from, to)
        .expect("a way");
    let toward = side
        .way_toward(&whose(&[(MUD, Toll::Never)]), from, to, 4096)
        .expect("part of a way");
    let ends = toward.points[toward.points.len() - 1];

    assert_eq!(through.points.len(), 2, "{:?}", through.points);
    assert!((through.costs() - 44.0).abs() < 0.3, "{}", through.costs());
    assert!(!toward.reaches);
    assert!((ends.x - 10.0).abs() < 0.2, "{ends}");
}

#[test]
fn a_kind_lifted_away_with_its_tile_is_forgotten_and_a_way_is_found_as_before() {
    let stride = Stride::default();
    let shapes = [floor(METRES_OF_A_TILE)];
    let at = TileAt::default();

    let mut mesh = laid_over(stride, &shapes, &[at], |at| {
        kind(if at.x < 8.0 { MUD } else { 0 })
    });
    let never = whose(&[(MUD, Toll::Never)]);
    let (from, to) = (DVec3::new(12.0, 0.0, 4.0), DVec3::new(3.0, 0.0, 9.0));

    assert!(mesh.way_of(&never, from, to).is_err());

    mesh.lay(Tile::built(at, &stride, &shapes).expect("a tile"));

    assert_eq!(
        mesh.way_of(&never, from, to).expect("a way"),
        mesh.way(from, to).expect("a way")
    );
}

fn nearest_to(way: &Way, is_it: impl Fn(DVec3) -> bool) -> f64 {
    let around = 64;

    places_along(way)
        .into_iter()
        .map(|at| {
            (1..=80)
                .map(|step| f64::from(step) * 0.0125)
                .find(|far| {
                    (0..around).any(|part| {
                        let turned = f64::from(part) / f64::from(around) * std::f64::consts::TAU;
                        let toward = DVec3::new(turned.cos(), 0.0, turned.sin());

                        is_it(at + toward * *far)
                    })
                })
                .unwrap_or(1.0)
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_way_keeps_a_radius_in_from_the_border_of_its_road_and_round_the_corners_of_it() {
    let is_off = |at: DVec3| a_road_around(at) == Footing::PLAIN;

    for radius in [0.25, 0.6] {
        let stride = Stride {
            radius,
            ..Stride::default()
        };
        let mesh = laid_over(stride, &[floor(32.0)], &tiles(2), a_road_around);
        let cart = whose(&[(0, Toll::Never)]);

        let way = mesh
            .way_of(&cart, DVec3::new(4.0, 0.0, 3.0), DVec3::new(28.0, 0.0, 3.0))
            .expect("a way");

        let nearest = nearest_to(&way, is_off);

        assert!(way.tiles().len() >= 2);
        assert!(
            nearest >= radius - stride.radius / 2.0,
            "{radius}: {nearest} {:?}",
            way.points
        );
    }
}

#[test]
fn a_way_beside_a_lawn_never_walked_keeps_a_radius_from_it() {
    let is_lawn = |at: DVec3| (8.0..24.0).contains(&at.x) && (4.0..20.0).contains(&at.z);
    let underfoot = |at: DVec3| kind(if is_lawn(at) { LAWN } else { 0 });

    for radius in [0.25, 0.6] {
        let stride = Stride {
            radius,
            ..Stride::default()
        };
        let mesh = laid_over(stride, &[floor(32.0)], &tiles(2), underfoot);

        for toll in [Toll::Never, Toll::Times(5.0)] {
            let way = mesh
                .way_of(
                    &whose(&[(LAWN, toll)]),
                    DVec3::new(4.0, 0.0, 6.0),
                    DVec3::new(28.0, 0.0, 6.0),
                )
                .expect("a way");

            let nearest = nearest_to(&way, is_lawn);

            assert!(
                nearest >= radius * 0.75,
                "{radius} {toll:?}: {nearest} {:?}",
                way.points
            );
        }
    }
}

#[test]
fn a_path_narrower_than_a_walker_is_wide_is_walked_down_its_middle() {
    let is_path = |at: DVec3| (15.75..16.25).contains(&at.z) || at.x < 6.0 || at.x > 26.0;
    let stride = Stride {
        radius: 0.4,
        ..Stride::default()
    };

    let mesh = laid_over(stride, &[floor(32.0)], &tiles(2), |at| {
        kind(if is_path(at) { 0 } else { LAWN })
    });

    let way = mesh
        .way_of(
            &whose(&[(LAWN, Toll::Never)]),
            DVec3::new(3.0, 0.0, 12.0),
            DVec3::new(29.0, 0.0, 12.0),
        )
        .expect("a way");

    let along_the_path: Vec<DVec3> = places_along(&way)
        .into_iter()
        .filter(|at| (7.0..25.0).contains(&at.x))
        .collect();

    assert!(!along_the_path.is_empty());
    assert!(
        along_the_path
            .iter()
            .all(|at| (at.z - 16.0).abs() < stride.radius / 2.0),
        "{:?}",
        way.points
    );
}

#[test]
fn a_road_crossed_on_purpose_is_crossed_straight_and_kinds_that_cost_alike_are_no_border() {
    let is_road = |at: DVec3| (14.0..18.0).contains(&at.z);
    let mesh = laid_over(Stride::default(), &[floor(32.0)], &tiles(2), |at| {
        kind(if is_road(at) { ROAD } else { LAWN })
    });
    let (from, to) = (DVec3::new(9.0, 0.0, 4.0), DVec3::new(9.0, 0.0, 28.0));

    let dear = mesh
        .way_of(&whose(&[(ROAD, Toll::Times(3.0))]), from, to)
        .expect("a way");
    let alike = mesh
        .way_of(
            &whose(&[(ROAD, Toll::Times(2.0)), (LAWN, Toll::Times(2.0))]),
            from,
            to,
        )
        .expect("a way");

    for way in [dear, alike] {
        assert!(way.length() < 24.05, "{} {:?}", way.length(), way.points);
    }
}
