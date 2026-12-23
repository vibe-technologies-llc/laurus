use std::time::Duration;

use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_render::{Flat, Grading, Lens, Shutter, View};
use laurus_scene::{self as scene, Id, Place, Scene, Standing, Written};
use laurus_script::{Faults, Script, Scripts};

use super::{Jolts, MOST_AT_ONCE, MOST_DEGREES, MOST_METRES, as_it_is_shaken};
use crate::{carried::ViewMoves, game::Game, models::METERED};

const RATES: [u32; 5] = [30, 60, 90, 120, 240];
const LOOKED_AT_A_SECOND: u32 = 30;
const ONCE: &str = r"
let waited = 0.0;
let is_done = false;

fn each_step(seconds) {
    waited += seconds;

    if !is_done && waited > 0.25 {
        is_done = true;

        JOLTS
    }
}
";

pub fn seen_from(at: DVec3) -> View {
    View {
        position: at,
        toward: Vec3::NEG_Z,
        up: Vec3::Y,
        vertical_field: 0.9,
        exposure: METERED,
        white: None,
        flat: None,
        grade: Grading::NONE,
        lens: Lens::NONE,
        shutter: Shutter::NONE,
    }
}

fn jolted_by(jolts: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("a.rhai", &ONCE.replace("JOLTS", jolts))
        .expect("a script");
    game.world.spawn(Script {
        file: "a.rhai".to_owned(),
        ..Script::default()
    });
    game.begin(&Scene {
        entities: [(
            Id::new("eyes").expect("an id"),
            Written::default()
                .with(&Place {
                    at: [0.0, 1.6, 0.0],
                    ..Place::default()
                })
                .with(&scene::View::default()),
        )]
        .into(),
        ..Scene::default()
    })
    .expect("it begins");

    game
}

