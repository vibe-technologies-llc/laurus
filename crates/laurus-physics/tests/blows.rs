use std::{
    collections::BTreeMap,
    time::{Duration, Instant},
};

use bevy_ecs::entity::Entity;
use glam::{DQuat, DVec3, Mat3, Vec3};
use laurus_physics::{
    Bends, Body, Cast, Embodied, Form, Forms, Impact, Knock, Laid, Limb, Limbs, Moving, Past,
    Physics, Piece, Solid, Touches, Walker, touching,
};
use laurus_scene::{Clock, Flat, Model, Place, Terrain, Tilemap, Whole};

use crate::yard::{A_SECOND, Yard, at, slab};

const FALLS_AT: f64 = 9.81;
const A_HAIR: f64 = 0.02;

fn asked(mut yard: Yard) -> Yard {
    yard.world.resource_mut::<Physics>().tells_impacts(true);
    yard
}

fn ball(across: f64) -> Solid {
    Solid {
        shape: "ball".to_owned(),
        size: [across; 3],
        friction: 0.0,
        ..Solid::default()
    }
}

fn weightless() -> Body {
    Body {
        gravity: 0.0,
        ..Body::default()
    }
}

fn weighing(kilograms: f32) -> Body {
    Body {
        kilograms: Some(kilograms),
        ..weightless()
    }
}

fn led() -> Body {
    Body {
        moves: "led".to_owned(),
        ..Body::default()
    }
}

fn gate(size: [f64; 3]) -> Solid {
    Solid {
        lets_through: true,
        ..slab(size)
    }
}

fn going(velocity: [f32; 3]) -> Moving {
    Moving {
        velocity: Vec3::from(velocity),
        ..Moving::default()
    }
}

fn felt_by(yard: &Yard, me: Entity) -> Vec<(Entity, Impact)> {
    let touches = yard.world.resource::<Touches>();

    assert_eq!(touches.began.len(), touches.impacts.len());

    touches
        .began
        .iter()
        .zip(&touches.impacts)
        .filter_map(|(pair, impact)| match pair {
            [one, other] if *one == me => Some((*other, *impact)),
            [one, other] if *other == me => Some((*one, -*impact)),
            _ => None,
        })
        .collect()
}

fn first_felt_by(yard: &mut Yard, me: Entity, steps: usize) -> (Entity, Impact) {
    for _ in 0..steps {
        yard.steps(1);

        if let Some(felt) = felt_by(yard, me).first() {
            return *felt;
        }
    }

    panic!("nothing touched it")
}

fn knock(impact: Impact) -> Knock {
    impact.knock.expect("a blow")
}

fn lands_at(from: f64, bottom: f64) -> f64 {
    (2.0 * FALLS_AT * (from - bottom)).sqrt()
}

#[test]
fn what_falls_is_told_the_speed_it_fell_at_and_not_that_of_one_already_stopped() {
    for steps_a_second in [30, 60, 144] {
        for high in [0.05, 0.3, 1.0, 5.0, 20.0] {
            let mut yard = asked(Yard::with_ground());
            let a_step = 1.0 / f64::from(steps_a_second);

            yard.world.resource_mut::<Clock>().passed = Duration::from_secs(1) / steps_a_second;

            let falls = yard.put((
                at([3.0, 0.25 + high, -2.0]),
                ball(0.5),
                Body {
                    kilograms: Some(2.0),
                    ..Body::default()
                },
            ));

            let (_, impact) = first_felt_by(&mut yard, falls, 1000);
            let blow = knock(impact);
            let landed = impact.at.expect("a place");
            let speed = blow.speed;
            let push = blow.push().expect("a push");
            let expected = lands_at(high, 0.0);
            let met_again_in_a_step = 2.0 * FALLS_AT * a_step;

            assert!(blow.facing.distance(Vec3::Y) < 1e-6, "{blow:?}");
            assert!(
                (speed - expected).abs() < FALLS_AT * a_step * 1.5,
                "{speed} {expected}"
            );
            assert!(
                (push - (2.0 * speed + met_again_in_a_step)).abs() < 0.01 * speed,
                "{push} {speed}"
            );
            assert!(landed.distance(DVec3::new(3.0, 0.0, -2.0)) < A_HAIR * 2.0);
        }
    }
}

