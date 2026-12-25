use std::f32::consts::FRAC_PI_2;

use glam::Vec3;

use super::met::held_back;

const METRES_LOOKED_AHEAD: f32 = 0.02;
const METRES_THEY_PART_IN_A_STEP: f32 = 0.004;
const LEAST_METRES_APART: f32 = 0.004;
const SHARE_OF_THEIR_THICKNESS_THEY_NEVER_PASS: f32 = 0.5;
const MOST_LOOKS_ALONG_A_TURN: usize = 128;
const MOST_CROSSED_BY_A_STRAND: usize = 24;
const TIMES_THE_MEAN_A_CELL_IS_WIDE: f32 = 2.0;
const LEAST_SHARE_OF_THE_LONGEST_A_CELL_IS_WIDE: f32 = 0.25;
const SMALLEST_CELL: f32 = 0.02;
const SHORTEST_WAY_OUT: f32 = 1e-6;
const LEAST_LIGHTNESS: f32 = 1e-9;
const SINE_SQUARED_OF_WHAT_LIES_ALONG: f32 = 1e-4;
const SHARE_THAT_SLIDES_WHERE_IT_WOULD_ROLL: f32 = 0.1;
const SHARE_IT_LEANS_BY_ITS_LAY: f32 = 0.08;
const RADIANS_OF_ITS_LAY_A_STRAND: f32 = 2.399_963;
const NOWHERE: u32 = u32::MAX;

