use glam::DVec3;
use laurus_navigation::{
    Able, By, DROPPED_AT_MOST, End, Error, Link, LinkId, Mesh, Shape, Sought, Stride, Way,
};

use crate::shapes::{boxed, floor, laid, stair, tiles};

const ON_THE_TOWER: DVec3 = DVec3::new(12.0, 3.0, 12.0);
const BESIDE_IT: DVec3 = DVec3::new(12.0, 0.0, 6.0);

fn leaves_the_ground() -> Stride {
    Stride {
        leaves_the_ground: true,
        ..Stride::default()
    }
}

fn climbs() -> Able {
    Able {
        climbs: true,
        ..Able::default()
    }
}

fn leaps() -> Able {
    Able {
        leaps: 4.0,
        runs: 4.0,
        ..Able::default()
    }
}

fn ladder(least: [f64; 3], most: [f64; 3]) -> Shape {
    Shape {
        is_climbed: true,
        ..boxed(least, most)
    }
}

fn a_tower() -> Vec<Shape> {
    vec![floor(32.0), boxed([10.0, 0.0, 10.0], [14.0, 3.0, 14.0])]
}

fn with_a_ladder(high: f64) -> Vec<Shape> {
    let mut shapes = a_tower();

    shapes.push(ladder([11.7, 0.0, 9.9], [12.3, high, 10.0]));
    shapes
}

fn links_by(mesh: &Mesh, by: By) -> Vec<Link> {
    mesh.links().filter(|link| link.by == by).copied().collect()
}

fn crosses_by(way: &Way) -> Vec<By> {
    way.crossed.iter().map(|crossed| crossed.link.by).collect()
}

fn nearly(at: f64) -> End {
    End {
        at: DVec3::new(at, 0.0, 4.0),
        across: 1.0,
        below: 0.5,
        above: 0.5,
    }
}

#[test]
fn a_ladder_leads_up_and_down_who_climbs_and_nobody_else() {
    let mesh = laid(Stride::default(), &with_a_ladder(3.0), &tiles(2));

    let up = mesh
        .way_of(&climbs(), BESIDE_IT, ON_THE_TOWER)
        .expect("a way up");
    let down = mesh
        .way_of(&climbs(), ON_THE_TOWER, BESIDE_IT)
        .expect("a way down");
    let link = up.crossed[0].link;

    assert_eq!(crosses_by(&up), [By::Climb]);
    assert_eq!(crosses_by(&down), [By::Climb]);
    assert_eq!(up.points[up.crossed[0].begins], link.from);
    assert_eq!(up.points[up.crossed[0].begins + 1], link.to);
    assert!((link.from.x - 12.0).abs() < 0.2 && (link.to.x - 12.0).abs() < 0.2);
    assert!(link.from.z < 9.9 - 0.2 && link.to.z > 10.2, "{link:?}");
    assert!((link.rises() - 3.0).abs() < 0.1, "{link:?}");
    assert!(matches!(
        mesh.way(BESIDE_IT, ON_THE_TOWER),
        Err(Error::NoWay { .. })
    ));
}

#[test]
fn a_ladder_that_stands_out_above_its_top_leads_up_alone() {
    let mesh = laid(Stride::default(), &with_a_ladder(3.9), &tiles(2));

    assert!(mesh.way_of(&climbs(), BESIDE_IT, ON_THE_TOWER).is_ok());
    assert!(mesh.way_of(&climbs(), ON_THE_TOWER, BESIDE_IT).is_err());
}