#[test]
fn each_of_two_is_told_the_way_out_of_the_other_toward_itself() {
    let mut yard = asked(Yard::empty());

    let floor = yard.put((at([0.0, -0.5, 0.0]), slab([10.0, 1.0, 10.0])));
    let falls = yard.put((at([0.0, 1.0, 0.0]), slab([0.5; 3]), Body::default()));

    let (other, from_above) = first_felt_by(&mut yard, falls, A_SECOND);
    let from_below = felt_by(&yard, floor);

    assert_eq!(other, floor);
    assert_eq!(from_below.len(), 1);
    assert!(knock(from_above).facing.distance(Vec3::Y) < 1e-6);
    assert!(knock(from_below[0].1).facing.distance(Vec3::NEG_Y) < 1e-6);
    assert_eq!(knock(from_below[0].1).speed, knock(from_above).speed);
    assert_eq!(from_below[0].1.at, from_above.at);
}

#[test]
fn what_lands_flat_is_met_in_the_middle_of_its_side() {
    let mut yard = asked(Yard::with_ground());

    let falls = yard.put((at([4.0, 1.5, -3.0]), slab([2.0, 1.0, 0.6]), Body::default()));

    let (_, impact) = first_felt_by(&mut yard, falls, A_SECOND);
    let landed = impact.at.expect("a place");

    assert!(
        landed.distance(DVec3::new(4.0, 0.0, -3.0)) < 0.1,
        "{landed}"
    );
}

#[test]
fn what_slides_along_a_wall_is_told_only_the_speed_it_comes_into_it_with() {
    let mut yard = asked(Yard::empty());

    let wall = yard.put((at([0.0, 0.0, -1.0]), slab([200.0, 4.0, 1.0])));
    let slides = yard.put((
        at([0.0, 0.0, 0.5]),
        ball(1.0),
        weighing(3.0),
        going([20.0, 0.0, -0.5]),
    ));

    let (met, impact) = first_felt_by(&mut yard, slides, A_SECOND * 3);
    let blow = knock(impact);

    assert_eq!(met, wall);
    assert!(blow.facing.distance(Vec3::Z) < 1e-6, "{blow:?}");
    assert!((blow.speed - 0.5).abs() < 1e-6, "{blow:?}");
    assert!(
        (blow.push().expect("a push") - 1.5).abs() < 0.02,
        "{blow:?}"
    );
}

#[test]
fn two_that_meet_are_told_how_fast_they_come_together_and_what_is_between_them() {
    let mut yard = asked(Yard::empty());

    let light = yard.put((
        at([-2.0, 0.0, 0.0]),
        ball(1.0),
        weighing(1.0),
        going([3.0, 0.0, 0.0]),
    ));
    let heavy = yard.put((
        at([2.0, 0.0, 0.0]),
        ball(1.0),
        weighing(4.0),
        going([-2.0, 0.0, 0.0]),
    ));

    let (met, impact) = first_felt_by(&mut yard, light, A_SECOND);
    let blow = knock(impact);
    let as_heavy_as_one = 1.0 * 4.0 / (1.0 + 4.0);

    assert_eq!(met, heavy);
    assert!(blow.facing.distance(Vec3::NEG_X) < 1e-6, "{blow:?}");
    assert!((blow.speed - 5.0).abs() < 1e-6, "{blow:?}");
    assert!(
        (blow.push().expect("a push") - 5.0 * as_heavy_as_one).abs() < 0.05,
        "{blow:?}"
    );
}

#[test]
fn what_leaves_as_it_is_first_found_to_touch_comes_together_at_no_speed() {
    let mut yard = asked(Yard::empty());

    yard.put((at([0.0, -0.5, 0.0]), slab([4.0, 1.0, 4.0])));

    let leaves = yard.put((
        at([0.0, 0.499, 0.0]),
        ball(1.0),
        weighing(1.0),
        going([0.0, 6.0, 0.0]),
    ));

    let (_, impact) = first_felt_by(&mut yard, leaves, 2);

    assert_eq!(knock(impact).speed, 0.0);
}

