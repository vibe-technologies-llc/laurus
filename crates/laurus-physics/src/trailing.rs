#[cfg(test)]
mod tests;

use std::{f64::consts::TAU, mem};

use glam::{DQuat, DVec3, Quat, Vec3};

pub use self::apart::{Kin, kept_apart};
use self::solids::Solids;
use crate::cloth::{Blowing, Capsule, Gusts, Nearby};

mod apart;
mod solids;

pub const MOST_BONES_OF_A_TRAIL: usize = 32;

const GRAVITY: DVec3 = DVec3::new(0.0, -9.81, 0.0);
const SHORTEST_BONE: f64 = 1e-4;
const TURNS_A_STEP: usize = 2;
const TURNS_ITS_LENGTHS_ARE_KEPT_OVER: usize = 2;
const TURNS_IT_IS_KEPT_OUT_OVER: usize = 3;
const STIFFEST_A_STEP: f64 = 1e4;
const MOST_THAT_IS_SLOWED: f64 = 2.0;
const TIMES_ITS_WEIGHT_IT_HOLDS_AT_MOST: f64 = 60.0;
const HOW_FAST_A_ROD_SWINGS_SQUARED: f64 = 1.5;
const KILOGRAMS_A_CUBIC_METRE_OF_AIR: f64 = 1.2;
const HOW_BLUNT_IT_IS_TO_THE_AIR: f64 = 1.1;
const SHARE_THE_AIR_HOLDS_ALONG_IT: f64 = 0.1;
const FASTEST_AIR_FELT: f64 = 40.0;
const METRES_A_STEP_CHANGES_BY_AT_A_LEAP: f64 = 0.25;
const RADIANS_A_STEP_TURNS_BY_AT_A_LEAP: f64 = 1.0;
const METRES_A_STEP_CHANGES_BY_THAT_ARE_FELT: f64 = 0.06;
const METRES_A_STEP_ONE_TAKEN_UP_MAY_BE_GOING_BY: f64 = 1.0;
const LONG_STEPS_IT_SETTLES_OVER: usize = 60;
const STEPS_IT_SETTLES_OVER: usize = 90;
const SHARE_OF_ITS_SWING_A_LONG_STEP_LASTS: f64 = 0.3;
const SHARE_OF_ITS_SPEED_KEPT_AS_IT_SETTLES: f64 = 0.6;
const METRES_ONE_AT_REST_CREEPS: f64 = 1e-6;
const STEPS_STILL_BEFORE_IT_RESTS: u8 = 20;
const TURNS_ALL_OF_IT_IS_KEPT_OUT_OVER: usize = 6;
const LEAST_SHARE_OF_A_BONE_THAT_IS_PUSHED: f64 = 0.25;
const SHARE_OF_THE_WIND_THAT_FLUTTERS: f64 = 0.6;
const WAVES_FOR_EACH_OF_ITS_LENGTHS: f64 = 1.5;
const METRES_THE_SHORTEST_WAVE_IS: f64 = 1.0;

type Bones<T> = [T; MOST_BONES_OF_A_TRAIL];

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Trails {
    pub stiff: f64,
    pub weighs: f64,
    pub slowed: f64,
    pub drag: f64,
    pub thick: f64,
    pub most: f64,
}

#[derive(Clone, Copy, Debug)]
pub struct Led<'a> {
    pub seconds: f64,
    pub at: DVec3,
    pub turned: DQuat,
    pub bones: &'a [Vec3],
    pub limbs: &'a [Capsule],
    pub apart: &'a [f32],
    pub blowing: Blowing,
    pub stream: DVec3,
    pub flutters_from: f64,
    pub nearby: &'a [Nearby],
    pub is_in_a_plane: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Trailed {
    pub at: DVec3,
    pub went: Vec3,
    pub ends: Vec<Vec3>,
    pub speeds: Vec<Vec3>,
}

#[derive(Clone, Debug)]
pub struct Trail {
    at: DVec3,
    went: Option<DVec3>,
    turned: DQuat,
    ends: Vec<DVec3>,
    speeds: Vec<DVec3>,
    aims: Vec<DVec3>,
    sides: Sides,
    has_leapt: bool,
    still_for: u8,
    were: Vec<DVec3>,
    still_before: u8,
    is_not_turned_along: bool,
}