#[test]
fn one_who_cannot_climb_goes_round_by_the_stair_and_one_who_can_takes_what_is_shorter() {
    let mut shapes = with_a_ladder(3.0);

    shapes.extend(stair([11.0, 0.0, 14.0], 1, 3.0, 0.1, 0.1));
    shapes.extend((0..15).map(|step| {
        let near = 21.5 - 0.5 * f64::from(step);

        boxed(
            [11.0, -0.5, near - 0.5],
            [13.0, 0.2 * f64::from(step + 1), near],
        )
    }));

    let mesh = laid(Stride::default(), &shapes, &tiles(2));
    let around = mesh.way(BESIDE_IT, ON_THE_TOWER).expect("the stair");
    let up = mesh
        .way_of(&climbs(), BESIDE_IT, ON_THE_TOWER)
        .expect("the ladder");
    let from_behind = mesh
        .way_of(&climbs(), DVec3::new(12.0, 0.0, 23.0), ON_THE_TOWER)
        .expect("the stair");

    assert!(around.crossed.is_empty() && around.length() > 25.0);
    assert_eq!(crosses_by(&up), [By::Climb]);
    assert!(up.costs() < around.costs());
    assert!(from_behind.crossed.is_empty());
}

#[test]
fn an_edge_is_dropped_from_by_who_may_drop_as_far_and_never_climbed() {
    let mesh = laid(leaves_the_ground(), &a_tower(), &tiles(2));
    let drops = |drops| Able {
        drops,
        ..Able::default()
    };

    let down = mesh
        .way_of(&drops(3.0), ON_THE_TOWER, BESIDE_IT)
        .expect("a way down");
    let landing = down.crossed[0].link.to;

    assert_eq!(crosses_by(&down), [By::Drop]);
    assert!(landing.z < 9.75 && landing.z > 8.8, "{landing}");
    assert!(
        mesh.way_of(&drops(2.0), ON_THE_TOWER, BESIDE_IT).is_err(),
        "it is three metres down"
    );
    assert!(mesh.way_of(&drops(3.0), BESIDE_IT, ON_THE_TOWER).is_err());
    assert!(links_by(&mesh, By::Drop).len() >= 12);
    assert!(links_by(&mesh, By::Leap).is_empty());
}

#[test]
fn nobody_is_led_off_an_edge_through_a_rail_or_onto_what_is_too_low_to_stand_under() {
    let mut shapes = a_tower();

    shapes.push(boxed([10.0, 3.0, 9.9], [14.0, 4.2, 10.0]));
    shapes.push(boxed([10.0, 3.0, 14.0], [14.0, 6.0, 14.1]));
    shapes.push(boxed([14.0, 1.2, 9.0], [17.0, 1.4, 15.0]));

    let mesh = laid(leaves_the_ground(), &shapes, &tiles(2));

    for link in links_by(&mesh, By::Drop) {
        let past_the_rails = link.from.y > 2.0 && (link.to.z < 9.9 || link.to.z > 14.1);
        let under_the_table = link.to.y < 1.0
            && (14.0..17.0).contains(&link.to.x)
            && (9.0..15.0).contains(&link.to.z);

        assert!(!past_the_rails && !under_the_table, "{link:?}");
    }
}

#[test]
fn nobody_is_led_between_bars_too_close_to_get_through() {
    let wall = [floor(32.0), boxed([0.0, 0.0, 20.0], [32.0, 0.9, 20.3])];
    let barred = |aside: f64| {
        let bars = (0..64).map(|bar| {
            let across = 0.5 * f64::from(bar) + aside;

            boxed([across, 0.0, 20.1], [across + 0.05, 3.0, 20.15])
        });
        let shapes: Vec<Shape> = wall.iter().cloned().chain(bars).collect();

        links_by(&laid(leaves_the_ground(), &shapes, &tiles(2)), By::Vault)
    };
    let open = laid(leaves_the_ground(), &wall, &tiles(2));

    assert!(!links_by(&open, By::Vault).is_empty());

    for aside in [0.03, 0.155, 0.28, 0.405] {
        assert_eq!(barred(aside), []);
    }
}

#[test]
fn an_edge_higher_than_anyone_drops_from_leads_nowhere() {
    let of = |high: f64| {
        let shapes = [floor(32.0), boxed([10.0, 0.0, 10.0], [14.0, high, 14.0])];

        links_by(&laid(leaves_the_ground(), &shapes, &tiles(2)), By::Drop)
    };

    assert!(!of(DROPPED_AT_MOST - 0.5).is_empty());
    assert_eq!(of(DROPPED_AT_MOST + 1.0), []);
}

