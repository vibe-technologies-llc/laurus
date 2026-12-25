mod at_steps;

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use glam::Vec3;
use laurus_asset::Keys;
use laurus_physics::{Solid, Walker};
use laurus_scene::{Id, Known, Place, Scene, Standing};
use laurus_script::{Faults, Script, Scripts};

use super::{A_TENTH, FILE, advanced, clip, hand, is_near, playing, sliding, under, with_an_arm};
use crate::{
    game::Game,
    motion::{
        Gait, GoesOnAlone, Mark, Motion, Over, Posture, Rigs, State, Value, Way, graphed,
        parts::{FLAG, NUMBER, TRIGGER},
    },
};

const GRAPH: &str = "arm";

fn state(name: &str, plays: &str, loops: bool) -> State {
    State {
        of: GRAPH.to_owned(),
        name: name.to_owned(),
        plays: plays.to_owned(),
        loops,
        ..State::default()
    }
}

fn way(from: &str, to: &str, when: &str, over: f32) -> Way {
    Way {
        of: GRAPH.to_owned(),
        from: from.to_owned(),
        to: to.to_owned(),
        when: when.to_owned(),
        over,
        ..Way::default()
    }
}

fn value(name: &str, is: &str) -> Value {
    Value {
        name: name.to_owned(),
        is: is.to_owned(),
        ..Value::default()
    }
}

fn with_a_graph(over: f32) -> (Game, Entity, Entity) {
    let (mut game, arm, _) = with_an_arm(Motion {
        blends_over: 0.0,
        ..playing(GRAPH)
    });

    under(
        &mut game,
        arm,
        State {
            begins: true,
            ..state("rests", "out", true)
        },
    );
    under(&mut game, arm, state("rises", "up", false));
    under(&mut game, arm, way("rests", "rises", "lift", over));
    under(&mut game, arm, way("rests", "rises", "height > 2", over));
    under(
        &mut game,
        arm,
        Way {
            ended: true,
            ..way("rises", "rests", "", 0.0)
        },
    );
    under(&mut game, arm, value("height", NUMBER));

    let lift = under(&mut game, arm, value("lift", TRIGGER));

    (game, arm, lift)
}

fn motion_of(game: &Game, arm: Entity) -> Motion {
    game.world.get::<Motion>(arm).expect("a motion").clone()
}

fn posture_of(game: &Game, arm: Entity) -> &Posture {
    game.world.get::<Posture>(arm).expect("a posture")
}

#[test]
fn a_graph_goes_by_a_value_and_by_a_trigger_which_the_way_it_fires_takes_back() {
    let (mut game, arm, lift) = with_a_graph(0.0);

    advanced(&mut game, 5);

    assert_eq!(motion_of(&game, arm).state, "rests");
    assert!(is_near(hand(&game, arm), Vec3::X * 0.5));

    game.world.get_mut::<Value>(lift).expect("a value").set = true;
    advanced(&mut game, 1);

    assert_eq!(motion_of(&game, arm).state, "rises");
    assert!(!game.world.get::<Value>(lift).expect("a value").set);
    assert!(is_near(hand(&game, arm), Vec3::Y), "{}", hand(&game, arm));

    advanced(&mut game, 12);

    let back = hand(&game, arm);

    assert_eq!(motion_of(&game, arm).state, "rests");
    assert!(
        back.y.abs() < 1e-3 && (0.0..0.31).contains(&back.x),
        "{back}"
    );

    let height = game
        .world
        .query::<(Entity, &Value)>()
        .iter(&game.world)
        .find(|(_, value)| value.name == "height")
        .map(|(entity, _)| entity)
        .expect("a height");

    game.world.get_mut::<Value>(height).expect("a value").number = 1.5;
    advanced(&mut game, 1);

    assert_eq!(motion_of(&game, arm).state, "rests");

    game.world.get_mut::<Value>(height).expect("a value").number = 2.5;
    advanced(&mut game, 1);

    assert_eq!(motion_of(&game, arm).state, "rises");
}

#[test]
fn a_switch_eased_by_inertia_starts_where_the_pose_was_and_ends_on_the_new_one_exactly() {
    let (mut game, arm, lift) = with_a_graph(0.5);

    advanced(&mut game, 15);

    let before = hand(&game, arm);

    game.world.get_mut::<Value>(lift).expect("a value").set = true;
    game.advance(Duration::ZERO);

    let at_the_switch = hand(&game, arm);

    assert_eq!(motion_of(&game, arm).state, "rises");
    assert!(posture_of(&game, arm).is_eased());
    assert!(
        at_the_switch.distance(before) < 1e-5,
        "{before} {at_the_switch}"
    );

    let mut was = at_the_switch;

    for _ in 0..5 {
        advanced(&mut game, 1);

        let now = hand(&game, arm);

        assert!(now.distance(was) < 1.5, "{was} {now}");

        was = now;
    }

    assert!(!posture_of(&game, arm).is_eased());
    assert!(
        hand(&game, arm).distance(Vec3::Y * 5.0) < 1e-5,
        "{}",
        hand(&game, arm)
    );
}

