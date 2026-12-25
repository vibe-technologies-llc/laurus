use bevy_ecs::entity::Entity;
use glam::Vec3;
use laurus_physics::{Body, Doing, Embodied, Moving, Physics, Solid, Walker};
use laurus_scene::{Flat, FlatShape, Place, Tilemap, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const NIMBLE: [f32; 3] = [4.5, 0.0, 0.0];
const HEIGHT_OF_A_LEAP: f32 = 1.95;

fn flat() -> Yard {
    let mut yard = Yard::empty();

    yard.put((Whole, Flat::default()));
    yard
}

fn meshed() -> Solid {
    Solid {
        shape: "mesh".to_owned(),
        ..Solid::default()
    }
}

fn map(tiles: &str, feels: &str) -> (Tilemap, Solid) {
    let tilemap = Tilemap {
        tiles: tiles.into(),
        feels: feels.to_owned(),
        ..Tilemap::default()
    };

    (tilemap, meshed())
}

fn runner() -> Walker {
    Walker {
        height: 1.2,
        width: 0.5,
        step: 0.2,
        gravity: 1.6,
        leaps_late: 0.1,
        leaps_early: 0.12,
        ..Walker::default()
    }
}

fn leaps(yard: &mut Yard, walker: Entity, metres: f32) {
    yard.leaps(walker, metres * 1.6);
}

fn row(tile: &str, many: usize) -> String {
    vec![tile; many].join(" ")
}

fn stands(yard: &Yard, walker: Entity) -> bool {
    yard.does(walker) == Doing::OnFoot
}

#[test]
fn a_walker_runs_over_a_hundred_seams_and_over_hills_without_leaving_the_ground_or_slowing() {
    let hills = [
        format!("{} . . 8 9 {}", row(".", 34), row(".", 71)),
        format!(
            "{} . 8 1 1 9 . . 4 5 1 1 6 7 {}",
            row(".", 34),
            row(".", 62)
        ),
        row("1", 109),
    ]
    .join("\n");
    let feels =
        "slope 0 1 8\nslope 1 0 9\nslope 0 0.5 4\nslope 0.5 1 5\nslope 1 0.5 6\nslope 0.5 0 7";

    for speed in [0.6_f32, 1.5, 4.5, 6.3, 9.0] {
        for way in [1.0_f32, -1.0] {
            let mut yard = flat();

            yard.put((at([0.0, 2.0, 0.0]), map(&hills, feels)));

            let from = if way > 0.0 { 1.0 } else { 107.0 };
            let walker = yard.put((at([from, 1.0, 0.0]), runner()));

            yard.walks(walker, [0.0; 3], A_SECOND / 2);
            yard.walks(walker, [speed * way, 0.0, 0.0], A_SECOND / 2);

            let gone = f64::from(speed * way) / A_SECOND as f64;
            let mut highest = f64::NEG_INFINITY;
            let steps = (100.0 / gone.abs()).min(A_SECOND as f64 * 60.0) as usize;

            for step in 0..steps {
                let before = yard.at(walker);

                yard.walks(walker, [speed * way, 0.0, 0.0], 1);

                let after = yard.at(walker);

                assert!(stands(&yard, walker), "{speed} {way} {step} {after}");
                assert!(
                    (after.x - before.x - gone).abs() < gone.abs() * 0.02,
                    "{speed} {way} {step} {before} {after}"
                );
                assert!(
                    (after.y - before.y).abs() < gone.abs() * 1.05 + 1e-3,
                    "{speed} {way} {step} {before} {after}"
                );

                highest = highest.max(after.y);
            }

            assert!(steps < 100 || highest > 1.9 || speed < 1.5, "{highest}");
        }
    }
}

#[test]
fn a_platform_is_leapt_through_from_below_stood_on_and_dropped_from() {
    let mut yard = flat();

    yard.put((
        at([0.0, 4.0, 0.0]),
        map(
            &format!(
                ". . . 4 4 4 . .\n{e}\n{e}\n{e}\n1 1 1 1 1 1 1 1",
                e = row(".", 8)
            ),
            "platform 4",
        ),
    ));

    let walker = yard.put((at([4.5, 0.0, 0.0]), runner()));

    yard.walks(walker, [0.0; 3], A_SECOND / 2);

    let floor = yard.at(walker).y;

    leaps(&mut yard, walker, 4.4);

    let mut before = yard.at(walker).y;
    let mut rises = true;

    for _ in 0..A_SECOND * 2 {
        yard.walks(walker, [0.0; 3], 1);

        let now = yard.at(walker).y;

        assert!(now > before - 1e-9 || !rises || now > 4.3, "{before} {now}");

        rises &= now > before;
        before = now;
    }

    assert!((yard.at(walker).y - 4.01).abs() < 0.01, "{before}");
    assert!(stands(&yard, walker));

    leaps(&mut yard, walker, HEIGHT_OF_A_LEAP);
    yard.walks(walker, [0.0, -4.5, 0.0], 1);

    assert_eq!(yard.does(walker), Doing::InTheAir);

    let mut fastest: f64 = 0.0;

    for _ in 0..A_SECOND * 2 {
        let before = yard.at(walker).y;

        yard.walks(walker, [0.0, -4.5, 0.0], 1);
        fastest = fastest.max(before - yard.at(walker).y);

        assert!(yard.at(walker).y <= before + 1e-9);
    }

    assert!((yard.at(walker).y - floor).abs() < 1e-3);
    assert!(stands(&yard, walker) && fastest > 0.1);
}

#[test]
fn a_leap_through_a_platform_never_snags_on_its_edge_whichever_way_it_goes() {
    for nth in 0..60 {
        let from = 0.4 + f64::from(nth) * 0.05;

        for way in [NIMBLE, [-4.5, 0.0, 0.0], [1.0, 0.0, 0.0]] {
            let run = |tiles: &str| {
                let mut yard = flat();

                yard.put((at([-20.0, 0.0, 0.0]), slab([200.0, 0.02, 1.0])));
                yard.put((at([2.0, 1.5, 0.0]), map(tiles, "platform 4")));

                let walker = yard.put((at([from, 0.0, 0.0]), runner()));

                yard.walks(walker, [0.0; 3], A_SECOND / 4);
                leaps(&mut yard, walker, 1.2);

                (0..A_SECOND / 4)
                    .map(|_| {
                        yard.walks(walker, way, 1);
                        yard.at(walker)
                    })
                    .collect::<Vec<_>>()
            };

            assert_eq!(run("4 4\n"), run(". .\n"), "{from} {way:?}");
        }
    }
}

#[test]
fn a_leap_asked_for_late_off_a_platform_or_early_before_landing_on_one_is_still_made() {
    let mut yard = flat();

    yard.put((at([0.0, 0.0, 0.0]), map(&row("4", 10), "platform 4")));

    let walker = yard.put((at([8.0, 0.0, 0.0]), runner()));

    yard.walks(walker, [0.0; 3], A_SECOND / 4);

    while stands(&yard, walker) {
        yard.walks(walker, NIMBLE, 1);
    }

    yard.walks(walker, NIMBLE, 3);

    let left = yard.at(walker);

    leaps(&mut yard, walker, 1.0);
    yard.walks(walker, [-4.5, 0.0, 0.0], 4);

    assert!(yard.at(walker).y > left.y + 0.1, "{left}");

    yard.world.get_mut::<Place>(walker).expect("a place").at = [5.0, 1.0, 0.0];

    while yard.at(walker).y > 0.3 {
        yard.walks(walker, [0.0; 3], 1);
    }

    assert_eq!(yard.does(walker), Doing::InTheAir);

    leaps(&mut yard, walker, 1.0);

    let highest = (0..A_SECOND / 2)
        .map(|_| {
            yard.walks(walker, [0.0; 3], 1);
            yard.at(walker).y
        })
        .fold(f64::NEG_INFINITY, f64::max);

    assert!((highest - 1.0).abs() < 0.1, "{highest}");
}

#[test]
fn platforms_one_over_another_are_dropped_through_one_at_a_time_crouched_or_with_a_wish_down() {
    for crouched in [true, false] {
        let mut yard = flat();

        yard.put((
            at([0.0, 3.0, 0.0]),
            map(&vec![row("4", 6); 4].join("\n"), "platform 4"),
        ));

        let walker = yard.put((at([3.0, 3.0, 0.0]), runner()));
        let down = if crouched { 0.0 } else { -4.5 };

        yard.walks(walker, [0.0; 3], A_SECOND / 4);

        for floor in [3.0, 2.0, 1.0, 0.0] {
            let stood = yard.at(walker).y;

            assert!((stood - floor - 0.01).abs() < 2e-3, "{floor} {stood}");

            yard.crouches(walker, crouched);
            yard.walks(walker, [0.0, down, 0.0], 2);
            leaps(&mut yard, walker, 1.0);
            yard.walks(walker, [0.0, down, 0.0], 1);
            yard.crouches(walker, false);
            yard.walks(walker, [0.0; 3], A_SECOND);
        }

        assert!(yard.at(walker).y < -2.0);
    }
}

#[test]
fn a_box_said_to_be_a_platform_lets_up_and_bears_and_rises_under_who_falls_onto_it() {
    let mut yard = flat();
    let plank = Solid {
        is_a_platform: true,
        ..slab([3.0, 0.2, 1.0])
    };

    let lift = yard.put((at([0.0, 0.0, 0.0]), plank, Body::default().led()));
    let walker = yard.put((at([0.0, 0.5, 0.0]), runner()));
    let mut lands = false;

    for _ in 0..A_SECOND * 2 {
        yard.world.get_mut::<Place>(lift).expect("a place").at[1] += 6.0 / A_SECOND as f64;
        yard.walks(walker, [0.0; 3], 1);

        let above = yard.at(walker).y - yard.at(lift).y - 0.1;

        lands |= stands(&yard, walker);

        assert!(above > -0.1, "{above}");
        assert!(!lands || above.abs() < 0.12, "{above}");
    }

    assert!(lands && stands(&yard, walker));
}

#[test]
fn loose_things_land_on_a_platform_lie_there_and_pass_it_from_below() {
    let mut yard = flat();

    yard.put((at([0.0, 0.0, 0.0]), map(&row("4", 8), "platform 4")));

    let falls = yard.put((at([2.0, 2.0, 0.0]), slab([0.6; 3]), Body::default()));
    let thrown = yard.put((at([5.0, -2.0, 0.0]), slab([0.6; 3]), Body::default()));

    yard.steps(1);
    yard.world.entity_mut(thrown).insert(Moving {
        velocity: Vec3::Y * 9.0,
        spin: Vec3::ZERO,
    });

    let highest = (0..A_SECOND * 3)
        .map(|_| {
            yard.steps(1);
            yard.at(thrown).y
        })
        .fold(f64::NEG_INFINITY, f64::max);

    assert!(highest > 1.5, "{highest}");

    for body in [falls, thrown] {
        assert!((yard.at(body).y - 0.3).abs() < 0.02, "{}", yard.at(body));
    }
}

#[test]
fn a_crate_slides_from_ground_onto_platforms_over_slopes_and_back_without_catching() {
    for speed in [2.0_f32, 5.0, 9.0] {
        let mut yard = flat();
        let ice = |solid: Solid| Solid {
            friction: 0.0,
            ..solid
        };
        let ground = format!("{} {} {}", row("1", 12), row("4", 8), row("1", 40));
        let (tilemap, solid) = map(&ground, "platform 4");

        yard.put((at([0.0, 0.0, 0.0]), tilemap, ice(solid)));

        let body = yard.put((
            at([2.0, 0.301, 0.0]),
            ice(slab([0.6, 0.6, 1.0])),
            Body::default(),
        ));

        yard.steps(A_SECOND / 4);
        yard.world.entity_mut(body).insert(Moving {
            velocity: Vec3::X * speed,
            spin: Vec3::ZERO,
        });

        while yard.at(body).x < 40.0 {
            yard.steps(1);

            let moving = *yard.world.get::<Moving>(body).expect("it moves");

            assert!(
                (moving.velocity.x - speed).abs() < speed * 0.03 && moving.spin.z.abs() < 0.2,
                "{speed} {} {moving:?}",
                yard.at(body)
            );
        }
    }
}

#[test]
fn tiles_that_are_open_or_a_ladder_stop_nobody_and_a_sloped_ceiling_presses_who_leaps_aside() {
    let runs_over = |tiles: &str| {
        let mut yard = flat();

        yard.put((
            at([0.0, 4.0, 0.0]),
            map(tiles, "open 5\nladder 6\nceiling 1 0 7"),
        ));

        let walker = yard.put((at([0.5, 0.0, 0.0]), runner()));

        yard.walks(walker, NIMBLE, A_SECOND);
        (yard, walker)
    };
    let nothing_in_the_way = ".\n.\n.\n.\n1 1 1 1 1 1";

    let (bare, alone) = runs_over(nothing_in_the_way);
    let (mut yard, walker) =
        runs_over("1 1 1 1 1 1\n. . . 7 . .\n. . . . . .\n5 6 5 6 5 .\n1 1 1 1 1 1");

    assert_eq!(yard.at(walker), bare.at(alone));

    yard.world.get_mut::<Place>(walker).expect("a place").at = [3.2, 0.0, 0.0];
    yard.walks(walker, [0.0; 3], 5);
    leaps(&mut yard, walker, 1.5);

    let highest = (0..A_SECOND)
        .map(|_| {
            yard.walks(walker, [0.0; 3], 1);
            yard.at(walker).y + 1.2
        })
        .fold(f64::NEG_INFINITY, f64::max);

    assert!((2.1..2.9).contains(&highest), "{highest}");
    assert!(yard.at(walker).x > 3.3, "{}", yard.at(walker));
}

fn with_a_ladder() -> (Yard, Entity) {
    let mut yard = flat();

    yard.put((
        at([0.0, 4.0, 0.0]),
        map(
            "4 4 6 4 4\n. . 6 . .\n. . 6 . .\n. . 6 . .\n1 1 1 1 1",
            "platform 4\nladder 6",
        ),
    ));

    let walker = yard.put((at([0.5, 0.0, 0.0]), runner()));

    yard.walks(walker, NIMBLE, A_SECOND / 3);
    yard.walks(walker, [0.0; 3], A_SECOND * 2);

    (yard, walker)
}

fn climbs_until_it_stands(yard: &mut Yard, walker: Entity, way: f32) -> usize {
    let mut steps = 0;

    loop {
        let before = yard.at(walker);

        yard.walks(walker, [0.0, way, 0.0], 1);
        steps += 1;

        let after = yard.at(walker);

        assert!(after.distance(before) < 0.045, "{before} {after}");
        assert!(steps < A_SECOND * 5, "{after}");

        if stands(yard, walker) {
            return steps;
        }

        assert_eq!(yard.does(walker), Doing::Climbing, "{after}");
        assert!(
            steps == 1 || (after.y > before.y) == (way > 0.0),
            "{before} {after}"
        );
    }
}

#[test]
fn a_ladder_is_climbed_in_front_of_up_to_its_top_stood_on_there_and_come_down() {
    let (mut yard, walker) = with_a_ladder();

    let below = yard.at(walker);

    assert!(
        (below.x - 2.0).abs() < 0.4 && stands(&yard, walker),
        "{below}"
    );

    yard.walks(walker, [0.0, -4.5, 0.0], 10);

    assert!(yard.at(walker).distance(below) < 1e-6);

    yard.walks(walker, NIMBLE, 6);
    climbs_until_it_stands(&mut yard, walker, 4.5);

    let above = yard.at(walker);

    assert!((above.y - 4.01).abs() < 1e-3, "{above}");

    yard.walks(walker, [0.0, 4.5, 0.0], 20);

    assert!(yard.at(walker).distance(above) < 1e-6);

    yard.walks(walker, NIMBLE, A_SECOND / 6);

    assert!((yard.at(walker).y - 4.01).abs() < 1e-3);

    yard.walks(walker, [-4.5, 0.0, 0.0], A_SECOND / 6);
    yard.walks(walker, [0.0; 3], 10);
    climbs_until_it_stands(&mut yard, walker, -4.5);

    assert!((yard.at(walker).y - below.y).abs() < 1e-3);
}

#[test]
fn a_ladder_is_leapt_off_sidled_off_and_taken_hold_of_in_a_fall() {
    let (mut yard, walker) = with_a_ladder();

    yard.walks(walker, NIMBLE, 6);
    yard.walks(walker, [0.0, 4.5, 0.0], A_SECOND / 2);

    let held = yard.at(walker);

    yard.walks(walker, [0.0; 3], 30);

    assert_eq!(
        (yard.at(walker), yard.does(walker)),
        (held, Doing::Climbing)
    );

    leaps(&mut yard, walker, 1.0);
    yard.walks(walker, [0.0, 4.5, 0.0], 5);

    assert_eq!(yard.does(walker), Doing::InTheAir);
    assert!(yard.at(walker).y > held.y + 0.2);

    yard.walks(walker, [0.0; 3], 10);
    yard.walks(walker, [0.0, 4.5, 0.0], 2);

    assert_eq!(yard.does(walker), Doing::Climbing);

    let mut steps = 0;

    while yard.does(walker) == Doing::Climbing {
        yard.walks(walker, NIMBLE, 1);
        steps += 1;

        assert!(steps < A_SECOND);
    }

    assert_eq!(yard.does(walker), Doing::InTheAir);
    assert!(yard.at(walker).x > 3.0);
}

#[test]
fn a_ladder_that_passes_a_platform_is_stepped_off_there() {
    let mut yard = flat();

    yard.put((
        at([0.0, 5.0, 0.0]),
        map(
            ". . 6 . .\n. . 6 . .\n4 4 6 4 4\n. . 6 . .\n. . 6 . .\n1 1 1 1 1",
            "platform 4\nladder 6",
        ),
    ));

    let walker = yard.put((at([2.5, 0.0, 0.0]), runner()));

    yard.walks(walker, [0.0; 3], 10);

    while yard.at(walker).y < 2.9 {
        yard.walks(walker, [0.0, 4.5, 0.0], 1);
    }

    yard.walks(walker, NIMBLE, A_SECOND / 2);

    assert!(yard.at(walker).x > 3.0, "{}", yard.at(walker));
}

#[test]
fn a_ladder_of_a_box_that_lets_through_is_climbed_in_front_of_in_a_flat_scene_alone() {
    let climbs = |is_flat: bool| {
        let mut yard = if is_flat { flat() } else { Yard::empty() };
        let ladder = Solid {
            lets_through: true,
            is_climbed: true,
            ..slab([0.6, 3.0, 1.0])
        };

        yard.put((at([0.0, -0.5, 0.0]), slab([20.0, 1.0, 20.0])));
        yard.put((at([0.0, 1.5, 0.0]), ladder));

        let walker = yard.put((at([0.0; 3]), runner()));

        yard.walks(walker, [0.0; 3], 10);
        yard.walks(walker, [0.0, 4.5, 0.0], A_SECOND * 2);
        yard.at(walker).y
    };

    assert!((climbs(true) - 3.01).abs() < 1e-3);
    assert!(climbs(false) < 0.02);
}

#[test]
fn a_platform_seen_from_above_is_as_whole_as_anything() {
    let mut yard = Yard::empty();

    yard.put((
        Whole,
        Flat {
            falls: false,
            ..Flat::default()
        },
    ));
    yard.put((
        at([3.0, 0.0, 0.0]),
        Solid {
            is_a_platform: true,
            ..slab([1.0, 8.0, 1.0])
        },
    ));

    let walker = yard.put((at([0.0; 3]), runner()));

    yard.walks(walker, NIMBLE, A_SECOND);

    assert!((yard.at(walker).x - 2.25).abs() < 0.03);
}

#[test]
fn a_shape_said_to_be_a_platform_is_one_by_what_of_it_faces_up() {
    let mut yard = flat();
    let hill = FlatShape {
        form: "polygon".to_owned(),
        points: "-3 0, 3 0, 0 1.5".to_owned(),
        ..FlatShape::default()
    };

    yard.put((
        at([0.0, 0.0, 0.0]),
        hill,
        Solid {
            is_a_platform: true,
            ..meshed()
        },
    ));

    let walker = yard.put((at([-0.5, -1.5, 0.0]), runner()));

    yard.steps(1);
    yard.leaps(walker, 0.0);
    yard.world.get_mut::<Place>(walker).expect("a place").at = [-0.5, 2.0, 0.0];
    yard.walks(walker, [0.0; 3], A_SECOND);

    let stood = yard.at(walker);

    assert!(
        stands(&yard, walker) && (stood.y - 1.25).abs() < 0.08,
        "{stood}"
    );
    assert!(yard.world.get::<Embodied>(walker).is_some());
    assert!(yard.world.contains_resource::<Physics>());
}

#[test]
fn a_slope_that_is_mirrored_is_walked_up_from_the_side_it_rises_from() {
    let rows = [
        format!("{} 9m 1 1 1 8m {}", row(".", 6), row(".", 6)),
        row("1", 17),
    ]
    .join("\n");

    for (from, way) in [(1.0, 1.0_f32), (16.0, -1.0)] {
        let mut yard = flat();

        yard.put((at([0.0, 2.0, 0.0]), map(&rows, "slope 0 1 8\nslope 1 0 9")));

        let walker = yard.put((at([from, 1.0, 0.0]), runner()));
        let mut highest = f64::NEG_INFINITY;

        yard.walks(walker, [0.0; 3], A_SECOND / 2);

        for _ in 0..A_SECOND * 3 {
            yard.walks(walker, [3.0 * way, 0.0, 0.0], 1);
            highest = highest.max(yard.at(walker).y);
        }

        assert!(highest > 1.9, "{way} {highest}");
    }
}