#[test]
fn what_only_lets_through_is_told_a_place_within_both_and_no_blow() {
    for (size, from) in [
        ([4.0, 1.0, 4.0], [1.0, 2.0, -1.0]),
        ([0.2, 0.2, 0.2], [0.0, 1.0, 0.0]),
        ([40.0, 0.1, 0.1], [-19.0, 1.0, 0.2]),
    ] {
        let mut yard = asked(Yard::empty());

        let gate = yard.put((at([0.0; 3]), gate(size)));
        let falls = yard.put((at(from), slab([0.5; 3]), Body::default()));

        let (met, impact) = first_felt_by(&mut yard, falls, A_SECOND);
        let place = impact.at.expect("a place");
        let is_within = |middle: DVec3, size: DVec3| {
            ((place - middle).abs() - size / 2.0).max_element() < A_HAIR
        };

        assert_eq!(met, gate);
        assert_eq!(impact.knock, None);
        assert!(is_within(DVec3::ZERO, DVec3::from(size)), "{place}");
        assert!(
            yard.at(falls).distance(place) < 0.75,
            "{place} {}",
            yard.at(falls)
        );
    }
}

#[test]
fn a_led_body_and_a_walker_are_told_how_fast_they_ran_into_what_is_loose() {
    let mut yard = asked(Yard::with_ground());

    let ram = yard.put((at([-3.0, 0.6, 0.0]), slab([1.0; 3]), led()));
    let struck = yard.put((at([0.0, 0.5, 0.0]), slab([1.0; 3]), Body::default()));

    yard.steps(A_SECOND);

    let mut felt = None;

    for _ in 0..A_SECOND * 2 {
        yard.world.get_mut::<Place>(ram).expect("placed").at[0] += 2.0 / A_SECOND as f64;
        yard.steps(1);
        felt = felt.or_else(|| felt_by(&yard, ram).first().copied());
    }

    let (met, impact) = felt.expect("they met");

    assert_eq!(met, struck);
    assert!((knock(impact).speed - 2.0).abs() < 1e-3, "{impact:?}");
    assert!(knock(impact).facing.distance(Vec3::NEG_X) < 1e-3);
    assert!(knock(impact).push().expect("a push") > 0.0);

    let mut yard = asked(Yard::with_ground());

    let struck = yard.put((at([3.0, 0.5, 0.0]), slab([1.0; 3]), weighing(5.0)));
    let walker = yard.put((at([0.0; 3]), Walker::default()));
    let mut felt = None;

    for _ in 0..A_SECOND * 4 {
        yard.walks(walker, [1.5, 0.0, 0.0], 1);
        felt = felt.or_else(|| felt_by(&yard, walker).first().copied());
    }

    let (met, impact) = felt.expect("they met");

    assert_eq!(met, struck);
    assert!((0.0..1.6).contains(&knock(impact).speed), "{impact:?}");
    assert!(knock(impact).facing.x < -0.99, "{impact:?}");
}

#[test]
fn what_is_set_down_elsewhere_did_not_run_into_what_it_is_set_down_in() {
    let mut yard = asked(Yard::empty());

    let set_down = yard.put((at([50.0, 0.0, 0.0]), slab([1.0; 3]), led()));

    yard.put((at([0.0; 3]), slab([1.0; 3]), weightless()));
    yard.steps(5);
    yard.world.get_mut::<Place>(set_down).expect("placed").at[0] = 0.9;

    let (_, impact) = first_felt_by(&mut yard, set_down, 4);

    assert_eq!(knock(impact).speed, 0.0);
}

fn meshed() -> Solid {
    Solid {
        shape: "mesh".to_owned(),
        ..Solid::default()
    }
}

#[test]
fn a_blow_on_tiles_is_one_however_many_of_them_are_met() {
    let mut yard = asked(Yard::empty());

    yard.put((Whole, Flat::default()));

    let map = yard.put((
        at([0.0, 0.0, 3.0]),
        Tilemap {
            tiles: vec!["1"; 80].join(" ").into(),
            ..Tilemap::default()
        },
        meshed(),
    ));

    yard.steps(1);

    let falls = yard.put((
        at([32.0, 3.0, 3.0]),
        slab([1.6, 0.4, 1.0]),
        Body {
            kilograms: Some(2.0),
            ..Body::default()
        },
    ));
    let top = yard
        .world
        .resource::<Physics>()
        .ray(
            DVec3::new(32.0, 2.5, 3.0),
            Vec3::NEG_Y,
            10.0,
            Past::one(falls),
        )
        .expect("the tiles")
        .at
        .y;

    let (met, impact) = first_felt_by(&mut yard, falls, A_SECOND * 2);
    let blow = knock(impact);

    assert_eq!(met, map);
    assert_eq!(felt_by(&yard, falls).len(), 1);
    assert_eq!(blow.facing, Vec3::Y);
    assert!(
        (blow.speed - lands_at(2.8, top)).abs() < 0.3,
        "{blow:?} {top}"
    );
    assert!(
        (blow.push().expect("a push") / blow.speed - 2.0).abs() < 0.2,
        "{blow:?}"
    );
}

