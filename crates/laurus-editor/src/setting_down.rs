use std::{
    collections::{BTreeSet, HashMap},
    f32::consts::FRAC_PI_2,
};

use glam::{DVec3, Mat3, Quat, Vec3};
use laurus_render::{ItsOwn, MOST_PLUMBS, Met, Plumb};
use laurus_scene::Standing;

const FARTHEST_FALLEN: f32 = 1000.0;
const METRES_BETWEEN_LINES: f64 = 0.02;
const FEWEST_ACROSS: usize = 4;
const MOST_ACROSS: usize = 128;
const BENEATH_ITSELF: f64 = 0.01;
const STANDS_ALREADY: f64 = 5e-4;
const STEEPEST_LAIN_ON: f32 = 0.95 * FRAC_PI_2;
const TURNED_ALREADY: f32 = 1e-4;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Leans {
    AsItStands,
    WithTheSlope,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Falling {
    pub stands: Standing,
    pub things: Vec<u32>,
    pub corners: Vec<DVec3>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Fell {
    ToWhereItStands(Standing),
    Nowhere,
}

#[derive(Clone, Copy)]
pub struct Upon {
    pub thing: u32,
    pub gap: f64,
    pub facing: Vec3,
}

pub struct Sounding {
    turns: Vec<Quat>,
    lines_of_each: Vec<usize>,
    pub lines: Vec<Plumb>,
}

fn across(wide: f64, most: usize) -> usize {
    let wanted = (wide / METRES_BETWEEN_LINES).ceil();

    if wide <= 0.0 {
        1
    } else {
        (wanted as usize).clamp(FEWEST_ACROSS, most.max(1))
    }
}

pub fn upmost_of(turned: Mat3) -> Vec3 {
    [turned.x_axis, turned.y_axis, turned.z_axis]
        .into_iter()
        .map(|axis| axis.normalize_or(Vec3::Y))
        .map(|axis| axis * axis.y.signum())
        .max_by(|one, other| one.y.total_cmp(&other.y))
        .unwrap_or(Vec3::Y)
}

pub fn is_too_steep_to_lie_on(facing: Vec3) -> bool {
    facing.angle_between(Vec3::Y) >= STEEPEST_LAIN_ON
}

pub fn turned_about(pivot: DVec3, turn: Quat, point: DVec3) -> DVec3 {
    pivot + turn.as_dquat() * (point - pivot)
}

impl Falling {
    fn lines(&self, number: usize, turn: Quat, most_across: usize, climbs: f32) -> Vec<Plumb> {
        let pivot = self.stands.at;
        let [least, most] = self
            .corners
            .iter()
            .map(|corner| [turned_about(pivot, turn, *corner); 2])
            .reduce(|[least, most], [low, high]| [least.min(low), most.max(high)])
            .unwrap_or([pivot; 2]);

        let under = DVec3::new((least.x + most.x) * 0.5, least.y, (least.z + most.z) * 0.5);
        let falls = |from: DVec3, itself| Plumb {
            from,
            toward: Vec3::NEG_Y,
            farthest: FARTHEST_FALLEN,
            climbs,
            itself,
            passes: number,
        };

        let mut lines = vec![falls(under, None)];

        if self.corners.is_empty() {
            return lines;
        }

        let wide = most - least;
        let [columns, rows] = [wide.x, wide.z].map(|wide| across(wide, most_across));
        let back = turn.inverse();
        let high = (wide.y + 2.0 * BENEATH_ITSELF) as f32;

        lines.extend((0..rows).flat_map(|row| {
            (0..columns).map(move |column| {
                let share = |number: usize, of: usize| (number as f64 + 0.5) / of as f64;
                let from = DVec3::new(
                    least.x + wide.x * share(column, columns),
                    least.y - BENEATH_ITSELF,
                    least.z + wide.z * share(row, rows),
                );
                let itself = ItsOwn {
                    from: turned_about(pivot, back, from),
                    toward: back * Vec3::Y,
                    high,
                };

                falls(from, Some(itself))
            })
        }));

        lines
    }

    fn turned_by(&self, turn: Quat, falls: f64) -> Standing {
        Standing {
            at: self.stands.at - DVec3::Y * falls,
            turned: Mat3::from_quat(turn) * self.stands.turned,
        }
    }

    fn turn_onto(&self, facing: Vec3) -> Quat {
        let upmost = upmost_of(self.stands.turned);

        if upmost.angle_between(facing) < TURNED_ALREADY {
            Quat::IDENTITY
        } else {
            Quat::from_rotation_arc(upmost, facing)
        }
    }

    fn breadth(&self) -> f64 {
        self.corners
            .iter()
            .map(|corner| [*corner; 2])
            .reduce(|[least, most], [low, high]| [least.min(low), most.max(high)])
            .map_or(0.0, |[least, most]| {
                let wide = most - least;

                wide.x.hypot(wide.z)
            })
    }
}

impl Sounding {
    pub fn under(falling: &[Falling], turns: Option<Vec<Quat>>, climbs: f32) -> Self {
        let turns = turns.unwrap_or_else(|| vec![Quat::IDENTITY; falling.len()]);
        let for_each = MOST_PLUMBS / falling.len().max(1);
        let most_across = (for_each.saturating_sub(1).isqrt()).min(MOST_ACROSS);

        let lines: Vec<Vec<Plumb>> = falling
            .iter()
            .zip(&turns)
            .enumerate()
            .map(|(number, (falling, turn))| falling.lines(number, *turn, most_across, climbs))
            .collect();

        Self {
            turns,
            lines_of_each: lines.iter().map(Vec::len).collect(),
            lines: lines.into_iter().flatten().collect(),
        }
    }

    fn met_by_each<'a>(&self, met: &'a [Met]) -> Vec<&'a [Met]> {
        let mut rest = met;

        self.lines_of_each
            .iter()
            .map(|lines| {
                let (its_own, others) = rest.split_at((*lines).min(rest.len()));

                rest = others;
                its_own
            })
            .collect()
    }

    fn upon(&self, met: &[Met]) -> Vec<Vec<Upon>> {
        self.met_by_each(met)
            .into_iter()
            .map(|met| {
                let by_itself = met.get(1..).unwrap_or_default();
                let is_there = by_itself.iter().any(|met| *met != Met::IsNotThere);

                let heard = if is_there {
                    by_itself
                } else {
                    met.get(..1).unwrap_or_default()
                };

                heard
                    .iter()
                    .filter_map(|met| match *met {
                        Met::Something {
                            thing, gap, facing, ..
                        } => Some(Upon {
                            thing,
                            gap: f64::from(gap),
                            facing,
                        }),
                        Met::Nothing | Met::IsNotThere => None,
                    })
                    .collect()
            })
            .collect()
    }

    pub fn fell(&self, falling: &[Falling], met: &[Met]) -> Vec<Fell> {
        fell_upon(falling, &self.turns, &self.upon(met))
    }

    pub fn turned_with_the_slope(&self, falling: &[Falling], met: &[Met]) -> Vec<Quat> {
        let upon = self.upon(met);
        let falls = Falls::of(falling, &upon);

        falling
            .iter()
            .zip(&upon)
            .zip(&falls.each)
            .map(|((one, upon), falls_by)| {
                let facing = falls_by.and_then(|falls_by| {
                    let bears = upon
                        .iter()
                        .min_by(|a, b| falls.beneath(a).total_cmp(&falls.beneath(b)))?
                        .thing;
                    let within = falls_by + one.breadth();

                    let facing: Vec3 = upon
                        .iter()
                        .filter(|upon| upon.thing == bears)
                        .filter(|upon| falls.beneath(upon) <= within)
                        .map(|upon| upon.facing)
                        .sum();

                    facing.try_normalize()
                });

                facing
                    .filter(|facing| !is_too_steep_to_lie_on(*facing))
                    .map_or(Quat::IDENTITY, |facing| one.turn_onto(facing))
            })
            .collect()
    }
}