#[test]
fn a_way_that_begins_on_the_edge_of_two_tiles_goes_straight_to_its_ladder() {
    let shapes = [
        floor(32.0),
        boxed([13.5, 0.0, 13.5], [18.5, 3.0, 18.5]),
        ladder([15.7, 0.0, 18.5], [16.3, 3.0, 18.6]),
    ];
    let mesh = laid(Stride::default(), &shapes, &tiles(2));

    for step in 0..13 {
        let from = DVec3::new(16.0, 3.0, 14.4 + 0.25 * f64::from(step));

        let way = mesh
            .way_of(&climbs(), from, DVec3::new(17.0, 0.0, 23.0))
            .expect("a way down");

        assert_eq!(crosses_by(&way), [By::Climb]);
        assert!(
            way.points
                .windows(2)
                .all(|pair| pair[1].z >= pair[0].z - 0.1),
            "{:?}",
            way.points
        );
    }
}

#[test]
fn a_wall_is_vaulted_near_the_straight_way_and_not_far_aside() {
    let shapes = [
        floor(32.0),
        boxed([0.0, 0.0, 20.0], [32.0, 0.9, 20.3]),
        boxed([13.5, 0.0, 8.5], [18.5, 3.0, 13.5]),
    ];
    let mesh = laid(leaves_the_ground(), &shapes, &tiles(2));
    let vaults = Able {
        vaults: 1.0,
        runs: 4.0,
        ..Able::default()
    };

    for across in [13.0, 14.5, 16.0, 16.5, 19.0] {
        let from = DVec3::new(across, 0.0, 25.0);
        let to = DVec3::new(across, 0.0, 6.0);

        let way = mesh.way_of(&vaults, from, to).expect("a way over");
        let aside = (way.crossed[0].link.from.x - across).abs();

        assert_eq!(crosses_by(&way), [By::Vault]);
        assert!(aside <= 2.5, "{across}: {:?}", way.points);
    }
}

fn a_trench(wide: f64) -> Mesh {
    let shapes = [
        boxed([-1.0, -4.0, -1.0], [8.0, 0.0, 17.0]),
        boxed([8.0 + wide, -4.0, -1.0], [33.0, 0.0, 17.0]),
        boxed([-1.0, -4.5, -1.0], [33.0, -3.9, 17.0]),
    ];

    laid(leaves_the_ground(), &shapes, &tiles(2))
}

#[test]
fn a_gap_is_leapt_where_it_is_as_wide_as_one_can_and_no_wider() {
    let (from, to) = (DVec3::new(4.0, 0.0, 8.0), DVec3::new(14.0, 0.0, 8.0));

    let narrow = a_trench(1.2);
    let wide = a_trench(2.6);

    let over = narrow.way_of(&leaps(), from, to).expect("a way over");
    let back = narrow.way_of(&leaps(), to, from).expect("and back");

    assert_eq!(crosses_by(&over), [By::Leap]);
    assert_eq!(crosses_by(&back), [By::Leap]);
    assert!(over.crossed[0].link.to.x > 9.4, "{over:?}");
    assert!(narrow.way(from, to).is_err());
    assert!(wide.way_of(&leaps(), from, to).is_err());
    assert!(
        wide.way_of(
            &Able {
                leaps: 5.0,
                runs: 6.0,
                ..Able::default()
            },
            from,
            to
        )
        .is_ok()
    );
}

