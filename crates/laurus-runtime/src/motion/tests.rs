mod graphs;
pub(crate) mod landing;
mod matching;
mod midstride;
mod midway;
mod shaping;
mod treading;

use std::{
    f32::consts::{FRAC_PI_2, TAU},
    sync::Arc,
    time::Duration,
};

use bevy_ecs::{bundle::Bundle, entity::Entity, hierarchy::ChildOf};
use glam::{Affine3A, DVec3, Quat, Vec3};
use laurus_asset::{Between, Clip, Joint, Keys, Morphing, Rig, Skin, Track, Weighing, rows_of};
use laurus_physics::{Solid, Walker};
use laurus_scene::{Clock, Id, Model, Place, Scene, Standing};
use laurus_script::{Faults, Script, Scripts};

use super::{
    Gait, Gaze, Grip, HeldAt, HeldClip, Mark, Motion, Over, Posture, Reach, Rigs, posture::Passage,
};
use crate::game::Game;

const A_TENTH: Duration = Duration::from_millis(100);
const FILE: &str = "arm.glb";

fn clip(name: &str, seconds: f32, ends_at: Vec3) -> Clip {
    Clip {
        name: name.to_owned(),
        seconds,
        tracks: vec![Track {
            joint: 0,
            between: Between::Straight,
            seconds: vec![0.0, seconds],
            keys: Keys::Places(vec![[0.0; 3], ends_at.to_array()]),
        }],
        weighings: Vec::new(),
        turnings: Vec::new(),
        swappings: Vec::new(),
    }
}

fn weighing(morph: u32, from: f32, to: f32, over: f32) -> Weighing {
    Weighing {
        morph,
        between: Between::Straight,
        seconds: vec![0.0, over],
        keys: vec![from, to],
    }
}

fn morphing(name: &str, at_rest: f32) -> Morphing {
    Morphing {
        name: name.to_owned(),
        at_rest,
        joint: 0,
    }
}

fn sliding() -> Rig {
    let rows = rows_of(&Affine3A::IDENTITY);

    Rig {
        joints: vec![Joint {
            name: "hand".to_owned(),
            under: None,
            rows,
        }],
        skins: vec![Skin {
            joints: vec![0],
            into_the_joints: vec![rows],
        }],
        clips: vec![
            Clip {
                weighings: vec![weighing(0, 0.0, 1.0, 4.0)],
                ..clip("out", 4.0, Vec3::X * 4.0)
            },
            Clip {
                weighings: vec![weighing(0, 1.0, 0.0, 1.0)],
                ..clip("up", 1.0, Vec3::Y * 10.0)
            },
        ],
        morphs: vec![morphing("smile", 0.0), morphing("frown", 0.25)],
        dials: Vec::new(),
        skulls: Vec::new(),
        pieces: Vec::new(),
    }
}

fn with_an_arm(motion: Motion) -> (Game, Entity, Entity) {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep(FILE, &mut Arc::new(sliding()));
    game.begin(&Scene::default()).expect("it begins");

    let arm = game
        .world
        .spawn((
            Model {
                file: FILE.to_owned(),
                ..Model::default()
            },
            Place {
                at: [10.0, 0.0, 0.0],
                ..Place::default()
            },
            Standing::default(),
            motion,
        ))
        .id();
    let held = game
        .world
        .spawn((
            Grip {
                joint: "hand".to_owned(),
            },
            Place::default(),
            Standing::default(),
            ChildOf(arm),
        ))
        .id();

    (game, arm, held)
}

fn playing(clip: &str) -> Motion {
    Motion {
        clip: clip.to_owned(),
        ..Motion::default()
    }
}

fn advanced(game: &mut Game, frames: usize) {
    for _ in 0..frames {
        game.advance(A_TENTH);
    }
}

fn hand(game: &Game, arm: Entity) -> Vec3 {
    game.world
        .get::<Posture>(arm)
        .and_then(|posture| posture.joint(0))
        .expect("a hand")
        .translation
        .into()
}

fn weights(game: &Game, arm: Entity) -> [f32; 2] {
    game.world
        .get::<Posture>(arm)
        .and_then(|posture| posture.weights().try_into().ok())
        .expect("a weight for each morph")
}

fn is_near(found: Vec3, wanted: Vec3) -> bool {
    found.distance(wanted) < 1e-3
}

