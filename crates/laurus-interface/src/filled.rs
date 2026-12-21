use std::f32::consts::TAU;

use crate::{
    laid::Rect,
    parts::{AROUND, DOWN, UP},
};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Fill {
    #[default]
    Across,
    Back,
    Down,
    Up,
    Around,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Filled {
    pub way: Fill,
    share: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Ring {
    pub middle: [f32; 2],
    pub inner: f32,
    pub outer: f32,
    pub turns: f32,
}

pub type Region = Vec<[f32; 2]>;

const LEAST_AREA: f32 = 1e-6;
const PIXELS_A_STEP_ROUND: f32 = 4.0;
const FEWEST_STEPS_ROUND: f32 = 16.0;
const MOST_STEPS_ROUND: f32 = 256.0;

impl Fill {
    pub fn named(way: &str) -> Self {
        match way {
            DOWN => Self::Down,
            UP => Self::Up,
            AROUND => Self::Around,
            _ => Self::Across,
        }
    }

    pub fn where_it_mirrors(way: &str, mirrors: bool) -> Self {
        match Self::named(way) {
            Self::Across if mirrors => Self::Back,
            way => way,
        }
    }
}

pub fn held_to_a_share(share: f32) -> f32 {
    if share.is_nan() {
        0.0
    } else {
        share.clamp(0.0, 1.0)
    }
}

fn at_the_turn(middle: [f32; 2], reach: f32, turn: f32) -> [f32; 2] {
    let (across, up) = (turn * TAU).sin_cos();

    [middle[0] + reach * across, middle[1] - reach * up]
}

fn turn_of(middle: [f32; 2], at: [f32; 2]) -> f32 {
    let turn = (at[0] - middle[0]).atan2(middle[1] - at[1]) / TAU;

    if turn < 0.0 { turn + 1.0 } else { turn }
}

fn on_the_edge(of: &Rect, turn: f32) -> [f32; 2] {
    let middle = of.middle();
    let toward = at_the_turn([0.0; 2], 1.0, turn);
    let reach = [0, 1]
        .into_iter()
        .filter(|axis| toward[*axis].abs() > f32::EPSILON)
        .map(|axis| of.size[axis] / 2.0 / toward[axis].abs())
        .fold(f32::MAX, f32::min);

    [0, 1].map(|axis| middle[axis] + toward[axis] * reach)
}

fn area_of(region: &[[f32; 2]]) -> f32 {
    let doubled: f32 = region
        .iter()
        .zip(region.iter().cycle().skip(1))
        .map(|(one, next)| one[0] * next[1] - next[0] * one[1])
        .sum();

    doubled / 2.0
}

impl Filled {
    pub fn new(way: Fill, share: f32) -> Self {
        Self {
            way,
            share: held_to_a_share(share),
        }
    }

    pub const fn share(&self) -> f32 {
        self.share
    }

    pub fn is_whole(&self) -> bool {
        self.share >= 1.0
    }

    pub fn rect_of(&self, of: &Rect) -> Rect {
        let [wide, high] = of.size;

        match self.way {
            Fill::Across => Rect {
                at: of.at,
                size: [wide * self.share, high],
            },
            Fill::Back => Rect {
                at: [of.at[0] + wide * (1.0 - self.share), of.at[1]],
                size: [wide * self.share, high],
            },
            Fill::Down => Rect {
                at: of.at,
                size: [wide, high * self.share],
            },
            Fill::Up => Rect {
                at: [of.at[0], of.at[1] + high * (1.0 - self.share)],
                size: [wide, high * self.share],
            },
            Fill::Around => *of,
        }
    }

    pub fn regions(&self, of: &Rect) -> Option<Vec<Region>> {
        if self.is_whole() {
            return None;
        }

        if self.share <= 0.0 {
            return Some(Vec::new());
        }

        if self.way != Fill::Around {
            let Rect { at, size } = self.rect_of(of);

            let to = [at[0] + size[0], at[1] + size[1]];

            return Some(vec![vec![at, [to[0], at[1]], to, [at[0], to[1]]]]);
        }

        let middle = of.middle();
        let to = [of.at[0] + of.size[0], of.at[1] + of.size[1]];
        let corners = [[to[0], of.at[1]], to, [of.at[0], to[1]], of.at];

        let mut edge = vec![[middle[0], of.at[1]]];

        edge.extend(
            corners
                .into_iter()
                .filter(|corner| turn_of(middle, *corner) < self.share),
        );
        edge.push(on_the_edge(of, self.share));

        let regions = edge
            .windows(2)
            .map(|pair| vec![middle, pair[0], pair[1]])
            .filter(|region| area_of(region).abs() > LEAST_AREA)
            .collect();

        Some(regions)
    }
}

impl Ring {
    pub fn steps(&self) -> usize {
        if self.turns <= 0.0 || self.outer <= 0.0 {
            return 0;
        }

        let round = (TAU * self.outer / PIXELS_A_STEP_ROUND)
            .ceil()
            .clamp(FEWEST_STEPS_ROUND, MOST_STEPS_ROUND);

        (round * self.turns).ceil().max(1.0) as usize
    }

    pub fn at(&self, step: usize, reach: f32) -> [f32; 2] {
        let turn = self.turns * step as f32 / self.steps().max(1) as f32;

        at_the_turn(self.middle, reach, turn)
    }
}

#[cfg(test)]
mod tests {
    use super::{Fill, Filled, area_of, held_to_a_share};
    use crate::laid::Rect;

    const WHOLE: Rect = Rect {
        at: [10.0, 20.0],
        size: [100.0, 60.0],
    };

    fn covered(filled: &Filled) -> f32 {
        filled.regions(&WHOLE).map_or(6000.0, |regions| {
            regions.iter().map(|region| area_of(region).abs()).sum()
        })
    }

    #[test]
    fn a_share_out_of_its_range_is_held_to_it() {
        assert_eq!(held_to_a_share(1.5), 1.0);
        assert_eq!(held_to_a_share(-0.5), 0.0);
        assert_eq!(held_to_a_share(f32::NAN), 0.0);
        assert_eq!(
            Filled::new(Fill::Around, 7.0),
            Filled::new(Fill::Around, 1.0)
        );
    }

    #[test]
    fn what_is_filled_around_covers_its_share_of_a_square_and_starts_at_the_top() {
        let square = Rect {
            at: [0.0; 2],
            size: [100.0; 2],
        };

        let eighth = Filled::new(Fill::Around, 0.125)
            .regions(&square)
            .expect("a part of it");
        let half: f32 = Filled::new(Fill::Around, 0.5)
            .regions(&square)
            .expect("a part of it")
            .iter()
            .map(|region| area_of(region).abs())
            .sum();

        let [one] = &eighth[..] else {
            panic!("one piece, {eighth:?}");
        };
        let far: f32 = [100.0, 0.0]
            .iter()
            .zip(&one[2])
            .map(|(meant, is)| (meant - is).abs())
            .sum();

        assert_eq!(one[..2], [[50.0, 50.0], [50.0, 0.0]]);
        assert!(far < 1e-3, "{one:?}");
        assert!((half - 5000.0).abs() < 1e-2, "{half}");
    }

    #[test]
    fn every_way_covers_nothing_at_none_and_all_when_whole() {
        for way in [Fill::Across, Fill::Back, Fill::Down, Fill::Up, Fill::Around] {
            let none = Filled::new(way, 0.0);
            let whole = Filled::new(way, 1.0);

            assert_eq!(none.regions(&WHOLE), Some(Vec::new()));
            assert_eq!(whole.regions(&WHOLE), None);
            assert_eq!(covered(&whole), 6000.0);
        }

        let up = Filled::new(Fill::Up, 0.25).rect_of(&WHOLE);

        assert_eq!(up.at, [10.0, 65.0]);
        assert_eq!(up.size, [100.0, 15.0]);
        assert_eq!(covered(&Filled::new(Fill::Down, 0.5)), 3000.0);
    }
}
