use bevy_ecs::entity::Entity;
use glam::{DVec3, Mat3, Vec3};
use laurus_core::{records_spans, takes_spans};
use laurus_physics::{
    Body, Cast, Form, Forms, Hearing, Moving, Past, Physics, Piece, Solid, Sounds, Touches, Walker,
    bytes_of_solids, would_meet,
};
use laurus_scene::{Flat, Model, Place, Terrain, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const A_HAIR: f64 = 0.02;
const DEEPEST_ANYTHING_RESTS: f64 = 2e-4;
const SHARE_OF_ITS_FALL_GIVEN_BACK: f64 = 0.05;

fn led() -> Body {
    Body {
        moves: "led".to_owned(),
        ..Body::default()
    }
}

fn a_bowl_of_triangles() -> Piece {
    Piece {
        points: vec![
            [-5.0, 0.0, -5.0],
            [5.0, 0.0, -5.0],
            [5.0, 0.0, 5.0],
            [-5.0, 0.0, 5.0],
        ],
        triangles: vec![[0, 2, 1], [0, 3, 2]],
        placed: vec![
            (Mat3::IDENTITY, Vec3::ZERO),
            (Mat3::from_rotation_y(1.0) * 0.5, Vec3::new(20.0, 3.0, 0.0)),
        ],
    }
}

fn shaped(file: &str, shape: &str) -> (Model, Solid) {
    (
        Model {
            file: file.to_owned(),
            ..Model::default()
        },
        Solid {
            shape: shape.to_owned(),
            ..Solid::default()
        },
    )
}

#[test]
fn a_loose_box_falls_and_comes_to_rest_on_the_ground() {
    let mut yard = Yard::with_ground();

    let dropped = yard.put((at([0.0, 5.0, 0.0]), slab([1.0; 3]), Body::default()));

    yard.steps(A_SECOND / 2);

    let falling = yard.at(dropped).y;
    let fell_for_half_a_second = 5.0 - 9.81 * 0.125;

    assert!((falling - fell_for_half_a_second).abs() < 0.1, "{falling}");

    yard.steps(A_SECOND * 3);

    let rested = yard.at(dropped);

    assert!(
        (rested - DVec3::new(0.0, 0.5, 0.0)).length() < A_HAIR,
        "{rested}"
    );

    yard.steps(A_SECOND);

    assert_eq!(yard.at(dropped), rested);
}

struct Dropped {
    what: String,
    half: f64,
    lands_at: f64,
    entity: Entity,
}

fn dropped_in_a_row(yard: &mut Yard) -> Vec<Dropped> {
    const ACROSS: [f64; 3] = [0.1, 0.5, 1.0];
    const FALLS: [f64; 6] = [0.5, 1.0, 2.0, 8.0, 16.0, 40.0];

    let mut dropped = Vec::new();

    for shape in ["ball", "box", "capsule"] {
        for across in ACROSS {
            for falls in FALLS {
                let along = dropped.len() as f64 * 3.0;
                let tall = if shape == "capsule" {
                    across * 2.0
                } else {
                    across
                };

                let entity = yard.put((
                    at([along, falls + tall / 2.0, 0.0]),
                    Solid {
                        shape: shape.to_owned(),
                        ..slab([across, tall, across])
                    },
                    Body::default(),
                ));

                dropped.push(Dropped {
                    what: format!("a {shape} {across} across fell {falls}"),
                    half: tall / 2.0,
                    lands_at: (2.0 * 9.81 * falls).sqrt(),
                    entity,
                });
            }
        }
    }

    dropped
}

#[test]
fn what_falls_into_the_ground_comes_out_of_it_before_it_sleeps_and_is_not_thrown_up() {
    for is_flat in [true, false] {
        let mut yard = Yard::empty();

        if is_flat {
            yard.put((Whole, Flat::default()));
        }

        yard.put((at([80.0, -0.5, 0.0]), slab([200.0, 1.0, 10.0])));

        let dropped = dropped_in_a_row(&mut yard);
        let mut deepest = 0.0_f64;

        for _ in 0..A_SECOND * 6 {
            yard.steps(1);

            for one in &dropped {
                let goes = yard.world.get::<Moving>(one.entity).expect("moving");
                let given_back = f64::from(goes.velocity.y) / one.lands_at;

                deepest = deepest.max(one.half - yard.at(one.entity).y);

                assert!(
                    given_back < SHARE_OF_ITS_FALL_GIVEN_BACK,
                    "{}: {given_back}",
                    one.what
                );
            }
        }

        assert!(deepest > A_HAIR, "none fell into it: {deepest}");

        for one in dropped {
            let sunk = one.half - yard.at(one.entity).y;

            assert!(sunk.abs() < DEEPEST_ANYTHING_RESTS, "{}: {sunk}", one.what);
        }
    }
}

#[test]
fn what_falls_far_from_the_middle_of_the_world_falls_as_it_does_there() {
    let far = 2_000_000.0;
    let mut yard = Yard::empty();

    yard.put((at([far, -0.5, far]), slab([100.0, 1.0, 100.0])));

    let dropped = yard.put((at([far, 2.0, far]), slab([0.2; 3]), Body::default()));

    yard.steps(A_SECOND * 3);

    let rested = yard.at(dropped) - DVec3::new(far, 0.1, far);

    assert!(rested.length() < A_HAIR, "{rested}");
}

#[test]
fn a_body_the_game_puts_elsewhere_goes_on_from_there() {
    let mut yard = Yard::with_ground();

    let load = yard.put((at([0.0, 0.5, 0.0]), slab([1.0; 3]), Body::default()));

    yard.steps(A_SECOND);
    yard.world.get_mut::<Place>(load).expect("placed").at = [10.0, 3.0, 0.0];
    yard.steps(A_SECOND * 2);

    let rested = yard.at(load);

    assert!(
        (rested - DVec3::new(10.0, 0.5, 0.0)).length() < A_HAIR,
        "{rested}"
    );

    yard.world.get_mut::<Moving>(load).expect("moving").velocity = Vec3::new(0.0, 6.0, 0.0);
    yard.steps(A_SECOND / 4);

    assert!(yard.at(load).y > 1.5);
}

#[test]
fn ground_that_is_moved_or_taken_away_holds_up_nothing_where_it_was() {
    let mut yard = Yard::empty();

    let shelf = yard.put((at([0.0, 5.0, 0.0]), slab([2.0, 0.1, 2.0])));
    let book = yard.put((at([0.0, 5.2, 0.0]), slab([0.2; 3]), Body::default()));

    yard.steps(A_SECOND);

    assert!(yard.at(book).y > 5.1);

    yard.world.get_mut::<Place>(shelf).expect("placed").at = [0.0, 3.0, 0.0];
    yard.steps(A_SECOND * 2);

    let lower = yard.at(book).y;

    assert!((lower - 3.15).abs() < A_HAIR, "{lower}");

    yard.world.despawn(shelf);
    yard.steps(A_SECOND);

    assert!(yard.at(book).y < 0.0);
}

#[test]
fn solids_below_a_body_are_one_with_it() {
    let mut yard = Yard::with_ground();

    let table = yard.put((at([0.0, 2.0, 0.0]), Body::default()));

    for [x, z] in [[-0.5, -0.5], [0.5, -0.5], [0.5, 0.5], [-0.5, 0.5]] {
        yard.put_in(table, (at([x, 0.5, z]), slab([0.1, 1.0, 0.1])));
    }

    yard.put_in(table, (at([0.0, 1.05, 0.0]), slab([1.2, 0.1, 1.2])));

    let cup = yard.put((at([0.2, 4.0, 0.2]), slab([0.1; 3]), Body::default()));

    yard.steps(A_SECOND * 4);

    let stands = yard.at(table).y;
    let held_up = yard.at(cup).y;

    assert!(stands.abs() < A_HAIR, "{stands}");
    assert!((held_up - 1.15).abs() < A_HAIR, "{held_up}");
}

#[test]
fn a_led_body_goes_where_it_is_led_and_carries_what_is_on_it() {
    let mut yard = Yard::with_ground();

    let cart = yard.put((at([0.0, 1.0, 0.0]), slab([2.0, 0.2, 2.0]), led()));
    let load = yard.put((at([0.0, 1.35, 0.0]), slab([0.5; 3]), Body::default()));

    yard.steps(A_SECOND / 2);

    for _ in 0..A_SECOND * 2 {
        yard.world.get_mut::<Place>(cart).expect("placed").at[0] += 1.0 / A_SECOND as f64;
        yard.steps(1);
    }

    let (led, carried) = (yard.at(cart), yard.at(load));

    assert!((led - DVec3::new(2.0, 1.0, 0.0)).length() < 1e-9, "{led}");
    assert!((carried.x - 2.0).abs() < 0.2, "{carried}");
    assert!((carried.y - 1.35).abs() < A_HAIR, "{carried}");
}

#[test]
fn a_body_inside_another_thing_keeps_its_place_from_it() {
    let mut yard = Yard::with_ground();

    let group = yard.put(Place {
        at: [4.0, 1.0, -2.0],
        bearing: 90.0,
        scale: 2.0,
        ..Place::default()
    });
    let dropped = yard.put_in(
        group,
        (at([1.0, 1.0, 0.0]), slab([0.5; 3]), Body::default()),
    );

    yard.steps(A_SECOND * 3);

    let rested = yard.place(dropped);

    assert!((rested.at[0] - 1.0).abs() < A_HAIR, "{rested:?}");
    assert!((rested.at[1] + 0.25).abs() < A_HAIR, "{rested:?}");
    assert!(rested.bearing.abs() < 1.0, "{rested:?}");
    assert_eq!(rested.scale, 1.0);
}

#[test]
fn how_heavy_a_body_is_said_to_be_decides_what_moves_what() {
    let pushed_by = |kilograms| {
        let mut yard = Yard::with_ground();

        let hit = yard.put((at([0.0, 0.5, 0.0]), slab([1.0; 3]), Body::default()));

        yard.put((
            at([-3.0, 0.5, 0.0]),
            slab([1.0; 3]),
            Body {
                kilograms: Some(kilograms),
                ..Body::default()
            },
            Moving {
                velocity: Vec3::new(8.0, 0.0, 0.0),
                ..Moving::default()
            },
        ));
        yard.steps(A_SECOND * 2);
        yard.at(hit).x
    };

    let (light, heavy) = (pushed_by(5.0), pushed_by(50_000.0));

    assert!(light < 0.1, "{light}");
    assert!(heavy > 1.0, "{heavy}");
}

fn a_cube() -> Piece {
    Piece {
        points: (0..8)
            .map(|corner| [0, 1, 2].map(|axis| if corner >> axis & 1 == 0 { -0.5 } else { 0.5 }))
            .collect(),
        triangles: Vec::new(),
        placed: vec![(Mat3::IDENTITY, Vec3::ZERO)],
    }
}

#[test]
fn a_model_is_solid_as_the_mesh_it_is_and_a_loose_one_as_its_hull() {
    let mut yard = Yard::empty();
    let pieces = [a_bowl_of_triangles()];
    let mut forms = Forms::default();

    forms.keep(
        "floor".to_owned(),
        Cast::Mesh,
        Form::cast(Cast::Mesh, &pieces),
    );

    forms.keep(
        "cube".to_owned(),
        Cast::Hull,
        Form::cast(Cast::Hull, &[a_cube()]),
    );
    yard.world.insert_resource(forms);

    yard.put((
        Place {
            at: [0.0, 1.0, 0.0],
            scale: 2.0,
            ..Place::default()
        },
        shaped("floor", "mesh"),
    ));

    let on_the_floor = yard.put((at([8.0, 3.0, 0.0]), shaped("cube", "hull"), Body::default()));
    let on_the_smaller = yard.put((
        at([41.0, 9.0, 0.0]),
        shaped("cube", "hull"),
        Body::default(),
    ));

    yard.steps(A_SECOND * 3);

    let (low, high) = (yard.at(on_the_floor).y, yard.at(on_the_smaller).y);

    assert!((low - 1.5).abs() < A_HAIR, "{low}");
    assert!((high - 7.5).abs() < A_HAIR, "{high}");
}

#[test]
fn a_shape_is_weighed_by_its_triangles_and_once_however_many_stand_in_it() {
    const HILLS_ACROSS: u32 = 40;

    let hills = Piece {
        points: (0..HILLS_ACROSS * HILLS_ACROSS)
            .map(|at| {
                let [x, z] = [at % HILLS_ACROSS, at / HILLS_ACROSS];

                [x as f32, ((x * 7 + z * 3) % 5) as f32, z as f32]
            })
            .collect(),
        triangles: (0..HILLS_ACROSS * (HILLS_ACROSS - 1))
            .filter(|at| at % HILLS_ACROSS + 1 < HILLS_ACROSS)
            .flat_map(|at| {
                [
                    [at, at + HILLS_ACROSS, at + 1],
                    [at + 1, at + HILLS_ACROSS, at + HILLS_ACROSS + 1],
                ]
            })
            .collect(),
        placed: vec![(Mat3::IDENTITY, Vec3::ZERO)],
    };
    let least = size_of_val(&hills.points[..]) * 2 + size_of_val(&hills.triangles[..]);
    let mut yard = Yard::empty();

    let nothing = bytes_of_solids(&yard.world);

    yard.world.resource_mut::<Forms>().keep(
        "hills".to_owned(),
        Cast::Mesh,
        Form::cast(Cast::Mesh, &[hills]),
    );

    let kept = bytes_of_solids(&yard.world) - nothing;

    for along in 0..10 {
        yard.put((
            at([f64::from(along) * 100.0, 0.0, 0.0]),
            shaped("hills", "mesh"),
        ));
    }

    yard.steps(1);

    let standing = bytes_of_solids(&yard.world) - nothing;

    assert!((least..least * 8).contains(&kept), "{kept} of {least}");
    assert!(standing > kept);
    assert!(standing < kept * 2, "{standing} of {kept}");
}

#[test]
fn a_loop_spread_over_threads_is_told_on_each_of_them() {
    let pieces: Vec<Piece> = (0..400).map(|_| a_cube()).collect();

    records_spans(true);
    drop(Form::cast(Cast::Hull, &pieces));

    let told = takes_spans();
    let of_the_loop = told
        .iter()
        .flat_map(|of| &of.spans)
        .filter(|span| span.name == "cast solid shapes")
        .count();

    records_spans(false);

    assert!(!told.is_empty());
    assert!((1..pieces.len()).contains(&of_the_loop), "{of_the_loop}");
}

#[test]
fn a_loose_thing_waits_where_it_was_put_until_its_model_is_here() {
    let mut yard = Yard::with_ground();

    let late = yard.put((at([0.0, 5.0, 0.0]), shaped("cube", "hull"), Body::default()));

    yard.steps(A_SECOND);

    assert_eq!(yard.at(late).y, 5.0);

    yard.world.resource_mut::<Forms>().keep(
        "cube".to_owned(),
        Cast::Hull,
        Form::cast(Cast::Hull, &[a_cube()]),
    );
    yard.steps(A_SECOND * 3);

    let low = yard.at(late).y;

    assert!((low - 0.5).abs() < A_HAIR, "{low}");
}

#[test]
fn a_ray_says_what_it_met_and_where() {
    let mut yard = Yard::with_ground();

    let wall = yard.put((at([0.0, 1.0, -5.0]), slab([2.0, 2.0, 1.0])));
    let gate = yard.put((
        at([0.0, 1.0, -2.0]),
        Solid {
            lets_through: true,
            ..slab([2.0; 3])
        },
    ));

    yard.steps(1);

    let physics = yard.world.resource::<Physics>();
    let from = DVec3::new(0.0, 1.0, 0.0);

    let met = physics
        .ray(from, Vec3::NEG_Z, 100.0, Past::default())
        .expect("a wall");

    assert_ne!(met.entity, gate);
    assert_eq!(met.entity, wall);
    assert!((met.distance - 4.5).abs() < 1e-6, "{met:?}");
    assert!((met.at.z + 4.5).abs() < 1e-6, "{met:?}");
    assert!((met.facing - Vec3::Z).length() < 1e-6, "{met:?}");
    assert_eq!(physics.ray(from, Vec3::NEG_Z, 4.0, Past::default()), None);
    assert_eq!(physics.ray(from, Vec3::NEG_Z, 100.0, Past::one(wall)), None);
}

#[test]
fn a_ray_of_sound_crosses_each_thing_once_and_says_what_it_is_made_of() {
    let mut yard = Yard::with_ground();

    let curtain = yard.put((
        at([0.0, 1.0, -2.0]),
        Solid {
            sounds_like: "cloth".to_owned(),
            ..slab([2.0, 2.0, 0.1])
        },
    ));
    let wall = yard.put((at([0.0, 1.0, -5.0]), slab([2.0, 2.0, 1.0])));
    let behind = yard.put((
        at([0.0, 1.0, -8.0]),
        Solid {
            sounds_like: "wood".to_owned(),
            is_climbed: true,
            ..slab([2.0, 2.0, 0.2])
        },
    ));

    yard.steps(1);

    let physics = yard.world.resource::<Physics>();
    let from = DVec3::new(0.0, 1.0, 0.0);

    let hearing = Hearing::by_the_solids(physics, None);
    let past_the_curtain = Hearing::by_the_solids(physics, Some(curtain));

    let crossed = hearing.crossed(from, DVec3::NEG_Z, 100.0, 4);
    let two = hearing.crossed(from, DVec3::NEG_Z, 100.0, 2);
    let first_by = |hearing: &Hearing<'_>| {
        hearing
            .first_met(from, DVec3::NEG_Z, 100.0)
            .map(|stopped| (stopped.met.entity, stopped.sounds))
    };

    let whose: Vec<(Entity, Sounds)> = crossed
        .iter()
        .map(|stopped| (stopped.met.entity, stopped.sounds))
        .collect();

    assert_eq!(
        whose,
        [
            (curtain, Sounds::Cloth),
            (wall, Sounds::Stone),
            (behind, Sounds::Wood)
        ]
    );
    assert!((crossed[1].met.distance - 4.5).abs() < 1e-6, "{crossed:?}");
    assert_eq!(two.len(), 2);
    assert_eq!(first_by(&hearing), Some((curtain, Sounds::Cloth)));
    assert_eq!(first_by(&past_the_curtain), Some((wall, Sounds::Stone)));
}