struct Rod {
    long: Bones<f64>,
    masses: Bones<f64>,
    holds: Bones<f64>,
    slows: Bones<f64>,
}

struct Nearest {
    share: f64,
    other: f64,
    out: DVec3,
}

#[derive(Clone, Debug, Default)]
struct Sides(Vec<Vec3>);

pub fn leaps(otherwise: DVec3, turns: DQuat) -> bool {
    otherwise.length_squared() > METRES_A_STEP_CHANGES_BY_AT_A_LEAP.powi(2)
        || turns.angle_between(DQuat::IDENTITY) > RADIANS_A_STEP_TURNS_BY_AT_A_LEAP
}

fn arc(from: DVec3, to: DVec3) -> DQuat {
    match (from.try_normalize(), to.try_normalize()) {
        (Some(from), Some(to)) => DQuat::from_rotation_arc(from, to),
        _ => DQuat::IDENTITY,
    }
}

fn aims_of(bones: &[Vec3], ends: &[DVec3]) -> Vec<DVec3> {
    let mut turned = DQuat::IDENTITY;
    let mut from = DVec3::ZERO;

    bones
        .iter()
        .zip(ends)
        .map(|(bone, end)| {
            let aim = turned * bone.as_dvec3();

            turned = (arc(aim, *end - from) * turned).normalize();
            from = *end;
            aim
        })
        .collect()
}

fn nearest_between(bone: [DVec3; 2], limb: [DVec3; 2]) -> Nearest {
    let along = bone[1] - bone[0];
    let across = limb[1] - limb[0];
    let from = bone[0] - limb[0];

    let [long, wide] = [along, across].map(DVec3::length_squared);
    let [on_limb, on_bone, both] = [across.dot(from), along.dot(from), along.dot(across)];

    let apart = long * wide - both * both;
    let first = if apart > long * wide * 1e-9 {
        ((both * on_limb - on_bone * wide) / apart).clamp(0.0, 1.0)
    } else {
        1.0
    };

    let of_the_limb = if wide > 0.0 {
        ((both * first + on_limb) / wide).clamp(0.0, 1.0)
    } else {
        0.0
    };
    let share = if long > 0.0 {
        ((both * of_the_limb - on_bone) / long).clamp(0.0, 1.0)
    } else {
        1.0
    };

    Nearest {
        share,
        other: of_the_limb,
        out: bone[0] + along * share - limb[0] - across * of_the_limb,
    }
}

fn ends_of(limb: &Capsule, about: DVec3) -> [DVec3; 2] {
    limb.is.map(|end| end - about)
}

struct NearLimb {
    limb: usize,
    ends: [DVec3; 2],
}

struct Near(Vec<NearLimb>);

impl Sides {
    fn follow(&mut self, led: &Led<'_>, near: &Near, ends: &[DVec3]) {
        let limbs = led.limbs.len();
        let mut from = DVec3::ZERO;
        let mut sides = vec![Vec3::ZERO; led.bones.len() * limbs];

        for (bone, end) in ends.iter().enumerate() {
            for NearLimb { limb, ends } in &near.0 {
                let which = bone * limbs + limb;
                let out = nearest_between([from, *end], *ends).out;
                let was = self.of(which);

                let is_pressed_through =
                    out.dot(was) < 0.0 && out.length() < f64::from(led.apart[which]);

                sides[which] = if is_pressed_through {
                    was.as_vec3()
                } else {
                    out.normalize_or_zero().as_vec3()
                };
            }

            from = *end;
        }

        self.0 = sides;
    }

    fn turn(&mut self, by: DQuat) {
        for side in &mut self.0 {
            *side = by.as_quat() * *side;
        }
    }

    fn of(&self, which: usize) -> DVec3 {
        self.0
            .get(which)
            .map_or(DVec3::ZERO, |side| side.as_dvec3())
    }
}

fn limbs_near(led: &Led<'_>, reaches: f64) -> Near {
    let near = led
        .limbs
        .iter()
        .enumerate()
        .map(|(limb, capsule)| NearLimb {
            limb,
            ends: ends_of(capsule, led.at),
        })
        .filter(|NearLimb { limb, ends }| {
            let reaches = reaches + led.limbs[*limb].round;

            nearest_between([DVec3::ZERO; 2], *ends)
                .out
                .length_squared()
                < reaches * reaches
        })
        .collect();

    Near(near)
}

