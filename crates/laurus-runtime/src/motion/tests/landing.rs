use std::{sync::Arc, time::Duration};

use bevy_ecs::entity::Entity;
use glam::{Affine3A, DVec3, EulerRot, Vec3};
use laurus_asset::{Between, Clip, Joint, Keys, Rig, Track, rows_of};
use laurus_physics::{Limp, WentThrough};
use laurus_scene::{Clock, Id, Known, Place, Scene, Standing};
use laurus_script::{Faults, Scripts};
use toml::Value as Kept;

use super::{
    super::{LandsAgain, LedByAnAct, Motion, Posture, Rigs, Value, shown_now, who_walks},
    midway::{loaded_into, saved},
};
use crate::game::Game;

const FILE: &str = "climber.glb";
const HAND: u32 = 1;
const FRAME_RATES: [f64; 3] = [30.0, 60.0, 144.0];
const A_MILLIMETRE: f64 = 1e-3;
const A_TENTH_OF_A_DEGREE: f64 = 0.1;

const HEARS: &str = r#"
fn begins() { me.model.file = ""; }
fn told(what, with_it) { me.model.file += what + ";"; }
"#;

const LIFTS: &str = r#"
fn each_step(seconds) {
    me.place.at.x += 0.3 * seconds;
    me.place.at.y += 0.5 * seconds;
    me.place.bearing += 20.0 * seconds;
}
"#;

const HEADER: &str = "laurus = \"scene\"\nversion = 1\n";

const THE_GROUND: &str = r#"
[entities.ground]
place.at = [0.0, -0.5, 0.0]
solid = { shape = "box", size = [60.0, 1.0, 60.0] }
"#;

const A_WALKER: &str = r#"
[entities.someone]
place.at = [0.0, 0.01, 0.0]
walker = {}

[entities.figure]
parent = "someone"
place.bearing = 180.0
model.file = "climber.glb"
motion = { clip = "vault", carries = "hips", loops = false, blends_over = 0.0 }
"#;

const A_MODEL: &str = r#"
[entities.figure]
place = { at = [0.5, 0.0, 0.25], bearing = 30.0 }
model.file = "climber.glb"
motion = { clip = "vault", carries = "hips", loops = false, blends_over = 0.0 }
"#;

fn places(joint: u32, seconds: &[f32], places: &[[f32; 3]]) -> Track {
    Track {
        joint,
        between: Between::Straight,
        seconds: seconds.to_vec(),
        keys: Keys::Places(places.to_vec()),
    }
}

pub(crate) fn vaulting() -> Rig {
    let clip = |name: &str, tracks: Vec<Track>| Clip {
        name: name.to_owned(),
        seconds: 1.5,
        tracks,
        weighings: Vec::new(),
        turnings: Vec::new(),
        swappings: Vec::new(),
    };
    let hips = Affine3A::from_translation(Vec3::Y);
    let hand = Affine3A::from_translation(Vec3::new(0.25, 0.5, 0.25));

    Rig {
        joints: vec![
            Joint {
                name: "hips".to_owned(),
                under: None,
                rows: rows_of(&hips),
            },
            Joint {
                name: "hand".to_owned(),
                under: Some(0),
                rows: rows_of(&hand),
            },
        ],
        skins: Vec::new(),
        clips: vec![
            clip(
                "vault",
                vec![
                    places(
                        0,
                        &[0.0, 0.4, 1.0, 1.5],
                        &[
                            [0.0, 1.0, 0.0],
                            [0.0, 1.0, 0.2],
                            [0.0, 1.6, 1.0],
                            [0.0, 1.0, 1.5],
                        ],
                    ),
                    places(
                        1,
                        &[0.0, 1.0, 1.5],
                        &[[0.25, 0.5, 0.25], [0.1, 0.7, 0.4], [0.25, 0.5, 0.25]],
                    ),
                ],
            ),
            clip("stand", vec![places(0, &[0.0, 1.5], &[[0.0, 1.0, 0.0]; 2])]),
        ],
        morphs: Vec::new(),
        dials: Vec::new(),
        skulls: Vec::new(),
        pieces: Vec::new(),
    }
}

fn made() -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep(FILE, &mut Arc::new(vaulting()));
    game.world
        .resource_mut::<Scripts>()
        .read("hears.rhai", HEARS)
        .expect("a script");
    game.world
        .resource_mut::<Scripts>()
        .read("lifts.rhai", LIFTS)
        .expect("a script");
    game
}

