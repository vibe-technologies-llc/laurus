mod climbing;
mod clothes;
mod nimble;
mod roaming;

use std::{
    array::from_fn,
    f32::consts::{FRAC_PI_2, PI, TAU},
    iter::repeat_n,
};

use glam::{Mat3, Quat, Vec2, Vec3};
use laurus_core::Hold;

pub use self::clothes::{clothes, dressed};
use super::{Built, Jointed, Moves, Swings};

const KEYS_A_SECOND: f32 = 30.0;
const SIDES: u32 = 24;
const ROWS_OF_A_CAP: u32 = 8;

const SECONDS_OF_A_BREATH: f32 = 4.0;
const SECONDS_OF_A_STRIDE: f32 = 1.0;
const SECONDS_OF_A_TURN: f32 = 1.2;

const METRES_OF_A_STRIDE: f32 = 0.9;
const SHARE_OF_A_STRIDE_ON_THE_GROUND: f32 = 0.6;
const LIFTS_A_FOOT: f32 = 0.1;
const TIPS_A_FOOT: f32 = 0.25;
const SINKS_STANDING: f32 = 0.01;
const SINKS_IN_A_BREATH: f32 = 0.006;
const SINKS_WALKING: f32 = 0.06;
const ARMS_HANG: f32 = 1.35;
const ARMS_SWING: f32 = 0.4;
const ELBOWS_BEND: f32 = 0.25;

const FINGERS_POINT: Vec3 = Vec3::new(0.0, 0.45, 0.9);
const ELBOWS_ARE_OUT: f32 = 0.7;

const HIPS: usize = 0;
const SPINE: usize = 1;
const CHEST: usize = 2;
const NECK: usize = 3;
const HEAD: usize = 4;
const LEGS: [[usize; 3]; 2] = [[11, 12, 13], [15, 16, 17]];
const ARMS: [[usize; 2]; 2] = [[5, 6], [8, 9]];
const SIDEWAYS: [f32; 2] = [1.0, -1.0];

const JOINTS: [(&str, Option<usize>, Vec3); 19] = [
    ("hips", None, Vec3::new(0.0, 0.95, 0.0)),
    ("spine", Some(0), Vec3::new(0.0, 1.06, 0.0)),
    ("chest", Some(1), Vec3::new(0.0, 1.24, 0.0)),
    ("neck", Some(2), Vec3::new(0.0, 1.48, 0.0)),
    ("head", Some(3), Vec3::new(0.0, 1.58, 0.0)),
    ("left arm", Some(2), Vec3::new(0.18, 1.42, 0.0)),
    ("left forearm", Some(5), Vec3::new(0.45, 1.42, 0.0)),
    ("left hand", Some(6), Vec3::new(0.70, 1.42, 0.0)),
    ("right arm", Some(2), Vec3::new(-0.18, 1.42, 0.0)),
    ("right forearm", Some(8), Vec3::new(-0.45, 1.42, 0.0)),
    ("right hand", Some(9), Vec3::new(-0.70, 1.42, 0.0)),
    ("left thigh", Some(0), Vec3::new(0.09, 0.90, 0.0)),
    ("left shin", Some(11), Vec3::new(0.09, 0.49, 0.015)),
    ("left foot", Some(12), Vec3::new(0.09, 0.08, 0.0)),
    ("left toes", Some(13), Vec3::new(0.09, 0.03, 0.12)),
    ("right thigh", Some(0), Vec3::new(-0.09, 0.90, 0.0)),
    ("right shin", Some(15), Vec3::new(-0.09, 0.49, 0.015)),
    ("right foot", Some(16), Vec3::new(-0.09, 0.08, 0.0)),
    ("right toes", Some(17), Vec3::new(-0.09, 0.03, 0.12)),
];

