use glam::DVec3;
use laurus_navigation::{Able, By, Climbed, Free, Grip, Hanging, Mesh, Stride, Toll, Way};

use crate::shapes::{boxed, floor, laid, tiles};

const ITS_ROPE: u64 = 9;

const GRIP: Grip = Grip {
    hands: 1.7,
    reach: 0.45,
    under_its_end: 0.3,
};

const BELOW: DVec3 = DVec3::new(3.0, 0.0, 10.0);
const ON_THE_SHELF: DVec3 = DVec3::new(14.0, 4.0, 10.0);

const BESIDE_THE_SHELF: Hanging = Hanging {
    from: DVec3::new(10.5, 8.0, 10.0),
    metres: 7.0,
};

fn a_shelf() -> Mesh {
    let shapes = [floor(32.0), boxed([12.0, 0.0, 5.0], [18.0, 4.0, 15.0])];

    laid(Stride::default(), &shapes, &tiles(2))
}

fn with_a_rope(hanging: Hanging, free: Free) -> Mesh {
    let mut mesh = a_shelf();

    mesh.hangs(ITS_ROPE, hanging);
    mesh.ropes_are_linked(&GRIP, &|_| free);
    mesh
}

fn one_who_climbs() -> Able {
    Able {
        climbs: true,
        leaps: 4.0,
        runs: 4.0,
        ..Able::default()
    }
}

fn way(mesh: &Mesh, able: &Able, from: DVec3, to: DVec3) -> Way {
    mesh.way_toward(able, from, to, 1 << 14).expect("a way")
}

fn crosses_by(way: &Way) -> Vec<By> {
    way.crossed.iter().map(|crossed| crossed.link.by).collect()
}

#[test]
fn a_rope_leads_from_the_ground_under_it_to_the_ledge_beside_it_and_back() {
    let mesh = with_a_rope(BESIDE_THE_SHELF, Free::BothWays);
    let able = one_who_climbs();

    let up = way(&mesh, &able, BELOW, ON_THE_SHELF);
    let down = way(&mesh, &able, ON_THE_SHELF, BELOW);

    assert!(up.reaches && down.reaches);
    assert_eq!(crosses_by(&up), [By::Rope]);
    assert_eq!(crosses_by(&down), [By::Rope]);
    assert_eq!(mesh.links_of_the_rope(ITS_ROPE).count(), 2);

    let link = up.crossed[0].link;

    assert!(link.from.distance(DVec3::new(10.5, 0.0, 10.0)) < 0.1);
    assert!((link.to.x - 12.4).abs() < 0.4, "{}", link.to);
    assert!((link.to.y - 4.0).abs() < 0.1, "{}", link.to);
}

#[test]
fn a_rope_is_only_for_who_climbs_and_leaps_to_where_it_ends_and_from_it() {
    let mesh = with_a_rope(BESIDE_THE_SHELF, Free::BothWays);
    let high = with_a_rope(
        Hanging {
            metres: 5.2,
            ..BESIDE_THE_SHELF
        },
        Free::BothWays,
    );
    let climbs = one_who_climbs();

    let gets_up = |mesh: &Mesh, able: &Able| way(mesh, able, BELOW, ON_THE_SHELF).reaches;

    assert!(gets_up(&mesh, &climbs) && gets_up(&high, &climbs));

    for able in [
        Able::default(),
        Able {
            climbs: false,
            ..climbs.clone()
        },
        Able {
            leaps: 0.0,
            ..climbs.clone()
        },
        Able {
            runs: 1.0,
            ..climbs.clone()
        },
        Able {
            ropes: Toll::Never,
            ..climbs.clone()
        },
    ] {
        assert!(!gets_up(&mesh, &able), "{able:?}");
    }

    assert!(!gets_up(
        &high,
        &Able {
            leaps: 3.0,
            ..climbs
        }
    ));
}

#[test]
fn a_rope_costs_more_than_a_ladder_and_as_much_as_a_game_says() {
    let mesh = with_a_rope(BESIDE_THE_SHELF, Free::BothWays);
    let costs = |times: f64| {
        let able = Able {
            ropes: Toll::Times(times),
            ..one_who_climbs()
        };

        way(&mesh, &able, BELOW, ON_THE_SHELF).costs()
    };

    let link = way(&mesh, &one_who_climbs(), BELOW, ON_THE_SHELF).crossed[0].link;
    let as_a_ladder = link.along().length() + 2.0 * link.rises() + 1.0;

    assert!(link.costs > as_a_ladder);
    assert!((costs(3.0) - costs(1.0) - 2.0 * link.costs).abs() < 1e-6);
    assert!(costs(0.01) < costs(1.0));
}

#[test]
fn a_rope_leads_nowhere_once_it_is_cut_too_short_or_taken_down_and_leads_again_as_ground_is_laid() {
    let mut mesh = with_a_rope(BESIDE_THE_SHELF, Free::BothWays);
    let links = |mesh: &Mesh| mesh.links_of_the_rope(ITS_ROPE).count();

    let tile = mesh
        .lift(laurus_navigation::TileAt::of(BELOW))
        .expect("it is laid");

    mesh.ropes_are_linked(&GRIP, &|_| Free::BothWays);

    assert_eq!(links(&mesh), 0);

    mesh.lay(tile);
    mesh.ropes_are_linked(&GRIP, &|_| Free::BothWays);

    assert_eq!(links(&mesh), 2);

    mesh.hangs(
        ITS_ROPE,
        Hanging {
            metres: 2.0,
            ..BESIDE_THE_SHELF
        },
    );
    mesh.ropes_are_linked(&GRIP, &|_| Free::BothWays);

    assert_eq!(links(&mesh), 0);

    mesh.hangs(ITS_ROPE, BESIDE_THE_SHELF);
    mesh.ropes_are_linked(&GRIP, &|_| Free::BothWays);

    assert_eq!(links(&mesh), 2);

    mesh.takes_down(ITS_ROPE);
    mesh.ropes_are_linked(&GRIP, &|_| Free::BothWays);

    assert_eq!(links(&mesh), 0);
}

#[test]
fn a_rope_with_something_in_the_way_leads_nowhere_or_only_up() {
    let up_alone = with_a_rope(BESIDE_THE_SHELF, Free::OnlyUp);
    let barred = with_a_rope(BESIDE_THE_SHELF, Free::No);
    let able = one_who_climbs();

    assert!(way(&up_alone, &able, BELOW, ON_THE_SHELF).reaches);
    assert!(!way(&up_alone, &able, ON_THE_SHELF, BELOW).reaches);
    assert!(!way(&barred, &able, BELOW, ON_THE_SHELF).reaches);
}

#[test]
fn a_rope_that_hangs_over_level_ground_alone_leads_nowhere() {
    let mut mesh = a_shelf();
    let told = |climbed: &Climbed| panic!("{climbed:?}");

    mesh.hangs(
        ITS_ROPE,
        Hanging {
            from: DVec3::new(4.0, 8.0, 10.0),
            metres: 7.0,
        },
    );
    mesh.ropes_are_linked(&GRIP, &told);

    assert_eq!(mesh.links_of_the_rope(ITS_ROPE).count(), 0);
}