#[test]
fn a_clip_goes_round_and_what_grips_a_joint_goes_with_it() {
    let (mut game, arm, held) = with_an_arm(playing("out"));

    advanced(&mut game, 15);

    let there = hand(&game, arm);
    let stands = game.world.get::<Standing>(held).expect("it stands").at;

    assert!(is_near(there, Vec3::X * 1.5), "{there}");
    assert!(
        is_near(stands.as_vec3(), Vec3::X * 11.5),
        "{stands} is not where the hand is"
    );

    advanced(&mut game, 30);

    let round = hand(&game, arm);

    assert!(is_near(round, Vec3::X * 0.5), "{round}");
}

#[test]
fn a_loop_shows_its_first_pose_at_its_very_end_and_its_last_one_backwards_at_any_frame_rate() {
    for (pace, wanted) in [(1.0, 0.0), (-1.0, 1.0)] {
        for (lasts, clip, rounds) in [(1, "up", 3), (4, "out", 2), (12, "far", 1)] {
            for frames_a_second in [30, 60, 75, 144] {
                let mut rig = sliding();

                rig.clips
                    .push(self::clip("far", 12.0, Vec3::new(0.0, 0.0, 12.0)));

                let ends_at = rig.clips[rig.clip_named(clip).expect("a clip")]
                    .tracks
                    .first()
                    .and_then(|track| match &track.keys {
                        Keys::Places(places) => places.last().copied(),
                        _ => None,
                    })
                    .expect("where it ends");
                let (mut game, arm, _) = with_an_arm(Motion {
                    pace,
                    seconds: if pace < 0.0 { lasts as f32 } else { 0.0 },
                    ..playing(clip)
                });

                game.world
                    .resource_mut::<Rigs>()
                    .keep(FILE, &mut Arc::new(rig));
                game.advance(Duration::ZERO);

                for round in 1..=rounds {
                    for _ in 0..lasts * frames_a_second {
                        game.advance(Duration::from_secs(1) / frames_a_second);
                    }

                    let found = hand(&game, arm);

                    assert!(
                        is_near(found, Vec3::from(ends_at) * wanted),
                        "{clip} at {pace} and {frames_a_second} after {round}: {found}"
                    );
                }
            }
        }
    }
}

#[test]
fn a_clip_played_once_stops_at_its_end_and_one_played_backwards_at_its_beginning() {
    let (mut game, arm, _) = with_an_arm(Motion {
        loops: false,
        pace: 2.0,
        ..playing("up")
    });

    advanced(&mut game, 8);

    let ended = game.world.get::<Motion>(arm).expect("a motion").clone();

    assert!(!ended.plays);
    assert!(is_near(hand(&game, arm), Vec3::Y * 10.0));

    *game.world.get_mut::<Motion>(arm).expect("a motion") = Motion {
        pace: -2.0,
        plays: true,
        ..ended
    };
    advanced(&mut game, 8);

    assert!(!game.world.get::<Motion>(arm).expect("a motion").plays);
    assert!(is_near(hand(&game, arm), Vec3::ZERO));
}

#[test]
fn a_clip_that_takes_over_starts_at_its_beginning_and_is_blended_in() {
    let (mut game, arm, _) = with_an_arm(Motion {
        blends_over: 0.4,
        ..playing("out")
    });

    advanced(&mut game, 20);

    "up".clone_into(&mut game.world.get_mut::<Motion>(arm).expect("a motion").clip);

    advanced(&mut game, 2);

    let halfway = hand(&game, arm);

    advanced(&mut game, 2);

    let over = hand(&game, arm);

    assert!(is_near(halfway, Vec3::new(1.1, 1.0, 0.0)), "{halfway}");
    assert!(is_near(over, Vec3::Y * 4.0), "{over}");
}

#[test]
fn a_clip_a_step_asks_for_begins_with_that_step_and_is_blended_in_alike_at_any_frame_rate() {
    const STEP_IT_IS_ASKED_IN: u64 = 7;

    let asks = format!(
        "let steps = 0;\nfn each_step(seconds) {{ steps += 1; if steps == {STEP_IT_IS_ASKED_IN} {{ me.motion.clip = \"up\"; }} }}"
    );

    for frames_a_second in [20, 30, 60, 144] {
        let (mut game, arm, _) = with_an_arm(Motion {
            blends_over: 0.4,
            ..playing("out")
        });

        game.world
            .resource_mut::<Scripts>()
            .read("a.rhai", &asks)
            .expect("a script");
        game.world.entity_mut(arm).insert(Script {
            file: "a.rhai".to_owned(),
            ..Script::default()
        });

        game.advance(Duration::ZERO);

        for _ in 0..frames_a_second / 4 {
            game.advance(Duration::from_secs(1) / frames_a_second);
        }

        let clock = game.world.resource::<Clock>();
        let shown_at = clock.steps as f32 + clock.share_of_a_step;
        let since = (shown_at - STEP_IT_IS_ASKED_IN as f32) / 60.0;

        let plays = game.world.get::<Motion>(arm).expect("a motion").seconds;
        let share = since / 0.4;
        let blended = Vec3::new(shown_at / 60.0 * (1.0 - share), since * 10.0 * share, 0.0);
        let found = hand(&game, arm);

        assert!(
            (plays - since).abs() < 1e-4,
            "{frames_a_second} {plays} {since}"
        );
        assert!(
            is_near(found, blended),
            "{frames_a_second} {found} {blended}"
        );
    }
}