struct Meets {
    way: DVec3,
    deep: f64,
    share: f64,
}

impl NearLimb {
    fn meets(&self, led: &Led<'_>, sides: &Sides, bone: usize, ends: [DVec3; 2]) -> Option<Meets> {
        let which = bone * led.limbs.len() + self.limb;
        let least = f64::from(led.apart[which]);
        let nearest = nearest_between(ends, self.ends);
        let side = sides.of(which);
        let away = nearest.out.length();

        if away >= least {
            return None;
        }

        let (way, away) = if nearest.out.dot(side) < 0.0 || away <= SHORTEST_BONE {
            (side, nearest.out.dot(side))
        } else {
            (nearest.out / away, away)
        };

        (way != DVec3::ZERO).then_some(Meets {
            way,
            deep: least - away,
            share: nearest.share,
        })
    }
}

impl Near {
    fn pushes_out(
        &self,
        led: &Led<'_>,
        sides: &Sides,
        bone: usize,
        from: DVec3,
        lies: DVec3,
    ) -> DVec3 {
        let long = lies.length();
        let mut pushed = lies;

        for _ in 0..TURNS_IT_IS_KEPT_OUT_OVER {
            let mut is_out = true;

            for limb in &self.0 {
                let Some(meets) = limb.meets(led, sides, bone, [from, from + pushed]) else {
                    continue;
                };
                let share = meets.share.max(LEAST_SHARE_OF_A_BONE_THAT_IS_PUSHED);

                let put = pushed + meets.way * (meets.deep / share);

                pushed = put.try_normalize().map_or(pushed, |way| way * long);
                is_out = false;
            }

            if is_out {
                break;
            }
        }

        pushed
    }

    fn pushes_all_out(&self, led: &Led<'_>, sides: &Sides, rod: &Rod, ends: &mut [DVec3]) {
        for _ in 0..TURNS_ALL_OF_IT_IS_KEPT_OUT_OVER {
            let mut is_out = true;

            for bone in 0..ends.len() {
                for limb in &self.0 {
                    let above = bone.checked_sub(1);
                    let from = above.map_or(DVec3::ZERO, |above| ends[above]);

                    let Some(meets) = limb.meets(led, sides, bone, [from, ends[bone]]) else {
                        continue;
                    };

                    let (before, below) = if above.is_some() {
                        (1.0 - meets.share, meets.share)
                    } else {
                        (0.0, meets.share.max(LEAST_SHARE_OF_A_BONE_THAT_IS_PUSHED))
                    };

                    let put = meets.way * (meets.deep / (before * before + below * below));

                    if let Some(above) = above {
                        ends[above] += put * before;
                    }

                    ends[bone] += put * below;
                    is_out = false;
                }
            }

            if is_out {
                break;
            }

            keeps_its_lengths(rod, ends);
        }
    }
}

fn turned_clear(led: &Led<'_>, sides: &Sides, turned: &[Quat]) -> Option<Vec<Quat>> {
    let whole: f64 = led.bones.iter().map(|bone| f64::from(bone.length())).sum();
    let thickest = led.apart.iter().copied().fold(0.0, f32::max);

    let near = limbs_near(led, whole + f64::from(thickest));

    if near.0.is_empty() {
        return None;
    }

    let mut has_pushed = false;
    let mut from = DVec3::ZERO;

    let clear = led
        .bones
        .iter()
        .zip(turned)
        .enumerate()
        .map(|(bone, (along, turned))| {
            let lay = (*turned * *along).as_dvec3();
            let lies = near.pushes_out(led, sides, bone, from, lay);

            from += lies;

            if lies == lay {
                return *turned;
            }

            has_pushed = true;
            (arc(lay, lies).as_quat() * *turned).normalize()
        })
        .collect();

    has_pushed.then_some(clear)
}

