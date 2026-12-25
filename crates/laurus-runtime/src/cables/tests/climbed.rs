use std::time::Instant;

use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{Dangles, Doing, Moving, Solid, Walker, Walking, hands_on_a_rope};
use laurus_platform::{Event, Key, Press};
use laurus_scene::{Clock, Id, Place, Scene, Standing, Written};
use laurus_script::{Faults, Scripts};
use toml::Table;

use super::{A_SIXTIETH, RATES, begun, entity, long, plays_until, shown};
use crate::{
    breaking::tests::sample,
    cables::{Cable, slung::Slung},
    game::{Bound, Game, STEP},
    motion::how_it_walks,
    regions::Regions,
    saves::{comes_back_in, names_what_has_none, section_of},
};

const A_ROPE: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.line]
place.at = [0.0, 6.0, 0.0]
cable = { length = 5.0, is_climbed = true, meets_solids = SOLVED }

[entities.someone]
place.at = [-1.2, 0.02, 0.0]
walker = {}
script.file = "climbs.rhai"
"#;

const CLIMBS: &str = r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    let across = if steps / 100 % 2 == 0 { 1.5 } else { -1.5 };
    let wish = if rope_held_by(me) == () {
        vec(1.5, 0.0, 0.0)
    } else if steps < 260 {
        vec(0.0, 1.5, 0.0)
    } else {
        vec(across, 0.0, 0.0)
    };

    walk(me, wish);
}
"#;

const COMES_AND_HOLDS_STILL: &str = r#"
fn each_step(seconds) {
    walk(me, if rope_held_by(me) == () { vec(1.5, 0.0, 0.0) } else { vec(0.0, 0.0, 0.0) });
}
"#;

const HANGS_FROM_A_CRATE: &str = r#"
laurus = "scene"
version = 1

[entities.beam]
place.at = [0.0, 8.0, 0.0]
joint = { shape = "slider", axis = [0.0, 1.0, 0.0], least = -3.0, most = 0.1 }

[entities.load]
parent = "beam"
solid.size = [0.5, 0.5, 0.5]
body = { kilograms = 200.0, gravity = 0.0 }

[entities.line]
parent = "load"
place.at = [0.0, -0.3, 0.0]
cable = { length = 5.0, is_climbed = true }

[entities.someone]
place.at = [-0.5, 3.5, 0.0]
walker = {}
script.file = "climbs.rhai"
"#;