#[test]
fn a_mark_is_come_by_once_each_time_round_whichever_way_a_clip_is_played() {
    let passage = |from: f32, by: f32, has_just_begun: bool| Passage {
        clip: String::new(),
        from,
        by,
        lasts: 1.0,
        loops: true,
        has_just_begun,
        over: 1.0,
        left: 0.0,
    };

    assert!(passage(0.4, 0.2, false).comes_by(0.5));
    assert!(passage(0.4, 0.1, false).comes_by(0.5));
    assert!(!passage(0.5, 0.1, false).comes_by(0.5));
    assert!(passage(0.9, 0.2, false).comes_by(0.05));
    assert!(!passage(0.9, 0.2, false).comes_by(0.5));
    assert!(passage(0.5, 1.0, false).comes_by(0.5));
    assert!(passage(0.6, -0.2, false).comes_by(0.5));
    assert!(passage(0.1, -0.2, false).comes_by(0.95));
    assert!(passage(0.0, 0.1, true).comes_by(0.0));
    assert!(!passage(0.0, 0.1, false).comes_by(0.0));
    assert!(!passage(0.5, 5.0, false).comes_by(2.0));
}

#[test]
fn a_script_is_told_of_the_marks_of_the_clip_that_plays() {
    let (mut game, arm, _) = with_an_arm(playing("up"));

    for (clip, seconds, tells) in [
        ("up", 0.45, "step"),
        ("out", 0.45, "never"),
        ("", 0.0, "go"),
    ] {
        game.world.spawn((
            Mark {
                clip: clip.to_owned(),
                seconds,
                tells: tells.to_owned(),
                ..Mark::default()
            },
            ChildOf(arm),
        ));
    }

    game.world
        .resource_mut::<Scripts>()
        .read(
            "a.rhai",
            "fn told(what, with_it) { me.place.at.y += if what == \"never\" { 9.0 } else { 1.0 }; }",
        )
        .expect("a script");
    game.world.entity_mut(arm).insert(Script {
        file: "a.rhai".to_owned(),
        ..Script::default()
    });

    advanced(&mut game, 17);

    let faults = &game.world.resource::<Faults>().0;
    let told = game.world.get::<Place>(arm).expect("a place").at[1];

    assert!(faults.is_empty(), "{faults:?}");
    assert!((told - 4.0).abs() < 1e-9, "{told}");
}

#[test]
fn a_mark_of_a_made_clip_tells_whose_model_it_moves_the_same_at_any_frame_rate() {
    let told_at = |frames_a_second: u32| {
        let (mut game, arm, _) = with_an_arm(playing("up"));

        for (clip, seconds, tells) in [("up", 0.45, "step"), ("out", 0.45, "never")] {
            let marks = [Mark {
                clip: clip.to_owned(),
                seconds,
                tells: tells.to_owned(),
                ..Mark::default()
            }];

            let mut rigs = game.world.resource_mut::<Rigs>();

            let held = rigs.marks_of(FILE).to_vec();

            rigs.marks(FILE, &[held, marks.to_vec()].concat());
        }

        game.world
            .resource_mut::<Scripts>()
            .read(
                "a.rhai",
                "fn told(what, with_it) { me.place.at.y += if what == \"never\" { 9.0 } else { 1.0 }; }",
            )
            .expect("a script");
        game.world.entity_mut(arm).insert(Script {
            file: "a.rhai".to_owned(),
            ..Script::default()
        });

        for _ in 0..frames_a_second * 2 {
            game.advance(Duration::from_secs(1) / frames_a_second);
        }

        game.world.get::<Place>(arm).expect("a place").at[1]
    };

    for frames_a_second in [10, 60, 144] {
        let told = told_at(frames_a_second);

        assert!((told - 2.0).abs() < 1e-9, "{frames_a_second} {told}");
    }
}

