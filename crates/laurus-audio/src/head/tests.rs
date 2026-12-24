use std::{
    f32::consts::{PI, TAU},
    ops::{Add, Div, Mul, Sub},
};

use glam::Vec3;

use super::{HALF_A_HEAD, Head, Posed, path_to_an_ear};
use crate::{
    RATE,
    heard::{SOUND_GOES, SOUND_GOES_IN_WATER},
    kernel::Kernel,
    mixer::Block,
};

#[derive(Clone, Copy, Debug)]
struct Turning {
    along: f64,
    across: f64,
}

impl Add for Turning {
    type Output = Self;

    fn add(self, other: Self) -> Self {
        Self {
            along: self.along + other.along,
            across: self.across + other.across,
        }
    }
}

impl Sub for Turning {
    type Output = Self;

    fn sub(self, other: Self) -> Self {
        self + other * -1.0
    }
}

impl Mul<f64> for Turning {
    type Output = Self;

    fn mul(self, times: f64) -> Self {
        Self {
            along: self.along * times,
            across: self.across * times,
        }
    }
}

impl Mul for Turning {
    type Output = Self;

    fn mul(self, other: Self) -> Self {
        Self {
            along: self.along * other.along - self.across * other.across,
            across: self.along * other.across + self.across * other.along,
        }
    }
}

impl Div for Turning {
    type Output = Self;

    fn div(self, other: Self) -> Self {
        let turned_back = Self {
            along: other.along,
            across: -other.across,
        };

        self * turned_back * (1.0 / other.size().powi(2))
    }
}

impl Turning {
    const ONE: Self = Self {
        along: 1.0,
        across: 0.0,
    };

    fn size(self) -> f64 {
        self.along.hypot(self.across)
    }

    fn decibels(self) -> f32 {
        (20.0 * self.size().log10()) as f32
    }

    fn turned_by(self) -> f64 {
        self.across.atan2(self.along)
    }
}

fn at_a_sphere(away: f32, around: f32, hertz: f32) -> Turning {
    let aside = f64::from(around).cos();
    let waves = std::f64::consts::TAU * f64::from(hertz) * f64::from(HALF_A_HEAD) / SOUND_GOES;
    let radii = f64::from(away / HALF_A_HEAD);
    let over = |by: f64| Turning {
        along: 0.0,
        across: -1.0 / by,
    };

    let (from, on) = (over(waves * radii), over(waves));
    let mut from_twice = from;
    let mut from_once = from * (Turning::ONE - from);
    let mut on_twice = on;
    let mut on_once = on * (Turning::ONE - on);
    let (mut twice, mut once) = (1.0, aside);

    let first = from / (on * (on - Turning::ONE));
    let second = from * 3.0 * aside * (from - Turning::ONE)
        / (on * (on * on * 2.0 - on * 2.0 + Turning::ONE));

    let mut sum = first + second;

    for order in 2..120 {
        let order = f64::from(order);
        let odd = 2.0 * order - 1.0;

        let from_now = from * from_once * -odd + from_twice;
        let on_now = on * on_once * -odd + on_twice;
        let now = (odd * aside * once - (order - 1.0) * twice) / order;

        let term = from_now * ((2.0 * order + 1.0) * now) / (on * on_now * (order + 1.0) - on_once);

        if !term.size().is_finite() || !on_now.size().is_finite() {
            break;
        }

        sum = sum + term;

        (from_twice, from_once) = (from_once, from_now);
        (on_twice, on_once) = (on_once, on_now);
        (twice, once) = (once, now);

        if term.size() < 1e-9 * sum.size() {
            break;
        }
    }

    let carried = Turning {
        along: waves.cos(),
        across: -waves.sin(),
    };

    let heard = carried * sum * radii * over(waves);

    Turning {
        across: -heard.across,
        ..heard
    }
}

