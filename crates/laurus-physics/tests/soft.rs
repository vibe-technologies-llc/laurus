use std::{f32::consts::TAU, sync::Arc, time::Instant};

use bevy_ecs::{bundle::Bundle, entity::Entity};
use glam::{DVec3, Vec3};
use laurus_physics::{
    Body, Crumpled, FINEST_LATTICE, Forms, Hollow, Innards, LiesSoft, MOST_NODES_OF_A_SOFT_ONE,
    Moving, Past, Physics, Pin, Shove, Soft, Softened, Touches, Walker, shove, touching,
};
use laurus_scene::{Dress, Model, Place};

use crate::yard::{A_SECOND, Yard, at, slab};

struct Shape {
    points: Vec<[f32; 3]>,
    triangles: Vec<[u32; 3]>,
}

fn block([wide, high, deep]: [f32; 3]) -> Shape {
    let points = (0..8)
        .map(|corner| {
            [
                (corner & 1) as f32 * wide - wide / 2.0,
                (corner >> 1 & 1) as f32 * high - high / 2.0,
                (corner >> 2 & 1) as f32 * deep - deep / 2.0,
            ]
        })
        .collect();
    let faces = [
        [0, 2, 3, 1],
        [4, 5, 7, 6],
        [0, 1, 5, 4],
        [2, 6, 7, 3],
        [0, 4, 6, 2],
        [1, 3, 7, 5],
    ];

    Shape {
        points,
        triangles: faces
            .into_iter()
            .flat_map(|[a, b, c, d]| [[a, b, c], [a, c, d]])
            .collect(),
    }
}

fn rounded(across: u32, along: u32, stands: impl Fn(f32, f32) -> Vec3) -> Shape {
    let points = (0..=along)
        .flat_map(|row| (0..=across).map(move |column| (row, column)))
        .map(|(row, column)| {
            stands(column as f32 / across as f32, row as f32 / along as f32).to_array()
        })
        .collect();
    let triangles = (0..along)
        .flat_map(|row| (0..across).map(move |column| row * (across + 1) + column))
        .flat_map(|corner| {
            let over = corner + across + 1;

            [[corner, corner + 1, over], [corner + 1, over + 1, over]]
        })
        .collect();

    Shape { points, triangles }
}

fn ball(round: f32) -> Shape {
    rounded(24, 12, |around, down| {
        let (around, down) = (around * TAU, down * TAU / 2.0);

        Vec3::new(
            down.sin() * around.cos(),
            down.cos(),
            down.sin() * around.sin(),
        ) * round
    })
}

fn put_soft(yard: &mut Yard, name: &str, shape: &Shape, soft: Soft, rest: impl Bundle) -> Entity {
    let innards = Innards::of(&shape.points, &shape.triangles, soft.fine).expect("a lattice");
    let dress = Dress {
        file: name.to_owned(),
        ..Dress::default()
    };

    yard.world
        .resource_mut::<Forms>()
        .is_filled_with(dress, soft.fine, Some(Arc::new(innards)));
    yard.put((
        Model {
            file: name.to_owned(),
            ..Model::default()
        },
        soft,
        rest,
    ))
}

fn softened(yard: &Yard, entity: Entity) -> &Softened {
    yard.world.get(entity).expect("it is soft")
}

fn crate_of(kilograms: f32) -> impl Bundle {
    (
        slab([0.5; 3]),
        Body {
            kilograms: Some(kilograms),
            ..Body::default()
        },
    )
}

const SLAB_OF_FOAM: [f32; 3] = [1.2, 0.4, 1.2];

fn foam(stiff: f32) -> Soft {
    Soft {
        stiff,
        fine: 6,
        ..Soft::default()
    }
}

fn torus(ring: f32, round: f32) -> Shape {
    rounded(32, 16, |around, about| {
        let (around, about) = (around * TAU, about * TAU);
        let out = ring + round * about.cos();

        Vec3::new(out * around.cos(), round * about.sin(), out * around.sin())
    })
}

fn led() -> Body {
    Body {
        moves: "led".to_owned(),
        ..Body::default()
    }
}

fn moves(yard: &Yard, entity: Entity) -> Moving {
    *yard.world.get(entity).expect("it moves")
}

fn high(yard: &Yard, entity: Entity) -> f64 {
    let [least, most] = softened(yard, entity).reach().expect("it reaches");

    most.y - least.y
}