#[test]
fn a_clip_taken_up_at_a_moment_starts_there() {
    let (mut game, arm, _) = with_an_arm(Motion {
        seconds: 1.0,
        blends_over: 0.0,
        ..playing("out")
    });

    advanced(&mut game, 1);

    assert!(is_near(hand(&game, arm), Vec3::X * 1.1));

    {
        let mut motion = game.world.get_mut::<Motion>(arm).expect("a motion");

        "up".clone_into(&mut motion.clip);
        motion.seconds = 0.5;
    }

    advanced(&mut game, 1);

    assert!(is_near(hand(&game, arm), Vec3::Y * 6.0));
}

#[test]
fn a_game_that_is_only_looked_at_shows_the_moment_its_motions_are_written_at() {
    let (mut game, arm, held) = with_an_arm(Motion {
        seconds: 3.0,
        ..playing("out")
    });

    game.stand();
    game.stand();

    let stands = game.world.get::<Standing>(held).expect("it stands").at;

    assert!(is_near(hand(&game, arm), Vec3::X * 3.0));
    assert!(is_near(stands.as_vec3(), Vec3::X * 13.0));

    game.world.resource_mut::<HeldAt>().0 = Some(HeldClip {
        of: arm,
        clip: None,
        seconds: 1.0,
        alone: false,
    });
    game.stand();

    let written = game.world.get::<Motion>(arm).expect("a motion").seconds;

    assert!(is_near(hand(&game, arm), Vec3::X));
    assert_eq!(written, 3.0);

    game.world.entity_mut(arm).remove::<Motion>();
    game.stand();

    assert!(is_near(hand(&game, arm), Vec3::ZERO));
}

#[test]
fn another_clip_is_looked_at_and_so_is_a_layer_faded_in_as_far_as_it_is_by_then() {
    let (mut game, arm, _) = with_an_arm(playing("out"));

    let layer = under(
        &mut game,
        arm,
        (
            Over {
                fades_over: 0.5,
                ..Over::default()
            },
            Motion {
                loops: false,
                ..playing("up")
            },
        ),
    );
    let mut held = |of: Entity, clip: Option<&str>, seconds: f32| {
        game.world.resource_mut::<HeldAt>().0 = Some(HeldClip {
            of,
            clip: clip.map(str::to_owned),
            seconds,
            alone: false,
        });
        game.stand();

        hand(&game, arm)
    };

    assert!(is_near(held(arm, Some("up"), 0.4), Vec3::Y * 4.0));
    assert!(is_near(held(layer, None, 0.25), Vec3::Y * 1.25));
    assert!(is_near(held(layer, None, 0.5), Vec3::Y * 5.0));
    assert!(is_near(held(layer, None, 0.75), Vec3::Y * 3.75));
    assert!(is_near(held(arm, None, 1.0), Vec3::X));
}

#[test]
fn a_clip_shown_alone_is_all_a_model_does_whatever_moves_it_or_nothing_does() {
    let (mut game, arm, _) = with_an_arm(playing("out"));

    under(
        &mut game,
        arm,
        (
            Over {
                adds: true,
                ..Over::default()
            },
            playing("up"),
        ),
    );
    game.world.resource_mut::<HeldAt>().0 = Some(HeldClip {
        of: arm,
        clip: Some("up".to_owned()),
        seconds: 0.4,
        alone: true,
    });
    game.stand();

    let over_its_own = hand(&game, arm);

    game.world.entity_mut(arm).remove::<Motion>();
    game.stand();

    let with_no_motion = hand(&game, arm);

    game.world.resource_mut::<HeldAt>().0 = None;
    game.world.entity_mut(arm).insert(playing("out"));
    advanced(&mut game, 5);

    assert!(is_near(over_its_own, Vec3::Y * 4.0), "{over_its_own}");
    assert!(is_near(with_no_motion, Vec3::Y * 4.0), "{with_no_motion}");
    assert!(hand(&game, arm).x > 0.1);
}