pub fn fell_upon(falling: &[Falling], turns: &[Quat], upon: &[Vec<Upon>]) -> Vec<Fell> {
    let falls = Falls::of(falling, upon);

    falling
        .iter()
        .zip(turns)
        .zip(&falls.each)
        .map(|((falling, turn), falls)| match falls {
            None => Fell::Nowhere,

            Some(falls) if falls.abs() < STANDS_ALREADY && *turn == Quat::IDENTITY => {
                Fell::ToWhereItStands(falling.stands)
            }

            Some(falls) => Fell::ToWhereItStands(falling.turned_by(*turn, *falls)),
        })
        .collect()
}

pub fn falls_of(falling: &[Falling], upon: &[Vec<Upon>]) -> Vec<Option<f64>> {
    Falls::of(falling, upon).each
}

struct Falls {
    each: Vec<Option<f64>>,
    whose: HashMap<u32, usize>,
}

#[derive(Clone, Copy, PartialEq)]
enum Asked {
    NotYet,
    Now,
    Known,
}

impl Falls {
    fn of(falling: &[Falling], upon: &[Vec<Upon>]) -> Self {
        let mut falls = Self {
            each: vec![None; falling.len()],
            whose: falling
                .iter()
                .enumerate()
                .flat_map(|(number, one)| one.things.iter().map(move |thing| (*thing, number)))
                .collect(),
        };
        let mut asked = vec![Asked::NotYet; falling.len()];

        for number in 0..falling.len() {
            falls.asks(upon, &mut asked, number);
        }

        falls
    }

    fn beneath(&self, upon: &Upon) -> f64 {
        let goes_too = self
            .whose
            .get(&upon.thing)
            .and_then(|whose| self.each[*whose]);

        upon.gap + goes_too.unwrap_or(0.0)
    }

    fn asks(&mut self, upon: &[Vec<Upon>], asked: &mut [Asked], number: usize) {
        let mut waits = vec![number];

        while let Some(number) = waits.last().copied() {
            let had = asked[number];

            if had == Asked::NotYet {
                asked[number] = Asked::Now;

                let under: BTreeSet<usize> = upon[number]
                    .iter()
                    .filter_map(|upon| self.whose.get(&upon.thing).copied())
                    .filter(|under| asked[*under] == Asked::NotYet)
                    .collect();

                waits.extend(under);
            } else {
                if had == Asked::Now {
                    self.each[number] = upon[number]
                        .iter()
                        .map(|upon| self.beneath(upon))
                        .min_by(f64::total_cmp);
                    asked[number] = Asked::Known;
                }

                waits.pop();
            }
        }
    }
}

#[cfg(test)]
mod tests;