fn is_whole(yard: &Yard, entity: Entity) -> bool {
    softened(yard, entity).nodes().all(DVec3::is_finite)
}

#[test]
fn a_crate_comes_to_rest_on_a_cushion_and_so_does_the_cushion() {
    let mut yard = Yard::with_ground();

    let cushion = put_soft(
        &mut yard,
        "cushion",
        &block(SLAB_OF_FOAM),
        foam(0.4),
        at([0.0, 0.21, 0.0]),
    );
    let on = yard.put((at([0.0, 0.8, 0.0]), crate_of(20.0)));

    yard.steps(5 * A_SECOND);

    let stands = yard.at(on);

    assert!(stands.y > 0.55 && stands.y < 0.65, "{stands}");
    assert!(softened(&yard, cushion).is_at_rest());

    for _ in 0..10 * A_SECOND {
        yard.steps(1);

        assert_eq!(yard.at(on), stands);
        assert_eq!(moves(&yard, on), Moving::default());
    }
}

#[test]
fn a_cushion_keeps_its_room_under_a_load_and_its_shape_when_the_load_is_gone() {
    let mut yard = Yard::with_ground();

    let cushion = put_soft(
        &mut yard,
        "cushion",
        &block(SLAB_OF_FOAM),
        foam(0.4),
        at([0.0, 0.21, 0.0]),
    );
    let on = yard.put((at([0.0, 0.7, 0.0]), crate_of(60.0)));
    let whole = SLAB_OF_FOAM.iter().product::<f32>();

    yard.steps(3 * A_SECOND);

    let room = softened(&yard, cushion).room();
    let pressed = high(&yard, cushion);

    assert!((room / whole - 1.0).abs() < 0.03, "{room} of {whole}");
    assert!(yard.at(on).y < 0.64);

    yard.world.despawn(on);
    yard.steps(4 * A_SECOND);

    let nodes: Vec<DVec3> = softened(&yard, cushion).nodes().collect();
    let top = nodes.iter().map(|at| at.y).fold(0.0, f64::max);
    let lowest_of_the_top = nodes
        .iter()
        .map(|at| at.y)
        .filter(|high| *high > 0.3)
        .fold(1.0, f64::min);

    assert!((high(&yard, cushion) - 0.4).abs() < 0.03, "{pressed}");
    assert!(top - lowest_of_the_top < 0.03);
}

#[test]
fn a_heavy_crate_sinks_a_cushion_deeper_and_still_stands_above_the_ground() {
    let sunk = |kilograms: f32| {
        let mut yard = Yard::with_ground();

        put_soft(
            &mut yard,
            "cushion",
            &block(SLAB_OF_FOAM),
            foam(0.4),
            at([0.0, 0.21, 0.0]),
        );

        let on = yard.put((at([0.0, 0.7, 0.0]), crate_of(kilograms)));

        yard.steps(4 * A_SECOND);
        yard.at(on).y - 0.25
    };

    let [light, heavy, heaviest] = [5.0, 100.0, 3000.0].map(sunk);

    assert!(light > heavy + 0.02, "{light} {heavy}");
    assert!(heavy > heaviest, "{heavy} {heaviest}");
    assert!(heaviest > -0.02, "{heaviest}");
}

#[test]
fn a_thrown_ball_gives_a_loose_crate_what_it_loses() {
    let mut yard = Yard::empty();

    let thrown = put_soft(
        &mut yard,
        "ball",
        &ball(0.3),
        Soft::default(),
        at([-1.0, 50.0, 0.0]),
    );
    let struck = yard.put((at([0.0, 50.0, 0.0]), crate_of(15.0)));

    yard.steps(1);

    let goes = Moving {
        velocity: Vec3::new(8.0, 0.0, 0.0),
        ..moves(&yard, thrown)
    };

    *yard.world.get_mut::<Moving>(thrown).expect("it moves") = goes;

    let weighs = softened(&yard, thrown).kilograms();

    yard.steps(A_SECOND);

    let [ball, other] = [thrown, struck].map(|one| moves(&yard, one).velocity.x);

    let kept = weighs * ball + 15.0 * other;

    assert!(other > 1.0, "{other}");
    assert!(other > ball + 0.3, "it springs off: {ball} {other}");
    assert!((kept / (weighs * 8.0) - 1.0).abs() < 0.02, "{kept}");
}