#[test]
fn a_script_asks_what_clips_there_are_and_plays_one() {
    let (mut game, arm, _) = with_an_arm(Motion {
        blends_over: 0.0,
        ..Motion::default()
    });

    game.world
        .resource_mut::<Scripts>()
        .read(
            "a.rhai",
            r#"
            fn each_frame(seconds) {
                let known = clips(me);

                if known == ["out", "up"] && lasts(me, "up") == 1.0 && lasts(me, "in") == () {
                    me.motion.clip = known[0];
                }
            }
            "#,
        )
        .expect("a script");
    game.world.entity_mut(arm).insert(Script {
        file: "a.rhai".to_owned(),
        ..Script::default()
    });

    advanced(&mut game, 5);

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(hand(&game, arm).x > 0.2, "{}", hand(&game, arm));
}

fn under(game: &mut Game, arm: Entity, parts: impl Bundle) -> Entity {
    game.world.spawn((parts, ChildOf(arm))).id()
}

fn place_of(game: &Game, entity: Entity) -> Vec3 {
    let at = game.world.get::<Place>(entity).expect("a place").at;

    DVec3::from(at).as_vec3()
}

#[test]
fn a_motion_laid_over_another_takes_its_share_and_ends_by_itself() {
    let (mut game, arm, _) = with_an_arm(playing("out"));

    let over = under(
        &mut game,
        arm,
        (
            Over {
                share: 0.5,
                ..Over::default()
            },
            Motion {
                loops: false,
                ..playing("up")
            },
        ),
    );

    advanced(&mut game, 5);

    assert!(is_near(hand(&game, arm), Vec3::new(0.25, 2.5, 0.0)));

    game.world.get_mut::<Over>(over).expect("a layer").adds = true;
    advanced(&mut game, 5);

    assert!(is_near(hand(&game, arm), Vec3::new(1.0, 5.0, 0.0)));
    assert!(!game.world.get::<Motion>(over).expect("a motion").plays);

    game.world.entity_mut(over).despawn();
    advanced(&mut game, 1);

    assert!(is_near(hand(&game, arm), Vec3::X * 1.1));
}

#[test]
fn gaits_of_other_lengths_keep_step_while_the_speed_changes() {
    let (mut game, arm, _) = with_an_arm(Motion {
        blends_over: 0.0,
        ..playing("goes")
    });

    for (clip, along) in [("out", 0.0), ("up", 2.0)] {
        under(
            &mut game,
            arm,
            Gait {
                of: "goes".to_owned(),
                clip: clip.to_owned(),
                x: along,
                ..Gait::default()
            },
        );
    }

    advanced(&mut game, 20);

    assert!(is_near(hand(&game, arm), Vec3::X * 2.0));

    game.world.get_mut::<Motion>(arm).expect("a motion").along = 1.0;
    game.advance(Duration::ZERO);

    let halfway = hand(&game, arm);
    let seconds = game.world.get::<Motion>(arm).expect("a motion").seconds;

    assert!(is_near(halfway, Vec3::new(1.0, 2.5, 0.0)), "{halfway}");
    assert!((seconds - 1.25).abs() < 1e-5, "{seconds}");

    advanced(&mut game, 5);

    assert!(is_near(hand(&game, arm), Vec3::new(1.4, 3.5, 0.0)));
}

#[test]
fn what_has_ended_goes_on_with_what_is_next() {
    let (mut game, arm, _) = with_an_arm(Motion {
        loops: false,
        next: "out".to_owned(),
        blends_over: 0.0,
        ..playing("up")
    });

    advanced(&mut game, 12);

    let motion = game.world.get::<Motion>(arm).expect("a motion").clone();

    assert_eq!(motion.clip, "out");
    assert_eq!(motion.next, "");
    assert!(motion.plays && motion.loops);
    assert!(is_near(hand(&game, arm), Vec3::X * 0.2));
}

#[test]
fn a_body_is_carried_as_far_as_its_clip_goes_round_after_round() {
    let (mut game, arm, held) = with_an_arm(Motion {
        carries: "hand".to_owned(),
        ..playing("out")
    });

    game.world.get_mut::<Place>(arm).expect("a place").bearing = 180.0;
    advanced(&mut game, 50);

    let gone = place_of(&game, arm) - Vec3::X * 10.0;
    let stands = game.world.get::<Standing>(held).expect("it stands").at;

    assert!(is_near(gone, Vec3::NEG_X * 5.0), "{gone}");
    assert!(is_near(hand(&game, arm), Vec3::ZERO));
    assert!(is_near(stands.as_vec3(), Vec3::X * 5.0));
}

