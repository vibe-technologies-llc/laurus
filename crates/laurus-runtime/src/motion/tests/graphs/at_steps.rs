use std::{iter::from_fn, sync::Arc, time::Duration};

use bevy_ecs::entity::Entity;
use glam::Vec3;
use laurus_physics::{Solid, Walker};
use laurus_scene::{Clock, Place};
use laurus_script::{Faults, Script, Scripts};

use super::{GRAPH, motion_of, state, under, value, way, with_a_graph};
use crate::{
    game::{Game, STEP},
    motion::{
        Acted, Mark, Motion, Rigs, State, Value, Way, has_acted,
        parts::{FLAG, TRIGGER},
        tests::{clip, hand, playing, sliding, with_an_arm},
    },
};

const RATES: [Rate; 4] = [
    Rate::Even(30),
    Rate::Even(60),
    Rate::Even(144),
    Rate::Uneven,
];
const STEPS_LOOKED_AT: [u64; 5] = [36, 44, 60, 97, 130];
const STEPS_APART_THAT_ARE_ROUNDING: f64 = 2e-2;
const METRES_APART_THAT_ARE_ROUNDING: f32 = 5e-3;

#[derive(Clone, Copy, Debug)]
enum Rate {
    Even(u32),
    Uneven,
}

#[derive(Clone, Debug)]
struct Seen {
    state: String,
    begun_at: f64,
    hand: Vec3,
    along: f64,
}

impl Rate {
    fn frame(self, number: u64) -> Duration {
        match self {
            Self::Even(rate) => Duration::from_secs(1) / rate,
            Self::Uneven => Duration::from_micros(4_000 + number * 7_919 % 29_000),
        }
    }
}

fn plays_to(game: &mut Game, rate: Rate, steps: u64) {
    let until = STEP * steps as u32;

    let frames = from_fn(|| {
        let clock = *game.world.resource::<Clock>();
        let left = until.saturating_sub(clock.since_the_start);

        (!left.is_zero()).then(|| game.advance(rate.frame(clock.frames).min(left)))
    });

    frames.for_each(drop);
}

fn seen(game: &Game, arm: Entity) -> Seen {
    let clock = game.world.resource::<Clock>();
    let motion = motion_of(game, arm);
    let shown_at = clock.steps as f64 + f64::from(clock.share_of_a_step);

    Seen {
        begun_at: shown_at - f64::from(motion.seconds) / STEP.as_secs_f64(),
        state: motion.state,
        hand: hand(game, arm),
        along: game.world.get::<Place>(arm).expect("a place").at[0],
    }
}

fn led_by(game: &mut Game, arm: Entity, script: &str) {
    game.world
        .resource_mut::<Scripts>()
        .read("leads.rhai", script)
        .expect("a script");
    game.world.entity_mut(arm).insert(Script {
        file: "leads.rhai".to_owned(),
        ..Script::default()
    });
}

fn assert_it_goes_alike(begins: impl Fn() -> (Game, Entity)) {
    let of_each = RATES.map(|rate| {
        let (mut game, arm) = begins();

        game.advance(Duration::ZERO);

        let all = STEPS_LOOKED_AT.map(|steps| {
            plays_to(&mut game, rate, steps);
            seen(&game, arm)
        });

        let faults = &game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
        all
    });

    let [_, at_sixty, _, _] = &of_each;

    for (all, rate) in of_each.iter().zip(RATES) {
        for ((is, was), steps) in all.iter().zip(at_sixty).zip(STEPS_LOOKED_AT) {
            assert_eq!(is.state, was.state, "{rate:?} at {steps}");
            assert!(
                (is.begun_at - was.begun_at).abs() < STEPS_APART_THAT_ARE_ROUNDING,
                "{rate:?} at {steps}: {is:?} {was:?}"
            );
            assert!(
                is.hand.distance(was.hand) < METRES_APART_THAT_ARE_ROUNDING,
                "{rate:?} at {steps}: {is:?} {was:?}"
            );
            assert!(
                (is.along - was.along).abs() < f64::from(METRES_APART_THAT_ARE_ROUNDING),
                "{rate:?} at {steps}: {is:?} {was:?}"
            );
        }
    }
}