#[test]
fn what_lets_through_tells_who_came_in_and_who_left() {
    let mut yard = Yard::empty();

    let gate = yard.put((
        at([0.0; 3]),
        Solid {
            lets_through: true,
            ..slab([4.0, 1.0, 4.0])
        },
    ));
    let dropped = yard.put((at([0.0, 2.0, 0.0]), slab([0.2; 3]), Body::default()));
    let mut heard = Vec::new();

    for _ in 0..A_SECOND * 2 {
        yard.steps(1);

        let touches = yard.world.resource::<Touches>();

        heard.extend(touches.began.iter().map(|pair| (*pair, "came")));
        heard.extend(touches.ended.iter().map(|pair| (*pair, "left")));
    }

    let who: Vec<&str> = heard.iter().map(|(_, what)| *what).collect();

    assert_eq!(who, ["came", "left"]);
    assert!(
        heard
            .iter()
            .all(|(pair, _)| pair.contains(&gate) && pair.contains(&dropped))
    );
    assert!(yard.at(dropped).y < -1.0);
}

#[test]
fn a_body_that_is_one_no_more_is_solid_still() {
    let mut yard = Yard::with_ground();

    let block = yard.put((at([0.0, 5.0, 0.0]), slab([1.0; 3]), Body::default()));

    yard.steps(1);
    yard.world.entity_mut(block).remove::<Body>();
    yard.steps(3);

    let stays = yard.at(block);
    let lands = yard.put((at([0.0, 7.0, 0.0]), slab([0.2; 3]), Body::default()));

    yard.steps(A_SECOND * 2);

    assert_eq!(yard.at(block), stays);
    assert!((yard.at(lands).y - stays.y - 0.6).abs() < A_HAIR);
}