#[test]
fn a_gap_on_the_edge_between_two_tiles_is_leapt_as_any_other() {
    let shapes = [
        boxed([-1.0, -4.0, -1.0], [15.4, 0.0, 17.0]),
        boxed([16.6, -4.0, -1.0], [33.0, 0.0, 17.0]),
    ];

    let mut mesh = laid(leaves_the_ground(), &shapes, &tiles(2));
    let (from, to) = (DVec3::new(12.0, 0.0, 8.0), DVec3::new(20.0, 0.0, 8.0));

    let crossed = mesh.way_of(&leaps(), from, to).map(|way| crosses_by(&way));
    let beyond = laurus_navigation::TileAt { x: 1, z: 0 };
    let lifted = mesh.lift(beyond).expect("it was laid");
    let is_let_go = mesh.way_of(&leaps(), from, to).is_err();

    assert_eq!(crossed.expect("a way"), [By::Leap]);
    assert!(is_let_go);
    assert!(
        links_by(&mesh, By::Leap)
            .iter()
            .filter(|link| link.from.z < 16.0)
            .all(|link| link.to.x < 16.0 && link.from.x < 16.0)
    );

    mesh.lay(lifted);

    assert!(mesh.way_of(&leaps(), from, to).is_ok());
}

#[test]
fn a_low_wall_is_vaulted_by_who_vaults_as_high_and_a_tall_one_by_nobody() {
    let across = |high: f64| {
        let shapes = [
            boxed([-1.0, -1.0, -1.0], [17.0, 0.0, 17.0]),
            boxed([7.8, 0.0, -1.0], [8.2, high, 17.0]),
        ];

        laid(leaves_the_ground(), &shapes, &tiles(1))
    };
    let vaults = |vaults| Able {
        vaults,
        ..Able::default()
    };
    let (from, to) = (DVec3::new(4.0, 0.0, 8.0), DVec3::new(12.0, 0.0, 8.0));

    let over = across(0.9)
        .way_of(&vaults(1.0), from, to)
        .expect("a way over");

    assert_eq!(crosses_by(&over), [By::Vault]);
    assert!((over.crossed[0].link.over - 0.9).abs() < 0.08, "{over:?}");
    assert!(across(0.9).way_of(&vaults(0.7), from, to).is_err());
    assert!(across(1.6).way_of(&vaults(3.0), from, to).is_err());
    assert_eq!(links_by(&across(2.5), By::Vault), []);
}

#[test]
fn a_flat_floor_and_a_wall_on_it_make_no_links() {
    let shapes = [floor(16.0), boxed([6.0, 0.0, 6.0], [10.0, 3.0, 7.0])];
    let mesh = laid(leaves_the_ground(), &shapes, &tiles(1));
    let of_the_wall = mesh.links().filter(|link| {
        (2.0..14.0).contains(&link.from.x)
            && (2.0..14.0).contains(&link.from.z)
            && link.from.y < 1.0
    });

    assert_eq!(of_the_wall.count(), 0);
}

#[test]
fn a_link_is_placed_kept_from_and_taken_away() {
    let shapes = [
        floor(16.0),
        boxed([7.0, 0.0, -1.0], [9.0, 3.0, 17.0]),
        boxed([-1.0, -1.0, 16.0], [17.0, 3.0, 18.0]),
    ];
    let mut mesh = laid(Stride::default(), &shapes, &tiles(1));
    let (from, to) = (DVec3::new(2.0, 0.0, 8.0), DVec3::new(14.0, 0.0, 8.0));

    let shut = mesh.way(from, to).is_err();

    mesh.places(
        7,
        Sought {
            from: nearly(6.0),
            to: nearly(10.0),
            by: By::Walk,
            over: 0.0,
            costs: 5.0,
            goes_back: true,
            in_front_at: None,
        },
    );

    let through = mesh.way(from, to).expect("through it");
    let back = mesh.way(to, from).expect("and back");
    let kept_from = Able {
        keeps_from: vec![LinkId::Placed(7)],
        ..Able::default()
    };

    assert!(shut);
    assert_eq!(crosses_by(&through), [By::Walk]);
    assert_eq!(crosses_by(&back), [By::Walk]);
    assert!((through.costs() - through.length() - 5.0).abs() < 1e-9);
    assert!(mesh.way_of(&kept_from, from, to).is_err());

    mesh.takes_away(7);

    assert!(mesh.way(from, to).is_err());
    assert_eq!(mesh.links().count(), 0);
}

