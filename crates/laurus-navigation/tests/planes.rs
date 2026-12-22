use glam::{DVec2, DVec3};
use laurus_navigation::{Able, By, Link, Mesh, Seen, Shape, Stride, TileAt, Way};

use crate::shapes::{block, boxed, laid};

const DEEP: f64 = 3.0;

fn from_the_side(leaves_the_ground: bool) -> Stride {
    Stride {
        leaves_the_ground,
        seen: Seen::FromTheSide,
        ..Stride::default()
    }
}

fn across(least: [f64; 2], most: [f64; 2]) -> Shape {
    boxed([least[0], least[1], -DEEP], [most[0], most[1], DEEP])
}

fn platform(from: f64, to: f64, height: f64) -> Shape {
    Shape {
        is_passed_from_below: true,
        ..across([from, height - 0.25], [to, height])
    }
}

fn ladder(from: f64, to: f64, [low, high]: [f64; 2]) -> Shape {
    Shape {
        is_climbed: true,
        is_in_front: true,
        ..across([from, low], [to, high])
    }
}

fn wedge(corners: [[f64; 2]; 4]) -> Shape {
    let at = |corner: usize, z: f64| DVec3::new(corners[corner][0], corners[corner][1], z);

    block([
        at(0, -DEEP),
        at(1, -DEEP),
        at(1, DEEP),
        at(0, DEEP),
        at(3, -DEEP),
        at(2, -DEEP),
        at(2, DEEP),
        at(3, DEEP),
    ])
}

fn along(tiles: i32) -> Vec<TileAt> {
    (0..tiles).map(|x| TileAt { x, z: 0 }).collect()
}

fn anything() -> Able {
    Able {
        climbs: true,
        drops: 6.0,
        leaps: 7.0,
        runs: 4.0,
        vaults: 1.0,
        ..Able::default()
    }
}

fn at(x: f64, y: f64) -> DVec3 {
    DVec3::new(x, y, 0.0)
}

fn by(way: &Way) -> Vec<By> {
    way.crossed.iter().map(|crossed| crossed.link.by).collect()
}

fn links_by(mesh: &Mesh, by: By) -> Vec<Link> {
    mesh.links().filter(|link| link.by == by).copied().collect()
}

#[test]
fn a_walker_seen_from_the_side_goes_over_tiles_and_hills_and_is_stopped_by_walls_and_cliffs() {
    let shapes = [
        across([-2.0, -1.0], [40.0, 0.0]),
        wedge([[4.0, -0.5], [8.0, -0.5], [8.0, 2.0], [4.0, 0.0]]),
        across([8.0, -0.5], [18.0, 2.0]),
        wedge([[18.0, -0.5], [22.0, -0.5], [22.0, 0.0], [18.0, 2.0]]),
        across([30.0, 0.0], [30.5, 3.0]),
    ];
    let mesh = laid(from_the_side(false), &shapes, &along(3));

    let over = mesh
        .way(at(1.0, 0.0), at(28.0, 0.0))
        .expect("over the hill");
    let on_it = mesh.nearest(at(13.0, 2.0)).expect("its top").1;

    assert_eq!(over.points, [at(1.0, 0.0), at(28.0, 0.0)]);
    assert!((on_it.y - 2.0).abs() < 0.03, "{on_it}");
    assert!(mesh.way(at(1.0, 0.0), at(33.0, 0.0)).is_err());
    assert!(!mesh.stands(at(29.9, 0.0)) && mesh.stands(at(29.6, 0.0)));
}

#[test]
fn platforms_are_walked_under_leapt_up_through_and_dropped_through() {
    let shapes = [
        across([-2.0, -1.0], [18.0, 0.0]),
        platform(4.0, 10.0, 1.2),
        platform(6.0, 8.0, 3.0),
    ];
    let mesh = laid(from_the_side(true), &shapes, &along(1));
    let (ground, top) = (at(1.0, 0.0), at(7.0, 3.0));

    let under = mesh.way(ground, at(14.0, 0.0)).expect("under them");
    let up = mesh
        .way_of(&anything(), ground, top)
        .expect("up through both");
    let down = mesh.way_of(&anything(), top, at(7.0, 0.0)).expect("down");

    assert_eq!(under.points.len(), 2);
    assert_eq!(by(&up), [By::Leap, By::Leap]);
    assert_eq!(by(&down), [By::Drop, By::Drop]);
    assert!(up.crossed[1].link.along().length() < 1e-6);
    assert!(
        mesh.way_of(
            &Able {
                leaps: 4.0,
                ..anything()
            },
            ground,
            top
        )
        .is_err()
    );
}

#[test]
fn a_ladder_in_front_leads_to_each_floor_it_passes_and_to_the_one_on_its_top() {
    let shapes = [
        across([-2.0, -1.0], [18.0, 0.0]),
        across([-2.0, 2.75], [6.0, 3.0]),
        across([7.0, 2.75], [18.0, 3.0]),
        platform(3.0, 6.0, 6.0),
        ladder(6.0, 7.0, [0.0, 3.0]),
        ladder(6.0, 7.0, [3.0, 6.0]),
    ];
    let mesh = laid(from_the_side(false), &shapes, &along(1));
    let climbs = Able {
        climbs: true,
        ..Able::default()
    };
    let foot = at(2.0, 0.0);

    let ways = [at(2.0, 3.0), at(12.0, 3.0), at(4.0, 6.0)]
        .map(|to| mesh.way_of(&climbs, foot, to).expect("a way up"));

    for way in &ways {
        assert_eq!(by(way), [By::Climb]);
        assert_eq!(way.crossed[0].link.in_front_at, Some(6.5));
    }

    let [left, right, top] = ways.map(|way| way.crossed[0].link.to);

    assert!((5.0..6.0).contains(&left.x) && (7.0..8.0).contains(&right.x));
    assert!((top - at(6.5, 6.0)).length() < 0.1, "{top}");
    assert!(mesh.way(foot, at(2.0, 3.0)).is_err());

    let back = mesh.way_of(&climbs, at(4.0, 6.0), foot).expect("back down");

    assert_eq!(by(&back), [By::Climb]);
    assert!(back.crossed[0].link.rises() < -5.9);
}