const LIMBS: [(usize, Vec3, Vec3, Vec2); 15] = [
    (
        0,
        Vec3::new(-0.06, 0.95, 0.0),
        Vec3::new(0.06, 0.95, 0.0),
        Vec2::new(0.11, 0.1),
    ),
    (
        1,
        Vec3::new(0.0, 1.0, 0.0),
        Vec3::new(0.0, 1.2, 0.0),
        Vec2::new(0.13, 0.09),
    ),
    (
        2,
        Vec3::new(0.0, 1.22, 0.0),
        Vec3::new(0.0, 1.38, 0.0),
        Vec2::new(0.17, 0.11),
    ),
    (
        3,
        Vec3::new(0.0, 1.44, 0.0),
        Vec3::new(0.0, 1.56, 0.0),
        Vec2::splat(0.05),
    ),
    (
        4,
        Vec3::new(0.0, 1.63, 0.01),
        Vec3::new(0.0, 1.71, 0.01),
        Vec2::new(0.08, 0.1),
    ),
    (
        5,
        Vec3::new(0.18, 1.42, 0.0),
        Vec3::new(0.44, 1.42, 0.0),
        Vec2::splat(0.048),
    ),
    (
        6,
        Vec3::new(0.45, 1.42, 0.0),
        Vec3::new(0.69, 1.42, 0.0),
        Vec2::splat(0.038),
    ),
    (
        7,
        Vec3::new(0.72, 1.42, 0.0),
        Vec3::new(0.82, 1.42, 0.0),
        Vec2::new(0.02, 0.04),
    ),
    (
        11,
        Vec3::new(0.09, 0.90, 0.0),
        Vec3::new(0.09, 0.50, 0.015),
        Vec2::splat(0.075),
    ),
    (
        12,
        Vec3::new(0.09, 0.49, 0.015),
        Vec3::new(0.09, 0.10, 0.0),
        Vec2::splat(0.052),
    ),
    (
        15,
        Vec3::new(-0.09, 0.90, 0.0),
        Vec3::new(-0.09, 0.50, 0.015),
        Vec2::splat(0.075),
    ),
    (
        16,
        Vec3::new(-0.09, 0.49, 0.015),
        Vec3::new(-0.09, 0.10, 0.0),
        Vec2::splat(0.052),
    ),
    (
        8,
        Vec3::new(-0.18, 1.42, 0.0),
        Vec3::new(-0.44, 1.42, 0.0),
        Vec2::splat(0.048),
    ),
    (
        9,
        Vec3::new(-0.45, 1.42, 0.0),
        Vec3::new(-0.69, 1.42, 0.0),
        Vec2::splat(0.038),
    ),
    (
        10,
        Vec3::new(-0.72, 1.42, 0.0),
        Vec3::new(-0.82, 1.42, 0.0),
        Vec2::new(0.02, 0.04),
    ),
];

#[derive(Clone, Copy, Default)]
struct Foot {
    ankle: Vec3,
    turned: f32,
    tipped: f32,
}

#[derive(Clone, Copy, Default)]
struct Stands {
    sinks: f32,
    along: f32,
    aside: f32,
    turned: f32,
    feet: [Foot; 2],
    swing: [f32; 2],
    leans: f32,
    rolls: f32,
    nods: f32,
    raised: [f32; 2],
    elbows: [f32; 2],
    knees: f32,
    holds: Option<[Vec3; 2]>,
}

const fn rest(joint: usize) -> Vec3 {
    JOINTS[joint].2
}

fn limb(built: &mut Built, joint: usize, [from, to]: [Vec3; 2], thick: Vec2) {
    let along = (to - from).normalize();
    let side = if along.x.abs() > 0.5 {
        Vec3::Y
    } else {
        Vec3::X
    };

    let front = side.cross(along);

    let girth = PI * (thick.x + thick.y);
    let first = built.places.len() as u32;
    let rows = 2 * ROWS_OF_A_CAP + 1;

    for row in 0..=rows {
        let is_past_the_middle = row > ROWS_OF_A_CAP;
        let angle = PI * (row - u32::from(is_past_the_middle)) as f32 / (2 * ROWS_OF_A_CAP) as f32;
        let (out, down) = angle.sin_cos();
        let end = if is_past_the_middle { to } else { from };

        for turn in 0..=SIDES {
            let around = turn as f32 / SIDES as f32;
            let (across, ahead) = (around * TAU).sin_cos();

            let place = end + side * (across * out * thick.x) + front * (ahead * out * thick.y)
                - along * (down * thick.y);
            let normal = side * (across * out / thick.x) + front * (ahead * out / thick.y)
                - along * (down / thick.y);

            built.corner(
                place,
                normal.normalize(),
                Vec2::new(around * girth, -along.dot(place - from)),
            );
            built.holds.push(Hold::strongest([(joint as u16, 1.0)]));
        }
    }

    let across = SIDES + 1;

    for row in 0..rows {
        for turn in 0..SIDES {
            let corner = first + row * across + turn;
            let [a, b, c, d] = [corner, corner + 1, corner + across + 1, corner + across];

            if row > 0 {
                built.indices.extend([a, b, c]);
            }

            if row + 1 < rows {
                built.indices.extend([a, c, d]);
            }
        }
    }
}