pub fn apart_at_rest(at: DVec3, bones: &[Vec3], limbs: &[Capsule], thick: f64) -> Vec<f32> {
    let mut from = DVec3::ZERO;
    let mut apart = Vec::with_capacity(bones.len() * limbs.len());

    for bone in bones {
        let to = from + bone.as_dvec3();

        for limb in limbs {
            let rests = nearest_between([from, to], ends_of(limb, at)).out.length();

            apart.push((limb.round + thick).min(rests) as f32);
        }

        from = to;
    }

    apart
}

impl Rod {
    fn of(hangs: &Trails, bones: &[Vec3], seconds: f64) -> Self {
        let count = bones.len();
        let mut long = [0.0; MOST_BONES_OF_A_TRAIL];
        let mut masses = [0.0; MOST_BONES_OF_A_TRAIL];
        let mut holds = [0.0; MOST_BONES_OF_A_TRAIL];

        for (long, bone) in long.iter_mut().zip(bones) {
            *long = f64::from(bone.length()).max(SHORTEST_BONE);
        }

        for bone in 0..count {
            masses[bone] = (long[bone] + long.get(bone + 1).copied().unwrap_or(0.0)) * 0.5;
        }

        let mut sags = 0.0;
        let mut below = 0.0;
        let mut pulls = 0.0;

        for bone in (0..count).rev() {
            below += masses[bone];
            pulls += below * long[bone];
            sags += -GRAVITY.y * pulls * long[bone];
        }

        let per_weight = |bone: usize| sags / long[bone].powi(3);
        let most = (0..count)
            .map(|bone| STIFFEST_A_STEP * masses[bone] / (seconds * seconds * per_weight(bone)))
            .fold(f64::INFINITY, f64::min);
        let holds_up =
            (hangs.stiff / hangs.weighs).clamp(0.0, most.min(TIMES_ITS_WEIGHT_IT_HOLDS_AT_MOST));

        let whole: f64 = long[..count].iter().sum();
        let swings_back = (holds_up + 1.0).min(most);

        let quick = (swings_back * -GRAVITY.y * HOW_FAST_A_ROD_SWINGS_SQUARED
            / whole.max(SHORTEST_BONE))
        .sqrt();
        let slowed = hangs.slowed.clamp(0.0, MOST_THAT_IS_SLOWED);
        let mut slows = [0.0; MOST_BONES_OF_A_TRAIL];

        for bone in 0..count {
            holds[bone] = holds_up * per_weight(bone);
            slows[bone] = 2.0 * slowed * swings_back * per_weight(bone) / quick;
        }

        Self {
            long,
            masses,
            holds,
            slows,
        }
    }
}

fn bends_toward(
    rod: &Rod,
    count: usize,
    foretold: &[DVec3],
    aims: &Bent,
    seconds: f64,
) -> Bones<DVec3> {
    let mut middle = [0.0; MOST_BONES_OF_A_TRAIL];
    let mut next = [0.0; MOST_BONES_OF_A_TRAIL];
    let mut second = [0.0; MOST_BONES_OF_A_TRAIL];
    let mut pulled = [DVec3::ZERO; MOST_BONES_OF_A_TRAIL];

    for bone in 0..count {
        let heavy = rod.masses[bone] / (seconds * seconds);

        middle[bone] += heavy;
        pulled[bone] += foretold[bone] * heavy;

        let slows = rod.slows[bone] / seconds;
        let holds = rod.holds[bone] + slows;

        if holds <= 0.0 {
            continue;
        }

        let turns = aims.turns_with[bone];
        let aim = (aims.at[bone] * rod.holds[bone] + aims.was[bone] * slows) / holds
            - aims.above[bone] * turns;

        middle[bone] += holds;
        pulled[bone] += aim * holds;

        if bone > 0 {
            let near = 1.0 + turns;

            middle[bone - 1] += holds * near * near;
            next[bone - 1] -= holds * near;
            pulled[bone - 1] -= aim * holds * near;

            if bone > 1 {
                middle[bone - 2] += holds * turns * turns;
                next[bone - 2] -= holds * near * turns;
                second[bone - 2] += holds * turns;
                pulled[bone - 2] += aim * holds * turns;
            }
        }
    }

    for bone in 0..count {
        let share = next[bone] / middle[bone];
        let far_share = second[bone] / middle[bone];
        let held = pulled[bone];

        if bone + 1 < count {
            middle[bone + 1] -= share * next[bone];
            pulled[bone + 1] -= held * share;
        }

        if bone + 2 < count {
            next[bone + 1] -= share * second[bone];
            middle[bone + 2] -= far_share * second[bone];
            pulled[bone + 2] -= held * far_share;
        }
    }

    for bone in (0..count).rev() {
        let mut held = pulled[bone];

        if bone + 1 < count {
            held -= pulled[bone + 1] * next[bone];
        }

        if bone + 2 < count {
            held -= pulled[bone + 2] * second[bone];
        }

        pulled[bone] = held / middle[bone];
    }

    pulled
}

