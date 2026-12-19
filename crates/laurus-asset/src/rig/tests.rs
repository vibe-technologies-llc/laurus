use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use glam::{Affine3A, Quat, Vec3};

use super::{Above, Between, Clip, Joint, Keys, Playing, Rig, Skin, Track, rows_of};

fn placed(name: &str, under: Option<u32>, at: Vec3) -> Joint {
    Joint {
        name: name.to_owned(),
        under,
        rows: rows_of(&Affine3A::from_translation(at)),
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

fn clip(name: &str, tracks: Vec<Track>) -> Clip {
    Clip {
        name: name.to_owned(),
        seconds: 1.0,
        tracks,
    }
}

fn arm() -> Rig {
    let quarter = Quat::from_rotation_z(FRAC_PI_2).to_array();

    Rig {
        joints: vec![
            placed("shoulder", None, Vec3::Y),
            placed("elbow", Some(0), Vec3::X),
        ],
        skins: vec![Skin {
            joints: vec![0, 1],
            into_the_joints: vec![
                rows_of(&Affine3A::from_translation(-Vec3::Y)),
                rows_of(&Affine3A::from_translation(Vec3::new(-1.0, -1.0, 0.0))),
            ],
        }],
        clips: vec![
            clip(
                "raise",
                vec![track(
                    0,
                    Between::Straight,
                    &[0.0, 1.0],
                    Keys::Turns(vec![[0.0, 0.0, 0.0, 1.0], quarter]),
                )],
            ),
            clip(
                "reach",
                vec![track(
                    1,
                    Between::Straight,
                    &[0.0, 1.0],
                    Keys::Places(vec![[1.0, 0.0, 0.0], [3.0, 0.0, 0.0]]),
                )],
            ),
        ],
    }
}

const fn playing(clip: usize, seconds: f32, share: f32) -> Playing {
    Playing {
        clip,
        seconds,
        share,
    }
}

fn is_near(found: Vec3, wanted: Vec3) -> bool {
    found.distance(wanted) < 1e-5
}

#[test]
fn a_joint_carries_what_hangs_under_it() {
    let rig = arm();

    let at_rest = rig.stands(&[]);
    let raised = rig.stands(&[playing(0, 1.0, 1.0)]);
    let halfway = rig.stands(&[playing(0, 0.5, 1.0)]);

    assert!(is_near(
        at_rest[1].translation.into(),
        Vec3::new(1.0, 1.0, 0.0)
    ));
    assert!(is_near(
        raised[1].translation.into(),
        Vec3::new(0.0, 2.0, 0.0)
    ));
    assert!(is_near(
        halfway[1].translation.into(),
        Vec3::new(FRAC_PI_4.cos(), 1.0 + FRAC_PI_4.sin(), 0.0)
    ));
}

#[test]
fn a_skin_at_rest_leaves_its_corners_where_they_are() {
    let rig = arm();

    let at_rest = rig.bends(0, &rig.stands(&[]));
    let raised = rig.bends(0, &rig.stands(&[playing(0, 1.0, 1.0)]));
    let hand = super::affine_of(&raised[1]).transform_point3(Vec3::new(2.0, 1.0, 0.0));

    assert!(
        at_rest
            .iter()
            .all(|rows| { super::affine_of(rows).abs_diff_eq(Affine3A::IDENTITY, 1e-6) })
    );
    assert!(is_near(hand, Vec3::new(0.0, 3.0, 0.0)), "{hand}");
    assert!(rig.bends(1, &[]).is_empty());
}

#[test]
fn clips_are_blended_by_their_shares_and_what_is_left_is_the_rest() {
    let rig = arm();
    let elbow = |playing: &[Playing]| Vec3::from(rig.stands(playing)[1].translation);

    let half_a_reach = elbow(&[playing(1, 1.0, 0.5)]);
    let twice_over = elbow(&[playing(1, 1.0, 1.0), playing(1, 1.0, 1.0)]);
    let between = elbow(&[playing(1, 1.0, 0.25), playing(1, 0.0, 0.75)]);

    assert!(is_near(half_a_reach, Vec3::new(2.0, 1.0, 0.0)));
    assert!(is_near(twice_over, Vec3::new(3.0, 1.0, 0.0)));
    assert!(is_near(between, Vec3::new(1.5, 1.0, 0.0)));
}

#[test]
fn a_clip_holds_its_ends_and_is_read_as_its_keys_say() {
    let keys = vec![[0.0, 0.0, 0.0], [4.0, 0.0, 0.0]];
    let read = |between, keys: Vec<[f32; 3]>, at| {
        let rig = Rig {
            joints: vec![placed("one", None, Vec3::ZERO)],
            skins: Vec::new(),
            clips: vec![clip(
                "goes",
                vec![track(0, between, &[1.0, 3.0], Keys::Places(keys))],
            )],
        };

        rig.stands(&[playing(0, at, 1.0)])[0].translation.x
    };
    let curved = vec![
        [0.0; 3],
        [0.0; 3],
        [2.0, 0.0, 0.0],
        [2.0, 0.0, 0.0],
        [4.0, 0.0, 0.0],
        [0.0; 3],
    ];

    for (at, wanted) in [(0.0, 0.0), (1.5, 1.0), (3.0, 4.0), (9.0, 4.0)] {
        assert!((read(Between::Straight, keys.clone(), at) - wanted).abs() < 1e-5);
        assert!((read(Between::Curved, curved.clone(), at) - wanted).abs() < 1e-5);
    }

    for (at, wanted) in [(0.0, 0.0), (2.9, 0.0), (3.0, 4.0)] {
        assert!((read(Between::Held, keys.clone(), at) - wanted).abs() < 1e-5);
    }
}

#[test]
fn turns_go_the_short_way_round() {
    let away = Quat::from_rotation_y(0.2);
    let the_long_way = (-away).to_array();
    let rig = Rig {
        joints: vec![placed("one", None, Vec3::ZERO)],
        skins: Vec::new(),
        clips: vec![clip(
            "turns",
            vec![track(
                0,
                Between::Straight,
                &[0.0, 1.0],
                Keys::Turns(vec![[0.0, 0.0, 0.0, 1.0], the_long_way]),
            )],
        )],
    };

    let halfway = rig.stands(&[playing(0, 0.5, 1.0)])[0];
    let blended = rig.stands(&[playing(0, 1.0, 0.5)])[0];
    let wanted = Affine3A::from_rotation_y(0.1);

    assert!(halfway.abs_diff_eq(wanted, 1e-4));
    assert!(blended.abs_diff_eq(wanted, 1e-4));
}

#[test]
fn a_joint_no_clip_moves_keeps_the_very_transform_it_was_given() {
    let mut rig = arm();
    let sheared = [
        [1.0, 0.7, 0.0, 0.0],
        [0.0, 1.0, 0.3, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];

    rig.joints[0].rows = sheared;

    let stands = rig.stands(&[playing(1, 0.0, 1.0)]);

    assert_eq!(rows_of(&stands[0]), sheared);
}

#[test]
fn a_rig_that_names_what_it_does_not_hold_is_not_whole() {
    let breaking: [fn(&mut Rig); 8] = [
        |rig| rig.joints[0].under = Some(0),
        |rig| rig.joints[1].under = Some(2),
        |rig| rig.skins[0].joints[1] = 2,
        |rig| {
            rig.skins[0].into_the_joints.pop();
        },
        |rig| rig.clips[0].tracks[0].joint = 9,
        |rig| rig.clips[0].tracks[0].seconds = vec![1.0, 1.0],
        |rig| rig.clips[0].tracks[0].between = Between::Curved,
        |rig| rig.clips[1].tracks[0].keys = Keys::Places(Vec::new()),
    ];

    assert!(arm().is_whole());

    for breaks in breaking {
        let mut rig = arm();

        breaks(&mut rig);

        assert!(!rig.is_whole());
    }
}

fn at(stands: &[Affine3A], joint: usize) -> Vec3 {
    stands[joint].translation.into()
}

fn leg() -> Rig {
    Rig {
        joints: vec![
            placed("hips", None, Vec3::Y * 2.0),
            placed("thigh", Some(0), Vec3::ZERO),
            placed("shin", Some(1), Vec3::new(0.0, -1.0, 0.1)),
            placed("foot", Some(2), Vec3::new(0.0, -1.0, -0.1)),
        ],
        ..Rig::default()
    }
}

#[test]
fn a_layer_moves_its_branch_alone_and_one_that_adds_goes_on_from_what_is_there() {
    let rig = arm();
    let base = [playing(0, 1.0, 1.0)];
    let over = [playing(1, 1.0, 1.0)];

    let layered = |below: Option<usize>, adds: bool, share: f32| {
        rig.stands_under(
            &base,
            &[Above {
                playing: &over,
                below,
                adds,
                share,
            }],
        )
    };

    let raised = rig.stands(&base);

    assert!(is_near(at(&raised, 1), Vec3::Y * 2.0));
    assert!(is_near(at(&layered(Some(1), false, 1.0), 1), Vec3::Y * 4.0));
    assert!(is_near(at(&layered(Some(1), false, 0.5), 1), Vec3::Y * 3.0));
    assert!(is_near(at(&layered(None, true, 0.5), 1), Vec3::Y * 3.0));

    let lowered = rig.stands_under(
        &over,
        &[Above {
            playing: &base,
            below: Some(1),
            adds: false,
            share: 1.0,
        }],
    );

    assert!(is_near(at(&lowered, 1), Vec3::new(3.0, 1.0, 0.0)));
}

#[test]
fn a_foot_goes_where_it_is_put_and_the_knee_stays_on_its_side() {
    let rig = leg();
    let at_rest = rig.stands(&[]);

    let mut stepped = at_rest.clone();
    let mut too_far = at_rest.clone();
    let flat = Quat::from_rotation_x(0.4);
    let wanted = Vec3::new(0.3, 0.6, 0.5);

    rig.reaches(&mut stepped, 3, wanted, Some(flat), 1.0);
    rig.reaches(&mut too_far, 3, Vec3::new(9.0, 2.0, 0.0), None, 1.0);

    let long =
        |stands: &[Affine3A], joint: usize| at(stands, joint).distance(at(stands, joint - 1));

    assert!(is_near(at(&stepped, 3), wanted), "{}", at(&stepped, 3));
    assert!(at(&stepped, 2).z > 0.5, "{}", at(&stepped, 2));
    assert!((long(&stepped, 2) - long(&at_rest, 2)).abs() < 1e-5);
    assert!((long(&stepped, 3) - long(&at_rest, 3)).abs() < 1e-5);
    assert!(
        stepped[3]
            .to_scale_rotation_translation()
            .1
            .angle_between(flat)
            < 1e-2
    );
    assert!((at(&too_far, 3) - at(&too_far, 0)).normalize().x > 0.999);
    assert!(at(&too_far, 3).x < 2.02);
}

#[test]
fn a_head_turns_to_what_it_sees_no_further_than_it_may() {
    let rig = arm();
    let stands = rig.stands(&[playing(0, 1.0, 1.0)]);

    let seen = |to: Vec3, most: f32| {
        let by = rig
            .turn_to_see(&stands, 1, Vec3::X, to, most)
            .expect("a joint");
        let mut turned = stands.clone();

        rig.turns(&mut turned, 1, by);

        turned[1].transform_vector3(Vec3::X)
    };

    let elbow = at(&stands, 1);

    assert!(is_near(seen(elbow + Vec3::Z * 3.0, 3.0), Vec3::Z));
    assert!(is_near(seen(elbow + Vec3::Z * 3.0, 0.0), Vec3::Y));
    assert!((seen(elbow + Vec3::Z, 0.5).angle_between(Vec3::Y) - 0.5).abs() < 1e-3);
}

#[test]
fn a_clip_is_worn_by_a_skeleton_with_other_bones_and_other_axes() {
    let quarter = Quat::from_rotation_z(FRAC_PI_2);
    let theirs = arm();

    let turned_over =
        Affine3A::from_rotation_translation(Quat::from_rotation_x(FRAC_PI_2), Vec3::Y * 2.0);
    let longer = Rig {
        joints: vec![
            Joint {
                name: "rig:Shoulder".to_owned(),
                under: None,
                rows: rows_of(&turned_over),
            },
            placed("ELBOW", Some(0), Vec3::X * 2.0),
            placed("finger", Some(1), Vec3::X),
        ],
        ..Rig::default()
    };

    let mut worn = longer.to_wear(&theirs);

    assert_eq!(worn.clips[1].seconds, theirs.clips[1].seconds);
    assert_eq!(longer.worn(&theirs, 2), None);

    worn.clips[0] = longer.worn(&theirs, 0).expect("a clip");

    assert!(worn.is_whole());
    assert_eq!(worn.clips.len(), 2);
    assert_eq!(worn.clips[0].name, "raise");

    let stands = worn.stands(&[playing(0, 1.0, 1.0)]);

    assert!(is_near(at(&stands, 1), Vec3::Y * 4.0), "{}", at(&stands, 1));
    assert!(is_near(at(&stands, 2), Vec3::Y * 5.0));
    assert!(
        stands[0]
            .to_scale_rotation_translation()
            .1
            .angle_between(quarter * Quat::from_rotation_x(FRAC_PI_2))
            < 1e-2
    );
}

#[test]
fn where_a_clip_has_a_joint_is_where_it_stands_when_it_is_played() {
    let rig = arm();

    for clip in 0..2 {
        for seconds in [0.0, 0.3, 1.0] {
            let stands = rig.stands(&[playing(clip, seconds, 1.0)]);
            let found = rig.where_a_clip_has(1, clip, seconds).expect("a joint");

            assert!(is_near(found, at(&stands, 1)));
        }
    }
}