pub(super) type Ends = [Vec3; 2];

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Strand {
    pub of: u32,
    pub ends: [u32; 2],
    pub at: Ends,
    pub speeds: Ends,
    pub thick: f32,
    pub friction: f32,
    pub is_of_a_cloth: bool,
    pub rope: u64,
    pub along: [f32; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Crossing {
    pub of: [u32; 2],
    pub ends: [[u32; 2]; 2],
    apart: f32,
    away: f32,
    friction: f32,
    lay: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Turned {
    pub before: [Ends; 2],
    pub now: [Ends; 2],
    pub lightness: [[f32; 2]; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Nearest {
    shares: [f32; 2],
    out: Vec3,
}

struct Kept {
    toward: Vec3,
    by: f32,
    shares: [f32; 2],
}

fn on([from, to]: Ends, share: f32) -> Vec3 {
    from + (to - from) * share
}

fn share_within(part: f32, whole: f32) -> f32 {
    if whole > 0.0 {
        (part / whole).clamp(0.0, 1.0)
    } else {
        0.0
    }
}

fn nearest_between(one: Ends, other: Ends) -> Nearest {
    let along = one[1] - one[0];
    let across = other[1] - other[0];
    let from = one[0] - other[0];

    let long = along.length_squared();
    let wide = across.length_squared();
    let shared = along.dot(across);
    let begins = along.dot(from);
    let meets = across.dot(from);

    let spreads = long * wide - shared * shared;
    let own = if spreads > SINE_SQUARED_OF_WHAT_LIES_ALONG * long * wide {
        ((shared * meets - begins * wide) / spreads).clamp(0.0, 1.0)
    } else {
        let begin = share_within(-begins, long);
        let end = share_within((other[1] - one[0]).dot(along), long);

        begin.midpoint(end)
    };

    let its = share_within(meets + shared * own, wide);
    let own = share_within(shared * its - begins, long);

    Nearest {
        shares: [own, its],
        out: from + along * own - across * its,
    }
}

fn ends_at_a_share(before: Ends, now: Ends, share: f32) -> Ends {
    [before[0].lerp(now[0], share), before[1].lerp(now[1], share)]
}

fn farthest_it_goes(before: &[Ends; 2], now: &[Ends; 2]) -> f32 {
    let begins = now[0][0] - before[0][0];
    let ends = now[0][1] - before[0][1];
    let its_begins = now[1][0] - before[1][0];
    let its_ends = now[1][1] - before[1][1];

    begins
        .distance_squared(its_begins)
        .max(begins.distance_squared(its_ends))
        .max(ends.distance_squared(its_begins))
        .max(ends.distance_squared(its_ends))
        .sqrt()
}

fn faces_as_they_cross(one: Ends, other: Ends) -> Vec3 {
    let along = (one[1] - one[0]).normalize_or(Vec3::X);
    let across = (other[1] - other[0]).normalize_or(Vec3::X);

    along
        .cross(across)
        .try_normalize()
        .unwrap_or_else(|| along.any_orthonormal_vector())
}

fn first_met(before: &[Ends; 2], now: &[Ends; 2], never_nearer: f32) -> Option<(Nearest, Vec3)> {
    let goes = farthest_it_goes(before, now);
    let mut gone = 0.0;

    for _ in 0..MOST_LOOKS_ALONG_A_TURN {
        let one = ends_at_a_share(before[0], now[0], gone);
        let other = ends_at_a_share(before[1], now[1], gone);

        let nearest = nearest_between(one, other);
        let away = nearest.out.length();

        if away <= never_nearer {
            let toward = if away > SHORTEST_WAY_OUT {
                nearest.out / away
            } else {
                faces_as_they_cross(one, other)
            };

            return Some((nearest, toward));
        }

        gone += (away - never_nearer * 0.5) / goes;

        if gone.is_nan() || gone >= 1.0 {
            return None;
        }
    }

    None
}

fn is_beside(one: &Strand, other: &Strand) -> bool {
    let between = (one.along[0] - other.along[1]).max(other.along[0] - one.along[1]);

    between <= (one.thick + other.thick) * FRAC_PI_2 || between <= 0.0
}

fn cell_of(at: Vec3, cell: f32) -> [i32; 3] {
    let cells = (at / cell).floor();

    [cells.x as i32, cells.y as i32, cells.z as i32]
}

fn fastest_between(one: Ends, other: Ends) -> f32 {
    farthest_it_goes(&[[Vec3::ZERO; 2]; 2], &[one, other])
}

pub(super) fn near_one_another(
    strands: &[Strand],
    seconds: f32,
    may_meet: impl Fn(&Strand, &Strand) -> bool,
) -> Vec<Crossing> {
    let drifts = strands
        .iter()
        .flat_map(|strand| strand.speeds)
        .sum::<Vec3>()
        / (strands.len().max(1) * 2) as f32;
    let boxes: Vec<Ends> = strands
        .iter()
        .map(|strand| {
            let goes = strand.speeds[0]
                .distance(drifts)
                .max(strand.speeds[1].distance(drifts));
            let around = Vec3::splat(
                strand.thick.max(LEAST_METRES_APART * 0.5)
                    + goes * seconds
                    + METRES_LOOKED_AHEAD * 0.5,
            );
            let [from, to] = strand.at;

            [from.min(to) - around, from.max(to) + around]
        })
        .collect();

    let widest = |[least, most]: &Ends| (*most - *least).max_element();
    let longest = boxes.iter().map(widest).fold(0.0, f32::max);
    let mean = boxes.iter().map(widest).sum::<f32>() / boxes.len().max(1) as f32;

    let cell = (mean * TIMES_THE_MEAN_A_CELL_IS_WIDE)
        .max(longest * LEAST_SHARE_OF_THE_LONGEST_A_CELL_IS_WIDE)
        .max(SMALLEST_CELL);

    let mut held: Vec<([i32; 3], bool, u32)> = Vec::with_capacity(strands.len() * 4);

    for ((of, strand), index) in boxes.iter().zip(strands).zip(0..) {
        let from = cell_of(of[0], cell);
        let to = cell_of(of[1], cell);

        for x in from[0]..=to[0] {
            for y in from[1]..=to[1] {
                for z in from[2]..=to[2] {
                    held.push(([x, y, z], strand.is_of_a_cloth, index));
                }
            }
        }
    }

    held.sort_unstable();

    let mut near = Vec::new();

    for all in held.chunk_by(|one, other| one.0 == other.0) {
        let ropes = all.partition_point(|(_, is_of_a_cloth, _)| !is_of_a_cloth);

        for (place, (cell_of_both, _, one)) in all[..ropes].iter().enumerate() {
            for (_, _, other) in &all[place + 1..] {
                let [first, second] = [*one.min(other), *one.max(other)];
                let own = boxes[first as usize];
                let its = boxes[second as usize];

                let begins = own[0].max(its[0]);

                let is_found_here = begins.cmple(own[1].min(its[1])).all()
                    && cell_of(begins, cell) == *cell_of_both;

                if !is_found_here {
                    continue;
                }

                near.extend(
                    crossing(
                        &strands[first as usize],
                        &strands[second as usize],
                        seconds,
                        &may_meet,
                    )
                    .map(|crossing| ([first, second], crossing)),
                );
            }
        }
    }

    nearest_few(near)
}

fn crossing(
    one: &Strand,
    other: &Strand,
    seconds: f32,
    may_meet: impl Fn(&Strand, &Strand) -> bool,
) -> Option<Crossing> {
    let is_one_rope = !one.is_of_a_cloth && !other.is_of_a_cloth && one.rope == other.rope;

    if !may_meet(one, other) || is_one_rope && is_beside(one, other) {
        return None;
    }

    let apart = (one.thick + other.thick).max(LEAST_METRES_APART);
    let nears = fastest_between(one.speeds, other.speeds) * seconds;
    let away = nearest_between(one.at, other.at).out.length();

    (away <= apart + nears + METRES_LOOKED_AHEAD).then(|| Crossing {
        of: [one.of, other.of],
        ends: [one.ends, other.ends],
        apart,
        away,
        friction: (one.friction * other.friction).sqrt(),
        lay: (!one.is_of_a_cloth && !other.is_of_a_cloth)
            .then(|| (one.ends[0] + other.ends[0]) as f32 * RADIANS_OF_ITS_LAY_A_STRAND),
    })
}

fn nearest_few(mut near: Vec<([u32; 2], Crossing)>) -> Vec<Crossing> {
    near.sort_unstable_by(|([one, with], crossing), ([other, its], its_crossing)| {
        one.cmp(other)
            .then_with(|| crossing.away.total_cmp(&its_crossing.away))
            .then_with(|| with.cmp(its))
    });

    let (mut of, mut met) = (NOWHERE, 0);

    near.retain(|([one, _], _)| {
        met = if *one == of { met + 1 } else { 1 };
        of = *one;
        met <= MOST_CROSSED_BY_A_STRAND
    });
    near.sort_unstable_by_key(|(pair, _)| *pair);
    near.into_iter().map(|(_, crossing)| crossing).collect()
}

impl Crossing {
    fn is_kept(&self, turned: &Turned, share: f32) -> Option<Kept> {
        let least = self
            .apart
            .min(self.away + METRES_THEY_PART_IN_A_STEP * share);
        let [one, other] = turned.now;

        if let Some((met, toward)) = first_met(
            &turned.before,
            &turned.now,
            self.apart * SHARE_OF_THEIR_THICKNESS_THEY_NEVER_PASS,
        ) {
            let above = (on(one, met.shares[0]) - on(other, met.shares[1])).dot(toward);

            if above < least {
                return Some(Kept {
                    toward,
                    by: least - above,
                    shares: met.shares,
                });
            }
        }

        let nearest = nearest_between(one, other);
        let away = nearest.out.length();

        (away < least && away > SHORTEST_WAY_OUT).then(|| Kept {
            toward: nearest.out / away,
            by: least - away,
            shares: nearest.shares,
        })
    }

    fn rolls(&self, now: [Ends; 2], toward: Vec3, by: f32, holds: Vec3) -> Vec3 {
        let Some(lay) = self.lay else {
            return Vec3::ZERO;
        };

        let along = (now[0][1] - now[0][0]).normalize_or_zero();
        let across = (now[1][1] - now[1][0]).normalize_or_zero();
        let aside = toward.cross(along);

        let lies_along = along.dot(across).powi(2);

        let is_let_go = aside.dot(holds) * (1.0 - SHARE_THAT_SLIDES_WHERE_IT_WOULD_ROLL);
        let leans = by * SHARE_IT_LEANS_BY_ITS_LAY * lay.sin();

        aside * ((is_let_go + leans) * lies_along)
    }

    pub fn pushes(&self, turned: &Turned, share: f32) -> Option<[[Vec3; 2]; 2]> {
        let Kept { toward, by, shares } = self.is_kept(turned, share)?;

        let [own, its] = shares;
        let [light, others] = turned.lightness;

        let parts = [1.0 - own, own, 1.0 - its, its];
        let gives = [
            parts[0] * light[0],
            parts[1] * light[1],
            parts[2] * others[0],
            parts[3] * others[1],
        ];

        let yields =
            parts[0] * gives[0] + parts[1] * gives[1] + parts[2] * gives[2] + parts[3] * gives[3];

        if yields < LEAST_LIGHTNESS {
            return None;
        }

        let went = on(turned.now[0], own) - on(turned.before[0], own);
        let came = on(turned.now[1], its) - on(turned.before[1], its);

        let holds = held_back(went - came, toward, by, self.friction);
        let push = (toward * by + self.rolls(turned.now, toward, by, holds) - holds) / yields;

        Some([
            [push * gives[0], push * gives[1]],
            [push * -gives[2], push * -gives[3]],
        ])
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::{Ends, Strand, Turned, near_one_another, nearest_between};

    const SECONDS: f32 = 1.0 / 60.0;

    fn strand(of: u32, at: Ends, speed: Vec3) -> Strand {
        Strand {
            of,
            ends: [0, 1],
            at,
            speeds: [speed; 2],
            thick: 0.01,
            friction: 0.5,
            is_of_a_cloth: false,
            rope: u64::from(of),
            along: [0.0, 1.0],
        }
    }

    #[test]
    fn the_nearest_places_of_two_strands_are_within_both_or_at_their_ends() {
        let along = [Vec3::ZERO, Vec3::X];

        for (other, shares, away) in [
            (
                [Vec3::new(0.25, 1.0, 2.0), Vec3::new(0.25, -1.0, 2.0)],
                [0.25, 0.5],
                2.0,
            ),
            (
                [Vec3::new(2.0, 0.0, 0.0), Vec3::new(3.0, 1.0, 0.0)],
                [1.0, 0.0],
                1.0,
            ),
            (
                [Vec3::new(0.5, 1.0, 0.0), Vec3::new(1.5, 1.0, 0.0)],
                [0.75, 0.25],
                1.0,
            ),
            (
                [Vec3::new(0.5, 1.0, 0.0), Vec3::new(0.5, 3.0, 0.0)],
                [0.5, 0.0],
                1.0,
            ),
        ] {
            let nearest = nearest_between(along, other);

            assert!((nearest.out.length() - away).abs() < 1e-5, "{nearest:?}");
            assert!((nearest.shares[0] - shares[0]).abs() < 1e-5, "{nearest:?}");
            assert!((nearest.shares[1] - shares[1]).abs() < 1e-5, "{nearest:?}");
        }
    }

    #[test]
    fn a_strand_that_leaps_over_another_in_one_turn_is_put_back_on_its_side() {
        let still = strand(0, [Vec3::NEG_X, Vec3::X], Vec3::ZERO);
        let falls = strand(
            1,
            [Vec3::new(0.0, 0.1, -1.0), Vec3::new(0.0, 0.1, 1.0)],
            Vec3::NEG_Y * 30.0,
        );

        let near = near_one_another(&[still, falls], SECONDS, |_, _| true);
        let turned = Turned {
            before: [still.at, falls.at],
            now: [still.at, falls.at.map(|at| at - Vec3::Y * 0.5)],
            lightness: [[0.0; 2], [1.0; 2]],
        };

        let [_, pushed] = near[0].pushes(&turned, 1.0).expect("they meet");
        let ends = up_by(turned.now[1], pushed);

        assert_eq!(near.len(), 1);
        assert!(
            ends.iter().all(|end| (end.y - 0.02).abs() < 1e-5),
            "{ends:?}"
        );
    }

    fn up_by(at: Ends, pushed: Ends) -> Ends {
        [0, 1].map(|end| at[end] + pushed[end])
    }

    #[test]
    fn strands_are_found_once_however_many_cells_they_lie_in_and_those_beside_one_another_never() {
        let mut all: Vec<Strand> = (0..40)
            .map(|index| {
                let along = index as f32 * 0.2;

                Strand {
                    of: 0,
                    ends: [index, index + 1],
                    along: [along, along + 0.2],
                    rope: 7,
                    ..strand(0, [Vec3::X * along, Vec3::X * (along + 0.2)], Vec3::ZERO)
                }
            })
            .collect();

        assert_eq!(near_one_another(&all, SECONDS, |_, _| true), []);

        all.push(strand(
            1,
            [Vec3::new(4.1, 0.01, -3.0), Vec3::new(4.1, 0.01, 3.0)],
            Vec3::ZERO,
        ));

        let near = near_one_another(&all, SECONDS, |_, _| true);

        assert_eq!(near.len(), 1);
        assert_eq!(near[0].ends, [[20, 21], [0, 1]]);
    }
}
