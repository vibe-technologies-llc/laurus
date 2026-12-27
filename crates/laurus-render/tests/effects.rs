use std::{iter::repeat_n, sync::Arc};

use glam::{DVec3, Vec3};
use laurus_core::steps::{Does, Operand, Own, Step, Steps};
use laurus_render::{
    Aged, AtASurface, Begins, Course, Emitter, Knot, LetGo, LetsGo, Meets, Puffs, Splash, View,
};

use crate::{
    gpu_is_skipped,
    lighting::{Lit, NIGHT, NO_STOPS, floor, held},
    particles::{A_PICTURE, RASTERIZED, alike, from_above, knot, one_at},
};

const TOWARD: usize = 3;
const COLOUR: usize = 8;
const NITS_AT_ONE: f32 = 1.2;
const FASTEST_RATE: u32 = 144;
const FRAMES_UNTIL_NOTHING_CHANGES: usize = 32;
const FRAMES_UNTIL_WHAT_WAS_SEEN_IS_FORGOTTEN: usize = 160;

const SPARK: Aged = Aged {
    half: 0.1,
    colour: Vec3::ONE,
    opacity: 1.0,
    nits: 100.0,
};

#[derive(Default)]
struct Woven {
    steps: Steps,
}

impl Woven {
    fn held(&mut self, three: Vec3) -> Operand {
        self.steps.held.push(three.extend(0.0).to_array());

        Operand::Held(self.steps.held.len() as u16 - 1)
    }

    fn step(&mut self, does: Does, into: u8, from: [Operand; 3]) -> Operand {
        self.steps.each.push(Step { does, into, from });

        Operand::Kept(into)
    }

    fn as_said_by(&mut self, puffs: &Puffs) -> [Operand; 11] {
        let aged = puffs.aged[0];
        let colour = self.held(aged.colour);
        let mut splat = |part: f32| self.held(Vec3::splat(part));

        [
            splat(puffs.life),
            splat(puffs.speed),
            splat(puffs.spread.to_degrees()),
            colour,
            splat(puffs.weight),
            splat(puffs.swirls),
            splat(puffs.spin.to_degrees()),
            splat(aged.half * 2.0),
            colour,
            splat(aged.opacity),
            splat(aged.nits),
        ]
    }

    fn course(self, gives: [Operand; 11], least_life: f32) -> Course {
        Course {
            steps: Arc::new(self.steps),
            gives,
            at: Vec3::ZERO,
            scale: 1.0,
            is_a_ring: false,
            least_life,
            let_go: None,
        }
    }
}

fn as_it_is(puffs: &Puffs) -> Course {
    let mut woven = Woven::default();

    let mut gives = woven.as_said_by(puffs);

    gives[TOWARD] = woven.held(Vec3::Y);

    woven.course(gives, puffs.life)
}

pub(crate) fn coursed(emitter: Emitter) -> Emitter {
    Emitter {
        course: Some(as_it_is(&emitter.puffs)),
        ..emitter
    }
}

fn let_go_by(
    (parent, child): (Emitter, Emitter),
    (when, how_many, keeps_speed): (LetsGo, f32, f32),
) -> Emitter {
    let puffs = Puffs {
        speed: child.puffs.speed + keeps_speed * parent.puffs.speed,
        ..child.puffs
    };

    Emitter {
        puffs,
        course: child.course.map(|course| Course {
            let_go: Some(LetGo {
                by: Box::new(parent),
                when,
                how_many,
                keeps_speed,
                is_heeded: course.gives.iter().any(|gives| gives.is_handed()),
            }),
            ..course
        }),
        ..child
    }
}

fn seen(lit: &mut Lit, view: View, emitters: Vec<Vec<Emitter>>) -> Vec<[f32; 4]> {
    seen_after(lit, view, emitters, (0, FRAMES_UNTIL_NOTHING_CHANGES))
}

fn seen_after(
    lit: &mut Lit,
    view: View,
    emitters: Vec<Vec<Emitter>>,
    (frames_of_nothing, frames_of_the_last): (usize, usize),
) -> Vec<[f32; 4]> {
    let last = emitters.last().cloned().unwrap_or_default();

    lit.emitters = repeat_n(Vec::new(), frames_of_nothing)
        .chain(emitters)
        .chain(repeat_n(last, frames_of_the_last))
        .collect();

    let frames = lit.emitters.len();
    let light = lit.filmed(&[], NIGHT, RASTERIZED, repeat_n(view, frames));

    lit.heard_nothing();

    light
        .into_iter()
        .map(|light| light.map(|part| part * NITS_AT_ONE))
        .collect()
}