fn a_cube_at(across: f32) -> Piece {
    Piece {
        points: (0..8)
            .map(|corner| [0, 1, 2].map(|axis| if corner >> axis & 1 == 0 { -0.5 } else { 0.5 }))
            .collect(),
        triangles: Vec::new(),
        placed: vec![(Mat3::IDENTITY, Vec3::X * across)],
    }
}

fn a_dumbbell(yard: &mut Yard, stands: [f64; 3]) -> Entity {
    let mut forms = Forms::default();

    forms.keep(
        "dumbbell".to_owned(),
        Cast::Hull,
        Form::cast(Cast::Hull, &[a_cube_at(-1.5), a_cube_at(1.5)]),
    );
    yard.world.insert_resource(forms);
    yard.put((
        at(stands),
        Model {
            file: "dumbbell".to_owned(),
            ..Model::default()
        },
        Solid {
            shape: "hull".to_owned(),
            ..Solid::default()
        },
        Body::default(),
    ))
}

#[test]
fn ground_of_many_heights_is_met_as_any_solid_is() {
    let mut yard = asked(Yard::empty());
    let mut forms = Forms::default();

    forms.keep(
        "level.png".to_owned(),
        Cast::Mesh,
        Form::ground(9, 9, |_, _| 0.5).expect("ground"),
    );
    yard.world.insert_resource(forms);

    let ground = yard.put((
        Place::default(),
        Terrain {
            heights: "level.png".to_owned(),
            across: 40.0,
            rises: 10.0,
            ..Terrain::default()
        },
        meshed(),
    ));
    let falls = yard.put((at([1.0, 8.0, 1.0]), ball(1.0), Body::default()));

    let (met, impact) = first_felt_by(&mut yard, falls, A_SECOND * 2);

    assert_eq!(met, ground);
    assert!(knock(impact).facing.distance(Vec3::Y) < 1e-3, "{impact:?}");
    assert!(
        (knock(impact).speed - lands_at(7.5, 5.0)).abs() < 0.3,
        "{impact:?}"
    );
}