#[test]
fn a_way_a_step_opens_begins_with_that_step_at_any_frame_rate() {
    for over in [0.0, 0.3] {
        assert_it_goes_alike(|| {
            let (mut game, arm, _) = with_a_graph(over);

            led_by(
                &mut game,
                arm,
                "let steps = 0; fn each_step(seconds) { steps += 1; if steps == 31 { trigger(me, \"lift\"); } }",
            );
            (game, arm)
        });
    }
}

#[test]
fn a_way_opened_by_how_a_walker_goes_begins_with_the_step_it_went_so() {
    assert_it_goes_alike(|| {
        let (mut game, arm, _) = with_an_arm(Motion {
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
                ..state("rests", "out", true)
            },
        );
        under(&mut game, arm, state("goes", "up", false));
        under(
            &mut game,
            arm,
            way("rests", "goes", "going_across > 1", 0.2),
        );
        led_by(
            &mut game,
            arm,
            "let steps = 0; fn each_step(seconds) { steps += 1; if steps > 30 { walk(me, vec(3.0, 0.0, 0.0)); } }",
        );
        (game, arm)
    });
}

#[test]
fn a_way_after_the_end_of_a_clip_heeds_what_the_step_before_it_said() {
    for free_from in [0, 88, 89, 90, 91, 92, 93, 94] {
        assert_it_goes_alike(|| {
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
            under(&mut game, arm, way("rests", "rises", "lift", 0.0));
            under(
                &mut game,
                arm,
                Way {
                    ended: true,
                    ..way("rises", "rests", "free", 0.0)
                },
            );
            under(&mut game, arm, value("lift", TRIGGER));
            under(&mut game, arm, value("free", FLAG));
            led_by(
                &mut game,
                arm,
                &format!(
                    "let steps = 0; fn each_step(seconds) {{ steps += 1; if steps == 31 {{ trigger(me, \"lift\"); }} if steps >= {free_from} {{ set_value(me, \"free\", true); }} }}"
                ),
            );
            (game, arm)
        });
    }
}

#[test]
fn each_step_of_a_frame_opens_a_way_of_its_own() {
    assert_it_goes_alike(|| {
        let (mut game, arm, _) = with_an_arm(Motion {
            blends_over: 0.0,
            ..playing(GRAPH)
        });

        for (name, plays) in [("first", "out"), ("second", "up"), ("third", "out")] {
            under(&mut game, arm, state(name, plays, true));
        }

        under(&mut game, arm, way("first", "second", "goes_on", 0.0));
        under(&mut game, arm, way("second", "third", "goes_on", 0.2));
        under(&mut game, arm, way("third", "first", "goes_on", 0.0));
        under(&mut game, arm, value("goes_on", TRIGGER));
        led_by(
            &mut game,
            arm,
            "let steps = 0; fn each_step(seconds) { steps += 1; if steps >= 31 && steps <= 34 { trigger(me, \"goes_on\"); } }",
        );
        (game, arm)
    });
}

#[test]
fn a_value_written_between_frames_is_heeded_from_the_frame_before() {
    let (mut game, arm, lift) = with_a_graph(0.0);

    plays_to(&mut game, Rate::Even(144), 30);
    game.world.get_mut::<Value>(lift).expect("a value").set = true;
    game.advance(STEP * 2);

    assert!((seen(&game, arm).begun_at - 30.0).abs() < STEPS_APART_THAT_ARE_ROUNDING);
}