#[test]
fn a_crate_thrown_at_something_soft_does_not_go_through_it() {
    let mut yard = Yard::empty();

    let wall = put_soft(
        &mut yard,
        "wall",
        &block([0.4, 2.0, 2.0]),
        foam(0.5),
        at([0.0, 50.0, 0.0]),
    );
    let thrown = yard.put((at([-2.0, 50.0, 0.0]), slab([0.2; 3]), Body::default()));

    yard.steps(1);
    yard.world
        .get_mut::<Moving>(thrown)
        .expect("it moves")
        .velocity
        .x = 30.0;

    for _ in 0..A_SECOND {
        yard.steps(1);

        assert!(yard.at(thrown).x < yard.at(wall).x);
        assert!(is_whole(&yard, wall));
    }
}

fn squeezed(yard: &mut Yard, soft: Soft) -> (Entity, Entity) {
    let jelly = put_soft(yard, "jelly", &block([0.5; 3]), soft, at([0.0, 0.26, 0.0]));
    let press = yard.put((at([0.0, 0.8, 0.0]), slab([2.0, 0.2, 2.0]), led()));

    (jelly, press)
}

fn presses_down(yard: &mut Yard, press: Entity, to: f64, steps: usize) {
    let from = yard.at(press).y;

    for step in 1..=steps {
        let share = step as f64 / steps as f64;

        yard.world.get_mut::<Place>(press).expect("it stands").at[1] = from + (to - from) * share;
        yard.steps(1);
    }
}

#[test]
fn a_jelly_pressed_nearly_flat_neither_bursts_nor_slips_through_and_comes_back() {
    let mut yard = Yard::with_ground();

    let (jelly, press) = squeezed(&mut yard, foam(0.1));

    presses_down(&mut yard, press, 0.16, 60);
    yard.steps(A_SECOND);

    let [least, most] = softened(&yard, jelly).reach().expect("it reaches");

    assert!(is_whole(&yard, jelly));
    assert!(least.y > -0.02 && most.y < 0.09, "{least} {most}");
    assert!(most.x - least.x < 5.0, "{least} {most}");

    presses_down(&mut yard, press, 2.0, 60);
    yard.steps(4 * A_SECOND);

    let mut unpressed = Yard::with_ground();

    let (other, _) = squeezed(&mut unpressed, foam(0.1));

    unpressed.steps(4 * A_SECOND);

    let room = softened(&yard, jelly).room();
    let [high, as_high] = [(&yard, jelly), (&unpressed, other)].map(|(yard, one)| high(yard, one));

    assert!((room / 0.125 - 1.0).abs() < 0.05, "{room}");
    assert!((high - as_high).abs() < 0.03, "{high} {as_high}");
}

#[test]
fn a_jelly_thrown_down_as_fast_as_it_goes_holds_together() {
    let mut yard = Yard::with_ground();

    let jelly = put_soft(
        &mut yard,
        "jelly",
        &ball(0.4),
        foam(0.0),
        at([0.0, 5.0, 0.0]),
    );

    yard.steps(1);
    yard.world
        .get_mut::<Moving>(jelly)
        .expect("it moves")
        .velocity = Vec3::new(20.0, -55.0, 0.0);

    for _ in 0..5 * A_SECOND {
        yard.steps(1);

        assert!(is_whole(&yard, jelly));
    }

    let [least, most] = softened(&yard, jelly).reach().expect("it reaches");

    assert!(least.y > -0.05, "{least}");
    assert!((most - least).max_element() < 1.5, "{least} {most}");
    assert!(softened(&yard, jelly).room() > 0.2);
}

#[test]
fn it_goes_on_the_same_from_how_it_lay_in_the_midst_of_a_squeeze() {
    let mut yard = Yard::with_ground();

    let (jelly, press) = squeezed(&mut yard, foam(0.2));

    presses_down(&mut yard, press, 0.4, 20);

    let lay: Crumpled = softened(&yard, jelly).lies().expect("it lies");
    let mut again = Yard::with_ground();

    let (jelly_again, press_again) = squeezed(&mut again, foam(0.2));
    let place = yard.place(jelly).clone();
    let stands = yard.place(press).clone();

    again
        .world
        .entity_mut(jelly_again)
        .insert((LiesSoft(lay), place));
    again.world.entity_mut(press_again).insert(stands);

    for step in 0..2 * A_SECOND {
        let to = 0.4 + f64::from(step as u32) * 0.01;

        for (yard, press) in [(&mut yard, press), (&mut again, press_again)] {
            yard.world.get_mut::<Place>(press).expect("it stands").at[1] = to;
            yard.steps(1);
        }

        let [one, other] = [(&yard, jelly), (&again, jelly_again)]
            .map(|(yard, jelly)| softened(yard, jelly).lies().expect("it lies"));

        assert_eq!(one, other, "at step {step}");
    }
}