#[test]
fn who_hangs_on_a_ladder_is_beside_its_climb_and_who_stands_at_its_foot_is_not() {
    let mesh = laid(Stride::default(), &with_a_ladder(3.0), &tiles(2));
    let beside = |y: f64, z: f64| mesh.climb_beside(DVec3::new(12.0, y, z), 0.5);

    assert!(beside(1.5, 9.6).is_some_and(|link| link.by == By::Climb));
    assert!(beside(0.02, 9.6).is_none());
    assert!(beside(1.5, 7.0).is_none());
}

fn a_passage(from: DVec3, to: DVec3, goes_back: bool) -> Sought {
    let end = |at| End {
        at,
        across: 1.0,
        below: 1.0,
        above: 1.0,
    };

    Sought {
        from: end(from),
        to: end(to),
        by: By::Passage,
        over: 0.0,
        costs: 0.0,
        goes_back,
        in_front_at: None,
    }
}

#[test]
fn a_passage_that_leads_away_from_the_goal_is_taken_where_it_makes_the_way_far_shorter() {
    let mut mesh = laid(Stride::default(), &[floor(64.0)], &tiles(4));
    let (start, goal) = (DVec3::new(24.0, 0.0, 24.0), DVec3::new(54.0, 0.0, 24.0));
    let (near, far) = (DVec3::new(12.0, 0.0, 24.0), DVec3::new(53.0, 0.0, 24.0));

    let walked = mesh.way(start, goal).expect("a way over the floor");

    mesh.places(1, a_passage(near, far, false));

    let way = mesh.way(start, goal).expect("a way by the passage");

    assert!(walked.costs() > 29.0, "{}", walked.costs());
    assert_eq!(crosses_by(&way), [By::Passage]);
    assert!(way.costs() < 16.0, "{}", way.costs());
    assert!(way.points[1].x < start.x, "{way:?}");

    let back = mesh.way(goal, start).expect("a way back");

    assert!(back.crossed.is_empty());

    mesh.places(1, a_passage(near, far, true));

    let back = mesh.way(goal, start).expect("a way back by the passage");

    assert_eq!(crosses_by(&back), [By::Passage]);
}

#[test]
fn a_passage_leads_between_floors_that_nothing_else_joins() {
    let mut mesh = laid(
        Stride::default(),
        &[
            boxed([-1.0, -1.0, -1.0], [15.0, 0.0, 15.0]),
            boxed([33.0, -1.0, -1.0], [49.0, 0.0, 15.0]),
        ],
        &tiles(4),
    );
    let (start, goal) = (DVec3::new(4.0, 0.0, 4.0), DVec3::new(44.0, 0.0, 4.0));
    let (near, far) = (DVec3::new(10.0, 0.0, 4.0), DVec3::new(36.0, 0.0, 4.0));

    assert!(mesh.way(start, goal).is_err());

    mesh.places(1, a_passage(near, far, false));

    let way = mesh.way(start, goal).expect("a way by the passage");

    assert_eq!(crosses_by(&way), [By::Passage]);
    assert!(mesh.way(goal, start).is_err());

    mesh.takes_away(1);

    assert!(mesh.way(start, goal).is_err());
}

#[test]
fn a_passage_that_is_dear_to_go_over_is_left_for_the_walk() {
    let mut mesh = laid(Stride::default(), &[floor(64.0)], &tiles(4));
    let (start, goal) = (DVec3::new(24.0, 0.0, 24.0), DVec3::new(54.0, 0.0, 24.0));
    let dear = Sought {
        costs: 100.0,
        ..a_passage(
            DVec3::new(20.0, 0.0, 24.0),
            DVec3::new(53.0, 0.0, 24.0),
            true,
        )
    };

    mesh.places(1, dear);

    let way = mesh.way(start, goal).expect("a way");

    assert!(way.crossed.is_empty());
}