fn farthest_apart(one: &[[f32; 4]], other: &[[f32; 4]]) -> f32 {
    one.iter()
        .flatten()
        .zip(other.iter().flatten())
        .map(|(one, other)| (one - other).abs())
        .fold(0.0, f32::max)
}

fn share_apart(one: &[[f32; 4]], other: &[[f32; 4]]) -> f32 {
    let apart: f32 = one
        .iter()
        .zip(other)
        .map(|(one, other)| (one[1] - other[1]).abs())
        .sum();

    apart / other.iter().map(|light| light[1]).sum::<f32>()
}

fn where_it_is(light: &[[f32; 4]]) -> Option<(f32, f32)> {
    let [mut across, mut down, mut whole] = [0.0; 3];

    for (at, light) in light.iter().enumerate() {
        across += (at % A_PICTURE.width as usize) as f32 * light[1];
        down += (at / A_PICTURE.width as usize) as f32 * light[1];
        whole += light[1];
    }

    (whole > 0.0).then_some((across / whole, down / whole))
}

fn beside(at: DVec3) -> View {
    View {
        vertical_field: 0.7,
        ..held(at + DVec3::Z * 8.0, Vec3::NEG_Z, Vec3::Y, NO_STOPS)
    }
}

fn thrown() -> Puffs {
    Puffs {
        life: 2.0,
        varies: 0.4,
        begins: Begins::InABall(Vec3::new(0.4, 0.1, 0.4)),
        speed: 2.0,
        spread: 0.8,
        weight: 0.6,
        drag: 0.7,
        swirls: 0.3,
        spin: 2.0,
        ..alike(SPARK)
    }
}

fn blown_along(whose: u64, puffs: Puffs, now: f64) -> Emitter {
    let wind = DVec3::new(2.0, 0.0, 0.0);
    let led = |seconds: f64| Knot {
        blown: wind * seconds,
        lagging: wind / f64::from(puffs.drag.max(0.1)),
        ..knot(
            seconds,
            40.0 * (seconds + 4.0),
            DVec3::new(0.0, 60.0, seconds * 0.5),
        )
    };

    Emitter {
        trail: (0..=16)
            .map(|at| led(now - f64::from(16 - at) * 0.25))
            .collect(),
        ..one_at(whose, DVec3::ZERO, puffs, 1.0)
    }
}

#[test]
fn an_emitter_told_as_steps_flies_as_one_that_is_told_as_it_is() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);
    let plain = blown_along(1, thrown(), 0.0);
    let view = beside(DVec3::new(0.0, 60.5, 0.0));

    for meets in [None, Some(bouncing(None))] {
        let plain = Emitter {
            meets,
            ..plain.clone()
        };
        let by_steps = coursed(plain.clone());

        let [as_told, as_worked] =
            [plain, by_steps].map(|emitter| seen(&mut lit, view, vec![vec![emitter]]));

        assert!(as_told.iter().any(|light| light[1] > 10.0));
        assert!(
            farthest_apart(&as_told, &as_worked) < 2.0,
            "{}",
            farthest_apart(&as_told, &as_worked)
        );
    }
}

fn bouncing(splash: Option<Splash>) -> Meets {
    Meets {
        does: AtASurface::Bounces,
        keeps_along: 0.8,
        keeps_against: 0.5,
        solid: 1.0,
        most_strikes: 0,
        seconds_a_step: 1.0 / 60.0,
        splash,
    }
}