#[test]
fn what_is_swept_stops_where_its_round_touches() {
    let mut yard = Yard::empty();

    let post = yard.put((at([0.8, 0.0, -5.0]), slab([1.0; 3])));

    yard.steps(1);

    let physics = yard.world.resource::<Physics>();
    let sweep = |across| physics.sweep(DVec3::ZERO, Vec3::NEG_Z, 100.0, across, Past::default());

    let met = sweep(1.0).expect("the post");

    assert_eq!(sweep(0.5), None);
    assert_eq!(met.entity, post);
    assert!(
        (met.at - DVec3::new(0.3, 0.0, -4.5)).length() < 1e-3,
        "{met:?}"
    );
    assert!((met.distance - 4.1).abs() < 1e-3, "{met:?}");
}

#[test]
fn what_is_within_a_reach_is_told_nearest_first_and_each_once() {
    let mut yard = Yard::empty();

    let far = yard.put((at([0.0, 0.0, -3.0]), slab([1.0; 3])));
    let near = yard.put((at([2.0, 0.0, 0.0]), Body::default()));

    yard.put((at([0.0, 0.0, 9.0]), slab([1.0; 3])));
    yard.put((at([1.4, 1.4, 0.0]), slab([0.1; 3])));

    let one_of_its_solids = yard.put_in(near, (at([0.0; 3]), slab([1.0; 3])));

    yard.steps(1);

    let found = |reach| {
        yard.world
            .resource::<Physics>()
            .within(DVec3::ZERO, reach, Past::one(far))
    };

    assert_eq!(found(1.6).len(), 1);
    assert_eq!(found(1.6)[0].0, one_of_its_solids);
    assert_eq!(found(3.0).len(), 2);
}