fn begun(parts: &[&str]) -> (Game, Scene) {
    let mut game = made();
    let text = format!("{HEADER}{}", parts.concat());

    let scene = Scene::read(&text, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    (game, scene)
}

fn landing(says: &str) -> String {
    format!(
        "\n[entities.lands]\nparent = \"figure\"\nlanding = {{ {says} }}\nscript.file = \"hears.rhai\"\nmodel = {{}}\n"
    )
}

fn named(game: &Game, name: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("an entity")
}

fn told(game: &Game) -> String {
    game.world
        .get::<laurus_scene::Model>(named(game, "lands"))
        .expect("what it heard")
        .file
        .clone()
}

fn frame(rate: f64) -> Duration {
    Duration::from_secs_f64(1.0 / rate)
}

fn seconds_in(game: &Game) -> f64 {
    f64::from(
        game.world
            .get::<Motion>(named(game, "figure"))
            .expect("a motion")
            .seconds,
    )
}

fn played_to(game: &mut Game, until: f64, rate: f64) {
    game.advance(Duration::ZERO);

    for _ in 0..1000 {
        let left = until - seconds_in(game);

        if left < 1e-6 {
            return;
        }

        game.advance(frame(rate).min(Duration::from_secs_f64(left)));
    }

    panic!("the clip never comes to {until}");
}

fn on(game: &mut Game, frames: usize) {
    for _ in 0..frames {
        game.advance(frame(60.0));
    }
}

fn body(game: &Game) -> Standing {
    let figure = named(game, "figure");

    shown_now(
        &game.world,
        who_walks(&game.world, figure).unwrap_or(figure),
    )
}

fn hand(game: &Game) -> DVec3 {
    let figure = named(game, "figure");
    let stands = shown_now(&game.world, figure);
    let hand = game
        .world
        .get::<Posture>(figure)
        .and_then(|posture| posture.joint(HAND))
        .expect("a hand")
        .translation;

    stands.at + (stands.turned * Vec3::from(hand)).as_dvec3()
}

fn bearing(stands: &Standing) -> f64 {
    -f64::from(stands.turned.to_euler(EulerRot::YXZ).0.to_degrees())
}

fn is_at(found: DVec3, wanted: DVec3) {
    assert!(
        found.distance(wanted) < A_MILLIMETRE,
        "{found} is not at {wanted}"
    );
}

fn is_turned_to(stands: &Standing, wanted: f64) {
    let off = (bearing(stands) - wanted + 180.0).rem_euclid(360.0) - 180.0;

    assert!(
        off.abs() < A_TENTH_OF_A_DEGREE,
        "{} is not {wanted}",
        bearing(stands)
    );
}

#[test]
fn a_model_stands_at_its_place_as_the_stretch_ends_at_any_frame_rate_wherever_in_a_step_it_ends() {
    let place = DVec3::new(1.2, 0.0, 1.6);

    for ends in [1.0, 1.004, 1.0111, 1.0166, 1.2345] {
        let lands = landing(&format!(
            "to = [1.2, 0.0, 1.6], bearing = -70.0, ends = {ends}"
        ));
        let (mut plain, _) = begun(&[A_MODEL]);

        played_to(&mut plain, ends, 60.0);

        assert!(body(&plain).at.distance(place) > 0.3);

        for rate in FRAME_RATES {
            let (mut game, _) = begun(&[A_MODEL, &lands]);

            played_to(&mut game, ends, rate);

            is_at(body(&game).at, place);
            is_turned_to(&body(&game), -70.0);

            on(&mut game, 5);

            assert_eq!(told(&game), "landed;", "{ends} {rate}");
        }
    }
}

#[test]
fn a_walker_stands_at_its_place_as_the_stretch_ends_at_any_frame_rate() {
    let place = DVec3::new(0.7, 0.01, -1.4);

    for ends in [1.0, 1.004, 1.0111, 1.5] {
        let lands = landing(&format!(
            "to = [0.7, 0.01, -1.4], bearing = 25.0, ends = {ends}"
        ));

        for rate in FRAME_RATES {
            let (mut game, _) = begun(&[THE_GROUND, A_WALKER, &lands]);

            played_to(&mut game, ends, rate);

            is_at(body(&game).at, place);
            is_turned_to(&body(&game), 25.0);

            on(&mut game, 5);

            assert_eq!(told(&game), "landed;", "{ends} {rate}");
        }
    }
}

#[test]
fn a_walker_whose_clip_ends_inside_a_step_is_left_where_it_landed() {
    for ends in [1.49, 1.4933, 1.5] {
        let lands = landing(&format!(
            "to = [0.7, 0.01, -1.4], bearing = 25.0, ends = {ends}"
        ));
        let (mut game, _) = begun(&[THE_GROUND, A_WALKER, &lands]);

        played_to(&mut game, 1.5, 60.0);
        on(&mut game, 30);

        let gone = body(&game).at.distance(DVec3::new(0.7, 0.01, -1.4));

        assert!((gone - (1.5 - ends)).abs() < 0.002, "{ends}: {gone}");
    }
}

#[test]
fn the_way_there_is_the_same_at_every_frame_rate() {
    let lands = landing("to = [0.7, 0.01, -1.4], bearing = 25.0, ends = 1.2");

    let ways = FRAME_RATES.map(|rate| {
        [0.3, 0.6, 0.9].map(|seconds| {
            let (mut game, _) = begun(&[THE_GROUND, A_WALKER, &lands]);

            played_to(&mut game, seconds, rate);
            body(&game).at
        })
    });

    for way in &ways[1..] {
        for (one, other) in way.iter().zip(&ways[0]) {
            is_at(*one, *other);
        }
    }

    assert!(ways[0][0].distance(ways[0][2]) > 0.3);
}

#[test]
fn a_joint_comes_to_the_place_and_not_the_body() {
    let place = DVec3::new(0.6, 1.7, -1.7);
    let lands = landing(
        "joint = \"hand\", to = [0.6, 1.7, -1.7], bearing = 200.0, ends = 1.0111, climbs = true, through = true",
    );

    for rate in FRAME_RATES {
        let (mut game, _) = begun(&[THE_GROUND, A_WALKER, &lands]);

        played_to(&mut game, 1.0111, rate);

        is_at(hand(&game), place);
        is_turned_to(&body(&game), 200.0);

        assert!(body(&game).at.distance(place) > 0.5);
    }
}

#[test]
fn a_joint_comes_to_the_place_while_another_clip_is_still_faded_out_at_first() {
    let lands = landing(
        "clip = \"vault\", joint = \"hand\", to = [0.3, 1.9, -1.3], bearing = 10.0, ends = 0.8, climbs = true, through = true",
    );
    let (mut game, _) = begun(&[THE_GROUND, A_WALKER, &lands]);

    let figure = named(&game, "figure");
    let mut motion = game.world.get_mut::<Motion>(figure).expect("a motion");

    motion.clip = "stand".to_owned();
    motion.blends_over = 3.0;
    on(&mut game, 20);

    let mut motion = game.world.get_mut::<Motion>(figure).expect("a motion");

    motion.clip = "vault".to_owned();
    motion.seconds = 0.0;
    on(&mut game, 2);

    assert!(seconds_in(&game) < 0.1);

    played_to(&mut game, 0.8, 60.0);
    is_at(hand(&game), DVec3::new(0.3, 1.9, -1.3));
}

#[test]
fn a_place_that_moves_is_followed_and_landed_on() {
    let lift = r#"
[entities.lift]
place = { at = [0.4, 0.0, 1.0], bearing = 10.0 }
body.moves = "led"
solid = { shape = "box", size = [0.2, 0.2, 0.2] }
script.file = "lifts.rhai"
"#;
    let lands = landing("at = \"lift\", to = [0.0, 0.2, 0.5], bearing = 15.0, ends = 1.0111");

    for rate in FRAME_RATES {
        let (mut game, _) = begun(&[A_MODEL, lift, &lands]);

        let lift = named(&game, "lift");

        played_to(&mut game, 1.0111, rate);

        let stands = shown_now(&game.world, lift);
        let place = stands.with(&Place {
            at: [0.0, 0.2, 0.5],
            bearing: 15.0,
            ..Place::default()
        });

        assert!(
            stands.at.distance(DVec3::new(0.4, 0.0, 1.0)) > 0.3,
            "{}",
            stands.at
        );

        is_at(body(&game).at, place.at);
        is_turned_to(&body(&game), bearing(&place));
    }
}

#[test]
fn two_stretches_of_a_clip_land_one_after_another() {
    let first = landing("to = [0.3, 0.0, 0.6], bearing = 0.0, ends_at = \"touches\"");
    let second = r#"
[entities.touches]
parent = "figure"
mark = { clip = "vault", seconds = 0.6111, tells = "touches" }

[entities.then]
parent = "figure"
landing = { to = [1.4, 0.0, 0.9], bearing = 60.0, begins = 0.7, ends = 1.3 }
"#;

    for rate in FRAME_RATES {
        let (mut game, _) = begun(&[A_MODEL, &first, second]);

        played_to(&mut game, 0.6111, rate);
        is_at(body(&game).at, DVec3::new(0.3, 0.0, 0.6));
        is_turned_to(&body(&game), 0.0);

        played_to(&mut game, 1.3, rate);
        is_at(body(&game).at, DVec3::new(1.4, 0.0, 0.9));
        is_turned_to(&body(&game), 60.0);
    }
}

#[test]
fn a_body_is_brought_to_a_height_its_clip_rises_to_or_not() {
    for climbs in [false, true] {
        let lands = landing(&format!(
            "to = [0.0, 1.0, -1.2], bearing = 0.0, ends = 1.004, climbs = {climbs}, through = true"
        ));
        let (mut game, _) = begun(&[THE_GROUND, A_WALKER, &lands]);

        played_to(&mut game, 1.004, 60.0);
        is_at(body(&game).at, DVec3::new(0.0, 1.0, -1.2));
    }
}

#[test]
fn a_place_too_far_for_the_clip_is_refused_and_the_body_goes_as_its_clip_does() {
    let near = landing("to = [0.0, 0.01, -1.8], ends = 1.0");
    let far = landing("to = [0.0, 0.01, -9.0], ends = 1.0");
    let let_go = landing("to = [0.0, 0.01, -9.0], ends = 1.0, most = 10.0");

    let ended = |lands: &str| {
        let (mut game, _) = begun(&[THE_GROUND, A_WALKER, lands]);

        played_to(&mut game, 1.0, 60.0);

        let at = body(&game).at;

        on(&mut game, 5);
        (at, told(&game))
    };

    let (_, near) = ended(&near);
    let (stood, far) = ended(&far);
    let (flown, let_go) = ended(&let_go);

    assert_eq!(near, "landed;");
    assert_eq!(far, "cannot land;");
    assert!(stood.length() < 1.3, "{stood}");
    assert_eq!(let_go, "landed;");

    is_at(flown, DVec3::new(0.0, 0.01, -9.0));
}

const A_WALL: &str = r#"
[entities.wall]
place.at = [0.0, 1.0, -0.9]
solid = { shape = "box", size = [4.0, 2.0, 0.3] }
"#;

#[test]
fn a_wall_between_stops_who_is_not_let_through_it() {
    let solid = landing("to = [0.0, 0.01, -1.9], ends = 1.0");
    let through = landing("to = [0.0, 0.01, -1.9], ends = 1.0, through = true");

    let ended = |lands: &str| {
        let (mut game, _) = begun(&[THE_GROUND, A_WALKER, A_WALL, lands]);

        played_to(&mut game, 1.0, 60.0);

        let at = body(&game).at;

        on(&mut game, 5);
        (at, told(&game))
    };

    let (stopped, short) = ended(&solid);
    let (passed, landed) = ended(&through);

    assert!(stopped.z > -0.75, "{stopped}");
    assert_eq!(short, "landing cut short;");

    is_at(passed, DVec3::new(0.0, 0.01, -1.9));

    assert_eq!(landed, "landed;");
}

fn is_solid_again(how: &str, game: &mut Game) {
    let someone = named(game, "someone");
    let figure = named(game, "figure");

    on(game, 3);

    assert!(game.world.get::<WentThrough>(someone).is_none(), "{how}");

    let stood = body(game).at;

    assert!(
        (stood.z + 0.9).abs() > 0.15 + 0.2,
        "{how}: it is left in the wall: {stood}"
    );

    let toward = if stood.z > -0.9 { -1.0 } else { 1.0 };

    if let Some(mut motion) = game.world.get_mut::<Motion>(figure) {
        motion.carries = String::new();
        motion.plays = false;
    }

    for _ in 0..120 {
        if let Some(mut walking) = game.world.get_mut::<laurus_physics::Walking>(someone) {
            walking.wanted = Vec3::Z * toward * 2.0;
        }

        game.advance(frame(60.0));
    }

    let now = body(game).at;

    assert!(
        (now.z + 0.9) * (stood.z + 0.9) > 0.0,
        "{how}: it walks through the wall: {stood} {now}"
    );
}

#[test]
fn a_walker_is_solid_again_however_its_landing_ends_and_is_never_left_inside_a_wall() {
    type Ends = fn(&mut Game);

    let endings: [(&str, Ends); 7] = [
        ("landed", |game| played_to(game, 1.0, 60.0)),
        ("another clip", |game| {
            let figure = named(game, "figure");

            game.world.get_mut::<Motion>(figure).expect("a motion").clip = "stand".to_owned();
        }),
        ("stopped", |game| {
            let figure = named(game, "figure");

            game.world
                .get_mut::<Motion>(figure)
                .expect("a motion")
                .plays = false;
        }),
        ("the landing is gone", |game| {
            let lands = named(game, "lands");

            game.world.entity_mut(lands).despawn();
        }),
        ("the model is gone", |game| {
            let figure = named(game, "figure");

            game.world.entity_mut(figure).remove::<Motion>();
        }),
        ("led by a cutscene", |game| {
            let figure = named(game, "figure");

            game.world.entity_mut(figure).insert(LedByAnAct);
        }),
        ("lying limp and risen", |game| {
            let someone = named(game, "someone");

            game.world.entity_mut(someone).insert(Limp);
            on(game, 20);
            game.world.entity_mut(someone).remove::<Limp>();
            on(game, 5);
        }),
    ];

    for (how, ends) in endings {
        let lands = landing("clip = \"vault\", to = [0.0, 0.01, -1.9], ends = 1.0, through = true");
        let (mut game, _) = begun(&[THE_GROUND, A_WALKER, A_WALL, &lands]);

        played_to(&mut game, 0.7, 60.0);

        let within = body(&game).at.z;

        assert!((within + 0.9).abs() < 0.35, "{how}: {within}");
        assert!(
            game.world
                .get::<WentThrough>(named(&game, "someone"))
                .is_some(),
            "{how}"
        );

        ends(&mut game);
        is_solid_again(how, &mut game);
    }
}

#[test]
fn a_landing_cut_short_lets_go_where_the_body_is_without_a_jump() {
    let lands = landing("clip = \"vault\", to = [0.9, 0.01, -1.6], bearing = 40.0, ends = 1.2");
    let (mut game, _) = begun(&[THE_GROUND, A_WALKER, &lands]);

    played_to(&mut game, 0.7, 60.0);

    let figure = named(&game, "figure");
    let mut before = body(&game).at;

    game.world.get_mut::<Motion>(figure).expect("a motion").clip = "stand".to_owned();

    for _ in 0..30 {
        game.advance(frame(60.0));

        let now = body(&game).at;

        assert!(now.distance(before) < 0.05, "{before} {now}");

        before = now;
    }

    assert_eq!(told(&game), "landing cut short;");
    assert!(before.distance(DVec3::new(0.9, 0.01, -1.6)) > 0.3);
}

#[test]
fn a_game_saved_midway_lands_as_it_would_have() {
    let lands = landing("to = [0.7, 0.01, -1.7], bearing = 25.0, ends = 1.0111, through = true");
    let parts = [THE_GROUND, A_WALKER, A_WALL, &lands];

    for saved_at in [0.2, 0.7, 0.95, 1.0, 1.2] {
        let (mut game, scene) = begun(&parts);

        played_to(&mut game, saved_at, 60.0);

        let section = saved(&mut game, &scene);
        let mut back = loaded_into(made(), &section, &scene);

        if saved_at < 1.0 {
            for game in [&mut game, &mut back] {
                played_to(game, 1.0111, 60.0);
                is_at(body(game).at, DVec3::new(0.7, 0.01, -1.7));
                is_turned_to(&body(game), 25.0);
            }
        }

        on(&mut game, 60);
        on(&mut back, 60);

        let apart = body(&game).at.distance(body(&back).at);

        assert!(apart < 0.005, "{saved_at}: {apart}");

        let kept = section["landings"].as_table().expect("a table").len();

        assert_eq!(kept > 0, saved_at < 1.0111, "{saved_at}");
    }
}

#[test]
fn what_a_save_says_of_a_landing_is_read_as_it_was_written_and_nothing_senseless_is() {
    let (mut game, scene) = begun(&[
        THE_GROUND,
        A_WALKER,
        A_WALL,
        &landing("to = [0.7, 0.01, -1.7], ends = 1.0, through = true"),
    ]);

    played_to(&mut game, 0.7, 60.0);

    let section = saved(&mut game, &scene);
    let kept = section["landings"]["figure"].clone();
    let again = LandsAgain::read(&kept).expect("a landing");

    assert_eq!(again.written(), kept);
    assert!(again.under.is_some());

    for (key, senseless) in [
        ("seconds", Kept::Float(f64::NAN)),
        ("from", Kept::Float(-1.0)),
        ("goes", Kept::String("sideways".to_owned())),
        ("clip", Kept::String("a".repeat(5000))),
        ("at", Kept::Array(vec![Kept::Float(f64::INFINITY); 3])),
    ] {
        let mut broken = kept.clone();

        broken[key] = senseless;

        assert!(
            LandsAgain::read(&broken).is_some_and(|again| again.under.is_none()),
            "{key}"
        );
    }
}

#[test]
fn a_script_lands_a_body_on_an_entity_and_the_landing_leaves_with_its_clip() {
    let bench = r#"
[entities.bench]
place = { at = [0.5, 0.01, -1.5], bearing = 35.0 }

[entities.leads]
script.file = "leads.rhai"
"#;
    let mut game = made();
    let text = format!("{HEADER}{THE_GROUND}{A_WALKER}{bench}");

    game.world
        .resource_mut::<Scripts>()
        .read(
            "leads.rhai",
            "fn begins() { land(find(\"figure\"), \"vault\", find(\"bench\")); }",
        )
        .expect("a script");

    let scene = Scene::read(&text, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game.advance(Duration::ZERO);
    on(&mut game, 1);
    played_to(&mut game, 1.5, 60.0);

    assert!(game.world.resource::<Faults>().0.is_empty());

    is_at(body(&game).at, DVec3::new(0.5, 0.01, -1.5));
    is_turned_to(&body(&game), 35.0);

    on(&mut game, 10);

    let left = game
        .world
        .query::<&super::super::Landing>()
        .iter(&game.world)
        .count();

    assert_eq!(left, 0);
}

#[test]
fn a_state_whose_end_leads_out_of_it_lands_before_it_is_left_at_any_frame_rate() {
    let graph = r#"
[entities.vaults]
parent = "figure"
state = { of = "body", name = "vaults", plays = "vault", begins = true, loops = false }

[entities.stands]
parent = "figure"
state = { of = "body", name = "stands", plays = "stand" }

[entities.leaves]
parent = "figure"
way = { of = "body", from = "vaults", to = "stands", ended = true, over = 0.2 }
"#;

    for figure in [A_WALKER, A_MODEL] {
        let figure = figure.replace("clip = \"vault\"", "clip = \"body\"");

        for ends in [1.48, 1.49, 1.4933, 1.5] {
            let lands = landing(&format!(
                "clip = \"vault\", to = [0.7, 0.01, -1.4], bearing = 25.0, ends = {ends}"
            ));

            for rate in FRAME_RATES {
                let (mut game, _) = begun(&[THE_GROUND, &figure, graph, &lands]);

                for _ in 0..(2.0 * rate) as usize {
                    game.advance(frame(rate));
                }

                let gone = body(&game).at.distance(DVec3::new(0.7, 0.01, -1.4));

                assert_eq!(told(&game), "landed;", "{ends} {rate}");
                assert!((gone - (1.5 - ends)).abs() < 0.002, "{ends} {rate}: {gone}");
            }
        }
    }
}

#[test]
fn a_state_of_a_graph_lands_as_its_clip_is_played() {
    let graph = r#"
[entities.stands]
parent = "figure"
state = { of = "body", name = "stands", plays = "stand", begins = true }

[entities.vaults]
parent = "figure"
state = { of = "body", name = "vaults", plays = "vault", loops = false }

[entities.sets-off]
parent = "figure"
way = { of = "body", from = "stands", to = "vaults", when = "go", over = 0.2 }

[entities.go]
parent = "figure"
value = { name = "go", is = "trigger" }
"#;
    let walker = A_WALKER.replace("clip = \"vault\"", "clip = \"body\"");
    let lands = landing("clip = \"vault\", to = [0.7, 0.01, -1.4], bearing = 25.0, ends = 1.2");

    let (mut game, _) = begun(&[THE_GROUND, &walker, graph, &lands]);

    on(&mut game, 10);

    let go = named(&game, "go");

    game.world.get_mut::<Value>(go).expect("a value").set = true;
    on(&mut game, 1);

    assert!(seconds_in(&game) < 0.1);

    played_to(&mut game, 1.2, 60.0);
    is_at(body(&game).at, DVec3::new(0.7, 0.01, -1.4));
    is_turned_to(&body(&game), 25.0);

    on(&mut game, 5);

    assert_eq!(told(&game), "landed;");
}

#[test]
fn a_target_that_goes_away_or_runs_off_cuts_the_landing_short() {
    let mark = "\n[entities.mark]\nplace.at = [0.4, 0.01, -1.4]\n";
    let lands = landing("at = \"mark\", ends = 1.0");

    for (runs_off, word) in [(false, "landing cut short;"), (true, "cannot land;")] {
        let (mut game, _) = begun(&[THE_GROUND, A_WALKER, mark, &lands]);

        let mark = named(&game, "mark");

        played_to(&mut game, 0.5, 60.0);

        if runs_off {
            game.world.get_mut::<Place>(mark).expect("a place").at[0] = 30.0;
        } else {
            game.world.entity_mut(mark).despawn();
        }

        let before = body(&game).at;

        on(&mut game, 5);

        assert!(body(&game).at.distance(before) < 0.2);
        assert_eq!(told(&game), word);
    }
}

const A_VAULT_AS_A_STATE: &str = r#"
[entities.vaults]
parent = "figure"
state = { of = "body", name = "vaults", plays = "vault", begins = true, loops = false }

[entities.stands]
parent = "figure"
state = { of = "body", name = "stands", plays = "stand" }
"#;

const LEFT_AT_ITS_END: &str = r#"
[entities.leaves]
parent = "figure"
way = { of = "body", from = "vaults", to = "stands", ended = true, over = 0.2 }
"#;

const LEFT_WHEN_TOLD: &str = r#"
[entities.leaves]
parent = "figure"
way = { of = "body", from = "vaults", to = "stands", when = "go", over = 0.2 }

[entities.go]
parent = "figure"
value = { name = "go", is = "trigger" }
"#;

#[derive(Clone, Copy, Debug)]
enum Rate {
    Even(u32),
    Uneven,
}

const RATES: [Rate; 4] = [
    Rate::Even(30),
    Rate::Even(60),
    Rate::Even(144),
    Rate::Uneven,
];

impl Rate {
    fn frame(self, number: u64) -> Duration {
        match self {
            Self::Even(rate) => Duration::from_secs(1) / rate,
            Self::Uneven => Duration::from_micros(4_000 + number * 7_919 % 29_000),
        }
    }
}

fn plays_until(game: &mut Game, rate: Rate, seconds: f64) {
    let until = Duration::from_secs_f64(seconds);

    loop {
        let clock = *game.world.resource::<Clock>();

        if clock.since_the_start >= until {
            return;
        }

        game.advance(rate.frame(clock.frames).min(until - clock.since_the_start));
    }
}

fn scene_of(figure: &str, parts: &[&str], ends: f64) -> Vec<String> {
    let figure = if parts.is_empty() {
        figure.to_owned()
    } else {
        figure.replace("clip = \"vault\"", "clip = \"body\"")
    };
    let lands = landing(&format!(
        "clip = \"vault\", to = [0.7, 0.01, -1.4], bearing = 25.0, ends = {ends}"
    ));

    [THE_GROUND.to_owned(), figure, lands]
        .into_iter()
        .chain(parts.iter().map(|part| (*part).to_owned()))
        .collect()
}

fn from_the_place(game: &Game) -> f64 {
    body(game).at.distance(DVec3::new(0.7, 0.01, -1.4))
}

#[test]
fn a_landing_that_ends_early_is_told_once_and_the_body_stops_as_near_whoever_plays_the_clip() {
    let graphs: [&[&str]; 3] = [
        &[],
        &[A_VAULT_AS_A_STATE],
        &[A_VAULT_AS_A_STATE, LEFT_AT_ITS_END],
    ];

    for figure in [A_WALKER, A_MODEL] {
        let drifts = if figure == A_WALKER { 0.25 } else { 0.102 };

        for ends in [1.4, 1.5] {
            for parts in graphs {
                for rate in RATES {
                    let parts = scene_of(figure, parts, ends);
                    let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
                    let (mut game, _) = begun(&parts);

                    plays_until(&mut game, rate, 2.5);

                    let stopped = from_the_place(&game);

                    plays_until(&mut game, rate, 3.0);

                    let case = format!("{ends} {rate:?} {parts:?}");

                    assert_eq!(told(&game), "landed;", "{case}");
                    assert!(
                        stopped >= 1.5 - ends - 0.002
                            && stopped < 1.5 - ends + drifts - 0.1 + 0.002,
                        "{case}: {stopped}"
                    );
                    assert!((from_the_place(&game) - stopped).abs() < 0.005, "{case}");
                }
            }
        }
    }
}

#[test]
fn a_walker_stops_at_one_place_after_a_landing_that_ends_early_at_any_frame_rate() {
    let graphs: [&[&str]; 3] = [
        &[],
        &[A_VAULT_AS_A_STATE],
        &[A_VAULT_AS_A_STATE, LEFT_AT_ITS_END],
    ];

    for ends in [1.2, 1.3, 1.4, 1.45] {
        for parts in graphs {
            let stopped = RATES.map(|rate| {
                let parts = scene_of(A_WALKER, parts, ends);
                let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
                let (mut game, _) = begun(&parts);

                plays_until(&mut game, rate, 2.5);

                body(&game)
            });

            for (stands, rate) in stopped.iter().zip(RATES) {
                assert!(
                    stands.at.distance(stopped[0].at) < A_MILLIMETRE,
                    "{ends} {rate:?}: {} and {}",
                    stands.at,
                    stopped[0].at
                );

                is_turned_to(stands, bearing(&stopped[0]));
            }
        }
    }
}

#[test]
fn a_game_saved_as_a_walker_walks_on_from_its_landing_stops_where_it_would_have() {
    for parts in [&[][..], &[A_VAULT_AS_A_STATE, LEFT_AT_ITS_END]] {
        let parts = scene_of(A_WALKER, parts, 1.2);
        let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
        let (mut whole, _) = begun(&parts);

        plays_until(&mut whole, Rate::Even(60), 3.0);

        for steps in [70, 74, 80, 88, 89, 90, 91, 95] {
            let (mut game, scene) = begun(&parts);

            plays_until(&mut game, Rate::Even(60), f64::from(steps) / 60.0);

            let section = saved(&mut game, &scene);
            let mut back = loaded_into(made(), &section, &scene);

            on(&mut back, 100);

            let apart = body(&back).at.distance(body(&whole).at);

            assert!(apart < 0.02, "{steps} {}: {apart}", parts.len());
        }
    }
}

#[test]
fn a_landing_cut_by_a_way_is_told_cut_once_and_the_body_stops() {
    for figure in [A_WALKER, A_MODEL] {
        for rate in RATES {
            let parts = scene_of(figure, &[A_VAULT_AS_A_STATE, LEFT_WHEN_TOLD], 1.4);
            let parts: Vec<&str> = parts.iter().map(String::as_str).collect();
            let (mut game, _) = begun(&parts);

            plays_until(&mut game, rate, 0.7);

            let go = named(&game, "go");

            game.world.get_mut::<Value>(go).expect("a value").set = true;
            plays_until(&mut game, rate, 1.5);

            let stopped = from_the_place(&game);

            plays_until(&mut game, rate, 3.0);

            assert_eq!(told(&game), "landing cut short;", "{rate:?}");
            assert!((from_the_place(&game) - stopped).abs() < 0.02, "{rate:?}");
        }
    }
}

#[test]
fn a_game_saved_at_any_moment_around_the_end_of_a_landing_tells_it_once() {
    let graphs: [&[&str]; 2] = [&[], &[A_VAULT_AS_A_STATE, LEFT_AT_ITS_END]];

    for graph in graphs {
        for ends in [1.4, 1.5] {
            let parts = scene_of(A_WALKER, graph, ends);
            let parts: Vec<&str> = parts.iter().map(String::as_str).collect();

            for steps in (ends * 60.0) as u32 - 8..=(ends * 60.0) as u32 + 3 {
                let saved_at = f64::from(steps) / 60.0;
                let (mut game, scene) = begun(&parts);

                plays_until(&mut game, Rate::Even(60), saved_at);

                let section = saved(&mut game, &scene);
                let mut back = loaded_into(made(), &section, &scene);

                on(&mut back, 120);

                let case = format!("{ends} {saved_at} {}", parts.len());

                assert_eq!(told(&back), "landed;", "{case}");
                assert!(from_the_place(&back) < 0.25, "{case}");
            }
        }
    }
}