#[test]
fn every_step_gives_on_the_card_what_it_gives_by_hand() {
    if gpu_is_skipped() {
        return;
    }

    const EVERY_STEP: [Does; 25] = [
        Does::Add,
        Does::Subtract,
        Does::Multiply,
        Does::Divide,
        Does::Power,
        Does::Least,
        Does::Greatest,
        Does::Remainder,
        Does::TurnedOver,
        Does::Held,
        Does::Eased,
        Does::Size,
        Does::Opposite,
        Does::Whole,
        Does::Fraction,
        Does::Sine,
        Does::Cosine,
        Does::Root,
        Does::Mix,
        Does::First,
        Does::Second,
        Does::Third,
        Does::Light,
        Does::Together,
        Does::Flat,
    ];

    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);
    let from = [
        Vec3::new(0.7, -0.4, 1.8),
        Vec3::new(0.3, 0.6, -0.9),
        Vec3::new(0.2, 0.5, 0.8),
    ];
    let puffs = Puffs {
        life: 10.0,
        ..alike(Aged { half: 1.0, ..SPARK })
    };

    let mut middle = |does: Does| {
        let mut woven = Woven::default();

        let mut gives = woven.as_said_by(&puffs);
        let from = from.map(|three| woven.held(three));
        let [half, quarter] = [0.5, 0.25].map(|part| woven.held(Vec3::splat(part)));

        let found = woven.step(does, 3, from);
        let less = woven.step(Does::Multiply, 0, [found, quarter, quarter]);

        gives[TOWARD] = woven.held(Vec3::Y);
        gives[COLOUR] = woven.step(Does::Add, 15, [less, half, half]);

        let steps = woven.steps.clone();
        let worked = steps.run((&gives, 0), &|_| Vec3::ZERO, &|_| 0.0)[COLOUR];
        let course = woven.course(gives, puffs.life);
        let emitter = Emitter {
            course: Some(course),
            ..one_at(1, DVec3::Y, puffs, 1.0)
        };
        let light = seen(&mut lit, from_above(), vec![vec![emitter]]);
        let [red, green, blue, _] = light[light.len() / 2 + A_PICTURE.width as usize / 2];

        (
            Vec3::new(red, green, blue),
            worked.clamp(Vec3::ZERO, Vec3::ONE) * SPARK.nits,
        )
    };

    for does in EVERY_STEP {
        let (found, wanted) = middle(does);

        assert!(wanted.max_element() > 1.0);
        assert!(
            (found - wanted).abs().max_element() < 0.5,
            "{found} against {wanted} by {does:?}"
        );
    }
}

#[test]
fn how_one_looks_follows_the_stops_all_along_its_life() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);
    let puffs = Puffs {
        life: 2.0,
        ..alike(Aged { half: 1.0, ..SPARK })
    };
    let mut woven = Woven::default();

    let mut gives = woven.as_said_by(&puffs);

    gives[TOWARD] = woven.held(Vec3::Y);

    let first = woven.steps.held.len() as u16;

    woven.steps.held.extend([
        [3.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.5, 0.0, 1.0, 0.0],
        [1.0, 0.0, 0.0, 1.0],
    ]);
    gives[COLOUR] = woven.step(
        Does::Along,
        0,
        [
            Operand::Own(Own::Share),
            Operand::Held(first),
            Operand::Held(0),
        ],
    );

    let course = woven.course(gives, puffs.life);

    for (seconds, wanted) in [
        (0.5, Vec3::new(0.5, 0.5, 0.0)),
        (1.0, Vec3::Y),
        (1.5, Vec3::new(0.0, 0.5, 0.5)),
    ] {
        let emitter = Emitter {
            course: Some(course.clone()),
            ..one_at(1, DVec3::Y, puffs, seconds)
        };
        let light = seen(&mut lit, from_above(), vec![vec![emitter]]);
        let [red, green, blue, _] = light[light.len() / 2 + A_PICTURE.width as usize / 2];

        let found = Vec3::new(red, green, blue) / SPARK.nits;

        assert!(
            (found - wanted).abs().max_element() < 0.02,
            "{found} against {wanted}"
        );
    }
}

fn a_shell(seconds: f64) -> Emitter {
    let rises = Puffs {
        life: 1.0,
        speed: 2.0,
        ..alike(Aged {
            nits: 0.0,
            opacity: 0.0,
            ..SPARK
        })
    };

    coursed(one_at(1, DVec3::Y * 58.0, rises, seconds))
}