#[test]
fn what_rests_on_the_ground_meets_the_wall_ahead_and_not_the_ground() {
    let mut yard = Yard::with_ground();

    let load = yard.put((at([0.0, 0.5, 0.0]), slab([1.0; 3]), Body::default()));
    let wall = yard.put((at([5.0, 1.0, 0.0]), slab([1.0, 2.0, 4.0])));

    yard.steps(A_SECOND * 2);

    let met = would_meet(&yard.world, load, Vec3::X, 100.0).expect("the wall");

    assert_eq!(met.entity, wall);
    assert!((met.distance - 4.0).abs() < A_HAIR, "{met:?}");
    assert_eq!(would_meet(&yard.world, load, Vec3::X, 3.0), None);
    assert_eq!(would_meet(&yard.world, load, Vec3::Y, 100.0), None);
}

#[test]
fn what_passes_a_layer_falls_through_what_is_on_it_and_lands_on_the_rest() {
    let mut yard = Yard::with_ground();

    yard.put((
        at([0.0, 3.0, 0.0]),
        Solid {
            layer: "nets".to_owned(),
            ..slab([10.0, 0.2, 10.0])
        },
    ));

    let caught = yard.put((at([-2.0, 4.0, 0.0]), slab([1.0; 3]), Body::default()));
    let falls = yard.put((
        at([2.0, 4.0, 0.0]),
        Solid {
            passes: "nets".to_owned(),
            ..slab([1.0; 3])
        },
        Body::default(),
    ));
    let walks = yard.put((
        at([0.0, 4.0, 0.0]),
        Walker {
            passes: "ropes, nets".to_owned(),
            ..Walker::default()
        },
    ));

    yard.steps(A_SECOND * 3);

    assert!((yard.at(caught).y - 3.6).abs() < A_HAIR);
    assert!((yard.at(falls).y - 0.5).abs() < A_HAIR);
    assert!(yard.at(walks).y < 0.1, "{}", yard.at(walks).y);

    yard.world.get_mut::<Solid>(caught).expect("a solid").passes = "nets".to_owned();
    yard.steps(A_SECOND * 3);

    assert!((yard.at(caught).y - 0.5).abs() < A_HAIR);
}

