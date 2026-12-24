use std::f32::consts::PI;

use glam::Vec2;

use crate::{
    error::{Error, Result},
    parts::{DISC, FlatShape, LINE, POLYGON, Profile},
};

pub const MOST_CORNERS: usize = 1024;
pub const MOST_POINTS: usize = 4096;
pub const FARTHEST_CORNER: f32 = 1e6;
pub const MOST_CORNERS_OF_A_PROFILE: usize = 256;
const BETWEEN_CORNERS: char = ',';
const BETWEEN_OUTLINES: char = ';';
const SIDES_OF_A_DISC: usize = 128;
const RADIANS_A_SIDE_OF_AN_ARC: f32 = PI / 32.0;
const MOST_SIDES_OF_AN_ARC: usize = 32;
const LEAST_APART: f32 = 1e-5;
const FARTHEST_MITRE: f32 = 4.0;
const STRAIGHT_ON: f32 = 1e-4;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Cut {
    pub points: Vec<Vec2>,
    pub triangles: Vec<[u32; 3]>,
    pub around: Vec<Vec<u32>>,
}

pub fn corners_of(text: &str) -> Result<Vec<Vec2>> {
    let mut corners = Vec::new();

    for said in text.split(BETWEEN_CORNERS) {
        if said.trim().is_empty() {
            continue;
        }

        if corners.len() == MOST_CORNERS {
            return Err(Error::TooManyCorners { most: MOST_CORNERS });
        }

        let mut words = said.split_whitespace().map(|word| {
            word.parse::<f32>()
                .ok()
                .filter(|metres| metres.abs() <= FARTHEST_CORNER)
        });

        match (words.next(), words.next(), words.next()) {
            (Some(Some(across)), Some(Some(up)), None) => corners.push(Vec2::new(across, up)),

            _ => {
                return Err(Error::NotACorner {
                    text: said.trim().to_owned(),
                });
            }
        }
    }

    Ok(corners)
}

pub fn corners_written(corners: &[Vec2]) -> String {
    corners
        .iter()
        .map(|corner| format!("{} {}", corner.x, corner.y))
        .collect::<Vec<_>>()
        .join(", ")
}

fn without_repeats(corners: &[Vec2], closes: bool) -> Vec<Vec2> {
    let mut kept: Vec<Vec2> = Vec::with_capacity(corners.len());

    for corner in corners {
        if kept
            .last()
            .is_none_or(|last| last.distance(*corner) > LEAST_APART)
        {
            kept.push(*corner);
        }
    }

    while closes && kept.len() > 1 && kept[0].distance(kept[kept.len() - 1]) <= LEAST_APART {
        kept.pop();
    }

    kept
}

fn area_twice(points: &[Vec2]) -> f32 {
    let following = points.iter().cycle().skip(1);

    points
        .iter()
        .zip(following)
        .map(|(one, next)| one.perp_dot(*next))
        .sum()
}

fn arc(before: Vec2, corner: Vec2, after: Vec2, round: f32, points: &mut Vec<Vec2>) {
    let (back, on) = (before - corner, after - corner);

    let room = back.length().min(on.length()) / 2.0;
    let (back, on) = (back.normalize_or_zero(), on.normalize_or_zero());

    let turned = PI - back.angle_to(on).abs();
    let begins = (round * (turned / 2.0).tan()).min(room);

    if turned < STRAIGHT_ON || begins < LEAST_APART {
        points.push(corner);

        return;
    }

    let radius = begins / (turned / 2.0).tan();
    let middle = corner + (back + on).normalize_or_zero() * radius.hypot(begins);
    let from = corner + back * begins - middle;
    let turns = if back.perp_dot(on) < 0.0 {
        turned
    } else {
        -turned
    };
    let sides =
        ((turned / RADIANS_A_SIDE_OF_AN_ARC).ceil() as usize).clamp(1, MOST_SIDES_OF_AN_ARC);

    points
        .extend((0..=sides).map(|side| {
            middle + Vec2::from_angle(turns * side as f32 / sides as f32).rotate(from)
        }));
}

fn rounded(corners: &[Vec2], round: f32, closes: bool) -> Vec<Vec2> {
    if round <= 0.0 || corners.len() < 3 {
        return corners.to_vec();
    }

    let count = corners.len();
    let mut points = Vec::with_capacity(count);

    for (at, corner) in corners.iter().enumerate() {
        let is_an_end = !closes && (at == 0 || at == count - 1);
        let has_room = points.len() + (count - at) + MOST_SIDES_OF_AN_ARC < MOST_POINTS / 2;

        if is_an_end || !has_room {
            points.push(*corner);
        } else {
            let before = corners[(at + count - 1) % count];
            let after = corners[(at + 1) % count];

            arc(before, *corner, after, round, &mut points);
        }
    }

    without_repeats(&points, closes)
}