#[test]
fn one_lets_go_another_where_it_is_then_and_hands_its_speed_on() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);
    let stands = Puffs {
        life: 1.0,
        ..alike(SPARK)
    };
    let view = beside(DVec3::Y * 60.0);

    let mut high = |seconds: f64, when: LetsGo, keeps_speed: f32| {
        let child = coursed(one_at(2, DVec3::Y * 58.0, stands, seconds));
        let child = let_go_by((a_shell(seconds), child), (when, 1.0, keeps_speed));
        let light = seen(&mut lit, view, vec![vec![child]]);

        where_it_is(&light).map(|(_, down)| {
            let across = A_PICTURE.height as f32;
            let tangent = (view.vertical_field * 0.5).tan() * 8.0;

            60.0 - ((down + 0.5) / across * 2.0 - 1.0) * tangent
        })
    };
    let is_at = |found: Option<f32>, wanted: f32| {
        assert!(
            found.is_some_and(|found| (found - wanted).abs() < 0.05),
            "{found:?} against {wanted}"
        );
    };

    assert_eq!(high(0.9, LetsGo::AtItsEnd, 0.0), None);

    is_at(high(1.5, LetsGo::AtItsEnd, 0.0), 60.0);
    is_at(high(1.5, LetsGo::AtItsEnd, 0.5), 60.5);

    assert_eq!(high(2.1, LetsGo::AtItsEnd, 0.0), None);

    is_at(high(0.5, LetsGo::AtItsBirth, 0.0), 58.0);
    is_at(high(0.5, LetsGo::AtItsBirth, 1.0), 59.0);

    assert_eq!(high(1.1, LetsGo::AtItsBirth, 0.0), None);

    is_at(high(0.5, LetsGo::AlongItsWay, 0.0), 58.0);

    assert_eq!(high(1.6, LetsGo::AlongItsWay, 0.0), None);
}

#[test]
fn what_is_let_go_heeds_how_what_let_it_go_looked_then() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);
    let large = Aged { half: 1.0, ..SPARK };
    let parent = Puffs {
        life: 1.0,
        ..alike(Aged {
            colour: Vec3::splat(0.25),
            ..large
        })
    };
    let child = Puffs {
        life: 2.0,
        ..alike(large)
    };
    let mut woven = Woven::default();

    let mut gives = woven.as_said_by(&child);

    gives[TOWARD] = woven.held(Vec3::Y);
    gives[COLOUR] = Operand::Own(Own::HandedColour);

    let child = Emitter {
        course: Some(woven.course(gives, child.life)),
        ..one_at(2, DVec3::Y, child, 2.0)
    };
    let parent = coursed(one_at(1, DVec3::Y, parent, 2.0));

    let child = let_go_by((parent, child), (LetsGo::AtItsEnd, 1.0, 0.0));
    let light = seen(&mut lit, from_above(), vec![vec![child]]);
    let found = light[light.len() / 2 + A_PICTURE.width as usize / 2][1];

    assert!((found - 25.0).abs() < 0.5, "{found}");
}

fn a_firework(seconds: f64) -> Vec<Emitter> {
    let shells = |whose: u64| {
        coursed(Emitter {
            trail: vec![
                knot(0.0, 0.0, DVec3::Y * 58.0),
                knot(seconds, 3.0 * seconds, DVec3::Y * 58.0),
            ],
            ..one_at(
                whose,
                DVec3::ZERO,
                Puffs {
                    life: 1.0,
                    varies: 0.4,
                    speed: 2.0,
                    spread: 0.3,
                    ..alike(SPARK)
                },
                seconds,
            )
        })
    };
    let child = |whose: u64, life: f32| {
        let at = one_at(
            whose,
            DVec3::Y * 58.0,
            Puffs {
                life,
                varies: 0.5,
                speed: 1.0,
                spread: 3.0,
                weight: 0.2,
                ..alike(Aged {
                    half: 0.03,
                    ..SPARK
                })
            },
            seconds,
        );

        coursed(at)
    };

    let sparks = let_go_by((shells(1), child(2, 0.8)), (LetsGo::AtItsEnd, 12.0, 0.3));
    let trail = let_go_by((shells(1), child(3, 0.4)), (LetsGo::AlongItsWay, 30.0, 0.0));
    let of_sparks = let_go_by(
        (sparks.clone(), child(4, 0.3)),
        (LetsGo::AlongItsWay, 10.0, 0.5),
    );

    vec![shells(1), sparks, trail, of_sparks]
}