fn passes(game: &mut Game, frames: u32, rate: u32) {
    for _ in 0..frames {
        game.advance(Duration::from_secs(1) / rate);
    }

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

fn turned(view: &View) -> f32 {
    view.toward.angle_between(Vec3::NEG_Z).to_degrees()
}

fn looked_at(game: &mut Game, seconds: u32, rate: u32, from: DVec3) -> Vec<View> {
    (0..seconds * LOOKED_AT_A_SECOND)
        .map(|_| {
            passes(game, rate / LOOKED_AT_A_SECOND, rate);

            as_it_is_shaken(&game.world, seen_from(from))
        })
        .collect()
}

fn most_turned(jolts: &str, from: DVec3) -> f32 {
    looked_at(&mut jolted_by(jolts), 2, 120, from)
        .iter()
        .map(turned)
        .fold(0.0, f32::max)
}

#[test]
fn a_jolt_shakes_the_view_the_same_at_every_frame_rate_and_dies_away() {
    let [first, rest @ ..] = RATES.map(|rate| {
        looked_at(
            &mut jolted_by("jolt(0.8); jolt(0.5, vec(3, 0, 0), 20.0);"),
            2,
            rate,
            DVec3::ZERO,
        )
    });

    assert!(first.iter().map(turned).fold(0.0, f32::max) > 0.5);
    assert_eq!(first[0], seen_from(DVec3::ZERO));
    assert_eq!(first.last(), Some(&seen_from(DVec3::ZERO)));

    for (views, rate) in rest.iter().zip(&RATES[1..]) {
        for (at, (one, other)) in first.iter().zip(views).enumerate() {
            assert!(
                one.toward.abs_diff_eq(other.toward, 1e-4)
                    && one.up.abs_diff_eq(other.up, 1e-4)
                    && one.position.abs_diff_eq(other.position, 1e-4),
                "{rate} a second at {at}: {one:?} {other:?}"
            );
        }
    }
}

#[test]
fn a_jolt_begins_and_ends_without_a_leap() {
    const RATE: u32 = 1000;
    const MOST_DEGREES_A_FRAME: f32 = 0.25;

    let mut game = jolted_by("jolt(1.0);");
    let mut before = seen_from(DVec3::ZERO);

    for _ in 0..2 * RATE {
        passes(&mut game, 1, RATE);

        let now = as_it_is_shaken(&game.world, seen_from(DVec3::ZERO));
        let by = now.toward.angle_between(before.toward).to_degrees();

        assert!(by < MOST_DEGREES_A_FRAME, "{by}");

        before = now;
    }
}

#[test]
fn a_view_far_from_where_it_is_jolted_shakes_less_and_beyond_its_reach_not_at_all() {
    let from_near_to_far = [0.0, 6.0, 12.0, 21.0]
        .map(|metres| most_turned("jolt(0.8, vec(0, 0, 0), 20.0);", DVec3::X * metres));

    assert!(
        from_near_to_far.is_sorted_by(|near, far| near > far),
        "{from_near_to_far:?}"
    );
    assert_eq!(from_near_to_far[3], 0.0);
}

#[test]
fn a_jolt_from_an_entity_is_felt_from_where_it_stands() {
    let jolts = "jolt(0.8, find(\"eyes\"), 10.0);";

    assert!(most_turned(jolts, DVec3::Y * 1.6) > 0.5);
    assert_eq!(most_turned(jolts, DVec3::new(0.0, 1.6, -11.0)), 0.0);
}

#[test]
fn several_jolts_add_up_and_never_past_the_most() {
    let light = most_turned("jolt(0.2);", DVec3::ZERO);
    let several = most_turned("jolt(0.2); jolt(0.2); jolt(0.2);", DVec3::ZERO);
    let mut game = jolted_by("for at in 0..200 { jolt(1.0); }");

    let views = looked_at(&mut game, 3, 120, DVec3::ZERO);
    let most_away = MOST_METRES
        .iter()
        .map(|most| most * most)
        .sum::<f64>()
        .sqrt();
    let most_round = (MOST_DEGREES[0] + MOST_DEGREES[1]) as f32;

    assert!(several > light * 1.5, "{several} {light}");
    assert!(views.iter().all(|view| view.position.length() <= most_away));
    assert!(views.iter().all(|view| turned(view) <= most_round));
    assert!(game.world.resource::<Jolts>().felt.len() <= MOST_AT_ONCE);
}

#[test]
fn a_person_who_asked_for_less_motion_sees_no_jolt() {
    let mut game = jolted_by("jolt(1.0);");

    game.world.insert_resource(ViewMoves(0.0));

    let views = looked_at(&mut game, 2, 60, DVec3::ZERO);

    assert!(views.iter().all(|view| *view == seen_from(DVec3::ZERO)));
}

#[test]
fn what_is_aimed_at_from_a_jolted_view_stays_where_it_was() {
    let mut game = jolted_by("jolt(1.0);");

    passes(&mut game, 1, 60);

    let eyes = game
        .world
        .query::<(Entity, &scene::View)>()
        .single(&game.world)
        .expect("one view")
        .0;
    let steady = *game.world.get::<Standing>(eyes).expect("it stands");
    let mut shook = false;

    for _ in 0..60 {
        passes(&mut game, 1, 60);

        shook |= turned(&as_it_is_shaken(&game.world, seen_from(steady.at))) > 0.2;

        assert_eq!(game.world.get::<Standing>(eyes), Some(&steady));
    }

    assert!(shook);
}

#[test]
fn a_flat_view_is_jolted_within_its_plane_and_never_turned() {
    let mut game = jolted_by("jolt(1.0);");
    let flat = View {
        flat: Some(Flat { high: 10.0 }),
        ..seen_from(DVec3::ZERO)
    };
    let mut farthest: f64 = 0.0;

    for _ in 0..60 {
        passes(&mut game, 1, 60);

        let shaken = as_it_is_shaken(&game.world, flat);

        assert_eq!([shaken.toward, shaken.up], [flat.toward, flat.up]);
        assert_eq!(shaken.position.z, 0.0);

        farthest = farthest.max(shaken.position.length());
    }

    assert!((0.02..0.3).contains(&farthest), "{farthest}");
}

#[test]
fn a_view_stays_as_a_jolt_has_it_while_the_world_is_paused() {
    let mut game = jolted_by("jolt(1.0);");

    passes(&mut game, 24, 60);

    let shaken = as_it_is_shaken(&game.world, seen_from(DVec3::ZERO));

    game.world.resource_mut::<scene::Clock>().is_paused = true;
    passes(&mut game, 30, 60);

    assert!(turned(&shaken) > 0.0);
    assert_eq!(as_it_is_shaken(&game.world, seen_from(DVec3::ZERO)), shaken);
}

#[test]
fn what_is_no_number_or_place_jolts_nothing_and_says_so() {
    for jolts in [
        "jolt(0.0 / 0.0);",
        "jolt(1.0, vec(0, 0, 0), 0.0 / 0.0);",
        "jolt(1.0, vec(1.0 / 0.0, 0, 0), 5.0);",
    ] {
        let mut game = jolted_by(jolts);

        for _ in 0..60 {
            game.advance(Duration::from_secs(1) / 60);
        }

        assert!(!game.world.resource::<Faults>().0.is_empty(), "{jolts}");
        assert_eq!(*game.world.resource::<Jolts>(), Jolts::default(), "{jolts}");
    }
}