#[test]
fn what_falls_on_a_terrain_comes_to_rest_where_its_heights_are() {
    let mut yard = Yard::empty();
    let mut forms = Forms::default();

    forms.keep(
        "steps.png".to_owned(),
        Cast::Mesh,
        Form::ground(9, 5, |x, _| if x < 4 { 0.25 } else { 0.75 }).expect("ground"),
    );
    yard.world.insert_resource(forms);
    yard.put((
        Place {
            scale: 2.0,
            ..Place::default()
        },
        Terrain {
            heights: "steps.png".to_owned(),
            across: 40.0,
            rises: 10.0,
            ..Terrain::default()
        },
        Solid {
            shape: "mesh".to_owned(),
            ..Solid::default()
        },
    ));

    let [low, high, beyond] = [[-25.0, 12.0], [25.0, 12.0], [0.0, 25.0]]
        .map(|[x, z]| yard.put((at([x, 20.0, z]), slab([1.0; 3]), Body::default())));

    yard.steps(A_SECOND * 5);

    let [low, high, beyond] = [low, high, beyond].map(|body| yard.at(body).y);

    assert!((low - 5.5).abs() < A_HAIR, "{low}");
    assert!((high - 15.5).abs() < A_HAIR, "{high}");
    assert!(beyond < -10.0, "{beyond}");
}

