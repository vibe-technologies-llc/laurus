use std::{collections::BTreeMap, f32::consts::FRAC_PI_2};

use glam::{Affine3A, Quat, Vec3, Vec4};

use super::{LaidKeys, Stretch};
use crate::rig::{Between, Clip, Joint, Keys, Playing, Rig, Track, Weighing, rows_of};

const APART: f32 = 1.0 / 60.0;
const MOMENTS: usize = 97;
const NEARLY: f32 = 1e-4;

fn joint(name: &str, under: Option<u32>, turned: Quat, at: Vec3) -> Joint {
    Joint {
        name: name.to_owned(),
        under,
        rows: rows_of(&Affine3A::from_rotation_translation(turned, at)),
    }
}

fn someone() -> Rig {
    let lying = Quat::from_rotation_x(-FRAC_PI_2);
    let leaning = Quat::from_rotation_z(0.4);

    Rig {
        joints: vec![
            joint("root", None, lying, Vec3::new(0.0, 0.0, 0.1)),
            joint("Hips", Some(0), lying.inverse(), Vec3::new(0.0, 0.0, 1.0)),
            joint(
                "Arm_L_04",
                Some(1),
                Quat::from_rotation_y(0.3),
                Vec3::new(0.2, 0.5, 0.0),
            ),
            joint("Hand_L_05", Some(2), leaning, Vec3::new(0.3, 0.0, 0.02)),
            joint(
                "Arm_R_11",
                Some(1),
                Quat::from_rotation_x(1.1),
                Vec3::new(-0.2, 0.5, 0.0),
            ),
            joint(
                "Hand_R_12",
                Some(4),
                Quat::IDENTITY,
                Vec3::new(-0.3, 0.01, 0.0),
            ),
        ],
        clips: vec![waves()],
        ..Rig::default()
    }
}

fn track(joint: u32, between: Between, seconds: &[f32], keys: Keys) -> Track {
    Track {
        joint,
        between,
        seconds: seconds.to_vec(),
        keys,
    }
}

fn turned(axis: Vec3, by: f32) -> [f32; 4] {
    Quat::from_axis_angle(axis.normalize(), by).to_array()
}

fn waves() -> Clip {
    Clip {
        tracks: vec![
            track(
                1,
                Between::Curved,
                &[0.0, 0.5, 2.0],
                Keys::Places(vec![
                    [0.0; 3],
                    [0.0, 0.0, 1.0],
                    [0.4, 0.0, 0.0],
                    [0.2, 0.1, 0.0],
                    [0.1, -0.4, 1.1],
                    [0.2, 0.1, 0.3],
                    [0.0, 0.0, 0.1],
                    [0.3, -1.2, 0.9],
                    [0.0; 3],
                ]),
            ),
            track(
                2,
                Between::Straight,
                &[0.0, 0.7, 1.4, 2.0],
                Keys::Turns(vec![
                    turned(Vec3::X, 0.2),
                    turned(Vec3::new(1.0, 1.0, 0.0), 0.9),
                    turned(Vec3::Z, -0.8),
                    turned(Vec3::Y, 0.4),
                ]),
            ),
            track(
                5,
                Between::Held,
                &[0.0, 1.0],
                Keys::Turns(vec![turned(Vec3::X, 0.1), turned(Vec3::X, 0.6)]),
            ),
        ],
        weighings: vec![Weighing {
            morph: 0,
            between: Between::Straight,
            seconds: vec![0.0, 2.0],
            keys: vec![0.0, 1.0],
        }],
        ..Clip::at_rest("wave", 2.0)
    }
}

fn stands(rig: &Rig, clip: &Clip, seconds: f32) -> Vec<Affine3A> {
    let rig = Rig {
        clips: vec![clip.clone()],
        ..rig.clone()
    };

    rig.stands(&[Playing {
        clip: 0,
        seconds,
        share: 1.0,
    }])
}

fn moments(lasts: f32) -> impl Iterator<Item = f32> {
    (0..=MOMENTS).map(move |moment| lasts * moment as f32 / MOMENTS as f32)
}

fn off_by(one: &[Affine3A], other: &[Affine3A]) -> f32 {
    one.iter()
        .zip(other)
        .flat_map(|(one, other)| {
            one.to_cols_array()
                .into_iter()
                .zip(other.to_cols_array())
                .map(|(one, other)| (one - other).abs())
        })
        .fold(0.0, f32::max)
}