struct Bent {
    at: Bones<DVec3>,
    was: Bones<DVec3>,
    above: Bones<DVec3>,
    turns_with: Bones<f64>,
}

impl Bent {
    fn of(
        rod: &Rod,
        bones: &[Vec3],
        ends: &[DVec3],
        (aims_were, ends_were): (&[DVec3], &[DVec3]),
    ) -> Self {
        let mut bent = Self {
            at: [DVec3::ZERO; MOST_BONES_OF_A_TRAIL],
            was: [DVec3::ZERO; MOST_BONES_OF_A_TRAIL],
            above: [DVec3::ZERO; MOST_BONES_OF_A_TRAIL],
            turns_with: [0.0; MOST_BONES_OF_A_TRAIL],
        };
        let mut turned = DQuat::IDENTITY;
        let mut from = DVec3::ZERO;
        let mut was_from = DVec3::ZERO;

        for (bone, along) in bones.iter().enumerate() {
            let aim = turned * along.as_dvec3();
            let lies = ends[bone] - from;
            let lay = ends_were[bone] - was_from;

            bent.at[bone] = aim;
            bent.was[bone] = arc(aims_were[bone], aim) * lay;

            if bone > 0 {
                let above = bones[bone - 1].as_dvec3();
                let straight = above.dot(along.as_dvec3()) / (rod.long[bone - 1] * rod.long[bone]);

                bent.above[bone] = from - bone.checked_sub(2).map_or(DVec3::ZERO, |on| ends[on]);
                bent.turns_with[bone] =
                    straight.clamp(0.0, 1.0) * rod.long[bone] / rod.long[bone - 1];
            }

            turned = arc(aim, lies) * turned;
            from = ends[bone];
            was_from = ends_were[bone];
        }

        bent
    }
}

fn keeps_its_lengths(rod: &Rod, ends: &mut [DVec3]) {
    let count = ends.len();
    let light = |bone: usize| 1.0 / rod.masses[bone];
    let mut ways = [DVec3::ZERO; MOST_BONES_OF_A_TRAIL];
    let mut middle = [0.0; MOST_BONES_OF_A_TRAIL];
    let mut next = [0.0; MOST_BONES_OF_A_TRAIL];
    let mut pulls = [0.0; MOST_BONES_OF_A_TRAIL];

    for bone in 0..count {
        let from = bone.checked_sub(1).map_or(DVec3::ZERO, |above| ends[above]);
        let lies = ends[bone] - from;
        let far = lies.length();

        ways[bone] = lies / far.max(SHORTEST_BONE);
        pulls[bone] = far - rod.long[bone];
        middle[bone] = light(bone) + bone.checked_sub(1).map_or(0.0, light);
    }

    for bone in 1..count {
        next[bone - 1] = -light(bone - 1) * ways[bone - 1].dot(ways[bone]);
    }

    for bone in 1..count {
        let share = next[bone - 1] / middle[bone - 1];

        middle[bone] -= share * next[bone - 1];
        pulls[bone] -= share * pulls[bone - 1];
    }

    for bone in (0..count).rev() {
        let after = if bone + 1 < count {
            next[bone] * pulls[bone + 1]
        } else {
            0.0
        };

        pulls[bone] = (pulls[bone] - after) / middle[bone];
    }

    for bone in 0..count {
        let onward = if bone + 1 < count {
            ways[bone + 1] * pulls[bone + 1]
        } else {
            DVec3::ZERO
        };

        ends[bone] += (onward - ways[bone] * pulls[bone]) * light(bone);
    }
}