fn block(built: &mut Built, joint: usize, least: Vec3, most: Vec3) {
    let slab = Built::slab(most - least);
    let first = built.places.len() as u32;

    built.holds.extend(repeat_n(
        Hold::strongest([(joint as u16, 1.0)]),
        slab.places.len(),
    ));
    built.places.extend(
        slab.places
            .iter()
            .map(|place| *place + (least + most) / 2.0),
    );
    built.normals.extend(slab.normals);
    built.within.extend(slab.within);
    built
        .indices
        .extend(slab.indices.iter().map(|index| first + index));
}

pub fn built() -> Built {
    let mut built = Built::default();

    for (joint, from, to, thick) in LIMBS {
        limb(&mut built, joint, [from, to], thick);
    }

    shod(&mut built);
    built
}

fn shod(built: &mut Built) {
    for ([_, _, foot], side) in LEGS.into_iter().zip(SIDEWAYS) {
        let middle = rest(foot).x;
        let [inner, outer] = [middle - 0.04 * side, middle + 0.05 * side];

        let [least, most] = [inner.min(outer), inner.max(outer)];

        block(
            built,
            foot,
            Vec3::new(least, 0.0, -0.07),
            Vec3::new(most, 0.07, 0.12),
        );
        block(
            built,
            foot + 1,
            Vec3::new(least, 0.0, 0.12),
            Vec3::new(most, 0.045, 0.19),
        );
    }
}

fn turned_from(rest: Vec3, ahead_at_rest: Vec3, to: Vec3, ahead: Vec3) -> Quat {
    let squared = |along: Vec3, ahead: Vec3| {
        let along = along.normalize();
        let aside = ahead.cross(along).normalize();

        Mat3::from_cols(aside, along, aside.cross(along))
    };

    Quat::from_mat3(&(squared(to, ahead) * squared(rest, ahead_at_rest).transpose()))
}

struct Bent {
    upper: Vec3,
    lower: Vec3,
    ahead: Vec3,
}

fn bent([upper, lower]: [Vec3; 2], way: Vec3, toward: Vec3) -> Bent {
    let far = way.length().min(upper.length() + lower.length() - 1e-4);

    let halfway = (far * far + upper.length_squared() - lower.length_squared()) / (2.0 * far);
    let out = (upper.length_squared() - halfway * halfway).max(0.0).sqrt();
    let way = way.normalize();
    let ahead = toward.reject_from_normalized(way).normalize();

    let middle = way * halfway + ahead * out;

    Bent {
        upper: middle,
        lower: way * far - middle,
        ahead,
    }
}

fn leg(hips: Vec3, turned: Quat, (foot, knee): (Foot, f32), bones: [usize; 3]) -> [Quat; 3] {
    let [thigh, shin, ankle] = bones.map(rest);
    let top = hips + turned * (thigh - rest(HIPS));

    let [upper, lower] = [shin - thigh, ankle - shin];

    let toward = Quat::from_rotation_y(foot.turned + knee) * Vec3::Z + turned * Vec3::Z;
    let bent = bent([upper, lower], foot.ankle - top, toward);

    let faces = |rest: Vec3| Vec3::Z.reject_from_normalized(rest.normalize());

    [
        turned_from(upper, faces(upper), bent.upper, bent.ahead),
        turned_from(lower, faces(lower), bent.lower, bent.ahead),
        Quat::from_rotation_y(foot.turned) * Quat::from_rotation_x(foot.tipped),
    ]
}