#[test]
fn an_edge_seen_from_the_side_is_dropped_off_leapt_up_and_leapt_over() {
    let shapes = [
        across([-2.0, -1.0], [6.0, 0.0]),
        across([8.0, -1.0], [12.0, 0.0]),
        across([12.0, -1.0], [20.0, 2.0]),
        across([20.0, -4.0], [34.0, -3.0]),
    ];
    let mesh = laid(from_the_side(true), &shapes, &along(2));

    let there = mesh
        .way_of(&anything(), at(1.0, 0.0), at(26.0, -3.0))
        .expect("a way there");
    let back = mesh.way_of(&anything(), at(15.0, 2.0), at(1.0, 0.0));
    let up_the_cliff = mesh.way_of(&anything(), at(26.0, -3.0), at(15.0, 2.0));

    assert_eq!(by(&there), [By::Leap, By::Leap, By::Drop]);
    assert_eq!(by(&back.expect("a way back")), [By::Drop, By::Leap]);
    assert!(up_the_cliff.is_err());
}

#[test]
fn a_low_wall_is_vaulted_and_a_shaft_lets_nobody_by_who_does_not_leap() {
    let shapes = [
        across([-2.0, -1.0], [10.0, 0.0]),
        across([5.0, 0.0], [5.4, 0.8]),
        across([11.0, -1.0], [18.0, 0.0]),
    ];
    let mesh = laid(from_the_side(true), &shapes, &along(1));
    let vaults = Able {
        vaults: 1.0,
        ..Able::default()
    };

    let over = mesh
        .way_of(&vaults, at(1.0, 0.0), at(9.0, 0.0))
        .expect("over the wall");

    assert_eq!(by(&over), [By::Vault]);
    assert!(mesh.way_of(&vaults, at(9.0, 0.0), at(14.0, 0.0)).is_err());
    assert!(
        links_by(&mesh, By::Drop)
            .iter()
            .all(|link| link.from.x < 6.0)
    );
}

#[test]
fn a_platform_that_begins_on_a_slope_is_joined_to_what_goes_on_under_it() {
    let shapes = [
        across([-2.0, -4.0], [4.0, 0.0]),
        wedge([[4.0, -4.0], [8.0, -4.0], [8.0, -2.5], [4.0, 0.0]]),
        across([8.0, -4.0], [18.0, -2.5]),
        platform(4.0, 10.0, 0.0),
    ];
    let mesh = laid(from_the_side(true), &shapes, &along(1));

    let on_it = mesh.way(at(1.0, 0.0), at(9.0, 0.0)).expect("onto it");
    let up = mesh
        .way(at(14.0, -2.5), at(1.0, 0.0))
        .expect("up the slope");
    let down = mesh
        .way_of(&anything(), at(1.0, 0.0), at(14.0, -2.5))
        .expect("off it");
    let around = mesh.way(at(14.0, -2.5), at(9.0, 0.0)).expect("and back");

    assert_eq!(on_it.points.len(), 2);
    assert_eq!(up.points.len(), 2);
    assert_eq!(by(&down), [By::Drop]);
    assert_eq!(around.points.len(), 3);
    assert!(
        (around.points[1].x - 4.0).abs() < 0.5,
        "{:?}",
        around.points
    );
}

#[test]
fn a_plane_seen_from_above_is_gone_over_round_its_walls_and_never_inside_them() {
    let stride = Stride {
        seen: Seen::FromAbove,
        ..Stride::default()
    };

    let ring: Vec<Shape> = {
        let corners = [
            DVec2::new(6.0, -10.0),
            DVec2::new(10.0, -10.0),
            DVec2::new(10.0, -2.0),
            DVec2::new(6.0, -2.0),
        ];
        let sides = (0..4).flat_map(|side| {
            let (from, to) = (corners[side], corners[(side + 1) % 4]);

            let [a, b, c, d] = [(from, -DEEP), (to, -DEEP), (to, DEEP), (from, DEEP)]
                .map(|(corner, z)| corner.extend(z));

            [[a, b, c], [a, c, d]]
        });

        vec![Shape {
            triangles: sides.collect(),
            ..Shape::default()
        }]
    };
    let mesh = laid(stride, &ring, &along(1));

    let laid_at = |x: f64, y: f64| stride.seen.laid(DVec3::new(x, y, 0.4));
    let way = mesh
        .way(laid_at(2.0, -6.0), laid_at(14.0, -6.0))
        .expect("round it");
    let inside = mesh.nearest(laid_at(8.0, -6.0));

    assert!(way.length() > 13.0 && way.length() < 17.0, "{way:?}");
    assert!(
        way.points
            .iter()
            .all(|point| !mesh.stands(*point) || point.y.abs() < 0.2)
    );
    assert!(inside.is_none(), "{inside:?}");
}