#[test]
fn what_lies_with_another_number_of_nodes_begins_as_it_is_made() {
    let mut yard = Yard::with_ground();

    let jelly = put_soft(
        &mut yard,
        "jelly",
        &block([0.5; 3]),
        foam(0.6),
        at([0.0, 0.26, 0.0]),
    );

    yard.world.entity_mut(jelly).insert(LiesSoft(Crumpled {
        from: DVec3::ZERO,
        at: vec![Vec3::ONE; 3],
        speeds: vec![Vec3::ZERO; 3],
        turned: glam::Quat::IDENTITY,
        scale: 1.0,
        still_for: 0,
    }));
    yard.steps(A_SECOND);

    assert!((high(&yard, jelly) - 0.5).abs() < 0.1);
}

fn pin_of(place: [f64; 3], size: [f64; 3]) -> Pin {
    Pin {
        at: place,
        size,
        ..Pin::default()
    }
}

#[test]
fn a_pin_holds_what_is_in_its_box_and_the_rest_hangs_from_it() {
    let mut yard = Yard::empty();

    let hangs = put_soft(
        &mut yard,
        "hangs",
        &block([0.4, 1.0, 0.4]),
        foam(0.4),
        at([0.0, 10.0, 0.0]),
    );

    yard.put_in(
        hangs,
        (at([0.0; 3]), pin_of([0.0, 0.5, 0.0], [1.0, 0.1, 1.0])),
    );
    yard.steps(3 * A_SECOND);

    let [least, most] = softened(&yard, hangs).reach().expect("it reaches");

    assert!((most.y - 10.5).abs() < 1e-3, "{most}");
    assert!(least.y < 9.49 && least.y > 9.3, "{least}");
    assert_eq!(yard.at(hangs), DVec3::new(0.0, 10.0, 0.0));

    yard.world.get_mut::<Place>(hangs).expect("it stands").at[0] = 1.0;
    yard.steps(3 * A_SECOND);

    let [least, most] = softened(&yard, hangs).reach().expect("it reaches");

    assert!((least.x + most.x - 2.0).abs() < 0.05, "{least} {most}");
}

#[test]
fn a_loose_hub_is_borne_by_the_tyre_that_is_pinned_to_it() {
    let mut yard = Yard::with_ground();

    let hub = yard.put((
        at([0.0, 0.6, 0.0]),
        slab([0.2, 0.2, 0.4]),
        Body {
            kilograms: Some(10.0),
            ..Body::default()
        },
    ));
    let tyre = put_soft(&mut yard, "tyre", &ball(0.5), foam(0.7), at([0.0; 3]));

    yard.world
        .entity_mut(tyre)
        .insert(bevy_ecs::hierarchy::ChildOf(hub));
    yard.put_in(tyre, (at([0.0; 3]), pin_of([0.0; 3], [0.5, 0.5, 1.0])));
    yard.steps(3 * A_SECOND);

    let stands = yard.at(hub);

    assert!(stands.y > 0.42 && stands.y < 0.52, "{stands}");
    assert_eq!(yard.at(tyre), DVec3::ZERO);

    shove(
        &mut yard.world,
        hub,
        Shove::Push(Vec3::new(300.0, 0.0, 0.0)),
    );
    yard.steps(A_SECOND);

    assert!(yard.at(hub).x > 0.2, "{}", yard.at(hub));
    assert!(yard.at(hub).y > 0.3);

    yard.steps(20 * A_SECOND);

    assert!(softened(&yard, tyre).is_at_rest());

    let rested_at = yard.at(hub);

    shove(
        &mut yard.world,
        tyre,
        Shove::Push(Vec3::new(300.0, 0.0, 0.0)),
    );
    yard.steps(A_SECOND);

    assert!(yard.at(hub).x > rested_at.x + 0.2, "{}", yard.at(hub));
}