fn is_inside([a, b, c]: [Vec2; 3], point: Vec2) -> bool {
    let beside = |from: Vec2, to: Vec2| (to - from).perp_dot(point - from);

    beside(a, b) >= 0.0 && beside(b, c) >= 0.0 && beside(c, a) >= 0.0
}

fn cut_into_triangles(points: &[Vec2]) -> Vec<[u32; 3]> {
    let mut left: Vec<u32> = (0..points.len() as u32).collect();
    let mut triangles = Vec::with_capacity(points.len().saturating_sub(2));
    let mut at = 0;
    let mut passed_over = 0;
    let point = |index: u32| points[index as usize];

    while left.len() > 3 {
        let count = left.len();

        at %= count;

        let ear = [
            left[(at + count - 1) % count],
            left[at],
            left[(at + 1) % count],
        ];
        let [a, b, c] = ear.map(point);

        let bulges = (b - a).perp_dot(c - b);

        let is_an_ear = bulges > 0.0
            && !left.iter().any(|other| {
                let other = point(*other);

                other != a && other != b && other != c && is_inside([a, b, c], other)
            });

        if is_an_ear || bulges == 0.0 || passed_over > count {
            if bulges > 0.0 {
                triangles.push(ear);
            }

            left.remove(at);
            at = at.saturating_sub(1);
            passed_over = 0;
        } else {
            at += 1;
            passed_over += 1;
        }
    }

    if let [a, b, c] = left[..]
        && (point(b) - point(a)).perp_dot(point(c) - point(b)) > 0.0
    {
        triangles.push([a, b, c]);
    }

    triangles
}

fn filled(mut points: Vec<Vec2>) -> Cut {
    if area_twice(&points) < 0.0 {
        points.reverse();
    }

    let triangles = cut_into_triangles(&points);

    if triangles.is_empty() {
        return Cut::default();
    }

    Cut {
        around: vec![(0..points.len() as u32).collect()],
        triangles,
        points,
    }
}

fn outlined(said: &str) -> Result<Cut> {
    let mut points = without_repeats(&corners_of(said)?, true);

    if points.len() < 3 {
        return Err(Error::TooFewCorners {
            text: said.trim().to_owned(),
        });
    }

    if area_twice(&points) < 0.0 {
        points.reverse();
    }

    Ok(Cut {
        around: vec![(0..points.len() as u32).collect()],
        triangles: cut_into_triangles(&points),
        points,
    })
}

fn round(radius: f32, sides: usize) -> Cut {
    let turn = 2.0 * PI / sides as f32;

    Cut {
        points: (0..sides)
            .map(|side| Vec2::from_angle((side as f32 - 0.5) * turn - PI / 2.0) * radius)
            .collect(),
        triangles: (1..sides as u32 - 1)
            .map(|side| [0, side, side + 1])
            .collect(),
        around: vec![(0..sides as u32).collect()],
    }
}

impl Profile {
    pub fn outlines(&self) -> Result<Vec<Cut>> {
        if self.points.trim().is_empty() {
            return Ok(vec![round(self.radius, self.sides.max(3) as usize)]);
        }

        let cuts: Vec<Cut> = self
            .points
            .split(BETWEEN_OUTLINES)
            .filter(|said| !said.trim().is_empty())
            .map(outlined)
            .collect::<Result<_>>()?;

        if cuts.iter().map(|cut| cut.points.len()).sum::<usize>() > MOST_CORNERS_OF_A_PROFILE {
            return Err(Error::TooManyCorners {
                most: MOST_CORNERS_OF_A_PROFILE,
            });
        }

        Ok(cuts)
    }
}

fn disc(half: Vec2) -> Cut {
    let turn = 2.0 * PI / SIDES_OF_A_DISC as f32;
    let points: Vec<Vec2> = (0..SIDES_OF_A_DISC)
        .map(|side| Vec2::from_angle(side as f32 * turn) * half)
        .collect();
    let rim = SIDES_OF_A_DISC as u32;

    Cut {
        points,
        triangles: (1..rim - 1).map(|side| [0, side, side + 1]).collect(),
        around: vec![(0..rim).collect()],
    }
}

fn ways_along(points: &[Vec2], closes: bool, at: usize) -> [Vec2; 2] {
    let count = points.len();
    let way = |from: usize, to: usize| (points[to] - points[from]).normalize_or_zero();

    let before = (at > 0 || closes).then(|| way((at + count - 1) % count, at));
    let after = (at + 1 < count || closes).then(|| way(at, (at + 1) % count));

    [
        before.or(after).unwrap_or(Vec2::X),
        after.or(before).unwrap_or(Vec2::X),
    ]
}