impl Trail {
    pub fn settled(hangs: &Trails, led: &Led<'_>) -> Self {
        let mut trail = Self::as_led(led);

        let whole: f64 = led.bones.iter().map(|bone| f64::from(bone.length())).sum();
        let swings_over = (whole / -GRAVITY.y).sqrt();
        let long_step = Led {
            seconds: (swings_over * SHARE_OF_ITS_SWING_A_LONG_STEP_LASTS).max(led.seconds),
            ..*led
        };

        trail.comes_to_rest(hangs, &long_step, LONG_STEPS_IT_SETTLES_OVER);
        trail.comes_to_rest(hangs, led, STEPS_IT_SETTLES_OVER);
        trail
    }

    fn comes_to_rest(&mut self, hangs: &Trails, led: &Led<'_>, steps: usize) {
        for _ in 0..steps {
            self.goes_on(hangs, led);

            for speed in &mut self.speeds {
                *speed *= SHARE_OF_ITS_SPEED_KEPT_AS_IT_SETTLES;
            }
        }

        self.speeds.fill(DVec3::ZERO);
        self.went = None;
    }

    pub fn as_led(led: &Led<'_>) -> Self {
        Self::lying(led, |bones| {
            bones.iter().map(|bone| bone.as_dvec3()).collect()
        })
    }

    pub fn turned_as(led: &Led<'_>, turned: &[Quat]) -> Self {
        Self::lying(led, |bones| {
            bones
                .iter()
                .zip(turned)
                .map(|(bone, turned)| (*turned * *bone).as_dvec3())
                .collect()
        })
    }

    fn lying(led: &Led<'_>, lie: impl FnOnce(&[Vec3]) -> Vec<DVec3>) -> Self {
        let ways = lie(led.bones);
        let ends: Vec<DVec3> = ways
            .iter()
            .scan(DVec3::ZERO, |from, way| {
                *from += *way;

                Some(*from)
            })
            .collect();

        Self {
            at: led.at,
            went: None,
            turned: led.turned,
            speeds: vec![DVec3::ZERO; led.bones.len()],
            aims: aims_of(led.bones, &ends),
            ends,
            sides: Sides::default(),
            has_leapt: false,
            still_for: 0,
            were: Vec::new(),
            still_before: 0,
            is_not_turned_along: false,
        }
    }

    pub fn goes_on_as(led: &Led<'_>, trailed: &Trailed) -> Option<Self> {
        let is_one = trailed.ends.len() == led.bones.len()
            && trailed.speeds.len() == led.bones.len()
            && trailed.at.is_finite()
            && trailed.went.is_finite()
            && trailed
                .ends
                .iter()
                .chain(&trailed.speeds)
                .all(|three| three.is_finite());

        let ends: Vec<DVec3> = trailed.ends.iter().map(|end| end.as_dvec3()).collect();

        is_one.then(|| Self {
            at: trailed.at,
            went: Some(trailed.went.as_dvec3()),
            aims: aims_of(led.bones, &ends),
            ends,
            speeds: trailed
                .speeds
                .iter()
                .map(|speed| speed.as_dvec3())
                .collect(),
            ..Self::as_led(led)
        })
    }

    pub fn trailed(&self) -> Trailed {
        Trailed {
            at: self.at,
            went: self.went.unwrap_or_default().as_vec3(),
            ends: self.ends.iter().map(|end| end.as_vec3()).collect(),
            speeds: self.speeds.iter().map(|speed| speed.as_vec3()).collect(),
        }
    }

    pub const fn is_at_rest(&self) -> bool {
        self.still_for >= STEPS_STILL_BEFORE_IT_RESTS
    }

    pub fn ends(&self) -> impl Iterator<Item = DVec3> {
        self.ends.iter().map(|end| self.at + *end)
    }

    pub fn fastest(&self) -> f64 {
        self.speeds
            .iter()
            .map(|speed| speed.length())
            .fold(0.0, f64::max)
    }

    pub fn turns(&self, bones: &[Vec3]) -> Vec<Quat> {
        let mut turned = DQuat::IDENTITY;
        let mut from = DVec3::ZERO;

        bones
            .iter()
            .zip(&self.ends)
            .map(|(bone, end)| {
                let by = arc(turned * bone.as_dvec3(), *end - from);

                turned = (by * turned).normalize();
                from = *end;
                turned.as_quat()
            })
            .collect()
    }

