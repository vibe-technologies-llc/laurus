use std::{iter::from_fn, time::Duration};

use bevy_ecs::entity::Entity;
use glam::Vec3;
use laurus_physics::{Solid, Walker};
use laurus_scene::{Clock, Place};
use laurus_script::{Faults, Script, Scripts};

use super::{GRAPH, motion_of, state, under, value, way, with_a_graph};
use crate::{
    game::{Game, STEP},
    motion::{
        Mark, Motion, State, Value, Way,
        parts::{FLAG, TRIGGER},
        tests::{hand, playing, with_an_arm},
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