#[test]
fn a_switch_eased_by_inertia_goes_on_as_fast_as_the_joints_went_at_any_frame_rate() {
    let metres_a_second_at = |rate: u32| -> f32 {
        let (mut game, arm, lift) = with_a_graph(0.5);
        let a_frame = Duration::from_secs(1) / rate;

        for (_, mut state) in game
            .world
            .query::<(Entity, &mut State)>()
            .iter_mut(&mut game.world)
        {
            if state.name == "rests" {
                state.pace = -1.0;
            }
        }

        for _ in 0..rate * 2 / 5 {
            game.advance(a_frame);
        }

        let before = hand(&game, arm).x;

        game.world.get_mut::<Value>(lift).expect("a value").set = true;

        let frames = rate / 30;

        for _ in 0..frames {
            game.advance(a_frame);
        }

        (before - hand(&game, arm).x) / (a_frame * frames).as_secs_f32()
    };

    for rate in [30, 60, 144] {
        let goes = metres_a_second_at(rate);

        assert!((0.95..1.6).contains(&goes), "{goes} at {rate}");
    }
}

#[test]
fn a_way_that_fades_blends_both_clips_over_its_time() {
    let (mut game, arm, lift) = with_a_graph(0.4);

    for (_, mut way) in game
        .world
        .query::<(Entity, &mut Way)>()
        .iter_mut(&mut game.world)
    {
        way.fades = true;
    }

    advanced(&mut game, 20);
    game.world.get_mut::<Value>(lift).expect("a value").set = true;
    advanced(&mut game, 2);

    let halfway = hand(&game, arm);

    assert!(!posture_of(&game, arm).is_eased());
    assert!(is_near(halfway, Vec3::new(1.1, 1.0, 0.0)), "{halfway}");
}

#[test]
fn a_graph_held_still_goes_on_alone_where_it_is_asked_and_says_how_far_its_switch_has_eased() {
    let (mut game, arm, lift) = with_a_graph(0.5);

    game.stand();
    game.world.get_mut::<Value>(lift).expect("a value").set = true;
    game.stand();

    let held = posture_of(&game, arm).state().map(str::to_owned);

    *game.world.resource_mut::<GoesOnAlone>() = GoesOnAlone {
        of: Some(arm),
        passed: A_TENTH,
    };
    game.stand();

    let graphed = graphed(&game.world, arm).expect("a graph");
    let (way, share) = graphed.switching.expect("a switch");

    assert_eq!(held.as_deref(), Some("rests"));
    assert_eq!(graphed.state, "rises");
    assert_eq!((way.from.as_str(), way.to.as_str()), ("rests", "rises"));
    assert!((share - 0.2).abs() < 1e-4, "{share}");
    assert!(!game.world.get::<Value>(lift).expect("a value").set);
    assert_eq!(graphed.point, None);
    assert_eq!(
        graphed
            .values
            .iter()
            .map(|value| value.name.as_str())
            .collect::<Vec<_>>(),
        ["height", "lift"]
    );

    for _ in 0..5 {
        game.stand();
    }

    assert!(graphed_switching_is_over(&game, arm));
}

fn graphed_switching_is_over(game: &Game, arm: Entity) -> bool {
    graphed(&game.world, arm).is_some_and(|graphed| graphed.switching.is_none())
}

fn phase(seconds: f32, marks: [f32; 2], lasts: f32) -> f32 {
    let [left, right] = marks;
    let since = (seconds - left).rem_euclid(lasts);

    let first = (right - left).rem_euclid(lasts);

    if since < first {
        since / first
    } else {
        1.0 + (since - first) / (lasts - first)
    }
}

