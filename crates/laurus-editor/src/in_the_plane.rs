use std::collections::HashMap;

use glam::{DVec2, DVec3, Quat, Vec3};
use laurus_runtime::{InThePlane, Reach, Stage};
use laurus_scene::{Decal, Flat, Id, Particles};

use crate::{
    document::{Document, Stood},
    panels::viewport::corners_of,
    setting_down::{
        Falling, Fell, Leans, Upon, falls_of, fell_upon, is_too_steep_to_lie_on, turned_about,
        upmost_of,
    },
};

const METRES_OF_A_SLIVER: f64 = 1e-4;
const METRES_SUNK_AND_STILL_ON_TOP: f64 = 1e-2;
const METRES_RAISED_TO_SEE_IF_SUNK: f64 = 1.1e-2;
const SHARE_A_CORNER_GOES_INWARD: f64 = 1e-3;
const PLACES_ASKED_FOR_THE_SLOPE: usize = 32;
const METRES_OFF_A_SIDE_TO_SEE_WHICH_IS_OUT: f64 = 1e-4;
const METRES_AS_NEAR_AS_EACH_OTHER: f64 = 1e-6;

pub type Side = [DVec2; 2];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Bearer {
    pub thing: u32,
    pub outline: InThePlane,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cut {
    pub falling: Falling,
    pub sides: Vec<Side>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Against {
    pub on: DVec2,
    pub out: DVec2,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Gathered {
    pub cuts: Vec<Cut>,
    pub bearers: Vec<Bearer>,
}

pub trait Shaped {
    fn outline(&self, id: &Id) -> Option<InThePlane>;
    fn reach(&self, id: &Id) -> Option<Reach>;
}

impl Shaped for Stage {
    fn outline(&self, id: &Id) -> Option<InThePlane> {
        self.in_the_plane(id)
    }

    fn reach(&self, id: &Id) -> Option<Reach> {
        self.reach_of(id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Flatness {
    InSpace,
    FromTheSide,
    FromAbove,
}

pub fn flatness_of(document: &Document) -> Flatness {
    match document.scene().part::<Flat>() {
        None => Flatness::InSpace,
        Some(flat) if flat.falls => Flatness::FromTheSide,
        Some(_) => Flatness::FromAbove,
    }
}

fn has_no_body(document: &Document, id: &Id) -> bool {
    document.scene().entities.get(id).is_none_or(|written| {
        written.part::<Decal>().is_some() || written.part::<Particles>().is_some()
    })
}

pub fn gathered(document: &Document, stood: &[Stood], shaped: &impl Shaped) -> Gathered {
    let numbers: HashMap<&Id, u32> = document.scene().entities.keys().zip(0..).collect();
    let cuts = stood
        .iter()
        .map(|stood| {
            let all = document.with_all_below([stood.id.clone()]);

            let sides = all
                .iter()
                .flat_map(|id| {
                    shaped.outline(id).map_or_else(
                        || {
                            shaped
                                .reach(id)
                                .filter(|_| !has_no_body(document, id))
                                .map_or_else(Vec::new, |reach| around_a_box(&corners_of(&reach)))
                        },
                        |outline| [outline.solid, outline.one_way].concat(),
                    )
                })
                .collect();

            Cut {
                falling: Falling {
                    stands: stood.at,
                    things: all
                        .iter()
                        .filter_map(|id| numbers.get(id).copied())
                        .collect(),
                    corners: Vec::new(),
                },
                sides,
            }
        })
        .collect();
    let bearers = document
        .scene()
        .entities
        .keys()
        .zip(0..)
        .filter_map(|(id, thing)| shaped.outline(id).map(|outline| Bearer { thing, outline }))
        .collect();

    Gathered { cuts, bearers }
}

pub fn around_a_box(corners: &[DVec3]) -> Vec<Side> {
    let Some(first) = corners.first().map(|corner| corner.truncate()) else {
        return Vec::new();
    };
    let [least, most] = corners.iter().fold([first; 2], |[least, most], corner| {
        [least.min(corner.truncate()), most.max(corner.truncate())]
    });

    let around = [
        least,
        DVec2::new(most.x, least.y),
        most,
        DVec2::new(least.x, most.y),
    ];

    (0..around.len())
        .map(|at| [around[at], around[(at + 1) % around.len()]])
        .collect()
}

fn height_at([from, to]: Side, x: f64) -> f64 {
    from.y + (to.y - from.y) * ((x - from.x) / (to.x - from.x))
}

fn span_of([from, to]: Side) -> [f64; 2] {
    [from.x.min(to.x), from.x.max(to.x)]
}

fn covers(side: Side, x: f64) -> bool {
    let [left, right] = span_of(side);

    right - left > METRES_OF_A_SLIVER && (left..=right).contains(&x)
}

fn underside_at(sides: &[Side], x: f64) -> Option<f64> {
    sides
        .iter()
        .filter(|side| covers(**side, x))
        .map(|side| height_at(*side, x))
        .min_by(f64::total_cmp)
}

fn clearance_over(falling: &[Side], side: Side) -> Option<f64> {
    let [low, high] = span_of(side);

    falling
        .iter()
        .filter_map(|over| {
            let [left, right] = span_of(*over);

            let [from, to] = [left.max(low), right.min(high)];

            (to - from > METRES_OF_A_SLIVER).then(|| {
                [from, to]
                    .map(|x| height_at(*over, x) - height_at(side, x))
                    .into_iter()
                    .fold(f64::INFINITY, f64::min)
            })
        })
        .min_by(f64::total_cmp)
}

fn is_inside(sides: &[Side], point: DVec2) -> bool {
    sides
        .iter()
        .filter(|[from, to]| (from.y > point.y) != (to.y > point.y))
        .filter(|[from, to]| {
            let across = from.x + (to.x - from.x) * ((point.y - from.y) / (to.y - from.y));

            across > point.x
        })
        .count()
        % 2
        == 1
}

fn is_sunk_into(falling: &[Side], solid: &[Side]) -> bool {
    let corners = falling.len().max(1) as f64;
    let middle: DVec2 = falling.iter().map(|[from, _]| *from).sum::<DVec2>() / corners;

    falling
        .iter()
        .flat_map(|[from, to]| {
            [
                from.lerp(middle, SHARE_A_CORNER_GOES_INWARD),
                from.midpoint(*to),
            ]
        })
        .filter(|point| {
            underside_at(falling, point.x)
                .is_some_and(|lowest| point.y - lowest < METRES_SUNK_AND_STILL_ON_TOP)
        })
        .any(|point| is_inside(solid, point + DVec2::Y * METRES_RAISED_TO_SEE_IF_SUNK))
}

fn gap_to(falling: &[Side], bearer: &InThePlane) -> Option<f64> {
    if is_sunk_into(falling, &bearer.solid) {
        return Some(0.0);
    }

    bearer
        .solid
        .iter()
        .chain(&bearer.one_way)
        .filter_map(|side| clearance_over(falling, *side))
        .filter(|gap| *gap >= -METRES_SUNK_AND_STILL_ON_TOP)
        .min_by(f64::total_cmp)
}

fn turned(cut: &Cut, turn: Quat) -> Vec<Side> {
    let pivot = cut.falling.stands.at;

    cut.sides
        .iter()
        .map(|side| side.map(|corner| turned_about(pivot, turn, corner.extend(pivot.z)).truncate()))
        .collect()
}

fn upon(sides: &[Side], cut: &Cut, bearers: &[Bearer]) -> Vec<Upon> {
    bearers
        .iter()
        .filter(|bearer| !cut.falling.things.contains(&bearer.thing))
        .filter_map(|bearer| {
            gap_to(sides, &bearer.outline).map(|gap| Upon {
                thing: bearer.thing,
                gap,
                facing: Vec3::Y,
            })
        })
        .collect()
}

fn upward([from, to]: Side) -> DVec2 {
    let along = to - from;
    let aside = DVec2::new(-along.y, along.x).normalize_or(DVec2::Y);

    if aside.y < 0.0 { -aside } else { aside }
}

fn slope_under(sides: &[Side], bearer: &InThePlane, fall: f64) -> Option<DVec2> {
    let [left, right] = sides
        .iter()
        .map(|side| span_of(*side))
        .reduce(|[least, most], [low, high]| [least.min(low), most.max(high)])?;

    let within = fall + (right - left);

    let slope: DVec2 = (0..PLACES_ASKED_FOR_THE_SLOPE)
        .filter_map(|place| {
            let share = (place as f64 + 0.5) / PLACES_ASKED_FOR_THE_SLOPE as f64;
            let x = left + (right - left) * share;
            let under = underside_at(sides, x)?;

            bearer
                .solid
                .iter()
                .chain(&bearer.one_way)
                .filter(|side| covers(**side, x))
                .map(|side| (height_at(*side, x), *side))
                .filter(|(high, _)| *high <= under + METRES_SUNK_AND_STILL_ON_TOP)
                .max_by(|(one, _), (other, _)| one.total_cmp(other))
                .filter(|(high, _)| under - high <= within)
                .map(|(_, side)| upward(side))
        })
        .sum();

    slope.try_normalize()
}

fn turn_in_the_plane(from: Vec3, onto: DVec2) -> Quat {
    let angle = from.truncate().as_dvec2().angle_to(onto);

    Quat::from_rotation_z(angle as f32)
}

fn leant(cuts: &[Cut], falling: &[Falling], bearers: &[Bearer]) -> Vec<Quat> {
    let upon: Vec<Vec<Upon>> = cuts
        .iter()
        .map(|cut| upon(&cut.sides, cut, bearers))
        .collect();
    let falls = falls_of(falling, &upon);

    cuts.iter()
        .zip(&upon)
        .zip(&falls)
        .map(|((cut, upon), fall)| {
            let fall = (*fall)?;
            let bears = upon
                .iter()
                .min_by(|one, other| one.gap.total_cmp(&other.gap))?
                .thing;
            let bearer = bearers.iter().find(|bearer| bearer.thing == bears)?;

            let slope = slope_under(&cut.sides, &bearer.outline, fall)?;

            (!is_too_steep_to_lie_on(slope.extend(0.0).as_vec3()))
                .then(|| turn_in_the_plane(upmost_of(cut.falling.stands.turned), slope))
        })
        .map(|turn| {
            turn.filter(|turn| turn.angle_between(Quat::IDENTITY) > 1e-4)
                .unwrap_or(Quat::IDENTITY)
        })
        .collect()
}

pub fn let_down(cuts: &[Cut], bearers: &[Bearer], leans: Leans) -> Vec<Fell> {
    let falling: Vec<Falling> = cuts.iter().map(|cut| cut.falling.clone()).collect();
    let turns = match leans {
        Leans::AsItStands => vec![Quat::IDENTITY; cuts.len()],
        Leans::WithTheSlope => leant(cuts, &falling, bearers),
    };
    let upon: Vec<Vec<Upon>> = cuts
        .iter()
        .zip(&turns)
        .map(|(cut, turn)| upon(&turned(cut, *turn), cut, bearers))
        .collect();

    fell_upon(&falling, &turns, &upon)
}

fn nearest_on([from, to]: Side, point: DVec2) -> DVec2 {
    let along = to - from;
    let long = along.length_squared();

    if long <= f64::EPSILON {
        from
    } else {
        from + along * ((point - from).dot(along) / long).clamp(0.0, 1.0)
    }
}

fn out_of(side: Side, solid: &[Side]) -> DVec2 {
    let out = upward(side);
    let beside = side[0].midpoint(side[1]) + out * METRES_OFF_A_SIDE_TO_SEE_WHICH_IS_OUT;

    if is_inside(solid, beside) { -out } else { out }
}

pub fn nearest<'a>(
    outlines: impl IntoIterator<Item = &'a InThePlane>,
    point: DVec2,
) -> Option<Against> {
    outlines
        .into_iter()
        .flat_map(|outline| {
            let solid = outline
                .solid
                .iter()
                .map(|side| (*side, out_of(*side, &outline.solid)));
            let one_way = outline.one_way.iter().map(|side| (*side, upward(*side)));

            solid
                .chain(one_way)
                .filter(|([from, to], _)| from.distance(*to) > METRES_OF_A_SLIVER)
                .map(|(side, out)| {
                    let on = nearest_on(side, point);
                    let faces = (point - on).normalize_or(out).dot(out);

                    (on.distance(point), faces, Against { on, out })
                })
                .collect::<Vec<_>>()
        })
        .min_by(|(near, faces, _), (far, other, _)| {
            if (near - far).abs() < METRES_AS_NEAR_AS_EACH_OTHER {
                other.total_cmp(faces)
            } else {
                near.total_cmp(far)
            }
        })
        .map(|(_, _, against)| against)
}

#[cfg(test)]
mod tests;