#[test]
fn what_lets_go_another_is_the_same_at_any_frame_rate_and_as_it_comes_into_view() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);
    let view = beside(DVec3::Y * 59.5);

    let mut at = |rate: u32| {
        let frames = (1..=rate * 3)
            .map(|frame| a_firework(f64::from(frame) / f64::from(rate)))
            .collect();

        seen_after(
            &mut lit,
            view,
            frames,
            (
                (FASTEST_RATE - rate) as usize * 3,
                FRAMES_UNTIL_WHAT_WAS_SEEN_IS_FORGOTTEN,
            ),
        )
    };

    let slow = at(30);
    let as_it_comes = at(1);
    let fast = at(FASTEST_RATE);

    assert!(slow.iter().filter(|light| light[1] > 1.0).count() > 50);
    assert!(share_apart(&slow, &fast) < 0.01);
    assert!(share_apart(&as_it_comes, &fast) < 0.01);
}

#[test]
fn nothing_let_go_by_another_is_ever_outside_the_ball_it_is_culled_by() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);

    for emitter in a_firework(3.0) {
        let (centre, radius) = emitter.ball().expect("a ball");
        let away = f64::from(radius) * 6.0;

        let view = View {
            vertical_field: 0.5,
            ..held(centre + DVec3::Z * away, Vec3::NEG_Z, Vec3::Y, NO_STOPS)
        };
        let light = seen(&mut lit, view, vec![vec![emitter]]);
        let tangent = f64::from(view.vertical_field * 0.5).tan();
        let across = f64::from(A_PICTURE.width);

        let farthest = light
            .iter()
            .enumerate()
            .filter(|(_, light)| light[1] > 0.01)
            .map(|(at, _)| {
                let [x, y] = [at as f64 % across, (at as f64 / across).floor()]
                    .map(|at| ((at + 0.5) / across * 2.0 - 1.0) * tangent);

                away * x.hypot(y)
            })
            .fold(0.0, f64::max);

        assert!(farthest > 0.0);
        assert!(
            farthest <= f64::from(radius) + tangent * away * 4.0 / across,
            "{farthest} of {radius}"
        );
    }
}

fn falling_with_a_splash(seconds: f64) -> Emitter {
    let falls = Puffs {
        life: 2.0,
        speed: -3.0,
        ..alike(Aged {
            colour: Vec3::new(0.25, 0.5, 0.75),
            ..SPARK
        })
    };
    let drops = Puffs {
        life: 1.0,
        ..alike(Aged { half: 0.5, ..SPARK })
    };
    let mut woven = Woven::default();

    let mut gives = woven.as_said_by(&drops);

    gives[TOWARD] = woven.held(Vec3::Y);
    gives[COLOUR] = Operand::Own(Own::HandedColour);

    let drop = Emitter {
        course: Some(woven.course(gives, drops.life)),
        ..one_at(2, DVec3::Y, drops, seconds)
    };

    Emitter {
        meets: Some(Meets {
            does: AtASurface::Goes,
            ..bouncing(Some(Splash {
                drops: 2,
                of: Box::new(drop),
            }))
        }),
        ..coursed(one_at(1, DVec3::Y, falls, seconds))
    }
}

#[test]
fn what_is_let_go_as_another_strikes_heeds_its_colour_there() {
    if gpu_is_skipped() {
        return;
    }

    let mut lit = Lit::of(&[floor(0.0)]).seen_at(A_PICTURE);

    let mut at = |rate: u32| {
        let frames = (1..=rate)
            .map(|frame| vec![falling_with_a_splash(f64::from(frame) / f64::from(rate))])
            .collect();

        seen_after(
            &mut lit,
            from_above(),
            frames,
            ((FASTEST_RATE - rate) as usize, FRAMES_UNTIL_NOTHING_CHANGES),
        )
    };

    let slow = at(30);
    let fast = at(FASTEST_RATE);
    let [red, green, blue, _] = slow[slow.len() / 2 + A_PICTURE.width as usize / 2];

    assert!(green > 10.0, "{green}");
    assert!((red / green - 0.5).abs() < 0.02, "{red} of {green}");
    assert!((blue / green - 1.5).abs() < 0.03, "{blue} of {green}");
    assert!(farthest_apart(&slow, &fast) < 1.0);
}