#[test]
fn a_walk_and_a_run_blended_keep_their_feet_in_step_by_their_marks() {
    let (mut game, arm, _) = with_an_arm(Motion {
        blends_over: 0.0,
        along: 1.0,
        ..playing("goes")
    });
    let marks = [("out", [1.0, 3.0], 4.0), ("up", [0.6, 0.7], 1.0)];

    for (clip, x) in [("out", 0.0), ("up", 2.0)] {
        under(
            &mut game,
            arm,
            Gait {
                of: "goes".to_owned(),
                clip: clip.to_owned(),
                x,
                ..Gait::default()
            },
        );
    }

    for (clip, [left, right], _) in marks {
        for (seconds, tells) in [(left, "left"), (right, "right")] {
            under(
                &mut game,
                arm,
                Mark {
                    clip: clip.to_owned(),
                    seconds,
                    tells: tells.to_owned(),
                    ..Mark::default()
                },
            );
        }
    }

    for frame in 0..80 {
        game.advance(Duration::from_millis(17 + frame % 7));

        let playing = posture_of(&game, arm).playing();
        let phases: Vec<f32> = playing
            .iter()
            .zip(marks)
            .map(|(playing, (_, marks, lasts))| phase(playing.seconds, marks, lasts))
            .collect();
        let apart = (phases[0] - phases[1]).abs();

        assert_eq!(playing.len(), 2);
        assert!(
            apart < 1e-3 || (apart - 2.0).abs() < 1e-3,
            "{frame}: {phases:?}"
        );
    }
}

#[test]
fn a_layer_that_adds_takes_what_its_clip_changes_from_a_pose_it_names() {
    let (mut game, arm, _) = with_an_arm(Motion {
        plays: false,
        seconds: 0.5,
        ..playing("up")
    });
    let mut rig = sliding();

    rig.clips.push(clip("lifted", 1.0, Vec3::Y * 2.0));
    rig.clips[2].tracks[0].keys = Keys::Places(vec![[0.0, 2.0, 0.0]; 2]);
    game.world
        .resource_mut::<Rigs>()
        .keep(FILE, &mut Arc::new(rig));

    let over = under(
        &mut game,
        arm,
        (
            Over {
                adds: true,
                from: "lifted".to_owned(),
                ..Over::default()
            },
            Motion {
                plays: false,
                seconds: 1.0,
                ..playing("out")
            },
        ),
    );

    advanced(&mut game, 1);

    assert!(
        is_near(hand(&game, arm), Vec3::new(1.0, 3.0, 0.0)),
        "{}",
        hand(&game, arm)
    );

    game.world.get_mut::<Over>(over).expect("a layer").from = String::new();
    advanced(&mut game, 1);

    assert!(
        is_near(hand(&game, arm), Vec3::new(1.0, 5.0, 0.0)),
        "{}",
        hand(&game, arm)
    );
}

#[test]
fn a_layer_over_a_model_plays_a_graph_of_its_own_by_the_values_of_the_model() {
    let (mut game, arm, lift) = with_a_graph(0.0);

    *game.world.get_mut::<Motion>(arm).expect("a motion") = playing("out");

    let over = under(
        &mut game,
        arm,
        (
            Over::default(),
            Motion {
                blends_over: 0.0,
                ..playing(GRAPH)
            },
        ),
    );

    advanced(&mut game, 3);

    assert_eq!(motion_of(&game, over).state, "rests");

    game.world.get_mut::<Value>(lift).expect("a value").set = true;
    advanced(&mut game, 2);

    assert_eq!(motion_of(&game, over).state, "rises");
    assert!(
        is_near(hand(&game, arm), Vec3::Y * 2.0),
        "{}",
        hand(&game, arm)
    );
}

#[test]
fn a_clip_a_script_plays_over_a_graph_fades_in_and_out_and_leaves_it_as_it_was() {
    let (mut game, arm, _) = with_a_graph(0.0);

    game.world
        .resource_mut::<Scripts>()
        .read("wave.rhai", "fn begins() { play_over(me, \"up\"); }")
        .expect("a script");
    game.world.entity_mut(arm).insert(Script {
        file: "wave.rhai".to_owned(),
        ..Script::default()
    });

    let played_over = |game: &mut Game| {
        game.world
            .query::<(&Over, &ChildOf)>()
            .iter(&game.world)
            .filter(|(over, above)| over.leaves && above.parent() == arm)
            .count()
    };

    advanced(&mut game, 1);

    let faults = &game.world.resource::<Faults>().0;
    let fading_in = hand(&game, arm);

    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(played_over(&mut game), 1);
    assert!(fading_in.y > 0.0 && fading_in.y < 1.0, "{fading_in}");

    advanced(&mut game, 4);

    assert!(
        is_near(hand(&game, arm), Vec3::Y * 5.0),
        "{}",
        hand(&game, arm)
    );

    advanced(&mut game, 6);

    assert_eq!(played_over(&mut game), 0);
    assert_eq!(motion_of(&game, arm).state, "rests");
    assert!(
        is_near(hand(&game, arm), Vec3::X * 1.1),
        "{}",
        hand(&game, arm)
    );
}