fn turning(seconds: f32, quarters: u8) -> Clip {
    let keys = 0..=quarters;

    Clip {
        name: "round".to_owned(),
        seconds,
        tracks: vec![Track {
            joint: 0,
            between: Between::Straight,
            seconds: keys
                .clone()
                .map(|key| seconds * f32::from(key) / f32::from(quarters))
                .collect(),
            keys: Keys::Turns(
                keys.map(|key| Quat::from_rotation_y(f32::from(key) * FRAC_PI_2).to_array())
                    .collect(),
            ),
        }],
        weighings: Vec::new(),
        turnings: Vec::new(),
        swappings: Vec::new(),
    }
}

fn who_turns(quarters: u8, motion: Motion) -> (Game, Entity, Entity) {
    let (mut game, arm, held) = with_an_arm(Motion {
        carries: "hand".to_owned(),
        ..motion
    });
    let mut rig = sliding();

    rig.clips = vec![turning(1.0, quarters), clip("still", 1.0, Vec3::ZERO)];
    game.world
        .resource_mut::<Rigs>()
        .keep(FILE, &mut Arc::new(rig));

    (game, arm, held)
}

fn faces(game: &Game, entity: Entity) -> Vec3 {
    game.world
        .get::<Standing>(entity)
        .expect("it stands")
        .turned
        * Vec3::Z
}

#[test]
fn a_body_turns_as_far_as_its_clip_turns_it_however_the_frames_fall() {
    for (frames, each) in [(8, 125), (40, 25), (23, 43), (3, 330)] {
        let (mut game, arm, held) = who_turns(4, playing("round"));

        let mut before = Vec3::Z;
        let mut turned = 0.0_f32;

        for _ in 0..frames {
            game.advance(Duration::from_millis(each));

            let now = faces(&game, arm);

            turned += before.cross(now).y.atan2(before.dot(now)).rem_euclid(TAU);
            before = now;

            assert!(faces(&game, held).distance(now) < 1e-3);
        }

        let wanted = TAU * frames as f32 * Duration::from_millis(each.min(250)).as_secs_f32();

        assert!(
            (turned - wanted).abs() < 1e-3,
            "{frames}: {turned} {wanted}"
        );
    }
}

#[test]
fn a_turn_that_is_played_round_after_round_goes_on_from_where_the_last_one_ended() {
    let (mut game, arm, held) = who_turns(1, playing("round"));
    let mut backwards = who_turns(
        1,
        Motion {
            pace: -1.0,
            ..playing("round")
        },
    );

    game.world.get_mut::<Place>(arm).expect("a place").bearing = -180.0;
    advanced(&mut game, 35);
    advanced(&mut backwards.0, 35);

    let place = game.world.get::<Place>(arm).expect("a place").clone();
    let back = backwards
        .0
        .world
        .get::<Place>(backwards.1)
        .expect("a place");

    assert!((place.bearing + 135.0).abs() < 0.05, "{place:?}");
    assert!((back.bearing + 45.0).abs() < 0.05, "{back:?}");
    assert_eq!([place.pitch, place.roll], [0.0; 2]);
    assert!(faces(&game, held).distance(faces(&game, arm)) < 1e-3);
}

#[test]
fn a_turn_is_kept_where_another_clip_takes_over_halfway() {
    let (mut game, arm, held) = who_turns(1, playing("round"));

    advanced(&mut game, 5);

    let before = faces(&game, held);

    "still".clone_into(&mut game.world.get_mut::<Motion>(arm).expect("a motion").clip);

    let mut turned = before.angle_between(Vec3::Z).to_degrees();

    for _ in 0..10 {
        advanced(&mut game, 1);

        let now = faces(&game, held).angle_between(Vec3::Z).to_degrees();

        assert!((-1e-2..10.0).contains(&(now - turned)), "{turned} {now}");

        turned = now;
    }

    assert!((45.0..60.0).contains(&turned), "{turned}");
    assert!(faces(&game, held).distance(faces(&game, arm)) < 1e-3);
}

#[test]
fn a_walker_is_turned_smoothly_by_its_clip_and_stays_upright() {
    let (mut game, arm, _) = who_turns(1, playing("round"));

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

    let a_frame = Duration::from_micros(4_100);
    let mut before = faces(&game, arm);

    for _ in 0..500 {
        game.advance(a_frame);

        let now = faces(&game, arm);
        let turned = before.angle_between(now).to_degrees();

        assert!((turned - 90.0 * 0.0041).abs() < 0.05, "{turned}");

        before = now;
    }

    let place = game.world.get::<Place>(arm).expect("a place");

    assert_eq!([place.pitch, place.roll], [0.0; 2]);
}