#[test]
fn a_limp_figure_is_told_of_each_limb_that_is_struck() {
    let mut yard = asked(Yard::empty());

    let limb = |under, high: f64| Limb {
        under,
        starts: Laid::still(DVec3::Y * high, DQuat::IDENTITY),
        reaches: DVec3::Y * 0.3,
        round: 0.1,
        kilograms: 10.0,
        bends: Bends::Hinge {
            least: 0.0,
            most: 1.0,
        },
        axis: DVec3::X,
        rests_at: DVec3::ZERO,
        rests_turned: DQuat::IDENTITY,
    };
    let figure = yard.put(Limbs::of(vec![limb(None, 3.0)]));
    let crate_ = yard.put((at([0.0, 0.5, 0.0]), slab([4.0, 1.0, 4.0]), led()));

    let (met, impact) = first_felt_by(&mut yard, figure, A_SECOND * 2);

    assert_eq!(met, crate_);
    assert!(knock(impact).speed > 3.0, "{impact:?}");
    assert_eq!(touching(&yard.world, figure), [crate_]);
    assert_eq!(touching(&yard.world, crate_), [figure]);
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_it_costs_to_be_told_of_blows() {
    let mut costs = [Vec::new(), Vec::new()];
    let mut blows = 0;

    for _ in 0..5 {
        for (asks, costs) in [false, true].into_iter().zip(&mut costs) {
            let mut yard = Yard::with_ground();

            yard.world.resource_mut::<Physics>().tells_impacts(asks);
            blows = 0;

            for nth in 0..1000 {
                let [column, row, level] = [nth % 10, nth / 10 % 10, nth / 100].map(f64::from);

                yard.put((
                    at([column * 1.05, 1.0 + level * 1.3, row * 1.05 + level * 0.2]),
                    ball(1.0),
                    Body::default(),
                ));
            }

            let begun = Instant::now();

            for _ in 0..2 * A_SECOND {
                yard.steps(1);
                blows += yard.world.resource::<Touches>().began.len();
            }

            costs.push(begun.elapsed().as_secs_f64() * 1e3 / (2 * A_SECOND) as f64);
        }
    }

    let [unasked, asked] = costs.map(|costs| costs.into_iter().fold(f64::INFINITY, f64::min));

    let mut yard = Yard::with_ground();

    let lies = yard.put((at([0.0, 0.5, 0.0]), ball(1.0), Body::default()));

    yard.steps(A_SECOND);

    let begun = Instant::now();

    for _ in 0..100_000 {
        assert_eq!(touching(&yard.world, lies).len(), 1);
    }

    let a_query = begun.elapsed().as_secs_f64() * 1e6 / 1e5;

    eprintln!(
        "a step of 1000 balls: {unasked:.3} ms unasked, {asked:.3} ms asked, {blows} blows in all; one ball's touching {a_query:.2} µs"
    );
}

#[test]
fn nothing_is_worked_out_of_a_blow_no_one_asks_of() {
    let mut yard = Yard::with_ground();

    let falls = yard.put((at([0.0, 2.0, 0.0]), ball(1.0), Body::default()));

    let (_, impact) = first_felt_by(&mut yard, falls, A_SECOND);

    assert_eq!(impact, Impact::default());
}

#[test]
fn what_touches_now_is_what_began_to_and_has_not_let_go() {
    let mut yard = Yard::with_ground();
    let mut told: BTreeMap<[Entity; 2], i32> = BTreeMap::new();

    let mut things = vec![
        yard.put((at([0.0, 1.0, 0.0]), gate([3.0, 2.0, 3.0]))),
        yard.put((at([0.5, 1.5, 0.5]), gate([2.0, 1.0, 2.0]), led())),
        a_dumbbell(&mut yard, [0.0, 6.0, 0.0]),
    ];

    for nth in 0..12 {
        let across = f64::from(nth) * 0.37 - 2.0;

        things.push(yard.put((
            at([across, 2.0 + f64::from(nth) * 0.8, across * 0.3]),
            slab([0.7, 0.5, 0.6]),
            Body::default(),
        )));
    }

    for step in 0..A_SECOND * 6 {
        if step % 40 == 0 {
            let thrown = things[3 + step / 40 % 12];

            yard.world
                .entity_mut(thrown)
                .insert(going([1.0, 5.0, -1.0]));
        }

        if step % 25 == 0 {
            let resized = things[3 + step / 25 % 12];

            yard.world.get_mut::<Solid>(resized).expect("solid").size[0] *= 1.02;
        }

        yard.steps(1);

        let touches = yard.world.resource::<Touches>();

        for (pairs, by) in [(&touches.began, 1), (&touches.ended, -1)] {
            for pair in pairs {
                let mut pair = *pair;

                pair.sort_unstable();
                *told.entry(pair).or_default() += by;
            }
        }

        for thing in &things {
            let mut now: Vec<Entity> = told
                .iter()
                .filter(|(pair, many)| pair.contains(thing) && **many > 0)
                .map(|([one, other], _)| if one == thing { *other } else { *one })
                .collect();

            now.sort_unstable();

            assert_eq!(touching(&yard.world, *thing), now, "{step}");
        }

        assert!(told.values().all(|many| *many >= 0));
    }

    assert!(
        told.values().any(|many| *many > 1),
        "the dumbbell lies on both ends"
    );
}

#[test]
fn what_was_there_from_the_start_and_what_sleeps_are_among_what_touches() {
    let mut yard = Yard::with_ground();

    let room = yard.put((at([0.0, 1.0, 0.0]), gate([6.0, 2.0, 6.0])));
    let still = yard.put((at([2.0, 1.0, 0.0]), slab([0.5; 3])));
    let lies = yard.put((at([0.0, 0.5, 0.0]), slab([1.0; 3]), Body::default()));
    let outside = yard.put((at([9.0, 0.5, 0.0]), slab([1.0; 3]), Body::default()));

    yard.steps(1);

    assert!(touching(&yard.world, room).contains(&still));
    assert!(touching(&yard.world, room).contains(&lies));

    yard.steps(A_SECOND * 10);

    let embodied = yard.world.get::<Embodied>(lies).expect("a body");

    assert!(yard.world.resource::<Physics>().is_asleep(embodied));
    assert!(touching(&yard.world, room).contains(&lies));
    assert!(touching(&yard.world, lies).contains(&room));
    assert!(!touching(&yard.world, room).contains(&outside));

    let brought = yard.put((at([-2.0, 1.0, 0.0]), slab([0.5; 3]), weightless()));

    yard.steps(1);

    assert!(touching(&yard.world, room).contains(&brought));
}

#[test]
fn what_is_gone_touches_nothing_at_once_and_what_is_solid_no_more_lets_go() {
    let mut yard = Yard::with_ground();

    let room = yard.put((at([0.0, 1.0, 0.0]), gate([6.0, 2.0, 6.0])));
    let [goes, softens, sits] =
        [-2.0, 0.0, 2.0].map(|x| yard.put((at([x, 0.5, 0.0]), slab([1.0; 3]), Body::default())));

    yard.steps(A_SECOND);
    yard.world.entity_mut(goes).despawn();

    assert!(!touching(&yard.world, room).contains(&goes));

    yard.world.entity_mut(softens).remove::<Solid>();
    yard.steps(1);

    let ended = &yard.world.resource::<Touches>().ended;

    assert!(ended.iter().all(|pair| !pair.contains(&goes)), "{ended:?}");
    assert!(
        ended
            .iter()
            .any(|pair| pair.contains(&room) && pair.contains(&softens)),
        "{ended:?}"
    );
    assert_eq!(touching(&yard.world, softens), []);
    assert_eq!(touching(&yard.world, sits).len(), 2);
}

#[test]
fn what_is_made_anew_while_it_touches_is_told_of_nothing() {
    let mut yard = asked(Yard::with_ground());

    yard.put((at([0.0, 1.0, 0.0]), gate([6.0, 2.0, 6.0])));

    let lies = yard.put((at([0.0, 0.5, 0.0]), slab([1.0; 3]), Body::default()));

    yard.steps(A_SECOND);

    for _ in 0..10 {
        yard.world.get_mut::<Solid>(lies).expect("solid").size[0] += 0.01;
        yard.steps(1);

        let touches = yard.world.resource::<Touches>();

        assert!(touches.began.is_empty() && touches.ended.is_empty());
        assert!(touches.impacts.is_empty());
        assert_eq!(touching(&yard.world, lies).len(), 2);
    }
}

#[test]
fn what_flies_through_a_thin_gate_within_a_step_is_told_to_have_come_and_gone_once() {
    let mut yard = asked(Yard::empty());

    let gate = yard.put((at([0.0; 3]), gate([0.02, 4.0, 4.0])));
    let flies = yard.put((
        at([-10.1, 0.3, 0.0]),
        ball(0.1),
        weighing(0.1),
        going([300.0, 0.0, 0.0]),
    ));
    let (mut came, mut left) = (Vec::new(), 0);

    for _ in 0..A_SECOND {
        yard.steps(1);
        came.extend(felt_by(&yard, flies));
        left += yard.world.resource::<Touches>().ended.len();
    }

    assert_eq!(came.len(), left);
    assert!(!came.is_empty());

    for (met, impact) in came {
        let crossed = impact.at.expect("a place");

        assert_eq!(met, gate);
        assert!(
            crossed.distance(DVec3::new(0.0, 0.3, 0.0)) < 0.02,
            "{crossed}"
        );
    }

    assert_eq!(touching(&yard.world, gate), []);
}

#[test]
fn a_push_is_what_stops_them_wherever_within_a_step_they_meet() {
    for speed in [0.2_f32, 0.5, 1.0, 2.0, 12.0] {
        for nth in 0..40 {
            let mut yard = asked(Yard::empty());

            yard.put((at([0.0, 0.0, -1.0]), slab([20.0, 4.0, 1.0])));

            let flies = yard.put((
                at([0.0, 0.0, 0.05 + f64::from(nth) * 0.00171]),
                ball(1.0),
                weighing(3.0),
                going([0.0, 0.0, -speed]),
            ));
            let (_, impact) = first_felt_by(&mut yard, flies, A_SECOND * 4);
            let blow = knock(impact);

            assert!((blow.speed - f64::from(speed)).abs() < 1e-6, "{blow:?}");
            assert!(
                (blow.push().expect("a push") / blow.speed - 3.0).abs() < 0.03,
                "{speed} {nth} {blow:?}"
            );
        }
    }
}