fn the_ray_and_the_ear_take(yard: &Yard, from: DVec3, toward: Vec3) -> (Option<Sounds>, Sounds) {
    let physics = yard.world.resource::<Physics>();

    let met = physics
        .ray(from, toward, 100.0, Past::default())
        .expect("the ray meets it");
    let heard = Hearing::by_the_solids(physics, None)
        .first_met(from, toward.as_dvec3(), 100.0)
        .expect("the ear meets it");

    assert_eq!(met.entity, heard.met.entity);

    (met.made_of, heard.sounds)
}

#[test]
fn a_ray_says_each_solid_is_made_of_what_the_ear_takes_it_for() {
    for name in Sounds::NAMES.into_iter().chain([""]) {
        let mut yard = Yard::empty();
        let solid = match name {
            "" => slab([2.0; 3]),
            said => Solid {
                sounds_like: said.to_owned(),
                ..slab([2.0; 3])
            },
        };

        yard.put((at([0.0, 0.0, -5.0]), solid));
        yard.steps(1);

        let (ray, ear) = the_ray_and_the_ear_take(&yard, DVec3::ZERO, Vec3::NEG_Z);

        assert_eq!(ray, Some(ear), "{name}");
        assert_eq!(ear, Sounds::named(name));
    }
}

#[test]
fn a_ray_says_a_triangle_of_a_model_is_made_of_what_its_solid_says() {
    let mut yard = Yard::empty();
    let mut forms = Forms::default();

    forms.keep(
        "floor".to_owned(),
        Cast::Mesh,
        Form::cast(Cast::Mesh, &[a_bowl_of_triangles()]),
    );
    yard.world.insert_resource(forms);

    let (model, solid) = shaped("floor", "mesh");

    yard.put((
        at([0.0; 3]),
        model,
        Solid {
            sounds_like: "earth".to_owned(),
            ..solid
        },
    ));
    yard.steps(1);

    let (ray, ear) = the_ray_and_the_ear_take(&yard, DVec3::Y * 5.0, Vec3::NEG_Y);

    assert_eq!((ray, ear), (Some(Sounds::Earth), Sounds::Earth));
}

#[test]
fn a_walker_is_made_of_nothing_a_ray_can_say_and_the_ear_takes_it_for_stone() {
    let mut yard = Yard::with_ground();

    yard.put((at([0.0, 0.0, -5.0]), Walker::default()));
    yard.steps(1);

    let (ray, ear) = the_ray_and_the_ear_take(&yard, DVec3::Y, Vec3::NEG_Z);

    assert_eq!((ray, ear), (None, Sounds::Stone));
}