#[test]
fn soft_ones_lie_on_one_another_unless_either_is_told_not_to() {
    let lower = |meets_soft: bool| {
        let mut yard = Yard::with_ground();

        put_soft(
            &mut yard,
            "under",
            &block(SLAB_OF_FOAM),
            foam(0.5),
            at([0.0, 0.21, 0.0]),
        );

        let over = put_soft(
            &mut yard,
            "over",
            &block([0.5; 3]),
            Soft {
                meets_soft,
                ..foam(0.5)
            },
            at([0.0, 0.7, 0.0]),
        );

        yard.steps(4 * A_SECOND);

        let [least, _] = softened(&yard, over).reach().expect("it reaches");

        (least.y, softened(&yard, over).is_at_rest())
    };

    let (lies_at, rests) = lower(true);
    let (goes_to, _) = lower(false);

    assert!(lies_at > 0.33 && lies_at < 0.42, "{lies_at}");
    assert!(rests);
    assert!(goes_to < 0.05, "{goes_to}");
}

#[test]
fn someone_stands_on_a_big_cushion_and_sinks_it_a_little() {
    let mut yard = Yard::with_ground();

    let cushion = put_soft(
        &mut yard,
        "cushion",
        &block([3.0, 0.6, 3.0]),
        foam(0.45),
        at([0.0, 0.31, 0.0]),
    );
    let walker = yard.put((at([0.0, 0.9, 0.0]), Walker::default()));

    yard.steps(3 * A_SECOND);

    let stands = yard.at(walker).y;

    assert!(stands > 0.4 && stands < 0.62, "{stands}");

    for _ in 0..A_SECOND {
        yard.steps(1);

        assert!((yard.at(walker).y - stands).abs() < 0.02);
    }

    yard.walks(walker, [1.5, 0.0, 0.0], A_SECOND / 2);

    assert!(yard.at(walker).x > 0.4, "{}", yard.at(walker));
    assert!(yard.at(walker).y > 0.4);
    assert!(is_whole(&yard, cushion));
}

#[test]
fn rays_meet_it_where_it_is_and_it_is_told_what_touches_it() {
    let mut yard = Yard::with_ground();

    let cushion = put_soft(
        &mut yard,
        "cushion",
        &block(SLAB_OF_FOAM),
        foam(0.5),
        at([0.0, 0.21, 0.0]),
    );
    let on = yard.put((at([0.0, 0.7, 0.0]), crate_of(10.0)));
    let mut began = Vec::new();

    for _ in 0..A_SECOND {
        yard.steps(1);
        began.extend(yard.world.resource::<Touches>().began.clone());
    }

    let met = yard
        .world
        .resource::<Physics>()
        .ray(DVec3::new(0.5, 3.0, 0.5), Vec3::NEG_Y, 5.0, Past::default())
        .expect("something is met");

    assert_eq!(met.entity, cushion);
    assert!((met.at.y - 0.4).abs() < 0.03, "{}", met.at);
    assert!(touching(&yard.world, cushion).contains(&on));
    assert!(touching(&yard.world, on).contains(&cushion));
    assert_eq!(
        began
            .iter()
            .filter(|pair| pair.contains(&cushion) && pair.contains(&on))
            .count(),
        1
    );

    yard.world.despawn(cushion);
    yard.steps(A_SECOND);

    assert!(yard.at(on).y < 0.3, "it is no longer borne");
}

#[test]
fn a_push_moves_it_by_its_weight_and_one_at_a_place_turns_it() {
    let mut yard = Yard::empty();
    let block = block([0.5; 3]);

    let pushed = put_soft(&mut yard, "one", &block, foam(0.6), at([0.0, 50.0, 0.0]));
    let turned = put_soft(&mut yard, "other", &block, foam(0.6), at([5.0, 50.0, 0.0]));

    yard.steps(1);

    let weighs = softened(&yard, pushed).kilograms();

    shove(&mut yard.world, pushed, Shove::Push(Vec3::X * weighs * 2.0));
    shove(
        &mut yard.world,
        turned,
        Shove::PushAt {
            impulse: Vec3::X * weighs,
            at: DVec3::new(4.75, 50.25, 0.0),
        },
    );
    yard.steps(A_SECOND / 4);

    let [one, other] = [pushed, turned].map(|entity| moves(&yard, entity));

    assert!((one.velocity.x - 2.0).abs() < 0.02, "{one:?}");
    assert!(one.spin.length() < 0.05, "{one:?}");
    assert!((other.velocity.x - 1.0).abs() < 0.05, "{other:?}");
    assert!(other.spin.z < -0.5, "{other:?}");
}

