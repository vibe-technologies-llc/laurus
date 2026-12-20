use std::{
    array,
    f32::consts::{SQRT_2, TAU},
};

use crate::RATE;

const FRAMES: f32 = RATE as f32;
const DECIBELS_OF_TEN_TIMES_THE_ROOT: f32 = 40.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Section {
    ahead: [f32; 3],
    back: [f32; 2],
}

#[derive(Clone, Copy)]
pub struct Abreast<const LANES: usize> {
    ahead: [[f32; LANES]; 3],
    back: [[f32; LANES]; 2],
}

#[derive(Clone, Copy)]
pub struct Passed<const LANES: usize> {
    pub once: [f32; LANES],
    pub twice: [f32; LANES],
}

impl Section {
    pub const PLAIN: Self = Self {
        ahead: [1.0, 0.0, 0.0],
        back: [0.0; 2],
    };

    fn over(whole: f32, ahead: [f32; 3], back: [f32; 2]) -> Self {
        Self {
            ahead: ahead.map(|weight| weight / whole),
            back: back.map(|weight| weight / whole),
        }
    }

    pub fn leaning(turns_at: f32, above: f32, above_unheard: f32) -> Self {
        let (highs, highs_unheard) = (2.0 * FRAMES * above, 2.0 * FRAMES * above_unheard);

        Self::over(
            turns_at + highs_unheard,
            [turns_at + highs, turns_at - highs, 0.0],
            [turns_at - highs_unheard, 0.0],
        )
    }

    pub fn bell(at: f32, narrow_by: f32, decibels: f32) -> Self {
        let root = 10.0_f32.powf(decibels / DECIBELS_OF_TEN_TIMES_THE_ROOT);
        let (sine, cosine) = (TAU * at / FRAMES).sin_cos();
        let wide = sine / (2.0 * narrow_by);

        Self::over(
            1.0 + wide / root,
            [1.0 + wide * root, -2.0 * cosine, 1.0 - wide * root],
            [-2.0 * cosine, 1.0 - wide / root],
        )
    }

    pub fn shelf_above(at: f32, decibels: f32) -> Self {
        let root = 10.0_f32.powf(decibels / DECIBELS_OF_TEN_TIMES_THE_ROOT);
        let (sine, cosine) = (TAU * at / FRAMES).sin_cos();

        let wide = sine * SQRT_2 * root.sqrt();
        let (more, less) = (root + 1.0, root - 1.0);

        Self::over(
            more - less * cosine + wide,
            [
                root * (more + less * cosine + wide),
                -2.0 * root * (less + more * cosine),
                root * (more + less * cosine - wide),
            ],
            [2.0 * (less - more * cosine), more - less * cosine - wide],
        )
    }
}

impl<const LANES: usize> Abreast<LANES> {
    pub const PLAIN: Self = Self {
        ahead: [[1.0; LANES], [0.0; LANES], [0.0; LANES]],
        back: [[0.0; LANES]; 2],
    };

    pub fn of(each: [Section; LANES]) -> Self {
        Self {
            ahead: array::from_fn(|taken| array::from_fn(|lane| each[lane].ahead[taken])),
            back: array::from_fn(|taken| array::from_fn(|lane| each[lane].back[taken])),
        }
    }

    #[inline]
    pub fn pass(
        &self,
        now: [f32; LANES],
        came: &Passed<LANES>,
        went: &Passed<LANES>,
    ) -> [f32; LANES] {
        array::from_fn(|lane| {
            self.ahead[0][lane] * now[lane]
                + self.ahead[1][lane] * came.once[lane]
                + self.ahead[2][lane] * came.twice[lane]
                - self.back[0][lane] * went.once[lane]
                - self.back[1][lane] * went.twice[lane]
        })
    }
}

impl<const LANES: usize> Passed<LANES> {
    pub const NOTHING: Self = Self {
        once: [0.0; LANES],
        twice: [0.0; LANES],
    };

    #[inline]
    pub fn takes(&mut self, now: [f32; LANES]) {
        self.twice = self.once;
        self.once = now;
    }
}
