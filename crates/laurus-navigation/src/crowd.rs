use std::collections::BTreeMap;

use glam::{DVec2, DVec3};

const NEARLY_NOTHING: f64 = 1e-9;
const SHARE_OF_ONE_WHO_GIVES_WAY_TOO: f64 = 0.5;
const KEEPS_TO_THE_RIGHT_BY: f64 = 0.05;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Mover {
    pub at: DVec3,
    pub velocity: DVec2,
    pub wanted: DVec2,
    pub radius: f64,
    pub height: f64,
    pub fastest: f64,
    pub gives_way: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Crowd {
    pub seconds_ahead: f64,
    pub heeds_within: f64,
    pub most_heeded: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Oncoming {
    pub rounds: Vec<Mover>,
}

#[derive(Clone, Copy, Debug)]
struct Line {
    point: DVec2,
    direction: DVec2,
}

type Cell = (i64, i64);

impl Default for Crowd {
    fn default() -> Self {
        Self {
            seconds_ahead: 2.0,
            heeds_within: 6.0,
            most_heeded: 10,
        }
    }
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

fn on_the_line(
    lines: &[Line],
    which: usize,
    fastest: f64,
    wanted: DVec2,
    toward_only: bool,
) -> Option<DVec2> {
    let line = lines[which];
    let dot = line.point.dot(line.direction);

    let discriminant = dot * dot + fastest * fastest - line.point.length_squared();

    if discriminant < 0.0 {
        return None;
    }

    let root = discriminant.sqrt();
    let (mut least, mut most) = (-dot - root, -dot + root);

    for other in &lines[..which] {
        let denominator = line.direction.perp_dot(other.direction);
        let numerator = other.direction.perp_dot(line.point - other.point);

        if denominator.abs() <= NEARLY_NOTHING {
            if numerator < 0.0 {
                return None;
            }

            continue;
        }

        let crossing = numerator / denominator;

        if denominator >= 0.0 {
            most = most.min(crossing);
        } else {
            least = least.max(crossing);
        }

        if least > most {
            return None;
        }
    }

    let along = if toward_only {
        if wanted.dot(line.direction) > 0.0 {
            most
        } else {
            least
        }
    } else {
        line.direction.dot(wanted - line.point).clamp(least, most)
    };

    Some(line.point + along * line.direction)
}

fn within_all(
    lines: &[Line],
    fastest: f64,
    wanted: DVec2,
    toward_only: bool,
) -> (DVec2, Option<usize>) {
    let mut result = if toward_only {
        wanted * fastest
    } else if wanted.length_squared() > fastest * fastest {
        wanted.normalize_or_zero() * fastest
    } else {
        wanted
    };

    for (index, line) in lines.iter().enumerate() {
        if line.direction.perp_dot(line.point - result) > 0.0 {
            match on_the_line(lines, index, fastest, wanted, toward_only) {
                Some(better) => result = better,
                None => return (result, Some(index)),
            }
        }
    }

    (result, None)
}

fn least_wrong(lines: &[Line], from: usize, fastest: f64, mut result: DVec2) -> DVec2 {
    let mut distance = 0.0;

    for (index, line) in lines.iter().enumerate().skip(from) {
        if line.direction.perp_dot(line.point - result) <= distance {
            continue;
        }

        let mut projected = Vec::with_capacity(index);

        for other in &lines[..index] {
            let determinant = line.direction.perp_dot(other.direction);

            let point = if determinant.abs() <= NEARLY_NOTHING {
                if line.direction.dot(other.direction) > 0.0 {
                    continue;
                }

                line.point.midpoint(other.point)
            } else {
                line.point
                    + other.direction.perp_dot(line.point - other.point) / determinant
                        * line.direction
            };

            projected.push(Line {
                point,
                direction: (other.direction - line.direction).normalize_or_zero(),
            });
        }

        let (better, failed) = within_all(&projected, fastest, line.direction.perp(), true);

        if failed.is_none() {
            result = better;
        }

        distance = line.direction.perp_dot(line.point - result);
    }

    result
}

fn leg_past(apart: DVec2, together: f64, passes_on_its_left: bool) -> DVec2 {
    let distance_squared = apart.length_squared();
    let leg = (distance_squared - together * together).max(0.0).sqrt();

    if passes_on_its_left {
        DVec2::new(
            apart.x * leg - apart.y * together,
            apart.x * together + apart.y * leg,
        ) / distance_squared
    } else {
        -DVec2::new(
            apart.x * leg + apart.y * together,
            -apart.x * together + apart.y * leg,
        ) / distance_squared
    }
}

fn line_from(one: &Mover, other: &Mover, share: f64, ahead: f64, seconds: f64) -> Line {
    let apart = flat(other.at) - flat(one.at);
    let closing = one.velocity - other.velocity;
    let distance_squared = apart.length_squared();
    let together = one.radius + other.radius;
    let together_squared = together * together;

    let (direction, change) = if distance_squared > together_squared {
        let off = closing - apart / ahead;
        let off_squared = off.length_squared();
        let along = off.dot(apart);

        if along < 0.0 && along * along > together_squared * off_squared {
            let length = off_squared.sqrt();
            let unit = off / length.max(NEARLY_NOTHING);

            (
                DVec2::new(unit.y, -unit.x),
                (together / ahead - length) * unit,
            )
        } else {
            let direction = leg_past(apart, together, apart.perp_dot(off) > 0.0);

            (direction, closing.dot(direction) * direction - closing)
        }
    } else {
        let off = closing - apart / seconds;
        let length = off.length();

        let unit = if length > NEARLY_NOTHING {
            off / length
        } else {
            DVec2::X
        };

        (
            DVec2::new(unit.y, -unit.x),
            (together / seconds - length) * unit,
        )
    };

    Line {
        point: one.velocity + share * change,
        direction,
    }
}

fn is_met_within(apart: DVec2, closing: DVec2, together: f64, ahead: f64) -> bool {
    let soonest =
        (apart.dot(closing) / closing.length_squared().max(NEARLY_NOTHING)).clamp(0.0, ahead);

    (apart - closing * soonest).length() < together
}

impl Oncoming {
    fn middle(&self) -> DVec2 {
        let all: DVec2 = self.rounds.iter().map(|round| flat(round.at)).sum();

        all / self.rounds.len().max(1) as f64
    }

    fn is_met_by(&self, one: &Mover, goes: DVec2, ahead: f64) -> bool {
        self.rounds.iter().any(|round| {
            let apart = flat(round.at) - flat(one.at);
            let together = one.radius + round.radius;

            is_met_within(apart, goes - round.velocity, together, ahead)
        })
    }

    fn lines_from(&self, one: &Mover, ahead: f64, seconds: f64) -> Vec<Line> {
        let is_met = [one.velocity, one.wanted]
            .into_iter()
            .any(|goes| self.is_met_by(one, goes, ahead));

        if !is_met {
            return Vec::new();
        }

        let to_its_middle = self.middle() - flat(one.at);
        let velocity: DVec2 = self.rounds.iter().map(|round| round.velocity).sum();
        let closing = one.velocity - velocity / self.rounds.len().max(1) as f64;

        let passes_on_its_left = to_its_middle.perp_dot(closing) > 0.0;

        self.rounds
            .iter()
            .map(|round| {
                let apart = flat(round.at) - flat(one.at);
                let together = one.radius + round.radius;

                if apart.length() <= together {
                    return line_from(one, round, 1.0, ahead, seconds);
                }

                let closing = one.velocity - round.velocity;
                let direction = leg_past(apart, together, passes_on_its_left);

                Line {
                    point: one.velocity + closing.dot(direction) * direction - closing,
                    direction,
                }
            })
            .collect()
    }
}

impl Crowd {
    fn cell(&self, at: DVec3) -> Cell {
        let reach = self.heeds_within.max(NEARLY_NOTHING);

        ((at.x / reach).floor() as i64, (at.z / reach).floor() as i64)
    }

    fn heeded(
        &self,
        movers: &[Mover],
        cells: &BTreeMap<Cell, Vec<usize>>,
        one: usize,
    ) -> Vec<usize> {
        let mover = &movers[one];
        let (x, z) = self.cell(mover.at);
        let mut near: Vec<(f64, usize)> = (x - 1..=x + 1)
            .flat_map(|x| (z - 1..=z + 1).map(move |z| (x, z)))
            .filter_map(|cell| cells.get(&cell))
            .flatten()
            .copied()
            .filter(|other| *other != one)
            .filter_map(|other| {
                let them = &movers[other];
                let distance = flat(them.at).distance(flat(mover.at));
                let is_level = (them.at.y - mover.at.y).abs() < mover.height.max(them.height);

                (is_level && distance < self.heeds_within).then_some((distance, other))
            })
            .collect();

        near.sort_by(|one, other| one.0.total_cmp(&other.0).then(one.1.cmp(&other.1)));
        near.truncate(self.most_heeded);
        near.into_iter().map(|(_, other)| other).collect()
    }

    pub fn steered(&self, movers: &[Mover], seconds: f64) -> Vec<DVec2> {
        self.steered_past(movers, &[], seconds)
    }

    pub fn steered_past(
        &self,
        movers: &[Mover],
        comes_at: &[Vec<Oncoming>],
        seconds: f64,
    ) -> Vec<DVec2> {
        let mut cells: BTreeMap<Cell, Vec<usize>> = BTreeMap::new();

        for (index, mover) in movers.iter().enumerate() {
            cells.entry(self.cell(mover.at)).or_default().push(index);
        }

        movers
            .iter()
            .enumerate()
            .map(|(index, mover)| {
                if !mover.gives_way {
                    return mover.velocity;
                }

                let heeded = self.heeded(movers, &cells, index);
                let past_what_comes = comes_at
                    .get(index)
                    .into_iter()
                    .flatten()
                    .flat_map(|thing| thing.lines_from(mover, self.seconds_ahead, seconds));
                let past_the_others = heeded.into_iter().map(|other| {
                    let them = &movers[other];
                    let share = if them.gives_way {
                        SHARE_OF_ONE_WHO_GIVES_WAY_TOO
                    } else {
                        1.0
                    };

                    line_from(mover, them, share, self.seconds_ahead, seconds)
                });

                let lines: Vec<Line> = past_what_comes.chain(past_the_others).collect();

                let wanted = if lines.is_empty() {
                    mover.wanted
                } else {
                    DVec2::from_angle(-KEEPS_TO_THE_RIGHT_BY).rotate(mover.wanted)
                };

                match within_all(&lines, mover.fastest, wanted, false) {
                    (steered, None) => steered,
                    (steered, Some(failed)) => least_wrong(&lines, failed, mover.fastest, steered),
                }
            })
            .collect()
    }
}