    pub fn turned_clear_of_limbs(&self, led: &Led<'_>, turned: &[Quat]) -> Option<Vec<Quat>> {
        turned_clear(led, &self.sides, turned)
    }

    pub const fn does_not_turn_along(&mut self) {
        self.is_not_turned_along = true;
    }

    fn comes_along(&mut self, led: &Led<'_>) -> DVec3 {
        let moved = led.at - self.at;
        let turns = if mem::take(&mut self.is_not_turned_along) {
            DQuat::IDENTITY
        } else {
            led.turned * self.turned.inverse()
        };
        let mut went = self
            .went
            .unwrap_or_else(|| self.is_taken_up_going_by(moved, led.seconds));

        let otherwise = moved - went;
        let far = otherwise.length();

        let is_a_leap = !self.has_leapt && leaps(otherwise, turns);

        self.at = led.at;
        self.turned = led.turned;
        self.has_leapt = is_a_leap;

        if is_a_leap {
            for three in self
                .ends
                .iter_mut()
                .chain(&mut self.speeds)
                .chain(&mut self.aims)
            {
                *three = turns * *three;
            }

            self.sides.turn(turns);

            went = turns * went;
        } else {
            went += otherwise * (METRES_A_STEP_CHANGES_BY_THAT_ARE_FELT / far).min(1.0);
        }

        self.went = Some(went);
        went
    }

    fn is_taken_up_going_by(&mut self, moved: DVec3, seconds: f64) -> DVec3 {
        if moved.length() > METRES_A_STEP_ONE_TAKEN_UP_MAY_BE_GOING_BY {
            return DVec3::ZERO;
        }

        for speed in &mut self.speeds {
            *speed += moved / seconds;
        }

        moved
    }

    fn foretold(&self, hangs: &Trails, led: &Led<'_>, lay: &[DVec3]) -> Bones<DVec3> {
        let seconds = led.seconds;
        let gusts = Gusts::about(led.at, &led.blowing);
        let carried = (hangs.stiff / hangs.weighs).clamp(0.0, 1.0);
        let falls = GRAVITY - led.turned * GRAVITY * carried;
        let held_a_metre =
            KILOGRAMS_A_CUBIC_METRE_OF_AIR * HOW_BLUNT_IT_IS_TO_THE_AIR * hangs.thick * hangs.drag
                / hangs.weighs;
        let mut foretold = [DVec3::ZERO; MOST_BONES_OF_A_TRAIL];
        let mut from = DVec3::ZERO;
        let flutter = Flutter::of(led);
        let mut along_it = 0.0;

        for (bone, (at, speed)) in lay.iter().zip(&self.speeds).enumerate() {
            let along = (self.ends[bone] - from).normalize_or_zero();

            along_it += f64::from(led.bones[bone].length());

            let air = gusts.at(at.as_vec3()).as_dvec3() + led.stream + flutter.pushes_at(along_it);
            let slips = air - *speed;

            let lengthwise = along * slips.dot(along);
            let across = slips - lengthwise;

            let holds = held_a_metre * across.length().min(FASTEST_AIR_FELT) * seconds;
            let blown =
                (across + lengthwise * SHARE_THE_AIR_HOLDS_ALONG_IT) * (holds / (1.0 + holds));

            foretold[bone] = *at + (*speed + blown + falls * seconds) * seconds;
            from = self.ends[bone];
        }

        foretold
    }