#[test]
fn it_stands_where_it_is_put_and_turns_with_its_place() {
    let mut yard = Yard::with_ground();

    let jelly = put_soft(
        &mut yard,
        "jelly",
        &block([0.4, 0.8, 0.4]),
        foam(0.6),
        at([0.0, 0.41, 0.0]),
    );

    yard.steps(2 * A_SECOND);

    *yard.world.get_mut::<Place>(jelly).expect("it stands") = Place {
        roll: 90.0,
        ..at([20.0, 0.25, 3.0])
    };
    yard.steps(1);

    let [least, most] = softened(&yard, jelly).reach().expect("it reaches");

    assert!((most.x - least.x - 0.8).abs() < 0.05, "{least} {most}");
    assert!(((least.x + most.x) / 2.0 - 20.0).abs() < 0.05);
}

#[test]
fn a_body_beside_it_keeps_it_stiff() {
    let mut yard = Yard::with_ground();

    let crate_that_is_soft = put_soft(
        &mut yard,
        "crate",
        &block([0.5; 3]),
        foam(0.3),
        (at([0.0, 1.0, 0.0]), crate_of(5.0)),
    );

    yard.steps(A_SECOND);

    assert!(yard.world.get::<Softened>(crate_that_is_soft).is_none());
    assert!((yard.at(crate_that_is_soft).y - 0.25).abs() < 0.01);
}

#[test]
fn a_lattice_is_never_larger_than_the_bound_and_says_so() {
    let shape = block([1.0; 3]);

    let fine = Innards::of(&shape.points, &shape.triangles, FINEST_LATTICE).expect("a lattice");
    let coarse = Innards::of(&shape.points, &shape.triangles, 3).expect("a lattice");

    assert!(fine.nodes() <= MOST_NODES_OF_A_SOFT_ONE);
    assert!(fine.is_coarser_than_asked());
    assert_eq!(coarse.nodes(), 64);
    assert!(!coarse.is_coarser_than_asked());
}

#[test]
fn a_shape_that_makes_no_sense_is_refused_and_a_flat_one_is_given_some_depth() {
    let of = |points: &[[f32; 3]], triangles: &[[u32; 3]]| Innards::of(points, triangles, 4);
    let flat = [[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]];

    assert_eq!(of(&flat, &[]), Err(Hollow::HasNoTriangles));
    assert_eq!(of(&flat, &[[0, 1, 9]]), Err(Hollow::HasNoTriangles));
    assert_eq!(of(&[[2.0; 3]; 3], &[[0, 1, 2]]), Err(Hollow::HasNoSize));
    assert_eq!(
        of(&[[f32::NAN; 3]; 3], &[[0, 1, 2]]),
        Err(Hollow::NotFinite)
    );
    assert_eq!(
        of(&[[1e30, 0.0, 0.0]; 3], &[[0, 1, 2]]),
        Err(Hollow::NotFinite)
    );
    assert!(of(&flat, &[[0, 1, 2]]).expect("it is thin").room() > 0.0);
}

#[test]
fn a_torus_keeps_its_hole_where_its_cells_are_fine_enough() {
    let shape = torus(1.0, 0.3);

    let innards = Innards::of(&shape.points, &shape.triangles, 10).expect("a lattice");
    let nearest = innards
        .at_rest()
        .iter()
        .map(|at| at.with_y(0.0).length())
        .fold(f32::INFINITY, f32::min);

    assert!(nearest > 0.4, "{nearest}");
}

#[test]
fn every_corner_is_held_by_shares_that_sum_to_one() {
    let shape = torus(1.0, 0.3);

    let innards = Innards::of(&shape.points, &shape.triangles, 8).expect("a lattice");
    let nodes = innards.at_rest();

    for (hold, point) in innards.holds().iter().zip(&shape.points) {
        let whole: f32 = hold.shares.iter().sum();
        let lies_at: Vec3 = hold
            .joints
            .iter()
            .zip(hold.shares)
            .map(|(node, share)| nodes[*node as usize] * share)
            .sum();

        assert!((whole - 1.0).abs() < 1e-5, "{whole}");
        assert!(hold.shares.iter().all(|share| *share >= 0.0));
        assert!(lies_at.distance(Vec3::from(*point)) < 0.12, "{lies_at}");
    }
}