#[test]
fn a_whole_stretch_at_its_own_pace_is_the_clip_to_the_bit() {
    let clip = waves();
    let whole = Stretch {
        begins: 0.0,
        ends: clip.seconds,
        pace: 1.0,
    };

    assert_eq!(clip.stretched(whole), clip);
}

#[test]
fn a_stretch_stands_as_the_clip_does_at_every_moment_of_it() {
    let rig = someone();
    let clip = waves();

    for (begins, ends, pace) in [(0.3, 1.7, 1.0), (0.5, 2.0, 2.5), (0.0, 1.0, 0.25)] {
        let cut = clip.stretched(Stretch { begins, ends, pace });

        assert!(rig.holds(&Clip {
            weighings: Vec::new(),
            ..cut.clone()
        }));
        assert_eq!(cut.seconds, (ends - begins) / pace);

        for at in moments(cut.seconds * 0.999) {
            let off = off_by(
                &stands(&rig, &cut, at),
                &stands(&rig, &clip, begins + at * pace),
            );

            assert!(off < NEARLY, "{begins} to {ends} at {at}: {off}");
        }
    }
}

#[test]
fn a_stretch_of_no_length_is_one_pose() {
    let cut = waves().stretched(Stretch {
        begins: 1.0,
        ends: 1.0,
        pace: 1.0,
    });

    assert_eq!(cut.seconds, 0.0);
    assert!(cut.tracks.iter().all(|track| track.seconds == [0.0]));
}

#[test]
fn sides_are_found_by_name_whatever_number_an_exporter_gave_them() {
    let rig = someone();

    let of = |names: &[&str]| {
        let rig = Rig {
            joints: names
                .iter()
                .map(|name| joint(name, None, Quat::IDENTITY, Vec3::ZERO))
                .collect(),
            ..Rig::default()
        };

        rig.sides(&BTreeMap::new()).pairs().collect::<Vec<_>>()
    };

    assert_eq!(
        rig.sides(&BTreeMap::new()).pairs().collect::<Vec<_>>(),
        [[2, 4], [3, 5]]
    );
    assert_eq!(of(&["left hand", "right hand"]), [[0, 1]]);
    assert_eq!(of(&["mixamorig:LeftArm", "mixamorig:RightArm"]), [[0, 1]]);
    assert_eq!(of(&["thigh.l", "thigh.r"]), [[0, 1]]);
    assert_eq!(of(&["LArm", "RArm", "Leg"]), [[0, 1]]);
    assert_eq!(
        of(&["b_LeftLeg01_015", "b_RightLeg01_019", "b_LeftLeg02_016"]),
        [[0, 1]]
    );
    assert_eq!(of(&["bright", "bleft_2", "hips"]), [[0, 1]]);
    assert_eq!(of(&["tail", "tair", "ear"]), Vec::<[usize; 2]>::new());

    let said = BTreeMap::from([("Arm_L_04".to_owned(), "Hand_R_12".to_owned())]);

    assert_eq!(rig.sides(&said).pairs().collect::<Vec<_>>(), [[2, 5]]);
}

#[test]
fn a_mirrored_clip_stands_as_a_mirror_shows_it_and_mirrored_twice_is_itself() {
    let rig = someone();
    let clip = waves();

    let sides = rig.sides(&BTreeMap::new());
    let mirrored = rig.mirrored(&clip, &sides);

    let twice = rig.mirrored(&mirrored, &sides);
    let rest = rig.stands(&[]);

    for at in moments(clip.seconds) {
        let was = stands(&rig, &clip, at);
        let is = stands(&rig, &mirrored, at);

        for from in 0..rig.joints.len() {
            let to = sides.joint(from);
            let turned = |stands: &[Affine3A], joint: usize| {
                Quat::from_mat3a(&(stands[joint].matrix3 * rest[joint].matrix3.inverse()))
            };

            let [one, other] = [turned(&was, from), turned(&is, to)];
            let across = Quat::from_xyzw(one.x, -one.y, -one.z, one.w);

            assert!(
                1.0 - across.dot(other).abs() < NEARLY,
                "joint {from} at {at}"
            );
        }

        assert!(off_by(&stands(&rig, &twice, at), &was) < NEARLY, "{at}");
    }

    assert!(off_by(&stands(&rig, &mirrored, 0.7), &stands(&rig, &clip, 0.7)) > 0.1);
}