    pub fn goes_on(&mut self, hangs: &Trails, led: &Led<'_>) {
        let count = led.bones.len();

        if count == 0 || count != self.ends.len() {
            return;
        }

        let felt = self.comes_along(led);

        self.were = self.ends.clone();
        self.still_before = self.still_for;

        let rod = Rod::of(hangs, led.bones, led.seconds);
        let ends_were = self.ends.clone();
        let mut lay = [DVec3::ZERO; MOST_BONES_OF_A_TRAIL];

        for (lay, end) in lay.iter_mut().zip(&self.ends) {
            *lay = *end - felt;
        }

        let foretold = self.foretold(hangs, led, &lay[..count]);

        for _ in 0..TURNS_A_STEP {
            let bent = Bent::of(&rod, led.bones, &self.ends, (&self.aims, &ends_were));
            let bends = bends_toward(&rod, count, &foretold, &bent, led.seconds);

            self.ends.copy_from_slice(&bends[..count]);

            for _ in 0..TURNS_ITS_LENGTHS_ARE_KEPT_OVER {
                keeps_its_lengths(&rod, &mut self.ends);
            }
        }

        let thrown = self.is_put_right(hangs, led, &rod, &ends_were);

        if self.ends.iter().any(|end| !end.is_finite()) {
            *self = Self::as_led(led);

            return;
        }

        let mut farthest = 0.0_f64;

        for (bone, speed) in self.speeds.iter_mut().enumerate() {
            let gone = self.ends[bone] - lay[bone] - thrown[bone];

            farthest = farthest.max(gone.distance(felt)).max(gone.length());
            *speed = gone / led.seconds;
        }

        self.still_for = if farthest < METRES_ONE_AT_REST_CREEPS {
            self.still_for.saturating_add(1)
        } else {
            0
        };
    }

    fn is_put_right(
        &mut self,
        hangs: &Trails,
        led: &Led<'_>,
        rod: &Rod,
        ends_were: &[DVec3],
    ) -> Bones<DVec3> {
        let whole: f64 = rod.long.iter().sum();
        let near = limbs_near(led, whole + hangs.thick);
        let bent_to = self.ends.clone();

        near.pushes_all_out(led, &self.sides, rod, &mut self.ends);

        let solids = Solids::about(led, hangs.thick, &self.ends, &self.speeds);

        let mut thrown = [DVec3::ZERO; MOST_BONES_OF_A_TRAIL];
        let mut turned = DQuat::IDENTITY;
        let mut from = DVec3::ZERO;

        for (bone, along) in led.bones.iter().enumerate() {
            let long = rod.long[bone];
            let bent = bent_to[bone];
            let aim = (turned * along.as_dvec3()).normalize_or(DVec3::NEG_Y);
            let lies = (self.ends[bone] - from).normalize_or(aim);

            let pushed = near.pushes_out(led, &self.sides, bone, from, lies * long);
            let mut way = pushed / long;

            let by = arc(aim, way);
            let angle = by.angle_between(DQuat::IDENTITY);

            if angle > hangs.most {
                way = DQuat::IDENTITY.slerp(by, hangs.most / angle) * aim;
            }

            way = solids.lays(bone, from, way, long);

            self.aims[bone] = aim * long;
            turned = (arc(aim, way) * turned).normalize();
            from += way * long;
            self.ends[bone] = from;
            thrown[bone] = thrown_by(from - bent, bent - ends_were[bone]);
        }

        self.sides.follow(led, &near, &self.ends);
        thrown
    }
}

struct Flutter {
    side: DVec3,
    speed: f64,
    wave: f64,
    whole: f64,
    gone: f64,
}

impl Flutter {
    fn of(led: &Led<'_>) -> Self {
        let velocity = led.blowing.velocity;
        let whole: f64 = led.bones.iter().map(|bone| f64::from(bone.length())).sum();
        let wave = (whole * WAVES_FOR_EACH_OF_ITS_LENGTHS).max(METRES_THE_SHORTEST_WAVE_IS);

        Self {
            side: velocity.cross(DVec3::Y).try_normalize().unwrap_or(DVec3::X),
            speed: velocity.length(),
            wave,
            whole: whole.max(SHORTEST_BONE),
            gone: led.blowing.blown.length() / wave + led.flutters_from,
        }
    }

    fn pushes_at(&self, along: f64) -> DVec3 {
        if self.speed == 0.0 {
            return DVec3::ZERO;
        }

        let turns = self.gone - along / self.wave;
        let swings = (TAU * (turns - turns.floor())).sin();

        self.side * (self.speed * SHARE_OF_THE_WIND_THAT_FLUTTERS * swings * along / self.whole)
    }
}

fn thrown_by(put: DVec3, went: DVec3) -> DVec3 {
    let Some(way) = put.try_normalize() else {
        return DVec3::ZERO;
    };
    let went = went.dot(way);
    let goes = went + put.length();

    way * (goes - went.max(0.0).min(goes))
}