#[test]
fn at_rest_every_corner_stands_where_the_model_has_it() {
    let mut yard = Yard::empty();
    let shape = torus(1.0, 0.3);
    let stands = Place {
        bearing: 40.0,
        pitch: 25.0,
        scale: 1.5,
        ..at([3.0, 50.0, 2.0])
    };

    let ring = put_soft(&mut yard, "ring", &shape, foam(0.5), stands.clone());

    yard.steps(1);

    let innards = Innards::of(&shape.points, &shape.triangles, 6).expect("a lattice");
    let (from, rows) = softened(&yard, ring).shown(0.0).expect("it is shown");

    for (hold, point) in innards.holds().iter().zip(&shape.points) {
        let point = Vec3::from(*point);
        let shown: Vec3 = hold
            .joints
            .iter()
            .zip(hold.shares)
            .map(|(node, share)| {
                let across = rows[*node as usize]
                    .map(|[x, y, z, moved]| Vec3::new(x, y, z).dot(point) + moved);

                Vec3::from(across) * share
            })
            .sum();
        let truly = DVec3::from(stands.at) + (stands.turned() * point * stands.scale).as_dvec3();

        assert!((from + shown.as_dvec3()).distance(truly) < 1e-3);
    }
}

fn quickest_and_median(yard: &mut Yard, steps: usize) -> [f64; 2] {
    let mut took: Vec<f64> = (0..steps)
        .map(|_| {
            let began = Instant::now();

            yard.steps(1);
            began.elapsed().as_secs_f64() * 1e6
        })
        .collect();

    took.sort_by(f64::total_cmp);

    [took[0], took[steps / 2]]
}

#[test]
fn what_it_costs_is_told() {
    let mut bare = Yard::with_ground();

    bare.put((at([0.0, 0.5, 0.0]), crate_of(20.0)));
    bare.steps(5 * A_SECOND);

    let without = quickest_and_median(&mut bare, 60);

    println!("nothing soft, \u{b5}s a step, quickest and median: {without:.0?}");

    for fine in [4, 6] {
        let mut yard = Yard::with_ground();
        let soft = Soft { fine, ..foam(0.3) };

        let jelly = put_soft(
            &mut yard,
            "jelly",
            &block([1.0; 3]),
            soft,
            at([0.0, 0.6, 0.0]),
        );

        yard.put((at([0.0, 1.5, 0.0]), crate_of(20.0)));
        yard.steps(10);

        let awake = quickest_and_median(&mut yard, 60);
        let nodes = softened(&yard, jelly).nodes().count();

        yard.steps(20 * A_SECOND);

        assert!(softened(&yard, jelly).is_at_rest());

        let at_rest = quickest_and_median(&mut yard, 60);

        println!(
            "{nodes} nodes, \u{b5}s a step, quickest and median: {awake:.0?} awake, {at_rest:.0?} at rest"
        );
    }
}

#[test]
fn one_turned_inside_out_comes_back_to_its_shape() {
    let mut yard = Yard::empty();

    let jelly = put_soft(
        &mut yard,
        "jelly",
        &block([0.5, 0.4, 0.3]),
        foam(0.4),
        at([0.0, 50.0, 0.0]),
    );

    yard.steps(1);

    let lay = softened(&yard, jelly).lies().expect("it lies");
    let mirrored = Crumpled {
        at: lay
            .at
            .iter()
            .map(|at| Vec3::new(-at.x, at.y, at.z))
            .collect(),
        ..lay
    };

    yard.world
        .entity_mut(jelly)
        .remove::<Softened>()
        .insert(LiesSoft(mirrored));
    yard.steps(1);

    let after_a_step = softened(&yard, jelly).room();

    assert!(after_a_step < 0.05, "{after_a_step}");

    yard.steps(4 * A_SECOND);

    let innards = Innards::of(
        &block([0.5, 0.4, 0.3]).points,
        &block([0.5, 0.4, 0.3]).triangles,
        6,
    )
    .expect("a lattice");
    let nodes: Vec<DVec3> = softened(&yard, jelly).nodes().collect();
    let farthest = |at: &[DVec3]| {
        at.iter()
            .flat_map(|one| at.iter().map(move |other| one.distance(*other)))
            .fold(0.0, f64::max)
    };
    let made: Vec<DVec3> = innards.at_rest().iter().map(|at| at.as_dvec3()).collect();
    let room = softened(&yard, jelly).room();

    assert!((room / 0.06 - 1.0).abs() < 0.02, "{room}");
    assert!((farthest(&nodes) - farthest(&made)).abs() < 0.02);
}