fn left_at(way_out: Way, pace: f32, carries: &str) -> (Game, Entity) {
    let (mut game, arm, _) = with_an_arm(Motion {
        blends_over: 0.0,
        carries: carries.to_owned(),
        ..playing(GRAPH)
    });

    under(
        &mut game,
        arm,
        State {
            begins: true,
            pace,
            ..state("goes", "out", true)
        },
    );
    under(&mut game, arm, state("rises", "up", false));
    under(&mut game, arm, way_out);

    for (clip, seconds, tells) in [
        ("out", 0.71, "there"),
        ("up", 0.0, "begun"),
        ("up", 0.012, "soon"),
        ("up", 0.5, "later"),
    ] {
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

    (game, arm)
}

#[test]
fn a_way_after_an_end_or_a_mark_eases_and_carries_alike_at_any_frame_rate() {
    for (fades, over) in [(false, 0.0), (false, 0.3), (true, 0.3)] {
        for (marked, pace) in [("", 4.7), ("there", 1.0), ("there", 0.93)] {
            for carries in ["", "hand"] {
                assert_it_goes_alike(|| {
                    left_at(
                        Way {
                            ended: marked.is_empty(),
                            marked: marked.to_owned(),
                            fades,
                            ..way("goes", "rises", "", over)
                        },
                        pace,
                        carries,
                    )
                });
            }
        }
    }
}

#[test]
fn every_mark_after_a_way_is_told_once_at_any_frame_rate() {
    const HEARS: &str = "let heard = \"\"; fn told(what, with_it) { heard += what + \";\"; me.motion.next = heard; }";

    for marked in ["", "there"] {
        for rate in RATES {
            let (mut game, arm) = left_at(
                Way {
                    ended: marked.is_empty(),
                    marked: marked.to_owned(),
                    ..way("goes", "rises", "", 0.2)
                },
                4.7,
                "",
            );

            led_by(&mut game, arm, HEARS);
            game.advance(Duration::ZERO);
            plays_to(&mut game, rate, 130);

            let heard = motion_of(&game, arm).next;

            assert_eq!(heard, "there;begun;soon;later;", "{marked:?} {rate:?}");
        }
    }
}

#[test]
fn a_clip_changed_for_another_carries_alike_at_any_frame_rate() {
    for over in [0.1, 0.3] {
        assert_it_goes_alike(|| {
            let (mut game, arm, _) = with_an_arm(Motion {
                blends_over: over,
                carries: "hand".to_owned(),
                pace: 4.7,
                ..playing("out")
            });

            led_by(
                &mut game,
                arm,
                "let steps = 0; fn each_step(seconds) { steps += 1; if steps == 37 { me.motion.clip = \"up\"; } }",
            );
            (game, arm)
        });
    }
}

const CHAINED: &str = "chained";

fn at_step(number: u64, does: &str) -> String {
    format!(
        "let steps = 0; fn each_step(seconds) {{ steps += 1; if steps == {number} {{ {does} }} }}"
    )
}

fn between_clips_and_graphs(motion: Motion) -> (Game, Entity) {
    let (mut game, arm, _) = with_an_arm(motion);

    under(
        &mut game,
        arm,
        State {
            begins: true,
            ..state("rests", "out", true)
        },
    );
    under(&mut game, arm, state("rises", "up", false));
    under(
        &mut game,
        arm,
        State {
            of: CHAINED.to_owned(),
            begins: true,
            pace: 2.0,
            ..state("lifts", "up", true)
        },
    );

    (game, arm)
}

#[test]
fn a_state_a_step_writes_begins_with_that_step_at_any_frame_rate() {
    for over in [0.0, 0.3] {
        for carries in ["", "hand"] {
            assert_it_goes_alike(|| {
                let (mut game, arm) = between_clips_and_graphs(Motion {
                    blends_over: over,
                    carries: carries.to_owned(),
                    ..playing(GRAPH)
                });

                led_by(&mut game, arm, &at_step(37, "me.motion.state = \"rises\";"));
                (game, arm)
            });
        }
    }
}

#[test]
fn a_state_written_as_a_way_is_due_goes_on_from_where_the_way_led() {
    for written_at in [59, 60, 61, 62] {
        assert_it_goes_alike(|| {
            let (mut game, arm) = between_clips_and_graphs(Motion {
                blends_over: 0.2,
                state: "rises".to_owned(),
                ..playing(GRAPH)
            });

            under(
                &mut game,
                arm,
                Way {
                    ended: true,
                    ..way("rises", "rests", "", 0.1)
                },
            );
            led_by(
                &mut game,
                arm,
                &at_step(written_at, "me.motion.state = \"rises\";"),
            );
            (game, arm)
        });
    }
}

#[test]
fn a_graph_or_a_clip_a_step_asks_for_begins_with_that_step_at_any_frame_rate() {
    for (plays, asks) in [("out", GRAPH), (GRAPH, "up"), (GRAPH, CHAINED)] {
        for over in [0.0, 0.3] {
            for carries in ["", "hand"] {
                assert_it_goes_alike(|| {
                    let (mut game, arm) = between_clips_and_graphs(Motion {
                        blends_over: over,
                        carries: carries.to_owned(),
                        pace: 1.7,
                        ..playing(plays)
                    });

                    led_by(
                        &mut game,
                        arm,
                        &at_step(37, &format!("me.motion.clip = \"{asks}\";")),
                    );
                    (game, arm)
                });
            }
        }
    }
}

#[test]
fn each_step_of_a_frame_asks_for_a_clip_of_its_own() {
    for over in [0.0, 0.3] {
        assert_it_goes_alike(|| {
            let (mut game, arm) = between_clips_and_graphs(Motion {
                blends_over: over,
                carries: "hand".to_owned(),
                ..playing("out")
            });

            led_by(
                &mut game,
                arm,
                "let steps = 0; fn each_step(seconds) { steps += 1; if steps == 31 { me.motion.clip = \"up\"; } if steps == 32 { me.motion.clip = \"out\"; } }",
            );
            (game, arm)
        });
    }
}

#[test]
fn what_follows_a_clip_begins_as_it_ends_at_any_frame_rate() {
    for next in ["out", GRAPH, CHAINED] {
        for over in [0.0, 0.3] {
            for carries in ["", "hand"] {
                assert_it_goes_alike(|| {
                    between_clips_and_graphs(Motion {
                        blends_over: over,
                        carries: carries.to_owned(),
                        loops: false,
                        next: next.to_owned(),
                        pace: 1.31,
                        ..playing("up")
                    })
                });
            }
        }
    }
}

#[test]
fn clips_worn_from_another_model_begin_alike_at_any_frame_rate() {
    for asks in ["me.motion.clip = \"wave\";", "me.motion.clip = \"lunge\";"] {
        for over in [0.0, 0.3] {
            assert_it_goes_alike(|| {
                let (mut game, arm) = between_clips_and_graphs(Motion {
                    blends_over: over,
                    carries: "hand".to_owned(),
                    clips_of: "moves.glb".to_owned(),
                    ..playing(GRAPH)
                });
                let mut moves = sliding();

                moves.clips.extend([
                    clip("wave", 1.0, Vec3::Z),
                    clip("lunge", 0.4, Vec3::X * 2.0),
                ]);
                game.world
                    .resource_mut::<Rigs>()
                    .keep("moves.glb", &mut Arc::new(moves));
                led_by(&mut game, arm, &at_step(37, asks));

                let mut motion = game.world.get_mut::<Motion>(arm).expect("a motion");

                motion.loops = false;
                "wave".clone_into(&mut motion.next);

                (game, arm)
            });
        }
    }
}

#[test]
fn both_ends_of_a_loop_are_told_once_a_round_backwards_at_any_frame_rate() {
    const HEARS: &str = "let heard = \"\"; fn told(what, with_it) { heard += what + \";\"; me.motion.next = heard; }";

    for rate in RATES {
        let (mut game, arm, _) = with_an_arm(Motion {
            pace: -1.0,
            seconds: 0.5,
            ..playing("up")
        });

        for (seconds, tells) in [(0.0, "first"), (1.0, "last"), (0.75, "between")] {
            under(
                &mut game,
                arm,
                Mark {
                    clip: "up".to_owned(),
                    seconds,
                    tells: tells.to_owned(),
                    ..Mark::default()
                },
            );
        }

        led_by(&mut game, arm, HEARS);
        game.advance(Duration::ZERO);
        plays_to(&mut game, rate, 140);

        let heard = motion_of(&game, arm).next;

        for told in ["first;", "last;", "between;"] {
            assert_eq!(heard.matches(told).count(), 2, "{rate:?}: {heard}");
        }
    }
}

#[test]
fn an_act_that_goes_round_shows_one_pose_at_its_very_end_however_its_time_was_rounded() {
    let (mut game, arm, _) = with_an_arm(playing("up"));

    game.advance(Duration::ZERO);

    for (pace, wanted) in [(1.0, 0.0), (-1.0, 1.0)] {
        for off in [-1e-6, 0.0, 1e-6] {
            let went = has_acted(
                &game.world,
                arm,
                &Acted {
                    clip: "up",
                    from: 0.0,
                    pace,
                    loops: true,
                    for_seconds: 3.0 + off,
                },
            )
            .expect("an act");

            assert!(
                (went.seconds - wanted).abs() < 1e-5,
                "{pace} {off}: {went:?}"
            );
        }
    }
}

#[test]
fn a_fade_begun_within_a_fade_goes_alike_at_any_frame_rate() {
    for last_fades in [true, false] {
        for second_at in [36, 41, 42, 43] {
            for carries in ["", "hand"] {
                assert_it_goes_alike(|| {
                    let (mut game, arm, _) = with_an_arm(Motion {
                        blends_over: 0.0,
                        carries: carries.to_owned(),
                        ..playing(GRAPH)
                    });

                    for (name, plays) in [("first", "out"), ("second", "up"), ("third", "out")] {
                        under(&mut game, arm, state(name, plays, true));
                    }

                    under(
                        &mut game,
                        arm,
                        Way {
                            fades: true,
                            ..way("first", "second", "goes_on", 0.4)
                        },
                    );
                    under(
                        &mut game,
                        arm,
                        Way {
                            fades: last_fades,
                            ..way("second", "third", "goes_on", 0.6)
                        },
                    );
                    under(&mut game, arm, value("goes_on", TRIGGER));
                    led_by(
                        &mut game,
                        arm,
                        &format!(
                            "let steps = 0; fn each_step(seconds) {{ steps += 1; if steps == 31 || steps == {second_at} {{ trigger(me, \"goes_on\"); }} }}"
                        ),
                    );
                    (game, arm)
                });
            }
        }
    }
}

fn faded_twice(fades: bool, carries: &str) -> (Game, Entity) {
    let (mut game, arm) = left_at(
        Way {
            marked: "there".to_owned(),
            fades: true,
            ..way("goes", "rises", "", 0.8)
        },
        1.0,
        carries,
    );

    under(&mut game, arm, state("sinks", "out", true));
    under(
        &mut game,
        arm,
        Way {
            marked: "later".to_owned(),
            fades,
            ..way("rises", "sinks", "", 0.7)
        },
    );

    (game, arm)
}

#[test]
fn a_fade_begun_at_a_mark_within_a_fade_goes_alike_at_any_frame_rate() {
    for fades in [true, false] {
        for carries in ["", "hand"] {
            assert_it_goes_alike(|| faded_twice(fades, carries));
        }
    }
}

#[test]
fn the_older_of_two_fades_goes_on_by_its_own_time() {
    const MARKED_AT: f32 = 0.71;
    const MARKED_AGAIN_AFTER: f32 = 0.5;

    for rate in RATES {
        let (mut game, arm) = faded_twice(true, "");

        game.advance(Duration::ZERO);

        for steps in [73, 80, 87, 95, 105] {
            plays_to(&mut game, rate, steps);

            let now = (STEP * steps as u32).as_secs_f32();
            let rises = now - MARKED_AT;
            let sinks = rises - MARKED_AGAIN_AFTER;

            let of_the_older = (rises / 0.8).min(1.0);
            let of_the_newer = (sinks / 0.7).clamp(0.0, 1.0);

            let older = Vec3::new(now, 0.0, 0.0)
                .lerp(Vec3::new(0.0, rises.min(1.0) * 10.0, 0.0), of_the_older);
            let wanted = older.lerp(Vec3::new(sinks.max(0.0), 0.0, 0.0), of_the_newer);
            let found = hand(&game, arm);

            assert!(
                found.distance(wanted) < METRES_APART_THAT_ARE_ROUNDING,
                "{rate:?} at {steps}: {found} and not {wanted}"
            );
        }
    }
}