const AN_OLDER_SCENE: &str = r#"laurus = "scene"
version = 1

[entities.arm]
model.file = "arm.glb"
motion = { clip = "goes", blends_over = 0.0 }

[entities.walks]
parent = "arm"
gait = { of = "goes", clip = "out" }

[entities.runs]
parent = "arm"
gait = { of = "goes", clip = "up", along = 2.0 }
"#;

#[test]
fn a_scene_written_with_gaits_by_speed_is_read_and_played_as_it_was() {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep(FILE, &mut Arc::new(sliding()));

    let scene = Scene::read(AN_OLDER_SCENE, game.registry()).expect("an older scene");
    let runs = scene.entities[&Id::new("runs").expect("an id")]
        .part::<Gait>()
        .expect("a gait");
    let written = scene.written(game.registry());

    assert_eq!(runs.x, 2.0);
    assert!(
        written.contains("gait = 2") && written.contains("x = 2.0"),
        "{written}"
    );

    game.begin(&scene).expect("it begins");

    let arm = game
        .world
        .resource::<Known>()
        .entity(&Id::new("arm").expect("an id"))
        .expect("an arm");

    game.world
        .entity_mut(arm)
        .insert((Place::default(), Standing::default()));
    advanced(&mut game, 20);

    assert!(
        is_near(hand(&game, arm), Vec3::X * 2.0),
        "{}",
        hand(&game, arm)
    );

    game.world.get_mut::<Motion>(arm).expect("a motion").along = 1.0;
    game.advance(Duration::ZERO);

    let seconds = game.world.get::<Motion>(arm).expect("a motion").seconds;

    assert!(
        is_near(hand(&game, arm), Vec3::new(1.0, 2.5, 0.0)),
        "{}",
        hand(&game, arm)
    );
    assert!((seconds - 1.25).abs() < 1e-5, "{seconds}");
}

const LIFTS_AGAIN: &str = "let lifted = 0; fn each_frame(seconds) { if seconds_since_the_start() > 0.5 * (lifted + 1) && lifted < 3 { lifted += 1; trigger(me, \"lift\"); } }";

fn lifted_by_a_script() -> (Game, Entity) {
    let (mut game, arm, _) = with_a_graph(0.3);

    game.world
        .resource_mut::<Scripts>()
        .read("lift.rhai", LIFTS_AGAIN)
        .expect("a script");
    game.world.entity_mut(arm).insert(Script {
        file: "lift.rhai".to_owned(),
        ..Script::default()
    });

    (game, arm)
}

#[test]
fn a_graph_played_again_from_its_tape_goes_the_same_way() {
    let (mut game, arm) = lifted_by_a_script();
    let (mut again, again_arm) = lifted_by_a_script();

    game.record();

    for frame in 0..300_u64 {
        game.advance(Duration::from_micros(4_000 + frame * 7_919 % 29_000));
    }

    for taped in &game.recorded() {
        again.replay(taped);
    }

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(motion_of(&game, arm).state, "rests");
    assert_eq!(motion_of(&again, again_arm), motion_of(&game, arm));
    assert_eq!(hand(&again, again_arm), hand(&game, arm));
    assert_eq!(
        posture_of(&again, again_arm).playing(),
        posture_of(&game, arm).playing()
    );
}

#[test]
fn a_graph_ends_where_it_would_whatever_the_frame_rate() {
    let after_two_seconds = |frames: u32| {
        let (mut game, arm, lift) = with_a_graph(0.3);

        game.world.get_mut::<Value>(lift).expect("a value").set = true;

        for _ in 0..frames * 2 {
            game.advance(Duration::from_secs(1) / frames);
        }

        (motion_of(&game, arm), hand(&game, arm))
    };

    let (slowly, slow_hand) = after_two_seconds(30);
    let (quickly, quick_hand) = after_two_seconds(144);

    assert_eq!(slowly.state, "rests");
    assert_eq!(slowly.state, quickly.state);
    assert!((slowly.seconds - 1.0).abs() < 1e-3, "{slowly:?}");
    assert!(
        (slowly.seconds - quickly.seconds).abs() < 1e-3,
        "{slowly:?} {quickly:?}"
    );
    assert!(
        slow_hand.distance(quick_hand) < 1e-2,
        "{slow_hand} {quick_hand}"
    );
}

