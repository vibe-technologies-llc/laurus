use std::{cmp::Ordering, mem};

use glam::{DVec2, DVec3};

use super::{
    cells::{Cells, Cornered, Face, Polygon},
    solid::Solid,
};

#[derive(Clone, Copy, Debug)]
struct Line {
    low: DVec2,
    high: DVec2,
    enters: i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Filled {
    left: usize,
    right: usize,
    times: i32,
}

struct Begun {
    filled: Filled,
    from: f64,
}

struct Laying {
    through: DVec3,
    right: DVec3,
    up: DVec3,
}

pub struct Section {
    laying: Laying,
    lines: Vec<Line>,
}

pub struct Cap {
    pub times: i32,
    pub polygon: Polygon,
}

impl Line {
    fn from(start: DVec2, end: DVec2) -> Option<Self> {
        let rises = Self {
            low: start,
            high: end,
            enters: -1,
        };
        let sinks = Self {
            low: end,
            high: start,
            enters: 1,
        };

        match start.y.total_cmp(&end.y) {
            Ordering::Less => Some(rises),
            Ordering::Equal => None,
            Ordering::Greater => Some(sinks),
        }
    }

    fn at(&self, height: f64) -> f64 {
        if height <= self.low.y {
            self.low.x
        } else if height >= self.high.y {
            self.high.x
        } else {
            self.low.x
                + (self.high.x - self.low.x) * ((height - self.low.y) / (self.high.y - self.low.y))
        }
    }

    fn crosses_at(&self, other: &Self) -> Option<f64> {
        let from = self.low.y.max(other.low.y);
        let to = self.high.y.min(other.high.y);

        if from >= to {
            return None;
        }

        let before = self.at(from) - other.at(from);
        let after = self.at(to) - other.at(to);

        (before * after < 0.0).then_some(from + (to - from) * (before / (before - after)))
    }
}

impl Laying {
    fn of(face: &Face) -> Self {
        let up = face.plane.toward.any_orthonormal_vector();

        Self {
            through: face.plane.through,
            right: up.cross(face.plane.toward),
            up,
        }
    }

    fn flat(&self, at: DVec3) -> DVec2 {
        let from = at - self.through;

        DVec2::new(from.dot(self.right), from.dot(self.up))
    }

    fn deep(&self, at: DVec2) -> DVec3 {
        self.through + self.right * at.x + self.up * at.y
    }
}

fn filled_between(standing: &[(usize, Line)]) -> Vec<Filled> {
    let mut times = 0;
    let mut filled = Vec::new();

    for pair in standing.windows(2) {
        times += pair[0].1.enters;

        if times != 0 {
            filled.push(Filled {
                left: pair[0].0,
                right: pair[1].0,
                times,
            });
        }
    }

    filled
}

impl Section {
    pub fn of(solid: &Solid, face: &Face) -> Self {
        let laying = Laying::of(face);
        let (lowest, highest) = face
            .outline
            .iter()
            .map(|corner| laying.flat(corner.at).y)
            .fold((f64::INFINITY, f64::NEG_INFINITY), |(least, most), y| {
                (least.min(y), most.max(y))
            });

        let lines = solid
            .sides
            .iter()
            .filter(|side| side.is_of_a_solid)
            .filter_map(|side| {
                let places = solid.places_of(side);
                let is_beyond = places.map(|at| face.plane.is_beyond(at));

                if is_beyond[0] == is_beyond[1] && is_beyond[1] == is_beyond[2] {
                    return None;
                }

                let crossed = |goes_beyond: bool| {
                    (0..3)
                        .find(|corner| {
                            is_beyond[*corner] != goes_beyond
                                && is_beyond[(corner + 1) % 3] == goes_beyond
                        })
                        .map(|corner| {
                            let [one, other] =
                                [corner, (corner + 1) % 3].map(|at| Cornered::bare(places[at]));

                            laying.flat(face.plane.crossed_between(&one, &other).at)
                        })
                };

                Line::from(crossed(false)?, crossed(true)?)
            })
            .filter(|line| line.high.y > lowest && line.low.y < highest)
            .collect();

        let mut section = Self { laying, lines };

        section
            .lines
            .sort_by(|one, other| one.low.y.total_cmp(&other.low.y));
        section.kept_between(lowest, highest)
    }