fn toward(bearing: f32, height: f32) -> Posed {
    let (aside, ahead) = bearing.to_radians().sin_cos();
    let (up, flat) = height.to_radians().sin_cos();

    Posed {
        toward: Vec3::new(aside * flat, up, -ahead * flat),
        away: 10.0,
        spread: 0.0,
        under_water: 0.0,
    }
}

fn toward_wet_ears(bearing: f32, height: f32) -> Posed {
    Posed {
        under_water: 1.0,
        ..toward(bearing, height)
    }
}

fn answers(posed: &Posed) -> [Vec<f32>; 2] {
    let mut head = Head::new();
    let mut ears = [Vec::new(), Vec::new()];
    let mut sounds = [0.0; Block::FRAMES];

    sounds[0] = std::f32::consts::SQRT_2;

    for _ in 0..32 {
        for [left, right] in head.hears(&sounds, posed, &Kernel::new()) {
            ears[0].push(left);
            ears[1].push(right);
        }

        sounds[0] = 0.0;
    }

    ears
}

fn at_hertz(answer: &[f32], hertz: f32) -> Turning {
    answer
        .iter()
        .enumerate()
        .map(|(frame, sample)| {
            let turn = f64::from(TAU) * f64::from(hertz) * frame as f64 / f64::from(RATE);

            Turning {
                along: turn.cos(),
                across: -turn.sin(),
            } * f64::from(*sample)
        })
        .fold(Turning::ONE * 0.0, Add::add)
}

fn level(answer: &[f32], hertz: f32) -> f32 {
    at_hertz(answer, hertz).decibels()
}

fn seconds_between(late: Turning, early: Turning, hertz: f32) -> f64 {
    (early / late).turned_by() / (f64::from(TAU) * f64::from(hertz))
}

#[test]
fn a_sound_at_the_side_is_heard_by_the_far_ear_two_thirds_of_a_millisecond_later() {
    let further = path_to_an_ear(-1.0, 50.0) - path_to_an_ear(1.0, 50.0);
    let later = f64::from(further) / SOUND_GOES;

    assert!((later - 0.000_656).abs() < 5e-6, "{later}");

    for bearing in [30.0_f32, 60.0, 90.0, 120.0, 150.0] {
        let around_the_near_ear = (90.0 - bearing).abs().to_radians();
        let [far, near] = answers(&toward(bearing, 0.0));

        for hertz in [125.0, 250.0, 500.0] {
            let heard = seconds_between(at_hertz(&far, hertz), at_hertz(&near, hertz), hertz);
            let published = seconds_between(
                at_a_sphere(10.0, PI - around_the_near_ear, hertz),
                at_a_sphere(10.0, around_the_near_ear, hertz),
                hertz,
            );

            assert!(
                (heard / published - 1.0).abs() < 0.15,
                "{bearing} {hertz} {heard} {published}"
            );
        }
    }
}

#[test]
fn ears_under_water_are_a_quarter_as_far_apart_in_time_and_have_no_head_between_them() {
    for bearing in [30.0_f32, 60.0, 90.0, 120.0, 150.0] {
        let between = |posed: &Posed| {
            let [far, near] = answers(posed);
            let hertz = 500.0;

            seconds_between(at_hertz(&far, hertz), at_hertz(&near, hertz), hertz)
        };

        let published = 2.0 * f64::from(HALF_A_HEAD) * f64::from(bearing.to_radians().sin())
            / SOUND_GOES_IN_WATER;
        let wet = between(&toward_wet_ears(bearing, 0.0));

        assert!((wet - published).abs() < 2e-6, "{bearing} {wet}");
        assert!(wet < 0.25 * between(&toward(bearing, 0.0)), "{bearing}");
    }

    for posed in [
        toward_wet_ears(90.0, 0.0),
        toward_wet_ears(180.0, 0.0),
        toward_wet_ears(0.0, 80.0),
    ] {
        for answer in answers(&posed) {
            for hertz in [250.0, 1000.0, 4000.0, 8000.0] {
                let heard = level(&answer, hertz);

                assert!(heard.abs() < 0.6, "{posed:?} {hertz} {heard}");
            }
        }
    }
}