#[test]
fn a_walker_steers_a_graph_by_how_fast_it_goes_and_whether_it_stands() {
    let (mut game, arm, _) = with_an_arm(Motion {
        carries: "hand".to_owned(),
        blends_over: 0.0,
        ..playing(GRAPH)
    });

    game.world.spawn((
        Solid {
            size: [100.0, 1.0, 100.0],
            ..Solid::default()
        },
        Place {
            at: [0.0, -0.5, 0.0],
            ..Place::default()
        },
    ));
    game.world.entity_mut(arm).insert(Walker::default());
    under(
        &mut game,
        arm,
        State {
            begins: true,
            ..state("goes", "out", true)
        },
    );
    under(&mut game, arm, state("rises", "up", true));
    under(
        &mut game,
        arm,
        way(
            "goes",
            "rises",
            "going_across > 0.5 and on_the_ground and not swimming",
            0.0,
        ),
    );
    under(&mut game, arm, value("swimming", FLAG));

    advanced(&mut game, 1);

    assert_eq!(motion_of(&game, arm).state, "goes");

    advanced(&mut game, 10);

    assert_eq!(motion_of(&game, arm).state, "rises");
}

const FIGURES: usize = 1_000;
const FRAMES_MEASURED: u32 = 120;

fn a_crowd(by_a_graph: bool) -> String {
    let mut scene = String::from("laurus = \"scene\"\nversion = 1\n");

    for figure in 0..FIGURES {
        let name = format!("figure-{figure}");
        let at = format!("[{}.0, 0.0, {}.0]", figure % 40, figure / 40);

        if !by_a_graph {
            scene.push_str(&format!(
                "\n[entities.{name}]\nmodel.file = \"figure.glb\"\nplace.at = {at}\nmotion.clip = \"walk\"\n"
            ));

            continue;
        }

        let below = [
            "state = { of = \"body\", name = \"stands\", plays = \"stand\", begins = true }",
            "state = { of = \"body\", name = \"goes\", plays = \"goes\" }",
            "gait = { of = \"goes\", clip = \"stand\" }",
            "gait = { of = \"goes\", clip = \"walk\", x = 1.0 }",
            "gait = { of = \"goes\", clip = \"turn\", y = 1.0 }",
            "space = { name = \"goes\", x = \"speed\", y = \"turning\" }",
            "way = { of = \"body\", from = \"stands\", to = \"goes\", when = \"speed > 0.5\", over = 0.3 }",
            "way = { of = \"body\", from = \"goes\", to = \"stands\", when = \"speed < 0.2\", over = 0.3 }",
            "value = { name = \"speed\" }",
            "value = { name = \"turning\", number = 0.3 }",
            "mark = { clip = \"walk\", seconds = 0.1, tells = \"left\" }",
            "mark = { clip = \"walk\", seconds = 0.6, tells = \"right\" }",
        ];

        scene.push_str(&format!(
            "\n[entities.{name}]\nmodel.file = \"figure.glb\"\nplace.at = {at}\nmotion.clip = \"body\"\n"
        ));

        for (part, said) in below.iter().enumerate() {
            scene.push_str(&format!(
                "\n[entities.{name}-{part}]\nparent = \"{name}\"\n{said}\n"
            ));
        }
    }

    scene
}

fn a_frame_of(by_a_graph: bool) -> Duration {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep("figure.glb", &mut super::treading::figure());

    let scene = Scene::read(&a_crowd(by_a_graph), game.registry()).expect("a crowd");

    game.begin(&scene).expect("it begins");

    let speeds: Vec<Entity> = game
        .world
        .query::<(Entity, &Value)>()
        .iter(&game.world)
        .filter(|(_, value)| value.name == "speed")
        .map(|(entity, _)| entity)
        .collect();
    let mut took = Duration::ZERO;

    for frame in 0..FRAMES_MEASURED {
        for (at, speed) in speeds.iter().enumerate() {
            if (at + frame as usize).is_multiple_of(150)
                && let Some(mut value) = game.world.get_mut::<Value>(*speed)
            {
                value.number = if value.number > 0.5 { 0.0 } else { 0.8 };
            }
        }

        let begun = Instant::now();

        game.advance(Duration::from_nanos(1_000_000_000 / 60));
        took += begun.elapsed();
    }

    let postures: Vec<String> = game
        .world
        .query::<&Posture>()
        .iter(&game.world)
        .map(|posture| posture.state().unwrap_or_default().to_owned())
        .collect();

    assert_eq!(postures.len(), FIGURES);
    assert_eq!(
        postures.iter().any(|state| state == "goes"),
        by_a_graph,
        "{postures:?}"
    );

    took / FRAMES_MEASURED
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_crowd_with_a_graph_each_costs() {
    let plainly = a_frame_of(false);
    let by_graphs = a_frame_of(true);

    println!(
        "{FIGURES} figures: {plainly:?} a frame each playing a clip, {by_graphs:?} each playing a graph"
    );
}