fn arm(shoulder: Vec3, wrist: Vec3, side: f32, bones: [usize; 2]) -> [Quat; 3] {
    let [arm, forearm] = bones.map(rest);
    let hand = rest(bones[1] + 1);

    let [upper, lower] = [forearm - arm, hand - forearm];

    let toward = Vec3::new(ELBOWS_ARE_OUT * side, -1.0, 0.0);
    let bent = bent([upper, lower], wrist - shoulder, toward);

    [
        turned_from(upper, Vec3::NEG_Y, bent.upper, bent.ahead),
        turned_from(lower, Vec3::NEG_Y, bent.lower, bent.ahead),
        turned_from(lower, Vec3::NEG_Y, FINGERS_POINT, Vec3::NEG_Y),
    ]
}

fn turns_of(stands: &Stands) -> (Vec3, [Quat; JOINTS.len()]) {
    let turned = Quat::from_rotation_y(stands.turned) * Quat::from_rotation_z(stands.rolls);
    let hips = rest(HIPS) + Vec3::new(stands.aside, -stands.sinks, stands.along);
    let torso = turned * Quat::from_rotation_x(stands.leans);
    let looks = turned * Quat::from_rotation_x(stands.nods);
    let mut whole = [turned; JOINTS.len()];

    whole[SPINE] = turned * Quat::from_rotation_x(stands.leans / 2.0);
    whole[CHEST] = torso;
    whole[NECK] = turned * Quat::from_rotation_x((stands.leans + stands.nods) / 2.0);
    whole[HEAD] = looks;

    for (index, [thigh, shin, foot]) in LEGS.into_iter().enumerate() {
        let knee = stands.knees * SIDEWAYS[index];
        let foots = (stands.feet[index], knee);
        let [upper, lower, sole] = leg(hips, turned, foots, [thigh, shin, foot]);

        whole[thigh] = upper;
        whole[shin] = lower;
        whole[foot] = sole;
        whole[foot + 1] = sole;
    }

    for (index, [arm, forearm]) in ARMS.into_iter().enumerate() {
        let hangs = Quat::from_rotation_z((stands.raised[index] - ARMS_HANG) * SIDEWAYS[index]);
        let swung = |by: f32| torso * Quat::from_rotation_x(-by) * hangs;

        whole[arm] = swung(stands.swing[index]);
        whole[forearm] = swung(stands.swing[index] + ELBOWS_BEND + stands.elbows[index]);
        whole[forearm + 1] = whole[forearm];
    }

    if let Some(wrists) = stands.holds {
        let chest = hips
            + whole[HIPS] * (rest(SPINE) - rest(HIPS))
            + whole[SPINE] * (rest(CHEST) - rest(SPINE));

        for (index, bones) in ARMS.into_iter().enumerate() {
            let shoulder = chest + whole[CHEST] * (rest(bones[0]) - rest(CHEST));
            let [upper, lower, hand] = arm(shoulder, wrists[index], SIDEWAYS[index], bones);

            whole[bones[0]] = upper;
            whole[bones[1]] = lower;
            whole[bones[1] + 1] = hand;
        }
    }

    let own = from_fn(|joint| {
        JOINTS[joint]
            .1
            .map_or(whole[joint], |above| whole[above].inverse() * whole[joint])
            .normalize()
    });

    (hips, own)
}

fn moving(name: &'static str, seconds: f32, stands: impl Fn(f32) -> Stands) -> Swings {
    let keys = (seconds * KEYS_A_SECOND).round() as u32;
    let shares: Vec<f32> = (0..=keys).map(|key| key as f32 / keys as f32).collect();
    let poses: Vec<(Vec3, [Quat; JOINTS.len()])> = shares
        .iter()
        .map(|share| turns_of(&stands(*share)))
        .collect();

    Swings {
        name,
        seconds: shares.iter().map(|share| share * seconds).collect(),
        turns: (0..JOINTS.len())
            .map(|joint| poses.iter().map(|(_, turns)| turns[joint]).collect())
            .collect(),
        places: Some(Moves {
            joint: HIPS,
            places: poses.iter().map(|(hips, _)| *hips).collect(),
        }),
        weights: Vec::new(),
    }
}