#[test]
fn each_ear_hears_the_highs_a_sphere_would_let_it() {
    for bearing in [30.0_f32, 60.0, 90.0, 120.0] {
        let around_the_near_ear = (90.0 - bearing).abs().to_radians();
        let [far, near] = answers(&toward(bearing, 0.0));

        for hertz in [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0] {
            let published = at_a_sphere(10.0, around_the_near_ear, hertz).decibels();
            let heard = level(&near, hertz);

            assert!(
                (heard - published).abs() < 2.5,
                "{bearing} {hertz} {heard} {published}"
            );
        }

        for hertz in [125.0, 250.0, 500.0, 1000.0] {
            let published = at_a_sphere(10.0, PI - around_the_near_ear, hertz).decibels();
            let heard = level(&far, hertz);

            assert!(
                (heard - published).abs() < 2.5,
                "{bearing} {hertz} {heard} {published}"
            );
        }

        for hertz in [2000.0, 4000.0, 6000.0, 12_000.0] {
            let published = at_a_sphere(10.0, PI - around_the_near_ear, hertz).decibels();
            let duller = published - level(&far, hertz);

            assert!((-2.0..11.0).contains(&duller), "{bearing} {hertz} {duller}");
        }
    }
}

#[test]
fn what_is_close_to_one_ear_is_louder_there_even_in_the_lows() {
    let [far, near] = answers(&Posed {
        away: 0.25,
        ..toward(90.0, 0.0)
    });

    for hertz in [125.0, 250.0, 500.0] {
        let at_the_near = at_a_sphere(0.25, 0.0, hertz).decibels();
        let at_the_far = at_a_sphere(0.25, PI, hertz).decibels();

        assert!((level(&near, hertz) - at_the_near).abs() < 1.5, "{hertz}");
        assert!((level(&far, hertz) - at_the_far).abs() < 1.5, "{hertz}");
    }
}

#[test]
fn what_is_straight_ahead_keeps_its_colour_and_what_is_all_around_has_none() {
    let [left, right] = answers(&toward(0.0, 0.0));

    assert_eq!(left, right);

    for hertz in [60.0, 250.0, 1000.0, 2000.0, 3000.0, 4000.0, 5000.0] {
        assert!(level(&left, hertz).abs() < 1.0, "{hertz}");
    }

    for hertz in [6000.0, 7000.0, 7500.0, 8000.0, 10_000.0, 14_000.0] {
        assert!((-6.5..0.1).contains(&level(&left, hertz)), "{hertz}");
    }

    let [left, right] = answers(&Posed {
        spread: 1.0,
        ..toward(70.0, 40.0)
    });

    for hertz in [60.0, 1000.0, 4000.0, 8000.0, 14_000.0] {
        assert!(level(&left, hertz).abs() < 0.2, "{hertz}");
        assert!(level(&right, hertz).abs() < 0.2, "{hertz}");
    }
}

#[test]
fn front_is_told_from_behind_and_above_from_below() {
    let apart = |one: Posed, other: Posed, hertz: f32| {
        level(&answers(&one)[0], hertz) - level(&answers(&other)[0], hertz)
    };

    for hertz in [4000.0, 5000.0, 10_000.0, 12_000.0] {
        assert!(
            apart(toward(0.0, 0.0), toward(180.0, 0.0), hertz) > 3.0,
            "{hertz}"
        );
    }

    for hertz in [4000.0, 6000.0, 8000.0, 10_000.0] {
        assert!(
            apart(toward(0.0, 70.0), toward(0.0, -70.0), hertz) > 4.0,
            "{hertz}"
        );
    }

    let lowest_of = |height: f32| {
        let [heard, _] = answers(&toward(0.0, height));

        (45..120)
            .map(|hundreds| hundreds as f32 * 100.0)
            .min_by(|one, other| level(&heard, *one).total_cmp(&level(&heard, *other)))
            .expect("a notch")
    };

    assert!(lowest_of(-40.0) < lowest_of(0.0) && lowest_of(0.0) < lowest_of(30.0));
}

