use std::f64::consts::FRAC_1_SQRT_2;

use crate::{
    developing::MIDDLE_GREY,
    matrix::Matrix,
    primaries::{Chromaticity, Primaries, adaptation},
    transfer::Transfer,
};

pub(crate) const BRIGHTEST_GRADED: f64 = 65_504.0;
const FARTHEST_IN_A_PICTURE: f64 = FRAC_1_SQRT_2;

const KELVIN_OF_DAYLIGHT: f64 = 6504.0;
const MIREDS_OF_A_KELVIN: f64 = 1e6;
const MIREDS_OF_ALL_THE_WARMTH: f64 = 100.0;
const MIREDS_EITHER_SIDE: f64 = 1.0;
const AWAY_FROM_THE_BLACK_BODIES: f64 = 0.02;

pub(crate) const CONSTANTS: [(&str, f64); 2] = [
    ("BRIGHTEST_GRADED", BRIGHTEST_GRADED),
    ("FARTHEST_IN_A_PICTURE", FARTHEST_IN_A_PICTURE),
];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Grade {
    pub lift: [f32; 3],
    pub gamma: [f32; 3],
    pub gain: [f32; 3],
    pub contrast: f32,
    pub saturation: f32,
    pub warmth: f32,
    pub tint: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vignette {
    pub strength: f32,
    pub reach: f32,
}

fn between(from: f32, to: f32, share: f32) -> f32 {
    from + (to - from) * share
}

fn each_between(from: [f32; 3], to: [f32; 3], share: f32) -> [f32; 3] {
    [0, 1, 2].map(|channel| between(from[channel], to[channel], share))
}

pub(crate) fn brightest_of(light: [f64; 3]) -> f64 {
    light.into_iter().fold(f64::MIN, f64::max)
}

pub(crate) fn contrasted(light: [f64; 3], by: f64) -> [f64; 3] {
    let brightest = brightest_of(light);

    if brightest <= 0.0 {
        return light;
    }

    let shown = (brightest / MIDDLE_GREY).powf(by - 1.0);

    light.map(|part| part * shown)
}

fn raised(light: f64, gamma: f64) -> f64 {
    if light.abs() > 1.0 {
        light.signum() * ((light.abs() - 1.0) / gamma + 1.0)
    } else {
        light.signum() * light.abs().powf(1.0 / gamma)
    }
}

fn on_the_uniform_scale(Chromaticity { x, y }: Chromaticity) -> [f64; 2] {
    let under = 12.0 * y - 2.0 * x + 3.0;

    [4.0 * x / under, 6.0 * y / under]
}

fn off_the_uniform_scale([u, v]: [f64; 2]) -> Chromaticity {
    let under = 2.0 * u - 8.0 * v + 4.0;

    Chromaticity::at(3.0 * u / under, 2.0 * v / under)
}

fn of_mireds(mireds: f64) -> [f64; 2] {
    on_the_uniform_scale(Chromaticity::of_a_black_body(MIREDS_OF_A_KELVIN / mireds))
}

impl Grade {
    pub const NEUTRAL: Self = Self {
        lift: [0.0; 3],
        gamma: [1.0; 3],
        gain: [1.0; 3],
        contrast: 1.0,
        saturation: 1.0,
        warmth: 0.0,
        tint: 0.0,
    };

    #[must_use]
    pub fn between(self, to: Self, share: f32) -> Self {
        Self {
            lift: each_between(self.lift, to.lift, share),
            gamma: each_between(self.gamma, to.gamma, share),
            gain: each_between(self.gain, to.gain, share),
            contrast: between(self.contrast, to.contrast, share),
            saturation: between(self.saturation, to.saturation, share),
            warmth: between(self.warmth, to.warmth, share),
            tint: between(self.tint, to.tint, share),
        }
    }

    pub fn lifted_to(self) -> [f64; 3] {
        self.lift
            .map(|lift| Transfer::Srgb.decoded(f64::from(lift)))
    }

    pub fn balance(self) -> Option<Matrix> {
        if self.warmth == 0.0 && self.tint == 0.0 {
            return Some(Matrix::IDENTITY);
        }

        let daylight = MIREDS_OF_A_KELVIN / KELVIN_OF_DAYLIGHT;
        let warmth = f64::from(self.warmth) * MIREDS_OF_ALL_THE_WARMTH;

        let [at, warmed, before, after] = [0.0, warmth, -MIREDS_EITHER_SIDE, MIREDS_EITHER_SIDE]
            .map(|mireds| of_mireds(daylight + mireds));

        let [along, up] = [after[0] - before[0], after[1] - before[1]];

        let long = along.hypot(up);
        let toward_magenta = [up / long, -along / long]
            .map(|part| part * f64::from(self.tint) * AWAY_FROM_THE_BLACK_BODIES);

        let white = on_the_uniform_scale(Primaries::WORKING.white);
        let seen_as = off_the_uniform_scale(
            [0, 1].map(|axis| white[axis] + warmed[axis] - at[axis] + toward_magenta[axis]),
        );

        Some(
            Primaries::WORKING.from_xyz()?
                * adaptation(Primaries::WORKING.white, seen_as)?
                * Primaries::WORKING.to_xyz()?,
        )
    }

    pub fn graded(self, light: [f64; 3]) -> Option<[f64; 3]> {
        let held = light.map(|part| part.clamp(0.0, BRIGHTEST_GRADED));
        let balanced = self.balance()? * held;
        let lifted_to = self.lifted_to();

        let led = [0, 1, 2].map(|channel| {
            let part = balanced[channel];
            let lifted = part + lifted_to[channel] * (1.0 - part);

            raised(
                lifted * f64::from(self.gain[channel]),
                f64::from(self.gamma[channel]),
            )
        });

        let contrasted = contrasted(led, f64::from(self.contrast));
        let weights = Primaries::WORKING.luminance_weights()?;

        let grey: f64 = (0..3)
            .map(|channel| contrasted[channel] * weights[channel])
            .sum();

        Some(contrasted.map(|part| {
            (grey + (part - grey) * f64::from(self.saturation))
                .clamp(-BRIGHTEST_GRADED, BRIGHTEST_GRADED)
        }))
    }
}

impl Vignette {
    pub const NONE: Self = Self {
        strength: 0.0,
        reach: 0.6,
    };

    #[must_use]
    pub fn between(self, to: Self, share: f32) -> Self {
        Self {
            strength: between(self.strength, to.strength, share),
            reach: between(self.reach, to.reach, share),
        }
    }

    pub fn left_at(self, [across, down]: [f64; 2]) -> f64 {
        let far = (across * 2.0 - 1.0).hypot(down * 2.0 - 1.0) * FARTHEST_IN_A_PICTURE;
        let reach = f64::from(self.reach);

        let into = ((far - (1.0 - reach)) / reach).clamp(0.0, 1.0);

        1.0 - f64::from(self.strength) * into * into * (3.0 - 2.0 * into)
    }
}

#[cfg(test)]
mod tests {
    use super::{Grade, Vignette, on_the_uniform_scale};
    use crate::{
        primaries::{Chromaticity, Primaries},
        transfer::Transfer,
    };

    const GREY: [f64; 3] = [0.18; 3];
    const SKIN: [f64; 3] = [0.42, 0.27, 0.19];

    fn graded(grade: Grade, light: [f64; 3]) -> [f64; 3] {
        grade.graded(light).expect("a grade")
    }

    fn close(found: [f64; 3], wanted: [f64; 3], tolerance: f64) -> bool {
        (0..3).all(|part| (found[part] - wanted[part]).abs() < tolerance)
    }

    fn luminance([red, green, blue]: [f64; 3]) -> f64 {
        let [of_red, of_green, of_blue] = Primaries::WORKING.luminance_weights().expect("weights");

        red * of_red + green * of_green + blue * of_blue
    }

    #[test]
    fn a_neutral_grade_leaves_every_light_as_it_was() {
        for light in [[0.0; 3], GREY, SKIN, [1.0; 3], [40.0, 3.0, 0.5]] {
            let found = graded(Grade::NEUTRAL, light);

            assert!(close(found, light, 1e-12), "{light:?} {found:?}");
        }
    }

    #[test]
    fn a_lift_raises_black_to_the_signal_it_says_and_leaves_white_where_it_is() {
        let grade = Grade {
            lift: [0.1, 0.0, -0.1],
            ..Grade::NEUTRAL
        };

        let [red, green, blue] = graded(grade, [0.0; 3]);

        assert!((Transfer::Srgb.encoded(red) - 0.1).abs() < 1e-7);
        assert!(green.abs() < 1e-12);
        assert!((Transfer::Srgb.encoded(blue) + 0.1).abs() < 1e-7);
        assert!(close(graded(grade, [1.0; 3]), [1.0; 3], 1e-12));
    }

    #[test]
    fn a_gamma_moves_what_lies_between_black_and_white_and_neither_of_them() {
        let grade = Grade {
            gamma: [2.0, 1.0, 0.5],
            ..Grade::NEUTRAL
        };

        assert!(close(graded(grade, [0.25; 3]), [0.5, 0.25, 0.0625], 1e-12));
        assert!(close(graded(grade, [0.0; 3]), [0.0; 3], 1e-12));
        assert!(close(graded(grade, [1.0; 3]), [1.0; 3], 1e-12));
        assert!(close(graded(grade, [5.0; 3]), [3.0, 5.0, 9.0], 1e-12));
    }

    #[test]
    fn a_gain_multiplies_a_channel_however_bright_it_is() {
        let grade = Grade {
            gain: [2.0, 1.0, 0.5],
            ..Grade::NEUTRAL
        };

        for bright in [0.01, 0.18, 1.0, 30.0] {
            let wanted = [2.0 * bright, bright, 0.5 * bright];

            assert!(close(graded(grade, [bright; 3]), wanted, 1e-12 * bright));
        }
    }

    #[test]
    fn a_contrast_turns_about_middle_grey_and_keeps_every_hue() {
        let grade = Grade {
            contrast: 1.5,
            ..Grade::NEUTRAL
        };

        let [red, green, blue] = graded(grade, SKIN);

        assert!(close(graded(grade, GREY), GREY, 1e-12));
        assert!(close(graded(grade, [0.72; 3]), [1.44; 3], 1e-12));
        assert!(close(graded(grade, [0.045; 3]), [0.0225; 3], 1e-12));
        assert!((red / green - SKIN[0] / SKIN[1]).abs() < 1e-12);
        assert!((blue / green - SKIN[2] / SKIN[1]).abs() < 1e-12);
    }

    #[test]
    fn no_saturation_is_a_grey_as_bright_and_more_of_it_parts_the_channels() {
        let with = |saturation| {
            graded(
                Grade {
                    saturation,
                    ..Grade::NEUTRAL
                },
                SKIN,
            )
        };

        let [none, twice] = [with(0.0), with(2.0)];
        let grey = luminance(SKIN);

        assert!(close(none, [grey; 3], 1e-12));
        assert!(((twice[0] - twice[2]) / (SKIN[0] - SKIN[2]) - 2.0).abs() < 1e-12);
        assert!((luminance(twice) - grey).abs() < 1e-12);
    }

    #[test]
    fn warmth_leads_white_along_the_colours_of_what_glows_and_keeps_it_as_bright() {
        let with = |warmth, tint| {
            graded(
                Grade {
                    warmth,
                    tint,
                    ..Grade::NEUTRAL
                },
                [1.0; 3],
            )
        };
        let chromaticity = |light: [f64; 3]| {
            let [x, y, z] = Primaries::WORKING.to_xyz().expect("a matrix") * light;

            on_the_uniform_scale(Chromaticity::at(x / (x + y + z), y / (x + y + z)))
        };

        let white = on_the_uniform_scale(Chromaticity::D65);
        let moved = |light| {
            let [u, v] = chromaticity(light);

            [u - white[0], v - white[1]]
        };
        let from = on_the_uniform_scale(Chromaticity::of_a_black_body(6504.0));
        let to = on_the_uniform_scale(Chromaticity::of_a_black_body(1e6 / (1e6 / 6504.0 + 100.0)));

        let warm = moved(with(1.0, 0.0));
        let magenta = moved(with(0.0, 1.0));

        assert!((warm[0] - (to[0] - from[0])).abs() < 1e-6, "{warm:?}");
        assert!((warm[1] - (to[1] - from[1])).abs() < 1e-6, "{warm:?}");
        assert!((magenta[0].hypot(magenta[1]) - 0.02).abs() < 1e-6);
        assert!(magenta[0] > 0.0 && magenta[1] < 0.0, "{magenta:?}");

        for (warmth, tint) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            assert!((luminance(with(warmth, tint)) - 1.0).abs() < 1e-9);
        }

        let [red, _, blue] = with(1.0, 0.0);
        let [_, green, _] = with(0.0, -1.0);

        assert!(red > 1.1 && blue < 0.7, "{red} {blue}");
        assert!(green > 1.03, "{green}");
    }

    #[test]
    fn half_way_between_two_grades_every_number_is_half_way() {
        let grade = Grade {
            lift: [0.2, 0.0, 0.0],
            gamma: [2.0, 1.0, 1.0],
            gain: [1.0, 3.0, 1.0],
            contrast: 2.0,
            saturation: 0.0,
            warmth: -1.0,
            tint: 0.5,
        };

        let half = Grade::NEUTRAL.between(grade, 0.5);

        assert_eq!(half.lift, [0.1, 0.0, 0.0]);
        assert_eq!(half.gamma, [1.5, 1.0, 1.0]);
        assert_eq!(half.gain, [1.0, 2.0, 1.0]);
        assert_eq!((half.contrast, half.saturation), (1.5, 0.5));
        assert_eq!((half.warmth, half.tint), (-0.5, 0.25));
        assert_eq!(Grade::NEUTRAL.between(grade, 1.0), grade);
        assert_eq!(Grade::NEUTRAL.between(grade, 0.0), Grade::NEUTRAL);
    }

    #[test]
    fn whatever_a_grade_may_say_no_light_becomes_what_is_no_number() {
        for (saturation, contrast, gamma, lift) in [
            (4.0, 4.0, 0.2, 0.5),
            (0.0, 0.25, 5.0, -0.5),
            (4.0, 0.25, 0.2, -0.5),
        ] {
            let grade = Grade {
                lift: [lift, -lift, lift],
                gamma: [gamma; 3],
                gain: [16.0, 0.0, 16.0],
                contrast,
                saturation,
                warmth: 1.0,
                tint: -1.0,
            };

            for light in [0.0, 1e-30, 1e-6, 0.18, 1.0, 1e4, 1e30] {
                let found = graded(grade, [light, 0.0, light]);

                assert!(
                    found.iter().all(|part| (*part as f32).is_finite()),
                    "{light} {found:?}"
                );
            }
        }
    }

    #[test]
    fn a_vignette_leaves_the_middle_and_takes_as_much_as_it_says_from_every_corner() {
        let vignette = Vignette {
            strength: 0.8,
            reach: 0.5,
        };

        assert!((vignette.left_at([0.5, 0.5]) - 1.0).abs() < 1e-12);

        for corner in [[0.0, 0.0], [1.0, 0.0], [0.0, 1.0], [1.0, 1.0]] {
            assert!((vignette.left_at(corner) - 0.2).abs() < 1e-7);
        }

        let [side, top] = [[1.0, 0.5], [0.5, 0.0]].map(|at| vignette.left_at(at));
        let farther = Vignette {
            reach: 1.0,
            ..vignette
        };

        assert!((side - top).abs() < 1e-12 && side > 0.2 && side < 1.0);
        assert!(farther.left_at([0.7, 0.5]) < vignette.left_at([0.7, 0.5]));
        assert!((Vignette::NONE.left_at([0.0, 0.0]) - 1.0).abs() < f64::EPSILON);
    }
}