const fn planted(leg: usize) -> Foot {
    Foot {
        ankle: rest(LEGS[leg][2]),
        turned: 0.0,
        tipped: 0.0,
    }
}

fn smooth(share: f32) -> f32 {
    share * share * (3.0 - 2.0 * share)
}

fn breathes(share: f32) -> Stands {
    Stands {
        sinks: SINKS_STANDING + SINKS_IN_A_BREATH * (0.5 - 0.5 * (share * TAU).cos()),
        along: 0.0,
        turned: 0.0,
        feet: [planted(0), planted(1)],
        ..Stands::default()
    }
}

fn strides(share: f32) -> Stands {
    let along = share * METRES_OF_A_STRIDE;
    let ahead = SHARE_OF_A_STRIDE_ON_THE_GROUND * METRES_OF_A_STRIDE / 2.0;

    let foot = |leg: usize| {
        let since_it_came_down = (share + 0.5 * leg as f32).fract();
        let came_down_at = along + ahead - since_it_came_down * METRES_OF_A_STRIDE;
        let lifted = ((since_it_came_down - SHARE_OF_A_STRIDE_ON_THE_GROUND)
            / (1.0 - SHARE_OF_A_STRIDE_ON_THE_GROUND))
            .max(0.0);

        Foot {
            ankle: rest(LEGS[leg][2])
                + Vec3::new(
                    0.0,
                    LIFTS_A_FOOT * (lifted * PI).sin().powi(2),
                    came_down_at + smooth(lifted) * METRES_OF_A_STRIDE,
                ),
            turned: 0.0,
            tipped: TIPS_A_FOOT * (lifted * TAU).sin(),
        }
    };
    let swing = ARMS_SWING * ((share - ahead / METRES_OF_A_STRIDE) * TAU).cos();

    Stands {
        sinks: SINKS_WALKING,
        along,
        turned: 0.0,
        feet: [foot(0), foot(1)],
        swing: [-swing, swing],
        ..Stands::default()
    }
}

fn turns_about(share: f32) -> Stands {
    let foot = |leg: usize| {
        let lifted = (share * 2.0 - leg as f32).clamp(0.0, 1.0);
        let turned = smooth(lifted) * FRAC_PI_2;

        Foot {
            ankle: Quat::from_rotation_y(turned) * rest(LEGS[leg][2])
                + Vec3::Y * LIFTS_A_FOOT * (lifted * PI).sin().powi(2),
            turned,
            tipped: 0.0,
        }
    };

    Stands {
        sinks: SINKS_STANDING + SINKS_WALKING * (share * PI).sin(),
        along: 0.0,
        turned: smooth(share) * FRAC_PI_2,
        feet: [foot(0), foot(1)],
        ..Stands::default()
    }
}

fn with_clips(clips: Vec<Swings>) -> Jointed {
    Jointed {
        names: JOINTS.map(|(name, ..)| name.to_owned()).to_vec(),
        under: JOINTS.map(|(_, under, _)| under).to_vec(),
        stand: JOINTS.map(|(.., at)| at).to_vec(),
        clips,
    }
}

pub fn jointed() -> Jointed {
    with_clips(
        [
            moving("stand", SECONDS_OF_A_BREATH, breathes),
            moving("walk", SECONDS_OF_A_STRIDE, strides),
            moving("turn", SECONDS_OF_A_TURN, turns_about),
        ]
        .into_iter()
        .chain(nimble::clips())
        .chain(climbing::clips())
        .collect(),
    )
}

pub fn roaming() -> Jointed {
    with_clips(
        [moving("stand", SECONDS_OF_A_BREATH, breathes)]
            .into_iter()
            .chain(roaming::clips())
            .collect(),
    )
}
