use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{
    Allows, Body, Hinge, Moving, Past, Physics, Rail, Rope, Solid, Spring, Walker, Walking, Weld,
    joint_of, would_meet,
};
use laurus_scene::{Flat, FlatShape, Place, Tilemap, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const DEPTHS: [f64; 5] = [0.0, 0.05, -0.3, 2.0, -40.0];

fn flat(falls: bool) -> Yard {
    let mut yard = Yard::empty();

    yard.put((
        Whole,
        Flat {
            falls,
            ..Flat::default()
        },
    ));
    yard
}

fn with_ground() -> Yard {
    let mut yard = flat(true);

    yard.put((at([0.0, -0.5, 0.0]), slab([200.0, 1.0, 1.0])));
    yard
}

fn tiles(rows: &str) -> (Tilemap, Solid) {
    let tilemap = Tilemap {
        tiles: rows.to_owned(),
        ..Tilemap::default()
    };

    (tilemap, meshed())
}

fn meshed() -> Solid {
    Solid {
        shape: "mesh".to_owned(),
        ..Solid::default()
    }
}

fn ball(across: f64) -> Solid {
    Solid {
        shape: "ball".to_owned(),
        size: [across; 3],
        ..Solid::default()
    }
}

fn row_of_tiles(many: usize) -> String {
    vec!["1"; many].join(" ")
}

fn is_in_its_plane(yard: &Yard, entity: Entity, depth: f64) -> bool {
    let place = yard.place(entity);

    place.at[2] == depth && place.bearing == 0.0 && place.pitch == 0.0
}

#[test]
fn a_body_in_a_flat_scene_never_leaves_its_plane_under_any_push() {
    let mut yard = with_ground();

    let bodies: Vec<(Entity, f64)> = DEPTHS
        .into_iter()
        .enumerate()
        .flat_map(|(nth, depth)| {
            [slab([1.0, 0.6, 0.02]), ball(0.7), slab([0.3, 2.0, 5.0])]
                .into_iter()
                .enumerate()
                .map(move |(which, solid)| (nth * 3 + which, depth, solid))
        })
        .map(|(nth, depth, solid)| {
            let stands = Place {
                roll: nth as f32 * 17.0,
                ..at([nth as f64 * 0.4 - 3.0, 1.0 + nth as f64 * 0.8, depth])
            };

            (yard.put((stands, solid, Body::default())), depth)
        })
        .collect();

    yard.steps(1);

    for step in 0..A_SECOND * 6 {
        if step % 20 == 0 {
            for (nth, (body, _)) in bodies.iter().enumerate() {
                let turn = (step * 7 + nth * 13) as f32;

                yard.world.entity_mut(*body).insert(Moving {
                    velocity: Vec3::new(turn.sin() * 9.0, turn.cos() * 9.0, 30.0),
                    spin: Vec3::new(20.0, -30.0, turn.sin() * 10.0),
                });
            }
        }

        yard.steps(1);

        for (body, depth) in &bodies {
            assert!(
                is_in_its_plane(&yard, *body, *depth),
                "step {step}: {:?}",
                yard.place(*body)
            );
            assert!(yard.at(*body).y > 0.0, "{:?}", yard.place(*body));
        }
    }
}

#[test]
fn things_at_other_depths_of_a_flat_scene_still_meet() {
    let mut yard = with_ground();

    let near = yard.put((at([0.0, 0.5, 5.0]), slab([1.0; 3]), Body::default()));
    let far = yard.put((at([0.1, 1.5, -5.0]), slab([1.0; 3]), Body::default()));

    yard.steps(A_SECOND * 2);

    assert!((yard.at(near).y - 0.5).abs() < 0.02, "{}", yard.at(near));
    assert!((yard.at(far).y - 1.5).abs() < 0.03, "{}", yard.at(far));
}

#[test]
fn a_thing_as_thin_as_paper_stands_and_weighs_as_it_is_written() {
    let mut yard = flat(true);
    let paper = slab([1.0, 1.0, 0.01]);
    let on_a_spring = |yard: &mut Yard, x: f64, kilograms: Option<f32>| {
        let spring = yard.put((
            at([x, 0.0, 0.0]),
            Spring {
                stiffness: 700.0,
                damping: 100.0,
                ..Spring::default()
            },
        ));
        let body = Body {
            kilograms,
            ..Body::default()
        };

        yard.put_in(spring, (at([0.0, -1.0, 0.0]), paper.clone(), body))
    };

    let light = on_a_spring(&mut yard, 0.0, None);
    let heavy = on_a_spring(&mut yard, 5.0, Some(21.0));

    yard.steps(A_SECOND * 10);

    let sags = |entity| -1.0 - yard.at(entity).y;

    assert!(
        (sags(light) - 7.0 * 9.81 / 700.0).abs() < 2e-3,
        "{}",
        sags(light)
    );
    assert!(
        (sags(heavy) - 21.0 * 9.81 / 700.0).abs() < 4e-3,
        "{}",
        sags(heavy)
    );
}

#[test]
fn a_walker_crosses_a_row_of_solid_tiles_without_a_snag_at_any_speed() {
    for speed in [0.05_f32, 0.4, 1.0, 2.7, 5.0, 9.0, 17.0, 40.0] {
        for depth in [0.0, 0.7] {
            let mut yard = flat(true);

            yard.put((at([-1.0, 0.0, depth]), tiles(&row_of_tiles(200))));

            let walker = yard.put((at([0.0, 0.0, 0.3]), Walker::default()));

            yard.walks(walker, [0.0; 3], A_SECOND / 2);

            let stands = yard.at(walker).y;

            yard.walks(walker, [speed, 0.0, 3.0], A_SECOND / 2);

            for _ in 0..A_SECOND * 2 {
                let before = yard.at(walker);

                yard.walks(walker, [speed, 0.0, 3.0], 1);

                let after = yard.at(walker);
                let gone = f64::from(speed) / A_SECOND as f64;

                assert!(
                    (after.x - before.x - gone).abs() < gone * 0.01,
                    "{speed} {before} {after}"
                );
                assert!((after.y - stands).abs() < 1e-4, "{speed} {before} {after}");
                assert_eq!(after.z, 0.3);
            }
        }
    }
}

#[test]
fn a_box_and_a_ball_slide_over_a_row_of_solid_tiles_without_catching_on_a_seam() {
    for speed in [1.0_f32, 3.0, 8.0, 20.0] {
        let mut yard = flat(true);
        let ice = Solid {
            friction: 0.0,
            ..slab([0.7, 0.5, 1.0])
        };

        yard.put((
            at([-1.0, 0.0, 0.0]),
            tiles(&row_of_tiles(200)).0,
            Solid {
                friction: 0.0,
                ..meshed()
            },
        ));

        let crate_of_ice = yard.put((at([0.0, 0.251, 0.0]), ice, Body::default()));
        let rolling = yard.put((
            at([10.0, 0.351, 0.0]),
            Solid {
                friction: 0.0,
                ..ball(0.7)
            },
            Body::default(),
        ));

        yard.steps(A_SECOND / 2);

        for body in [crate_of_ice, rolling] {
            yard.world.entity_mut(body).insert(Moving {
                velocity: Vec3::X * speed,
                spin: Vec3::ZERO,
            });
        }

        let [stood, lay] = [yard.at(crate_of_ice).y, yard.at(rolling).y];

        for _ in 0..A_SECOND * 3 {
            yard.steps(1);

            for (body, rests_at) in [(crate_of_ice, stood), (rolling, lay)] {
                let moving = yard.world.get::<Moving>(body).expect("it moves");

                assert!(
                    (moving.velocity.x - speed).abs() < speed * 0.02,
                    "{speed} {moving:?}"
                );
                assert!(moving.spin.z.abs() < 0.05, "{speed} {moving:?}");
                assert!(
                    (yard.at(body).y - rests_at).abs() < 0.01,
                    "{speed} {}",
                    yard.at(body)
                );
            }
        }
    }
}

#[test]
fn solid_tiles_stop_a_walker_at_a_wall_and_hold_them_on_a_ledge() {
    let mut yard = flat(true);

    yard.put((
        at([0.0, 4.0, 0.0]),
        tiles(". . . . . . 1\n. . 1 1 . . 1\n. . . . . . 1\n. . . . . . 1\n1 1 1 1 1 1 1\n"),
    ));

    let walker = yard.put((at([0.5, 0.0, 0.0]), Walker::default()));

    yard.walks(walker, [4.0, 0.0, 0.0], A_SECOND * 3);

    let stopped = yard.at(walker);

    assert!((stopped.x - (6.0 - 0.25)).abs() < 0.03, "{stopped}");
    assert!(stopped.y.abs() < 0.02, "{stopped}");

    yard.walks(walker, [0.0; 3], A_SECOND);
    yard.world.get_mut::<Place>(walker).expect("a place").at = [3.0, 4.5, 0.0];
    yard.walks(walker, [0.0; 3], A_SECOND);

    assert!(
        (yard.at(walker).y - 3.0).abs() < 0.02,
        "{}",
        yard.at(walker)
    );
}

#[test]
fn tiles_painted_anew_are_felt_anew() {
    let mut yard = flat(true);

    let map = yard.put((at([-1.0, 0.0, 0.0]), tiles("1 1 1")));
    let walker = yard.put((at([0.5, 0.0, 0.0]), Walker::default()));

    yard.walks(walker, [0.0; 3], A_SECOND);

    let stood = yard.at(walker).y;

    yard.world.get_mut::<Tilemap>(map).expect("a tilemap").tiles = "1 . .".to_owned();
    yard.walks(walker, [0.0; 3], A_SECOND);

    assert!(stood.abs() < 0.02, "{stood}");
    assert!(yard.at(walker).y < -3.0, "{}", yard.at(walker));
}

#[test]
fn a_flat_shape_is_solid_as_it_is_drawn() {
    let mut yard = flat(true);
    let slope = FlatShape {
        form: "polygon".to_owned(),
        points: "0 0, 10 0, 10 5".to_owned(),
        ..FlatShape::default()
    };
    let wedge = FlatShape {
        form: "polygon".to_owned(),
        points: "-1 -1, 1 -1, 0 1".to_owned(),
        ..FlatShape::default()
    };

    yard.put((at([0.0, 0.0, 0.0]), slope, meshed()));
    yard.put((at([-10.0, 0.0, 0.0]), slab([20.0, 0.02, 1.0])));

    let walker = yard.put((at([-1.0, 0.1, 0.0]), Walker::default()));
    let loose = yard.put((
        at([-15.0, 1.5, 0.0]),
        wedge,
        Solid {
            shape: "hull".to_owned(),
            ..Solid::default()
        },
        Body::default(),
    ));

    yard.walks(walker, [3.0, 0.0, 0.0], A_SECOND * 2);

    let up = yard.at(walker);

    assert!(up.x > 3.0 && (up.y - up.x / 2.0).abs() < 0.2, "{up}");
    assert!((yard.at(loose).y - 1.01).abs() < 0.02, "{}", yard.at(loose));
}

#[test]
fn a_hinge_in_a_flat_scene_swings_within_it_whatever_way_its_up_is() {
    let mut yard = flat(true);

    let post = yard.put((
        at([0.0, 5.0, 0.4]),
        Hinge {
            least: Some(-60.0),
            most: Some(60.0),
            ..Hinge::default()
        },
    ));
    let sign = yard.put_in(
        post,
        (at([1.0, 0.0, 0.1]), slab([1.0, 0.2, 0.1]), Body::default()),
    );
    let mut lowest = f64::INFINITY;

    for _ in 0..A_SECOND * 4 {
        yard.steps(1);

        let hangs = yard.at(sign);

        assert!((hangs.length() - 1.01_f64.sqrt()).abs() < 0.02, "{hangs}");
        assert!(is_in_its_plane(&yard, sign, 0.1), "{hangs}");

        lowest = lowest.min(hangs.y);
    }

    let joint = joint_of(&yard.world, post).expect("a joint");
    let Allows::Turning(turning) = joint.holds[0].allows else {
        panic!("it turns: {joint:?}");
    };

    assert!(
        (lowest + 60.0_f64.to_radians().sin()).abs() < 0.03,
        "{lowest}"
    );
    assert!(
        (turning.stands.to_degrees() - 60.0).abs() < 2.0,
        "{turning:?}"
    );
    assert!((turning.arm_at(turning.stands).y - yard.at(sign).y).abs() < 0.02);
    assert_eq!(joint.at, DVec3::new(0.0, 5.0, 0.4));
}

#[test]
fn a_rail_a_rope_a_spring_and_a_weld_hold_within_the_plane() {
    let mut yard = flat(true);
    let post = |x: f64| Place {
        roll: 90.0,
        ..at([x, 10.0, 0.0])
    };

    let rail = yard.put((post(0.0), Rail::default()));
    let rope = yard.put((
        at([20.0, 10.0, 1.0]),
        Rope {
            length: 2.0,
            ..Rope::default()
        },
    ));
    let spring = yard.put((at([30.0, 10.0, -1.0]), Spring::default()));
    let weld = yard.put((at([40.0, 10.0, 0.0]), Weld::default()));

    let hung = [rail, rope, spring, weld].map(|joint| {
        let held = yard.put_in(
            joint,
            (at([0.0, 0.0, 0.2]), slab([0.4; 3]), Body::default()),
        );

        yard.world.entity_mut(held).insert(Moving {
            velocity: Vec3::new(3.0, 0.0, 8.0),
            spin: Vec3::splat(3.0),
        });
        held
    });

    yard.steps(A_SECOND * 2);

    let [on_the_rail, on_the_rope, on_the_spring, welded] = hung.map(|held| yard.at(held));

    assert!(
        on_the_rail.y.abs() > 3.0 && on_the_rail.x.abs() < 0.02,
        "{on_the_rail}"
    );
    assert!(on_the_rope.truncate().length() < 2.05, "{on_the_rope}");
    assert!(on_the_spring.length() < 10.0, "{on_the_spring}");
    assert!(welded.truncate().length() < 0.02, "{welded}");

    for held in hung {
        assert!(is_in_its_plane(&yard, held, 0.2), "{:?}", yard.place(held));
    }
}

#[test]
fn a_plane_seen_from_above_lets_nothing_fall_and_walks_up_and_down_as_across() {
    let mut yard = flat(false);

    yard.put((at([5.0, 0.0, 0.0]), slab([1.0, 20.0, 1.0])));

    let walker = yard.put((at([0.0, 0.0, 0.2]), Walker::default()));
    let lying = yard.put((at([-5.0, 0.0, 0.0]), slab([1.0; 3]), Body::default()));

    yard.walks(walker, [0.0, 3.0, 0.0], A_SECOND);

    let up = yard.at(walker);

    assert!(
        (2.6..3.01).contains(&up.y) && up.x == 0.0 && up.z == 0.2,
        "{up}"
    );
    assert_eq!(yard.at(lying), DVec3::new(-5.0, 0.0, 0.0));
    assert!(yard.world.get::<Walking>(walker).expect("it walks").stands);

    yard.walks(walker, [3.0, -3.0, 0.0], A_SECOND * 3);

    let along = yard.at(walker);

    assert!((along.x - (4.5 - 0.25)).abs() < 0.03, "{along}");
    assert!(along.y < -5.0, "it slid along the wall: {along}");
}

#[test]
fn who_is_found_inside_a_solid_seen_from_above_is_put_out_of_it_and_not_thrown() {
    let mut yard = flat(false);

    yard.put((at([0.0, -0.5, 0.0]), slab([50.0, 1.0, 1.0])));

    let walker = yard.put((at([0.0; 3]), Walker::default()));

    yard.walks(walker, [0.0; 3], A_SECOND);

    let stands = yard.at(walker);

    assert!(
        (stands.y - 0.255).abs() < 1e-3 && stands.x == 0.0,
        "{stands}"
    );
}

#[test]
fn what_is_shoved_over_a_plane_seen_from_above_slides_to_rest() {
    let mut yard = flat(false);
    let skates = |gravity: f32| Body {
        gravity,
        ..Body::default()
    };

    let lying = yard.put((at([0.0, 0.0, 0.0]), slab([1.0; 3]), skates(1.0)));
    let adrift = yard.put((at([0.0, 5.0, 0.0]), slab([1.0; 3]), skates(0.0)));

    yard.steps(1);

    for body in [lying, adrift] {
        yard.world.entity_mut(body).insert(Moving {
            velocity: Vec3::new(4.0, 0.0, 0.0),
            spin: Vec3::Z * 3.0,
        });
    }

    yard.steps(A_SECOND * 3);

    let [slid, went] = [lying, adrift].map(|body| yard.at(body).x);
    let far = 4.0 * 4.0 / (2.0 * 0.7 * 9.81);

    assert!((slid - far).abs() < 0.1, "{slid} {far}");
    assert_eq!(yard.world.get::<Moving>(lying), Some(&Moving::default()));
    assert!(went > 11.0, "{went}");
}

#[test]
fn what_is_asked_of_a_flat_scene_is_asked_within_its_plane() {
    let mut yard = flat(true);

    let wall = yard.put((at([5.0, 0.0, -3.0]), slab([1.0, 4.0, 0.1])));
    let body = yard.put((
        at([0.0, 0.0, 2.0]),
        slab([1.0; 3]),
        Body {
            gravity: 0.0,
            ..Body::default()
        },
    ));

    yard.steps(1);

    let physics = yard.world.resource::<Physics>();
    let from = DVec3::new(0.0, 0.0, 7.0);
    let past = Past::one(body);

    let met = physics
        .ray(from, Vec3::new(1.0, 0.0, 5.0), 100.0, past)
        .expect("a wall");
    let swept = physics
        .sweep(from, Vec3::X, 100.0, 0.5, past)
        .expect("a wall");
    let near = physics.within(from, 5.0, past);
    let would = would_meet(&yard.world, body, Vec3::X, 100.0).expect("a wall");

    assert_eq!((met.entity, met.at), (wall, DVec3::new(4.5, 0.0, 7.0)));
    assert_eq!((swept.entity, swept.at.z), (wall, 7.0));
    assert!((swept.distance - 4.25).abs() < 1e-6);
    assert_eq!(near.first().map(|(entity, _)| *entity), Some(wall));
    assert!((would.distance - 4.0).abs() < 1e-3);
}

#[test]
fn a_scene_made_flat_and_no_longer_flat_is_felt_as_it_is() {
    let mut yard = Yard::empty();

    let ground = yard.put((at([0.0, -0.5, -20.0]), slab([200.0, 1.0, 1.0])));
    let falling = yard.put((at([0.0, 1.0, 0.0]), slab([1.0; 3]), Body::default()));
    let whole = yard.put(Whole);

    yard.world.entity_mut(whole).insert(Flat::default());
    yard.steps(A_SECOND);

    let held = yard.at(falling);

    yard.world.entity_mut(whole).remove::<Flat>();
    yard.steps(A_SECOND);

    let fell = yard.at(falling);

    assert!((held.y - 0.5).abs() < 0.02, "{held}");
    assert!(fell.y < -3.0, "{fell}");
    assert_eq!(yard.at(ground), DVec3::new(0.0, -0.5, -20.0));
}