#[test]
fn joined_ends_meet_without_a_jump_and_what_travels_goes_on() {
    let rig = someone();
    let clip = waves();

    let joined = rig.joined(&clip, 0.4, None, APART);
    let travels = rig.joined(&clip, 0.4, Some(1), APART);

    let first = stands(&rig, &joined, 0.0);

    assert!(rig.holds(&Clip {
        weighings: Vec::new(),
        ..joined.clone()
    }));
    assert!(off_by(&stands(&rig, &joined, 2.0), &first) < 1e-5);
    assert!(off_by(&stands(&rig, &joined, 1.5), &stands(&rig, &clip, 1.5)) < 1e-5);
    assert_eq!(joined.weighings[0].at(2.0), Some(0.0));

    let mut before = stands(&rig, &joined, 0.0);

    for at in moments(joined.seconds).skip(1) {
        let now = stands(&rig, &joined, at);
        let steps_into_what_is_held = [1.0, 2.0].iter().any(|held| (at - held).abs() < 0.03);

        assert!(
            off_by(&now, &before) < 0.15 || steps_into_what_is_held,
            "{at}"
        );

        before = now;
    }

    let [begins, ends] = [0.0, 2.0].map(|at| stands(&rig, &travels, at)[1].translation);

    assert!((begins.y - ends.y).abs() < 1e-5, "{begins} {ends}");
    assert!((begins.z - ends.z).abs() > 0.5, "{begins} {ends}");
}

#[test]
fn a_clip_whose_ends_meet_is_joined_by_leaving_it_as_it_is() {
    let rig = someone();
    let still = Clip {
        tracks: vec![track(
            2,
            Between::Straight,
            &[0.0, 0.5, 1.0],
            Keys::Turns(vec![
                turned(Vec3::X, 0.2),
                turned(Vec3::X, 0.9),
                turned(Vec3::X, 0.2),
            ]),
        )],
        ..Clip::at_rest("nods", 1.0)
    };

    assert_eq!(rig.joined(&still, 0.3, None, APART), still);
}

#[test]
fn keys_laid_over_take_the_place_of_a_joint_or_are_added_to_it() {
    let rig = someone();
    let clip = waves();
    let quarter = Quat::from_rotation_x(FRAC_PI_2);

    let laid = |adds: bool| {
        let mut over = clip.clone();

        rig.lays_keys_over(
            &mut over,
            LaidKeys {
                joint: 2,
                adds,
                seconds: vec![0.0, 1.0],
                keys: Keys::Turns(vec![Quat::IDENTITY.to_array(), quarter.to_array()]),
            },
            APART,
        );
        over
    };
    let own = |clip: &Clip, at: f32| {
        let stands = stands(&rig, clip, at);

        Quat::from_mat3a(&(stands[1].matrix3.inverse() * stands[2].matrix3))
    };

    let [instead, added] = [false, true].map(laid);

    for at in moments(clip.seconds) {
        let by = Quat::IDENTITY.slerp(quarter, at.min(1.0));

        assert!(own(&instead, at).angle_between(by) < 2e-3, "{at}");
        assert!(
            own(&added, at).angle_between(own(&clip, at) * by) < 2e-3,
            "{at}"
        );
    }

    assert!(rig.holds(&Clip {
        weighings: Vec::new(),
        ..added
    }));
}

#[test]
fn a_clip_takes_the_place_of_one_of_its_name_and_comes_after_the_others_else() {
    let rig = someone();

    let laid = rig.with_clips([Clip::at_rest("wave", 3.0), Clip::at_rest("bow", 1.0)]);

    let clips: Vec<(&str, f32)> = laid
        .clips
        .iter()
        .map(|clip| (clip.name.as_str(), clip.seconds))
        .collect();

    assert_eq!(clips, [("wave", 3.0), ("bow", 1.0)]);
}

#[test]
fn what_is_kept_between_two_curved_keys_is_one_curve_however_it_is_cut() {
    let clip = waves();
    let run = super::Run::of(&clip.tracks[0]);
    let cut = run.stretched(Stretch {
        begins: 0.9,
        ends: 1.6,
        pace: 1.0,
    });

    for at in moments(0.7) {
        let off: Vec4 = (cut.at(at) - run.at(0.9 + at)).abs();

        assert!(off.max_element() < 1e-5, "{at}: {off}");
    }
}

#[test]
fn a_pose_taken_apart_joint_by_joint_stands_as_it_did_put_together() {
    let rig = someone();

    for seconds in moments(1.0) {
        let stances = rig.stances_in(&rig.clips[0], seconds);
        let together = rig.stands_by(&stances);
        let again = rig.stands_by(&rig.stances_by(&together));

        assert!(off_by(&together, &stands(&rig, &rig.clips[0], seconds)) < 1e-5);
        assert!(off_by(&together, &again) < 1e-5);
    }
}
