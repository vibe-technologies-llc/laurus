use std::f64::consts::TAU;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, resource::Resource, world::World};
use glam::{DVec3, EulerRot, Mat3, Quat, Vec3};
use laurus_render::View;
use laurus_scene::{Place, Tide, truly_standing};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb};

use crate::carried::ViewMoves;

const MOST_AT_ONCE: usize = 64;
const SECONDS_BETWEEN_TWO_THAT_ARE_ONE: f64 = 1.0;
const SECONDS_TO_BE_FELT: f64 = 0.03;
const SECONDS_THE_LIGHTEST_LASTS: f64 = 0.3;
const SECONDS_LONGER_THE_HARDEST_LASTS: f64 = 0.6;
pub const FARTHEST_FELT: f64 = 1e5;
pub const NEAREST_FELT: f64 = 1e-3;

const MOST_DEGREES: [f64; 3] = [2.4, 1.8, 2.8];
const MOST_METRES: [f64; 2] = [0.05, 0.05];
const MOST_OF_A_FLAT_VIEW: [f64; 2] = [0.016, 0.016];

#[derive(Clone, Copy)]
struct Sway {
    a_second: [f64; 2],
    begins_the_other_way: bool,
}

const SWAYS: [Sway; 5] = [
    Sway::of([7.3, 12.1], false),
    Sway::of([8.9, 11.3], true),
    Sway::of([6.1, 9.7], false),
    Sway::of([7.9, 12.7], true),
    Sway::of([8.3, 10.9], false),
];
const THE_SLOWER_WEIGHS: f64 = 0.6;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Reaches {
    pub from: DVec3,
    pub metres: f64,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Jolted {
    pub hard: f64,
    pub reaches: Option<Reaches>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Jolt {
    begun: f64,
    is: Jolted,
}

#[derive(Clone, Debug, Default, PartialEq, Resource)]
pub struct Jolts {
    felt: Vec<Jolt>,
    first_of_them: f64,
    to_tell: Vec<Jolt>,
    only_made_here: Vec<Jolt>,
    only_told: Vec<Jolt>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Shaken {
    degrees: [f64; 3],
    metres: [f64; 2],
    of_a_flat_view: [f64; 2],
}

fn smooth(share: f64) -> f64 {
    let share = share.clamp(0.0, 1.0);

    share * share * (3.0 - 2.0 * share)
}

impl Sway {
    const fn of(a_second: [f64; 2], begins_the_other_way: bool) -> Self {
        Self {
            a_second,
            begins_the_other_way,
        }
    }

    fn at(self, seconds: f64) -> f64 {
        let [slower, quicker] = self.a_second.map(|times| (seconds * times * TAU).sin());

        let sways = slower * THE_SLOWER_WEIGHS + quicker * (1.0 - THE_SLOWER_WEIGHS);

        if self.begins_the_other_way {
            -sways
        } else {
            sways
        }
    }
}

impl Reaches {
    fn share_at(&self, at: DVec3) -> f64 {
        smooth(1.0 - self.from.distance(at) / self.metres)
    }
}

impl Jolted {
    fn is_like(&self, other: &Self) -> bool {
        let metres = |jolted: &Self| jolted.reaches.map(|reaches| reaches.metres as f32);

        self.hard as f32 == other.hard as f32 && metres(self) == metres(other)
    }

    fn metres_from(&self, other: &Self) -> f64 {
        self.reaches
            .zip(other.reaches)
            .map_or(0.0, |(one, other)| one.from.distance(other.from))
    }
}

fn is_kept_among(jolts: &mut Vec<Jolt>, jolt: Jolt) {
    jolts.retain(|kept| (jolt.begun - kept.begun).abs() <= SECONDS_BETWEEN_TWO_THAT_ARE_ONE);

    if jolts.len() == MOST_AT_ONCE {
        jolts.remove(0);
    }

    jolts.push(jolt);
}

fn is_one_with_one_of(jolts: &mut Vec<Jolt>, jolt: &Jolt) -> bool {
    let nearest = jolts
        .iter()
        .enumerate()
        .filter(|(_, other)| {
            other.is.is_like(&jolt.is)
                && (jolt.begun - other.begun).abs() <= SECONDS_BETWEEN_TWO_THAT_ARE_ONE
        })
        .min_by(|(_, one), (_, other)| {
            one.is
                .metres_from(&jolt.is)
                .total_cmp(&other.is.metres_from(&jolt.is))
        })
        .map(|(which, _)| which);

    nearest.map(|which| jolts.remove(which)).is_some()
}

impl Jolt {
    fn lasts(&self) -> f64 {
        SECONDS_THE_LIGHTEST_LASTS + SECONDS_LONGER_THE_HARDEST_LASTS * self.is.hard
    }

    fn is_over(&self, now: f64) -> bool {
        now - self.begun >= self.lasts()
    }

    fn strength(&self, now: f64, at: DVec3) -> f64 {
        let since = now - self.begun;
        let left = (1.0 - since / self.lasts()).clamp(0.0, 1.0);
        let near = self.is.reaches.map_or(1.0, |reaches| reaches.share_at(at));

        self.is.hard * near * smooth(since / SECONDS_TO_BE_FELT) * left * left
    }
}

impl Jolts {
    fn feels(&mut self, jolt: Jolt) {
        if jolt.is.hard <= 0.0 {
            return;
        }

        self.felt
            .retain(|felt| felt.begun <= jolt.begun && !felt.is_over(jolt.begun));

        if self.felt.is_empty() {
            self.first_of_them = jolt.begun;
        }

        if self.felt.len() == MOST_AT_ONCE {
            self.felt.remove(0);
        }

        self.felt.push(jolt);
    }

    fn is_made_here(&mut self, jolt: Jolt) {
        is_kept_among(&mut self.to_tell, jolt);

        if !is_one_with_one_of(&mut self.only_told, &jolt) {
            is_kept_among(&mut self.only_made_here, jolt);
            self.feels(jolt);
        }
    }

    pub fn is_told_by_the_host(&mut self, tide: &Tide, jolted: Jolted) {
        let jolt = Jolt {
            begun: tide.stepped - tide.ahead,
            is: jolted,
        };

        if !is_one_with_one_of(&mut self.only_made_here, &jolt) {
            is_kept_among(&mut self.only_told, jolt);
            self.feels(jolt);
        }
    }

    #[cfg(test)]
    pub fn when_those_felt_began(&self, tide: &Tide) -> Vec<f64> {
        let now = tide.stepped - tide.ahead;

        self.felt
            .iter()
            .filter(|jolt| !jolt.is_over(now))
            .map(|jolt| jolt.begun)
            .collect()
    }

    pub fn take_what_is_to_be_told(&mut self, tide: &Tide) -> Vec<(f64, Jolted)> {
        let now = tide.stepped - tide.ahead;

        self.to_tell
            .drain(..)
            .filter(|jolt| jolt.is.hard > 0.0 && !jolt.is_over(now))
            .map(|jolt| (now - jolt.begun, jolt.is))
            .collect()
    }

    fn shaken(&self, now: f64, at: DVec3) -> Shaken {
        let strength = self
            .felt
            .iter()
            .map(|jolt| jolt.strength(now, at))
            .sum::<f64>()
            .min(1.0);

        if strength <= 0.0 {
            return Shaken::default();
        }

        let sways = SWAYS.map(|sway| sway.at(now - self.first_of_them) * strength);
        let [pitch, yaw, roll, across, up] = sways;

        Shaken {
            degrees: [
                pitch * MOST_DEGREES[0],
                yaw * MOST_DEGREES[1],
                roll * MOST_DEGREES[2],
            ],
            metres: [across * MOST_METRES[0], up * MOST_METRES[1]],
            of_a_flat_view: [across * MOST_OF_A_FLAT_VIEW[0], up * MOST_OF_A_FLAT_VIEW[1]],
        }
    }
}

impl Shaken {
    fn times(self, times: f64) -> Self {
        Self {
            degrees: self.degrees.map(|by| by * times),
            metres: self.metres.map(|by| by * times),
            of_a_flat_view: self.of_a_flat_view.map(|by| by * times),
        }
    }

    fn lays_on(self, view: View) -> View {
        let right = view.toward.cross(view.up).normalize_or(Vec3::X);
        let up = right.cross(view.toward).normalize_or(Vec3::Y);

        if let Some(flat) = view.flat {
            let [across, rises] = self
                .of_a_flat_view
                .map(|share| share * f64::from(flat.high));

            return View {
                position: view.position + right.as_dvec3() * across + up.as_dvec3() * rises,
                ..view
            };
        }

        let [across, rises] = self.metres;
        let [pitch, yaw, roll] = self.degrees.map(|by| by.to_radians() as f32);

        let stands = Quat::from_mat3(&Mat3::from_cols(right, up, -view.toward));
        let turned = stands * Quat::from_euler(EulerRot::YXZ, yaw, pitch, roll);

        View {
            position: view.position + right.as_dvec3() * across + up.as_dvec3() * rises,
            toward: turned * Vec3::NEG_Z,
            up: turned * Vec3::Y,
            ..view
        }
    }
}

pub fn as_it_is_shaken(world: &World, view: View) -> View {
    let (Some(jolts), Some(tide)) = (world.get_resource::<Jolts>(), world.get_resource::<Tide>())
    else {
        return view;
    };
    let moves = world
        .get_resource::<ViewMoves>()
        .copied()
        .unwrap_or_default();

    let shaken = jolts
        .shaken(tide.shown - tide.ahead, view.position)
        .times(f64::from(moves.0));

    if shaken == Shaken::default() {
        view
    } else {
        shaken.lays_on(view)
    }
}

fn finite(call: &Call<'_>, index: usize) -> Result<f64, Refusal> {
    Some(call.number(index)?)
        .filter(|number| number.is_finite())
        .ok_or_else(|| call.refusal(index, Takes::Number))
}

pub fn where_it_truly_stands(world: &World, entity: Entity) -> Result<DVec3, Refusal> {
    if world.get_entity(entity).is_err() {
        return Err(Refusal::Gone);
    }

    let standing = truly_standing(
        entity,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    );

    Ok(standing.at)
}

fn jolted(world: &mut World, hard: f64, reaches: Option<Reaches>) -> Said {
    let tide = *world.resource::<Tide>();

    world.resource_mut::<Jolts>().is_made_here(Jolt {
        begun: tide.stepped - tide.ahead,
        is: Jolted {
            hard: hard.clamp(0.0, 1.0),
            reaches,
        },
    });

    Said::Nothing
}

pub const VERBS: &[Verb] = &[
    Verb {
        name: "jolt",
        takes: &[("hard", Takes::Number)],
        gives: Gives::Nothing,
        refuses: &[],
        says: "Shakes the view of whoever plays, wherever it stands, as hard as a number from 0 to 1 says, and dies away within a second; several add up to 1 and no further.",
        example: "jolt(0.4);",
        does: |world, call| {
            let hard = finite(call, 0)?;

            Ok(jolted(world, hard, None))
        },
    },
    Verb {
        name: "jolt",
        takes: &[
            ("hard", Takes::Number),
            ("from", Takes::VectorOrEntity),
            ("reaches", Takes::Number),
        ],
        gives: Gives::Nothing,
        refuses: &[Refuses::Gone],
        says: "Shakes the view of whoever plays as hard as a number from 0 to 1 says where it is jolted, at a place or where an entity stands, and less the farther off the view stands, to nothing so many metres away.",
        example: "jolt(1.0, find(\"crate\"), 30.0);\njolt(0.5, vec(0, 0, -4), 12.0);",
        does: |world, call| {
            let hard = finite(call, 0)?;
            let metres = finite(call, 2)?.clamp(NEAREST_FELT, FARTHEST_FELT);

            let from = match call.said(1) {
                Said::Vector(at) => Some(*at).filter(|at| at.is_finite()),
                _ => Some(where_it_truly_stands(world, call.entity(1)?)?),
            }
            .ok_or_else(|| call.refusal(1, Takes::VectorOrEntity))?;

            Ok(jolted(world, hard, Some(Reaches { from, metres })))
        },
    },
];

#[cfg(test)]
pub mod tests;