fn climbed(text: &str, solved: bool, script: &str) -> (Game, Scene) {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("climbs.rhai", script)
        .expect("a script");

    let text = text.replace("SOLVED", if solved { "true" } else { "false" });
    let scene = Scene::read(&text, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    (game, scene)
}

fn walking(game: &Game) -> Walking {
    *game
        .world
        .get::<Walking>(entity(game, "someone"))
        .expect("it walks")
}

fn presses(game: &mut Game, key: Key, press: Press) {
    game.world
        .resource_mut::<Bound>()
        .0
        .hear(&Event::Key { key, press });
}

fn stands(game: &Game, name: &str) -> DVec3 {
    game.world
        .get::<Standing>(entity(game, name))
        .expect("it stands")
        .at
}

fn hands(game: &Game) -> DVec3 {
    let on = walking(game).on_a_rope().expect("a rope");

    hands_on_a_rope(&Walker::default(), stands(game, "someone"), on.into, false)
}

fn has_no_faults(game: &Game) {
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

fn away_from(way: &[DVec3], at: DVec3) -> f64 {
    way.iter()
        .map(|corner| corner.distance(at))
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn a_rope_has_a_corner_at_the_hands_is_taut_above_them_and_hangs_below() {
    for solved in [false, true] {
        let (mut game, _) = climbed(A_ROPE, solved, CLIMBS);

        plays_until(&mut game, A_SIXTIETH, 330);

        for _ in 0..200 {
            game.advance(A_SIXTIETH);

            let on = walking(&game).on_a_rope().expect("a rope");
            let way = shown(&game, "line", 0);
            let hands = hands(&game);

            let corner = way
                .iter()
                .position(|at| at.distance(hands) < 1e-3)
                .unwrap_or_else(|| panic!("{solved}: {} away", away_from(&way, hands)));
            let straight = way[0].distance(hands);

            assert!(way[0].distance(DVec3::Y * 6.0) < 1e-3);
            assert!((long(&way[..=corner]) - straight).abs() < 0.02 * straight);
            assert!((straight - on.metres).abs() < 0.05, "{straight} {on:?}");
            assert!((long(&way) - 5.0).abs() < 0.35, "{}", long(&way));
        }

        assert_eq!(
            game.world
                .get::<Cable>(entity(&game, "line"))
                .expect("a cable")
                .parted,
            None
        );

        has_no_faults(&game);
    }
}

#[test]
fn a_climb_and_a_swing_are_the_same_at_every_frame_rate() {
    for solved in [false, true] {
        let [slowest, sixtieth, fast] = RATES.map(|frame| {
            let (mut game, _) = climbed(A_ROPE, solved, CLIMBS);

            plays_until(&mut game, frame, 700);

            assert!(walking(&game).on_a_rope().is_some());

            let someone = entity(&game, "someone");
            let lies = game
                .world
                .get::<Slung>(entity(&game, "line"))
                .expect("it hangs")
                .lies();

            (
                game.world.get::<Place>(someone).expect("a place").clone(),
                walking(&game),
                lies,
            )
        });

        assert!(slowest == sixtieth, "{solved}");
        assert!(sixtieth == fast, "{solved}");
        assert!(sixtieth.1.goes().length() > 0.3, "{}", sixtieth.1.goes());
    }
}

#[test]
fn a_climbed_rope_swung_against_a_line_moves_it_the_same_at_every_frame_rate() {
    const STEPS_UNTIL_THEIR_FEET_ARE_ABOVE_THE_LINE: u64 = 330;

    let beside = |says: &str| {
        let text = A_ROPE.replace(
            "meets_solids = SOLVED",
            &format!("meets_solids = true{says}"),
        );

        format!(
            r#"{text}
[entities.beside]
place.at = [0.6, 1.6, -1.5]
cable = {{ to = "beside-end", length = 3.1, meets_solids = true{says} }}

[entities.beside-end]
place.at = [0.6, 1.6, 1.5]
"#
        )
    };

    let [through, slowest, sixtieth, fast] = [
        ("", A_SIXTIETH),
        (", meets_cables = true", RATES[0]),
        (", meets_cables = true", RATES[1]),
        (", meets_cables = true", RATES[2]),
    ]
    .map(|(says, frame)| {
        let (mut game, _) = climbed(&beside(says), true, CLIMBS);
        let mut farthest = 0.0_f64;

        while game.world.resource::<Clock>().steps < 700 {
            game.advance(frame);

            if game.world.resource::<Clock>().steps > STEPS_UNTIL_THEIR_FEET_ARE_ABOVE_THE_LINE {
                farthest = shown(&game, "beside", 0)
                    .iter()
                    .map(|at| (at.x - 0.6).abs())
                    .fold(farthest, f64::max);
            }
        }

        assert!(walking(&game).on_a_rope().is_some());

        has_no_faults(&game);

        let lies = ["line", "beside"].map(|name| {
            game.world
                .get::<Slung>(entity(&game, name))
                .expect("it hangs")
                .lies()
        });

        (farthest, lies)
    });

    assert!(slowest.1 == sixtieth.1 && sixtieth.1 == fast.1);
    assert!(
        sixtieth.0 > through.0 + 0.02,
        "{} {}",
        sixtieth.0,
        through.0
    );
}

#[test]
fn a_swing_saved_midway_goes_on_as_it_would_have() {
    for solved in [false, true] {
        let still = CLIMBS.replace("steps < 260", "false");
        let still = still.replace("vec(across, 0.0, 0.0)", "vec(0.0, 0.0, 0.0)");
        let (mut game, scene) = climbed(A_ROPE, solved, &still);

        plays_until(&mut game, A_SIXTIETH, 150);

        assert!(walking(&game).on_a_rope().is_some());

        names_what_has_none(&mut game.world, &Regions::default());

        let all = ["someone", "line"].map(|name| entity(&game, name));
        let section = section_of(&mut game.world, &scene, &all).to_string();
        let read: Table = section.parse().expect("toml");

        let (mut back, _) = climbed(A_ROPE, solved, &still);

        let place = game
            .world
            .get::<Place>(all[0])
            .expect("it is placed")
            .clone();
        let someone = entity(&back, "someone");

        *back.world.get_mut::<Place>(someone).expect("a place") = place;
        back.world.insert_resource(*game.world.resource::<Clock>());
        comes_back_in(&mut back.world, &read);

        assert_eq!(
            walking(&back).on_a_rope().map(|on| on.metres),
            walking(&game).on_a_rope().map(|on| on.metres)
        );

        for _ in 0..60 {
            game.advance(STEP);
            back.advance(STEP);
        }

        let stands = |game: &Game| {
            let someone = entity(game, "someone");

            DVec3::from(game.world.get::<Place>(someone).expect("a place").at)
        };
        let lies = |game: &Game| {
            game.world
                .get::<Slung>(entity(game, "line"))
                .expect("it hangs")
                .lies()
        };

        assert_eq!(stands(&game), stands(&back), "{solved}");
        assert_eq!(walking(&game).goes(), walking(&back).goes());
        assert_eq!(lies(&game), lies(&back), "{solved}");
    }
}

#[test]
fn a_rope_let_go_of_swings_on_and_one_that_only_hangs_is_worked_out_no_longer_once_it_rests() {
    let (mut game, _) = climbed(A_ROPE, false, CLIMBS);
    let line = entity(&game, "line");

    assert!(game.world.get::<Slung>(line).is_none());

    plays_until(&mut game, A_SIXTIETH, 700);

    let someone = entity(&game, "someone");

    game.world.despawn(someone);

    let before = shown(&game, "line", 0);

    game.advance(A_SIXTIETH);

    let after = shown(&game, "line", 0);
    let furthest = before
        .iter()
        .zip(&after)
        .map(|(one, other)| one.distance(*other))
        .fold(0.0, f64::max);

    assert!((1e-3..0.3).contains(&furthest), "{furthest}");

    while game.world.resource::<Clock>().steps < 700 + 100 * 120
        && game.world.get::<Slung>(line).is_some()
    {
        game.advance(A_SIXTIETH);
    }

    assert!(game.world.get::<Slung>(line).is_none());
}

#[test]
fn who_hangs_above_a_cut_stays_and_who_hangs_below_one_falls_with_the_rope() {
    for (solved, share, holds) in [
        (false, 1.3, true),
        (true, 1.3, true),
        (false, 0.5, false),
        (true, 0.5, false),
    ] {
        let (mut game, _) = climbed(A_ROPE, solved, CLIMBS);

        plays_until(&mut game, A_SIXTIETH, 250);

        let metres = walking(&game).on_a_rope().expect("a rope").metres;
        let line = entity(&game, "line");

        game.world.get_mut::<Cable>(line).expect("a cable").parted = Some((metres * share) as f32);
        plays_until(&mut game, A_SIXTIETH, 254);

        assert_eq!(
            walking(&game).on_a_rope().is_some(),
            holds,
            "{solved} {share}"
        );
        assert!(holds || walking(&game).does() == Doing::InTheAir);

        plays_until(&mut game, A_SIXTIETH, 400);
        has_no_faults(&game);
    }
}

#[test]
fn a_rope_that_is_gone_lets_one_fall() {
    let (mut game, _) = climbed(A_ROPE, true, CLIMBS);

    plays_until(&mut game, A_SIXTIETH, 250);

    let line = entity(&game, "line");

    game.world.despawn(line);
    plays_until(&mut game, A_SIXTIETH, 400);

    assert_eq!(walking(&game).on_a_rope(), None);
    assert!(stands(&game, "someone").y < 0.1);

    has_no_faults(&game);
}

#[test]
fn a_loose_body_a_rope_hangs_from_is_pulled_down_by_who_climbs_it() {
    let falls = |script: &str| {
        let (mut game, _) = climbed(HANGS_FROM_A_CRATE, false, script);

        plays_until(&mut game, A_SIXTIETH, 60);

        let load = entity(&game, "load");

        (
            game.world.get::<Moving>(load).copied().unwrap_or_default(),
            walking(&game).on_a_rope().is_some(),
        )
    };

    let (pulled, holds) = falls(COMES_AND_HOLDS_STILL);
    let (left, passes) = falls("");

    assert!(holds && !passes);
    assert!(pulled.velocity.y < -0.3, "{pulled:?}");
    assert!(left.velocity.length() < 1e-3, "{left:?}");
}

#[test]
fn a_rope_of_a_scene_seen_from_the_side_is_climbed_in_its_plane_and_one_seen_from_above_is_not() {
    let flat = |falls: bool| {
        let text = A_ROPE
            .replace(
                "[entities.floor]",
                &format!("[flat]\nfalls = {falls}\n\n[entities.floor]"),
            )
            .replace("[0.0, 6.0, 0.0]", "[0.0, 6.0, -30.0]");
        let (mut game, _) = climbed(&text, true, CLIMBS);

        plays_until(&mut game, A_SIXTIETH, 500);

        game
    };

    let game = flat(true);
    let on = walking(&game).on_a_rope().expect("a rope");
    let feet = stands(&game, "someone");

    let hands = hands_on_a_rope(&Walker::default(), feet, on.into, true);
    let way = shown(&game, "line", 0);

    assert!(way.iter().all(|at| at.z.abs() < 1e-6));
    assert!(
        away_from(&way, hands.with_z(0.0)) < 1e-3,
        "{}",
        away_from(&way, hands)
    );

    let game = flat(false);

    assert!(game.world.resource::<Dangles>().0.is_empty());
    assert_eq!(walking(&game).on_a_rope(), None);
}

#[test]
fn a_cable_nobody_may_climb_or_that_is_held_at_both_ends_is_never_taken() {
    let (game, _) = begun(super::ROPES);

    assert!(game.world.resource::<Dangles>().0.is_empty());

    for (from, to) in [
        ("is_climbed = true", "is_climbed = false"),
        ("is_climbed = true", "is_climbed = true, to = \"floor\""),
    ] {
        let (mut game, _) = climbed(&A_ROPE.replace(from, to), false, CLIMBS);

        plays_until(&mut game, A_SIXTIETH, 200);

        let someone: Entity = entity(&game, "someone");

        assert!(game.world.resource::<Dangles>().0.is_empty());
        assert_eq!(walking(&game).on_a_rope(), None);
        assert!(
            game.world
                .get::<Place>(someone)
                .is_some_and(|place| place.at[0] > 0.5)
        );
    }
}

#[test]
fn the_sample_swinger_climbs_the_rope_and_goes_over_the_gap_both_ways() {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("scripts/swings.rhai", &sample("scripts/swings.rhai"))
        .expect("a script");

    let mut scene = Scene::read(&sample("climbs.toml"), game.registry()).expect("a scene");
    let kept = [
        "near-ledge",
        "far-ledge",
        "post-1",
        "post-2",
        "beam",
        "rope",
        "swinger",
    ];

    scene
        .entities
        .retain(|id, _| kept.contains(&id.as_str()) || id.as_str() == "ground");

    let ground = scene
        .entities
        .get_mut(&Id::new("ground").expect("an id"))
        .expect("the ground");

    *ground = Written::default()
        .with(&Place {
            at: [0.0, -0.5, 0.0],
            ..Place::default()
        })
        .with(&Solid {
            size: [80.0, 1.0, 80.0],
            ..Solid::default()
        });

    game.begin(&scene).expect("it begins");

    let mut has_climbed = false;
    let mut landed = Vec::new();

    while game.world.resource::<Clock>().steps < 60 * 100 {
        game.advance(A_SIXTIETH);

        let at = stands(&game, "swinger");
        let does = game
            .world
            .get::<Walking>(entity(&game, "swinger"))
            .expect("it walks")
            .does();

        has_climbed |= does == Doing::Climbing && (at.x - 20.0).abs() < 0.6 && at.y > 2.0;

        let side = at.x > 20.0;

        if does == Doing::OnFoot && at.y > 2.3 && landed.last() != Some(&side) {
            landed.push(side);
        }

        if has_climbed && landed.len() >= 4 {
            break;
        }
    }

    has_no_faults(&game);

    assert!(has_climbed);
    assert!(landed.len() >= 4, "{landed:?}");
}

#[test]
fn a_figure_is_told_a_rope_from_a_ladder_and_how_fast_it_goes_along_it() {
    let (mut game, _) = climbed(A_ROPE, false, CLIMBS);
    let someone = entity(&game, "someone");

    let told = |game: &Game| how_it_walks(&game.world, someone).expect("it walks");

    assert!(!told(&game).on_a_rope);

    plays_until(&mut game, A_SIXTIETH, 200);

    let climbs = told(&game);

    assert!(climbs.on_a_rope && climbs.climbing);
    assert!((climbs.up - 0.75).abs() < 0.01, "{}", climbs.up);

    plays_until(&mut game, A_SIXTIETH, 700);

    let swings = told(&game);

    assert!(swings.on_a_rope && swings.climbing);
    assert_eq!(swings.up, 0.0);
}

const SOMEONE_PLAYED: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.line]
place.at = [0.0, 8.0, -1.0]
cable = { length = 7.0, is_climbed = true }

[entities.someone]
place.at = [0.0, 0.02, 0.0]
walker = {}
person = { is_played = true, crouch_stays = true }

[entities.eyes]
parent = "someone"
place = { at = [0.0, 1.6, 0.0], pitch = 60.0 }
view = {}
"#;

#[test]
fn who_plays_climbs_where_they_look_and_down_by_crouching_which_does_not_stay() {
    let mut game = begun(SOMEONE_PLAYED).0;

    let metres = |game: &Game| walking(game).on_a_rope().map(|on| on.metres);

    presses(&mut game, Key::KeyW, Press::Pressed);
    plays_until(&mut game, A_SIXTIETH, 90);

    let taken = metres(&game).expect("a rope");

    plays_until(&mut game, A_SIXTIETH, 190);

    let higher = metres(&game).expect("a rope");

    presses(&mut game, Key::KeyW, Press::Released);
    presses(&mut game, Key::KeyC, Press::Pressed);
    plays_until(&mut game, A_SIXTIETH, 230);

    let lower = metres(&game).expect("a rope");
    let someone = entity(&game, "someone");

    assert!(higher < taken - 0.3, "{taken} {higher}");
    assert!(lower > higher + 0.3, "{higher} {lower}");
    assert!(
        !game
            .world
            .get::<Walker>(someone)
            .expect("a walker")
            .crouches
    );
}

#[test]
fn who_is_sent_somewhere_goes_past_a_rope_in_the_way() {
    let sent = "fn begins() { go_to(me, vec(4.0, 0.0, 0.0)); }";
    let text = A_ROPE.replace("walker = {}", "walker = {}\nnavigates = {}");

    let (mut game, _) = climbed(&text, false, sent);

    let mut has_held = false;

    while stands(&game, "someone").x < 3.5 {
        game.advance(A_SIXTIETH);
        has_held |= walking(&game).on_a_rope().is_some();

        assert!(game.world.resource::<Clock>().steps < 60 * 30);
    }

    assert!(!has_held);
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_ropes_to_climb_cost_who_is_near_none_of_them() {
    let ropes = |ropes: usize, are_climbed: bool| -> String {
        (0..ropes)
            .map(|rope| {
                format!(
                    "[entities.rope-{rope}]\nplace.at = [{}.0, 6.0, 500.0]\ncable = {{ length = 5.0, is_climbed = {are_climbed} }}\n",
                    rope * 4
                )
            })
            .collect()
    };
    let walkers: String = (0..200)
        .map(|walker| {
            format!(
                "[entities.walker-{walker}]\nplace.at = [{}.0, 0.02, {}.0]\nwalker = {{}}\n",
                walker % 20 * 2,
                walker / 20 * 2
            )
        })
        .collect();

    for (how, ropes) in [
        ("no rope", String::new()),
        ("50 ropes nobody may climb", ropes(50, false)),
        ("50 ropes to climb, far away", ropes(50, true)),
        ("no rope again", String::new()),
    ] {
        let text = format!(
            "laurus = \"scene\"\nversion = 1\n[entities.floor]\nplace.at = [0.0, -0.5, 0.0]\nsolid.size = [2000.0, 1.0, 2000.0]\n{ropes}{walkers}"
        );
        let mut game = begun(&text).0;

        let mut costs: Vec<f64> = (0..1200)
            .map(|step| {
                let across = if step / 60 % 2 == 0 { 1.4 } else { -1.4 };
                let mut walkers = game.world.query::<&mut Walking>();

                for mut walking in walkers.iter_mut(&mut game.world) {
                    walking.wanted = Vec3::X * across;
                }

                let began = Instant::now();

                game.advance(STEP);
                began.elapsed().as_secs_f64() * 1e6
            })
            .skip(200)
            .collect();

        costs.sort_by(f64::total_cmp);
        println!("{how}: {:.1} us a step", costs[costs.len() / 2]);
    }
}