    fn kept_between(mut self, lowest: f64, highest: f64) -> Self {
        for line in &mut self.lines {
            let [low, high] = [lowest, highest]
                .map(|height| height.clamp(line.low.y, line.high.y))
                .map(|height| DVec2::new(line.at(height), height));

            line.low = low;
            line.high = high;
        }

        self
    }

    fn heights(&self) -> Vec<f64> {
        let mut heights: Vec<f64> = self
            .lines
            .iter()
            .flat_map(|line| [line.low.y, line.high.y])
            .collect();

        for (index, line) in self.lines.iter().enumerate() {
            heights.extend(
                self.lines[index + 1..]
                    .iter()
                    .take_while(|other| other.low.y < line.high.y)
                    .filter_map(|other| line.crosses_at(other)),
            );
        }

        heights.sort_by(f64::total_cmp);
        heights.dedup();
        heights
    }

    fn quad(&self, filled: Filled, from: f64, to: f64) -> Polygon {
        let [left, right] = [filled.left, filled.right].map(|line| self.lines[line]);

        let mut corners: Vec<DVec2> = [
            DVec2::new(left.at(from), from),
            DVec2::new(right.at(from), from),
            DVec2::new(right.at(to), to),
            DVec2::new(left.at(to), to),
        ]
        .to_vec();

        corners.dedup();

        if corners.first() == corners.last() {
            corners.pop();
        }

        corners
            .into_iter()
            .map(|corner| Cornered::bare(self.laying.deep(corner)))
            .collect()
    }

    fn quads(&self) -> Vec<Cap> {
        let heights = self.heights();
        let mut standing: Vec<(usize, Line)> = Vec::new();
        let mut coming = self.lines.iter().copied().enumerate().peekable();
        let mut begun: Vec<Begun> = Vec::new();
        let mut caps = Vec::new();

        let mut ends = |begun: Vec<Begun>, at: f64| {
            caps.extend(begun.into_iter().map(|Begun { filled, from }| Cap {
                times: filled.times,
                polygon: self.quad(filled, from, at),
            }));
        };

        for pair in heights.windows(2) {
            let [from, to] = [pair[0], pair[1]];

            let middle = f64::midpoint(from, to);

            while let Some(line) = coming.next_if(|(_, line)| line.low.y <= from) {
                standing.push(line);
            }

            standing.retain(|(_, line)| line.high.y >= to);
            standing.sort_by(|(_, one), (_, other)| one.at(middle).total_cmp(&other.at(middle)));

            let filled = filled_between(&standing);
            let (goes_on, over): (Vec<Begun>, Vec<Begun>) = mem::take(&mut begun)
                .into_iter()
                .partition(|begun| filled.contains(&begun.filled));

            ends(over, from);
            begun = goes_on;

            for filled in filled {
                if begun.iter().all(|begun| begun.filled != filled) {
                    begun.push(Begun { filled, from });
                }
            }
        }

        if let Some(last) = heights.last() {
            ends(begun, *last);
        }

        caps
    }

    pub fn caps(&self, face: &Face, cells: &Cells) -> Vec<Cap> {
        let [cell, other] = face.between;
        let besides = || (0..cells.sites.len()).filter(move |beside| *beside != other);

        self.quads()
            .into_iter()
            .map(|cap| Cap {
                polygon: cells.within(cap.polygon, cell, besides()),
                ..cap
            })
            .filter(|cap| cap.polygon.len() >= 3)
            .collect()
    }
}