fn beside(points: &[Vec2], closes: bool, at: usize, half: f32) -> Vec2 {
    let [before, after] = ways_along(points, closes, at).map(Vec2::perp);

    let between = (before + after).normalize_or(after);
    let stretched = (1.0 / between.dot(after).max(f32::EPSILON)).clamp(1.0, FARTHEST_MITRE);

    between * half * stretched
}

fn cap(end: Vec2, from: Vec2, half: f32) -> impl Iterator<Item = Vec2> {
    let sides = MOST_SIDES_OF_AN_ARC;

    (1..sides).map(move |side| {
        end + Vec2::from_angle(-PI * side as f32 / sides as f32).rotate(from.normalize_or_zero())
            * half
    })
}

fn turned_to_the_viewer(cut: &mut Cut) {
    for corners in &mut cut.triangles {
        let [a, b, c] = corners.map(|corner| cut.points[corner as usize]);

        if (b - a).perp_dot(c - b) < 0.0 {
            corners.swap(1, 2);
        }
    }
}

fn stroked(points: &[Vec2], closes: bool, width: f32, is_round: bool) -> Cut {
    let count = points.len();
    let half = width / 2.0;

    if count < 2 {
        return Cut::default();
    }

    let sides: Vec<Vec2> = (0..count)
        .map(|at| beside(points, closes, at, half))
        .collect();
    let left = points
        .iter()
        .zip(&sides)
        .map(|(point, side)| *point + *side);
    let right = points
        .iter()
        .zip(&sides)
        .map(|(point, side)| *point - *side);

    let mut cut = Cut {
        points: left.chain(right).collect(),
        ..Cut::default()
    };
    let (rows, joins) = (count as u32, if closes { count } else { count - 1 });

    for from in 0..joins as u32 {
        let to = (from + 1) % rows;

        cut.triangles.push([from, from + rows, to + rows]);
        cut.triangles.push([from, to + rows, to]);
    }

    if closes {
        cut.around = vec![(0..rows).rev().collect(), (rows..rows * 2).collect()];

        if area_twice(points) < 0.0 {
            cut.around.iter_mut().for_each(|ring| ring.reverse());
        }

        turned_to_the_viewer(&mut cut);

        return cut;
    }

    let mut add_a_cap = |end: usize, from: Vec2, [begins, ends]: [u32; 2]| -> Vec<u32> {
        let first = cut.points.len() as u32;

        if is_round {
            cut.points.extend(cap(points[end], from, half));
        }

        let last = cut.points.len() as u32;
        let ring: Vec<u32> = [begins]
            .into_iter()
            .chain(first..last)
            .chain([ends])
            .collect();

        cut.triangles
            .extend(ring[1..].windows(2).map(|side| [begins, side[1], side[0]]));

        ring
    };

    let far = add_a_cap(count - 1, sides[count - 1], [rows - 1, rows * 2 - 1]);
    let near = add_a_cap(0, -sides[0], [rows, 0]);

    let mut around: Vec<u32> = (0..rows - 1).chain(far).collect();

    around.extend((rows + 1..rows * 2 - 1).rev());
    around.extend(&near[..near.len() - 1]);
    around.reverse();
    cut.around = vec![around];
    turned_to_the_viewer(&mut cut);

    cut
}

impl FlatShape {
    pub fn is_drawn_by_corners(&self) -> bool {
        matches!(self.form.as_str(), POLYGON | LINE)
    }

    pub fn corners(&self) -> Result<Vec<Vec2>> {
        if self.is_drawn_by_corners() {
            return corners_of(&self.points);
        }

        let half = Vec2::new(self.wide, self.high) / 2.0;

        Ok([[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
            .map(|corner| Vec2::from(corner) * half)
            .to_vec())
    }

    pub fn cut(&self) -> Result<Cut> {
        let corners = self.corners()?;

        Ok(match self.form.as_str() {
            DISC => disc(Vec2::new(self.wide, self.high) / 2.0),

            LINE => {
                let closes = corners.len() > 3
                    && corners[0].distance(corners[corners.len() - 1]) <= LEAST_APART;
                let kept = without_repeats(&corners, closes);

                stroked(
                    &rounded(&kept, self.round, closes),
                    closes,
                    self.width,
                    self.round > 0.0,
                )
            }

            _ => filled(rounded(&without_repeats(&corners, true), self.round, true)),
        })
    }
}

impl Cut {
    pub fn bounds(&self) -> Option<[Vec2; 2]> {
        let first = *self.points.first()?;

        Some(self.points.iter().fold([first; 2], |[least, most], point| {
            [least.min(*point), most.max(*point)]
        }))
    }

    pub fn sides(&self) -> impl Iterator<Item = [Vec2; 2]> {
        self.around.iter().flat_map(|ring| {
            let following = ring.iter().cycle().skip(1);

            ring.iter()
                .zip(following)
                .map(|(from, to)| [*from, *to].map(|point| self.points[point as usize]))
        })
    }
}

#[cfg(test)]
mod tests;