#[test]
fn a_walker_walks_as_fast_as_its_clip_carries_it() {
    let (mut game, arm, _) = with_an_arm(Motion {
        carries: "hand".to_owned(),
        ..playing("out")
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
    advanced(&mut game, 30);

    let gone = place_of(&game, arm) - Vec3::X * 10.0;

    assert!((2.0..3.2).contains(&gone.x), "{gone}");
    assert!(gone.y.abs() < 0.05, "{gone}");
}

fn three_bones() -> Rig {
    let joint = |name: &str, under: Option<u32>, at: Vec3| Joint {
        name: name.to_owned(),
        under,
        rows: rows_of(&Affine3A::from_translation(at)),
    };

    Rig {
        joints: vec![
            joint("upper", None, Vec3::ZERO),
            joint("lower", Some(0), Vec3::new(1.0, 0.1, 0.0)),
            joint("hand", Some(1), Vec3::new(1.0, -0.1, 0.0)),
        ],
        ..sliding()
    }
}

#[test]
fn a_hand_reaches_for_what_is_named_and_a_head_looks_where_its_gaze_stands() {
    let (mut game, arm, _) = with_an_arm(Motion::default());

    game.world
        .resource_mut::<Rigs>()
        .keep(FILE, &mut Arc::new(three_bones()));
    game.world.spawn((
        Id::new("cup").expect("an id"),
        Place {
            at: [11.0, 1.0, 0.0],
            ..Place::default()
        },
    ));

    let reach = under(
        &mut game,
        arm,
        Reach {
            joint: "hand".to_owned(),
            at: "cup".to_owned(),
            ..Reach::default()
        },
    );

    advanced(&mut game, 1);

    let posture = |game: &Game, joint: u32| {
        *game
            .world
            .get::<Posture>(arm)
            .and_then(|posture| posture.joint(joint))
            .expect("a joint")
    };
    let reached = Vec3::from(posture(&game, 2).translation);

    assert!(is_near(reached, Vec3::new(1.0, 1.0, 0.0)), "{reached}");

    game.world.entity_mut(reach).despawn();

    let gaze = under(
        &mut game,
        arm,
        (
            Gaze {
                joint: "upper".to_owned(),
                ..Gaze::default()
            },
            Place {
                at: [0.0, 0.0, 5.0],
                ..Place::default()
            },
        ),
    );

    advanced(&mut game, 1);
    game.world.get_mut::<Place>(gaze).expect("a place").at = [5.0, 0.0, 0.0];
    advanced(&mut game, 1);

    let eased = posture(&game, 0).transform_vector3(Vec3::Z);

    advanced(&mut game, 30);

    let seen = posture(&game, 0).transform_vector3(Vec3::Z);

    assert!(eased.x > 0.1 && eased.x < 0.7, "{eased}");
    assert!(
        (seen.angle_between(Vec3::Z).to_degrees() - 70.0).abs() < 0.5,
        "{seen}"
    );
}

#[test]
fn clips_of_another_model_are_worn_once_it_is_here() {
    let (mut game, arm, _) = with_an_arm(Motion {
        clips_of: "moves.glb".to_owned(),
        ..playing("wave")
    });

    advanced(&mut game, 5);

    assert_eq!(
        game.world.get::<Motion>(arm).expect("a motion").seconds,
        0.0
    );

    let mut moves = sliding();

    moves.clips = vec![clip("wave", 1.0, Vec3::Z)];
    game.world
        .resource_mut::<Rigs>()
        .keep("moves.glb", &mut Arc::new(moves));
    advanced(&mut game, 5);

    assert!(
        is_near(hand(&game, arm), Vec3::Z * 0.5),
        "{}",
        hand(&game, arm)
    );
}

fn a_body() -> Rig {
    let joint = |name: &str, under: Option<u32>, at: Vec3| Joint {
        name: name.to_owned(),
        under,
        rows: rows_of(&Affine3A::from_translation(at)),
    };

    Rig {
        joints: vec![
            joint("chest", None, Vec3::ZERO),
            joint("head", Some(0), Vec3::Y * 0.5),
            joint("upper", Some(0), Vec3::new(0.3, 0.2, 0.0)),
            joint("lower", Some(2), Vec3::new(0.5, 0.05, 0.0)),
            joint("hand", Some(3), Vec3::new(0.5, -0.05, 0.0)),
        ],
        ..sliding()
    }
}

fn placed_at(game: &mut Game, arm: Entity, name: &str, at: [f64; 3]) -> Entity {
    under(
        game,
        arm,
        (
            Id::new(name).expect("an id"),
            Place {
                at,
                ..Place::default()
            },
        ),
    )
}

fn joint_of(game: &Game, arm: Entity, joint: u32) -> Affine3A {
    *game
        .world
        .get::<Posture>(arm)
        .and_then(|posture| posture.joint(joint))
        .expect("a joint")
}

#[test]
fn an_elbow_points_at_the_child_of_its_figure_that_it_is_told_to() {
    let (mut game, arm, _) = with_an_arm(Motion::default());

    game.world
        .resource_mut::<Rigs>()
        .keep(FILE, &mut Arc::new(three_bones()));
    placed_at(&mut game, arm, "cup", [1.0, 1.0, 0.0]);

    let pointer = placed_at(&mut game, arm, "pointer", [0.0, 0.0, 3.0]);
    let reach = |toward: &str| Reach {
        joint: "hand".to_owned(),
        at: "cup".to_owned(),
        toward: toward.to_owned(),
        ..Reach::default()
    };
    let reaching = under(&mut game, arm, reach("pointer"));

    advanced(&mut game, 1);

    let elbow = |game: &Game| Vec3::from(joint_of(game, arm, 1).translation);
    let hand = |game: &Game| Vec3::from(joint_of(game, arm, 2).translation);

    assert!(elbow(&game).z > 0.3, "{}", elbow(&game));
    assert!(is_near(hand(&game), Vec3::new(1.0, 1.0, 0.0)));

    game.world.get_mut::<Place>(pointer).expect("a place").at = [0.0, 0.0, -3.0];
    game.world.get_mut::<Place>(arm).expect("a place").at = [-4.0, 2.0, 1.0];
    advanced(&mut game, 1);

    assert!(elbow(&game).z < -0.3, "{}", elbow(&game));
    assert!(is_near(hand(&game), Vec3::new(1.0, 1.0, 0.0)));

    game.world.despawn(pointer);
    advanced(&mut game, 1);

    let without_it = elbow(&game);

    game.world.entity_mut(reaching).insert(reach(""));
    advanced(&mut game, 1);

    assert_eq!(elbow(&game), without_it);
}

fn gazing_and_reaching(gaze_id: &str, reach_id: &str, along: &str) -> (Game, Entity) {
    let (mut game, arm, _) = with_an_arm(Motion::default());

    game.world
        .resource_mut::<Rigs>()
        .keep(FILE, &mut Arc::new(a_body()));
    placed_at(&mut game, arm, "cup", [0.8, 0.6, 0.4]);
    placed_at(&mut game, arm, "bird", [3.0, 0.5, 1.0]);
    under(
        &mut game,
        arm,
        (
            Id::new(gaze_id).expect("an id"),
            Gaze {
                joint: "head".to_owned(),
                along: along.to_owned(),
                at: "bird".to_owned(),
                most: 180.0,
                eases_over: 0.0,
                ..Gaze::default()
            },
        ),
    );
    under(
        &mut game,
        arm,
        (
            Id::new(reach_id).expect("an id"),
            Reach {
                joint: "hand".to_owned(),
                at: "cup".to_owned(),
                ..Reach::default()
            },
        ),
    );
    advanced(&mut game, 2);

    (game, arm)
}

#[test]
fn a_hand_ends_where_it_reaches_however_the_back_under_it_is_turned_and_ids_fall() {
    for (gaze, reach) in [("a", "b"), ("b", "a")] {
        let (game, arm) = gazing_and_reaching(gaze, reach, "chest");

        let [chest, head, hand] = [0, 1, 4].map(|joint| joint_of(&game, arm, joint));
        let sees = Vec3::new(3.0, 0.5, 1.0) - Vec3::from(head.translation);

        assert!(chest.transform_vector3(Vec3::Z).x > 0.3, "{gaze} {reach}");
        assert!(head.transform_vector3(Vec3::Z).angle_between(sees) < 1e-3);
        assert!(
            is_near(hand.translation.into(), Vec3::new(0.8, 0.6, 0.4)),
            "{gaze} {reach}: {}",
            hand.translation
        );
    }
}

#[test]
fn a_gaze_passes_over_joints_the_skeleton_lacks_or_its_own_does_not_hang_from() {
    let (only, arm) = gazing_and_reaching("a", "b", "chest");
    let (more, other) = gazing_and_reaching("a", "b", "nothing, hand,chest, head");

    for joint in 0..5 {
        assert_eq!(joint_of(&only, arm, joint), joint_of(&more, other, joint));
    }
}