fn heard_while(hertz: f32, stands: impl Fn(f32) -> Posed) -> Vec<f32> {
    const SECONDS: usize = 2;
    const THE_TONE_BEGINS_WITHIN: usize = 4 * Block::FRAMES;

    let mut head = Head::new();
    let kernel = Kernel::new();

    (0..RATE as usize * SECONDS / Block::FRAMES)
        .flat_map(|block| {
            let first = block * Block::FRAMES;
            let at = |frame: usize| frame as f32 / RATE as f32;

            let sounds =
                std::array::from_fn(|frame| (TAU * (hertz * at(first + frame)).fract()).sin());

            head.hears(&sounds, &stands(at(first)), &kernel)
                .map(|[left, _]| left)
        })
        .skip(THE_TONE_BEGINS_WITHIN)
        .collect()
}

fn steepest_and_loudest(heard: &[f32]) -> (f32, f32) {
    let most = |most: f32, sample: f32| most.max(sample.abs());

    (
        heard
            .windows(2)
            .map(|pair| pair[1] - pair[0])
            .fold(0.0, most),
        heard.iter().copied().fold(0.0, most),
    )
}

#[test]
fn a_head_that_turns_quickly_hears_neither_a_step_nor_a_second_tone() {
    const PICTURES: f32 = 60.0;
    const DEGREES_A_SECOND: f32 = 360.0;

    for hertz in [500.0, 2000.0, 6000.0] {
        let heard = heard_while(hertz, |seconds| {
            let shown = (seconds * PICTURES).floor() / PICTURES;

            toward(shown * DEGREES_A_SECOND, 10.0)
        });
        let (steepest, loudest) = steepest_and_loudest(&heard);
        let steepest_of_the_tone = 2.0 * loudest * (PI * hertz / RATE as f32).sin();

        assert!(
            steepest < steepest_of_the_tone * 1.02,
            "{hertz} {steepest} {steepest_of_the_tone}"
        );

        let a_second = &heard[RATE as usize / 2..RATE as usize * 3 / 2];
        let eased: Vec<f32> = a_second
            .iter()
            .enumerate()
            .map(|(frame, sample)| sample * (1.0 - (TAU * frame as f32 / RATE as f32).cos()))
            .collect();
        let tone = level(&eased, hertz);

        for beside in [1.0, 2.0, 3.0].map(|times| times * PICTURES) {
            let other = level(&eased, hertz - beside).max(level(&eased, hertz + beside));

            assert!(other < tone - 38.0, "{hertz} {beside} {other} {tone}");
        }
    }
}

#[test]
fn a_sound_that_is_suddenly_elsewhere_is_heard_there_without_a_step() {
    let heard = heard_while(500.0, |seconds| {
        toward(
            if ((seconds * 8.0) as usize).is_multiple_of(2) {
                -90.0
            } else {
                90.0
            },
            0.0,
        )
    });
    let (steepest, loudest) = steepest_and_loudest(&heard);

    let steepest_of_the_tone = 2.0 * loudest * (PI * 500.0 / RATE as f32).sin();

    assert!(
        steepest < steepest_of_the_tone * 1.1,
        "{steepest} {steepest_of_the_tone}"
    );
}

#[test]
fn nothing_that_makes_no_sense_stops_the_head() {
    let mut head = Head::new();
    let kernel = Kernel::new();

    for away in [0.0, -1.0, f32::NAN, f32::INFINITY, f32::MAX] {
        for toward in [Vec3::ZERO, Vec3::NAN, Vec3::INFINITY, Vec3::splat(1e30)] {
            for spread in [0.0, f32::NAN, 7.0] {
                head.forgets();
                head.hears(
                    &[1.0; Block::FRAMES],
                    &Posed {
                        toward,
                        away,
                        spread,
                        under_water: spread,
                    },
                    &kernel,
                );
            }
        }
    }
}
