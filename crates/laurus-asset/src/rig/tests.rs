use std::f32::consts::{FRAC_PI_2, FRAC_PI_4};

use glam::{Affine3A, Quat, Vec3};

use super::{
    Above, Between, Carried, Clip, Dial, Gone, Joint, Keys, Morphing, Nudge, OfAMaterial, Playing,
    Rig, Skin, Sole, Track, Turns, Unpaired, Weighing, rows_of,
};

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
        weighings: Vec::new(),
        turnings: Vec::new(),
        swappings: Vec::new(),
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
        morphs: Vec::new(),
        dials: Vec::new(),
        skulls: Vec::new(),
        pieces: Vec::new(),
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
            morphs: Vec::new(),
            dials: Vec::new(),
            skulls: Vec::new(),
            pieces: Vec::new(),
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
        morphs: Vec::new(),
        dials: Vec::new(),
        skulls: Vec::new(),
        pieces: Vec::new(),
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
                from: None,
                share,
                nudged: &[],
                weighs_besides: &[],
            }],
            None,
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
            from: None,
            share: 1.0,
            nudged: &[],
            weighs_besides: &[],
        }],
        None,
    );

    assert!(is_near(at(&lowered, 1), Vec3::new(3.0, 1.0, 0.0)));
}

#[test]
fn a_layer_that_adds_takes_its_changes_from_the_first_moment_of_the_clip_it_names() {
    let mut rig = arm();

    rig.clips.push(clip(
        "bent",
        vec![track(
            1,
            Between::Held,
            &[0.0],
            Keys::Places(vec![[2.0, 0.0, 0.0]]),
        )],
    ));

    let base = [playing(1, 0.0, 1.0)];
    let over = [playing(1, 1.0, 1.0)];

    let added = |from: Option<usize>| {
        rig.stands_under(
            &base,
            &[Above {
                playing: &over,
                below: None,
                adds: true,
                from,
                share: 1.0,
                nudged: &[],
                weighs_besides: &[],
            }],
            None,
        )
    };

    assert!(is_near(at(&added(None), 1), Vec3::new(3.0, 1.0, 0.0)));
    assert!(is_near(at(&added(Some(2)), 1), Vec3::new(2.0, 1.0, 0.0)));
}

#[test]
fn a_nudge_moves_and_turns_a_joint_from_where_its_clips_have_it() {
    let rig = arm();
    let base = [playing(1, 0.0, 1.0)];
    let quarter = Quat::from_rotation_z(FRAC_PI_2);

    let nudged = rig.stands_nudged(
        &base,
        &[
            Nudge {
                place: Vec3::ZERO,
                turn: quarter,
            },
            Nudge {
                place: Vec3::Y,
                turn: Quat::IDENTITY,
            },
        ],
        &[],
        None,
    );
    let posed = rig.posed(&base, None);

    assert!(is_near(at(&nudged, 1), Vec3::new(-1.0, 2.0, 0.0)));
    assert!(is_near(posed[1].0, Vec3::X));
    assert!(is_near(posed[0].0, Vec3::Y));
}

#[test]
fn a_foot_goes_where_it_is_put_and_the_knee_stays_on_its_side() {
    let rig = leg();
    let at_rest = rig.stands(&[]);

    let mut stepped = at_rest.clone();
    let mut too_far = at_rest.clone();
    let flat = Quat::from_rotation_x(0.4);
    let wanted = Vec3::new(0.3, 0.6, 0.5);

    rig.reaches(&mut stepped, 3, wanted, Some(flat), 1.0, None);
    rig.reaches(&mut too_far, 3, Vec3::new(9.0, 2.0, 0.0), None, 1.0, None);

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
fn a_jaw_falls_open_as_the_head_that_holds_it_stands() {
    let rig = Rig {
        joints: vec![
            placed("head", None, Vec3::Y),
            placed("jaw", Some(0), Vec3::ZERO),
            placed("chin", Some(1), Vec3::Z),
        ],
        ..Rig::default()
    };
    let falls = |stands: Vec<Affine3A>| {
        let mut opened = stands.clone();

        rig.opens(&mut opened, 1, FRAC_PI_2);

        assert_eq!(opened[0], stands[0]);

        at(&opened, 2) - at(&opened, 1)
    };
    let upright = rig.stands(&[]);
    let lying: Vec<Affine3A> = upright
        .iter()
        .map(|joint| Affine3A::from_rotation_x(-FRAC_PI_2) * *joint)
        .collect();
    let looking_aside: Vec<Affine3A> = upright
        .iter()
        .map(|joint| Affine3A::from_rotation_y(FRAC_PI_2) * *joint)
        .collect();

    assert!(is_near(falls(upright), Vec3::NEG_Y));
    assert!(is_near(falls(lying), Vec3::Z));
    assert!(is_near(falls(looking_aside), Vec3::NEG_Y));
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

    let pairing = longer.paired_with(&theirs);
    let mut worn = longer.to_wear(&theirs);

    assert_eq!(worn.clips[1].seconds, theirs.clips[1].seconds);
    assert_eq!(longer.worn(&theirs, &pairing, 2), None);

    worn.clips[0] = longer.worn(&theirs, &pairing, 0).expect("a clip");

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

            assert!(is_near(found.translation.into(), at(&stands, 1)));
        }
    }
}

fn is_turned(found: Quat, wanted: Quat) -> bool {
    found.angle_between(wanted) < 2e-3
}

fn turn(stands: &[Affine3A], joint: usize) -> Quat {
    stands[joint].to_scale_rotation_translation().1.normalize()
}

fn turning() -> Rig {
    let quarters = |count: i16| Quat::from_rotation_y(f32::from(count) * FRAC_PI_2).to_array();

    Rig {
        joints: vec![
            Joint {
                name: "upright".to_owned(),
                under: None,
                rows: rows_of(&Affine3A::from_rotation_x(-FRAC_PI_2)),
            },
            Joint {
                name: "hips".to_owned(),
                under: Some(0),
                rows: rows_of(&Affine3A::from_rotation_translation(
                    Quat::from_rotation_x(FRAC_PI_2),
                    Vec3::new(0.5, 0.0, 1.0),
                )),
            },
            placed("head", Some(1), Vec3::new(0.0, 1.0, 0.2)),
        ],
        skins: Vec::new(),
        clips: vec![clip(
            "turns",
            vec![
                track(
                    1,
                    Between::Straight,
                    &[0.0, 1.0],
                    Keys::Turns(
                        [0, 1]
                            .map(|count| {
                                (Quat::from_rotation_x(FRAC_PI_2)
                                    * Quat::from_array(quarters(count)))
                                .to_array()
                            })
                            .to_vec(),
                    ),
                ),
                track(
                    1,
                    Between::Straight,
                    &[0.0, 1.0],
                    Keys::Places(vec![[0.5, 0.0, 1.0], [0.5, -2.0, 1.0]]),
                ),
            ],
        )],
        morphs: Vec::new(),
        dials: Vec::new(),
        skulls: Vec::new(),
        pieces: Vec::new(),
    }
}

fn moved_by(gone: Gone, at: Vec3) -> Vec3 {
    gone.along + Quat::from_rotation_y(gone.turned) * at
}

#[test]
fn what_is_held_back_of_a_clip_and_how_far_it_has_gone_make_the_clip_again() {
    let rig = turning();

    for seconds in [0.0, 0.3, 1.0] {
        let playing = [playing(0, seconds, 1.0)];
        let gone = rig.has_gone(1, 0, seconds).expect("a joint");

        let whole = rig.stands(&playing);
        let held = rig.stands_under(&playing, &[], Some(&Carried::from_its_start(1)));

        assert!(is_near(at(&held, 1), Vec3::new(0.5, 1.0, 0.0)));
        assert!(is_turned(turn(&held, 1), Quat::IDENTITY));

        for joint in [1, 2] {
            assert!(moved_by(gone, at(&held, joint)).distance(at(&whole, joint)) < 1e-5);
        }
    }

    let gone = rig.has_gone(1, 0, 1.0).expect("a joint");

    assert!((gone.turned - FRAC_PI_2).abs() < 1e-5, "{gone:?}");
}

#[test]
fn rounds_of_a_turning_clip_follow_one_another_and_undo_one_another() {
    let round = turning().has_gone(1, 0, 1.0).expect("a joint");

    let one_by_one = round.then(round).then(round);
    let at_once = round.rounds(3);
    let undone = at_once.then(round.rounds(-3));
    let full = round.rounds(4);

    assert!(at_once.along.distance(one_by_one.along) < 1e-5);
    assert!((at_once.turned - one_by_one.turned).abs() < 1e-5);
    assert!(undone.along.length() < 1e-5 && undone.turned.abs() < 1e-5);
    assert!(full.along.length() < 1e-5 && full.turned.abs() < 1e-5);
    assert_eq!(round.rounds(0), Gone::default());
}

#[test]
fn a_clip_is_held_back_in_each_before_they_are_blended() {
    let mut rig = turning();

    rig.clips.push(clip("stands", Vec::new()));

    let held = rig.stands_under(
        &[playing(0, 1.0, 0.5), playing(1, 0.0, 0.5)],
        &[],
        Some(&Carried::from_its_start(1)),
    );

    assert!(is_near(at(&held, 1), Vec3::new(0.5, 1.0, 0.0)));
    assert!(is_turned(turn(&held, 1), Quat::IDENTITY));
}

#[test]
fn legs_are_bent_under_hips_let_down_and_soles_lie_as_they_are_told() {
    let rig = leg();
    let clip = rig.stands(&[]);
    let leans = Quat::from_rotation_x(0.3);
    let let_down = Vec3::Y * -0.4;

    let mut stands = clip.clone();
    let mut as_it_is = clip.clone();
    let mut only_turned = clip.clone();
    let sole = |moved: Vec3, turned: Quat| Sole {
        joint: 3,
        moved,
        turned,
    };

    rig.treads(
        &mut stands,
        Some(0),
        let_down,
        &[sole(Vec3::Y * -0.1, leans)],
    );
    rig.treads(
        &mut as_it_is,
        Some(0),
        Vec3::ZERO,
        &[sole(Vec3::ZERO, Quat::IDENTITY)],
    );
    rig.treads(
        &mut only_turned,
        Some(0),
        let_down,
        &[sole(let_down, leans)],
    );

    assert!(is_near(at(&stands, 0), Vec3::Y * 1.6));
    assert!(
        is_near(at(&stands, 3), Vec3::Y * -0.1),
        "{}",
        at(&stands, 3)
    );
    assert!(is_turned(turn(&stands, 3), leans));
    assert_eq!(as_it_is, clip);
    assert!(is_near(at(&only_turned, 3), let_down));
    assert!(is_turned(turn(&only_turned, 3), leans));
    assert!(is_turned(turn(&only_turned, 2), Quat::IDENTITY));
}

#[test]
fn a_leg_that_is_straight_bends_toward_its_toes() {
    let mut rig = leg();

    rig.joints[2].rows = rows_of(&Affine3A::from_translation(Vec3::NEG_Y));
    rig.joints[3].rows = rows_of(&Affine3A::from_translation(Vec3::NEG_Y));
    rig.joints
        .push(placed("toes", Some(3), Vec3::new(0.2, 0.0, 0.0)));

    let mut stands = rig.stands(&[]);

    rig.reaches(&mut stands, 3, Vec3::Y * 0.5, None, 1.0, None);

    assert!(is_near(at(&stands, 3), Vec3::Y * 0.5));
    assert!(at(&stands, 2).x > 0.5, "{}", at(&stands, 2));
}

#[test]
fn legs_hang_from_the_nearest_joint_that_is_over_all_of_them() {
    let under = |name: &str, under: Option<u32>| placed(name, under, Vec3::NEG_Y);
    let rig = Rig {
        joints: vec![
            under("root", None),
            under("hips", Some(0)),
            under("chest", Some(1)),
            under("thigh", Some(1)),
            under("shin", Some(3)),
            under("foot", Some(4)),
            under("arm", Some(2)),
            under("forearm", Some(6)),
            under("paw", Some(7)),
        ],
        ..Rig::default()
    };

    assert_eq!(rig.what_legs_hang_from(&[5]), Some(1));
    assert_eq!(rig.what_legs_hang_from(&[8]), Some(2));
    assert_eq!(rig.what_legs_hang_from(&[8, 5]), Some(1));
    assert_eq!(rig.what_legs_hang_from(&[1]), None);
    assert_eq!(rig.what_legs_hang_from(&[]), None);
}

fn someone(arms_hang: f32, faces: f32, axes: Quat) -> Rig {
    const JOINTS: [(&str, Option<u32>, Vec3); 13] = [
        ("hips", None, Vec3::new(0.0, 1.0, 0.0)),
        ("chest", Some(0), Vec3::new(0.0, 1.3, 0.0)),
        ("head", Some(1), Vec3::new(0.0, 1.6, 0.0)),
        ("arm.l", Some(1), Vec3::new(0.2, 1.4, 0.0)),
        ("forearm.l", Some(3), Vec3::new(0.5, 1.4, 0.0)),
        ("hand.l", Some(4), Vec3::new(0.75, 1.4, 0.0)),
        ("arm.r", Some(1), Vec3::new(-0.2, 1.4, 0.0)),
        ("forearm.r", Some(6), Vec3::new(-0.5, 1.4, 0.0)),
        ("hand.r", Some(7), Vec3::new(-0.75, 1.4, 0.0)),
        ("foot.l", Some(0), Vec3::new(0.1, 0.1, 0.0)),
        ("toes.l", Some(9), Vec3::new(0.1, 0.0, 0.2)),
        ("foot.r", Some(0), Vec3::new(-0.1, 0.1, 0.0)),
        ("toes.r", Some(11), Vec3::new(-0.1, 0.0, 0.2)),
    ];

    let turned = Quat::from_rotation_y(faces);
    let stands = |joint: usize| {
        let (_, _, at) = JOINTS[joint];
        let (shoulder, hangs) = match joint {
            3..=5 => (JOINTS[3].2, Quat::from_rotation_z(-arms_hang)),
            6..=8 => (JOINTS[6].2, Quat::from_rotation_z(arms_hang)),
            _ => (Vec3::ZERO, Quat::IDENTITY),
        };

        Affine3A::from_rotation_translation(
            turned * hangs * axes,
            turned * (shoulder + hangs * (at - shoulder)),
        )
    };

    Rig {
        joints: JOINTS
            .iter()
            .enumerate()
            .map(|(index, (name, under, _))| Joint {
                name: (*name).to_owned(),
                under: *under,
                rows: rows_of(&under.map_or_else(
                    || stands(index),
                    |under| stands(under as usize).inverse() * stands(index),
                )),
            })
            .collect(),
        ..Rig::default()
    }
}

fn raises_an_arm(rig: &mut Rig) {
    let rest = rig.stands(&[]);
    let lifts = Quat::from_axis_angle((turn(&rest, 0) * Vec3::X).cross(Vec3::Y).normalize(), 0.9);
    let above = turn(&rest, 1);

    let raised = (above.inverse() * lifts * turn(&rest, 3)).to_array();
    let before = (above.inverse() * turn(&rest, 3)).to_array();
    let hips = at(&rest, 0);

    rig.clips = vec![clip(
        "raises",
        vec![
            track(
                3,
                Between::Straight,
                &[0.0, 1.0],
                Keys::Turns(vec![before, raised]),
            ),
            track(
                0,
                Between::Straight,
                &[0.0, 1.0],
                Keys::Places(vec![
                    hips.to_array(),
                    (hips + turn(&rest, 0) * Vec3::Z).to_array(),
                ]),
            ),
        ],
    )];
}

#[test]
fn a_clip_made_in_one_pose_puts_hands_where_they_belong_in_another_that_faces_elsewhere() {
    let own_axes = Quat::from_rotation_x(0.7) * Quat::from_rotation_z(0.4);

    for (hangs, faces) in [
        (0.8, 0.0),
        (0.8, FRAC_PI_2),
        (0.0, 2.0 * FRAC_PI_2),
        (0.8, 2.3),
    ] {
        let mut theirs = someone(hangs, faces, Quat::IDENTITY);
        let own = someone(0.0, 0.0, own_axes);

        raises_an_arm(&mut theirs);

        let pairing = own.paired_with(&theirs);
        let mut worn = own.to_wear(&theirs);

        worn.clips[0] = own.worn(&theirs, &pairing, 0).expect("a clip");

        assert_eq!(pairing.unpaired, []);

        for seconds in [0.0, 0.5, 1.0] {
            let playing = [playing(0, seconds, 1.0)];

            let wanted = theirs.stands(&playing);
            let found = worn.stands(&playing);

            for joint in 0..wanted.len() {
                let wanted = Quat::from_rotation_y(-faces) * at(&wanted, joint);
                let found = at(&found, joint);

                assert!(
                    found.distance(wanted) < 5e-3,
                    "{hangs} {faces} {seconds} {joint}: {found} {wanted}"
                );
            }
        }
    }
}

#[test]
fn a_clip_between_skeletons_of_one_pose_is_turned_by_nothing() {
    let mut theirs = someone(0.2, 0.1, Quat::IDENTITY);
    let own = someone(0.0, 0.0, Quat::from_rotation_x(1.0));

    raises_an_arm(&mut theirs);

    let pairing = own.paired_with(&theirs);
    let worn = own.worn(&theirs, &pairing, 0).expect("a clip");
    let [rest, their_rest] = [&own, &theirs].map(|rig| rig.stands(&[]));
    let raised = theirs.stands(&[playing(0, 1.0, 1.0)]);

    assert_eq!(pairing.faces, Quat::IDENTITY);
    assert!(
        pairing
            .pairs
            .iter()
            .all(|pair| pair.is_some_and(|pair| pair.into_their_pose == Quat::IDENTITY))
    );

    let [arm] = &worn
        .tracks
        .iter()
        .filter(|track| track.joint == 3)
        .collect::<Vec<_>>()[..]
    else {
        panic!("{worn:?}");
    };
    let Keys::Turns(turns) = &arm.keys else {
        panic!("{arm:?}");
    };
    let moved = turn(&raised, 3) * turn(&their_rest, 3).inverse();
    let wanted = turn(&rest, 1).inverse() * (moved * turn(&rest, 3)).normalize();
    let found = Quat::from_array(*turns.last().expect("a key"));

    assert!(found.abs_diff_eq(wanted.normalize(), 1e-6));
}

fn hung_in(outermost: &[(&str, Affine3A)], rig: Rig) -> Rig {
    let by = outermost.len() as u32;
    let into = outermost
        .iter()
        .fold(Affine3A::IDENTITY, |above, (_, own)| above * *own)
        .inverse();

    let above = (0..)
        .zip(outermost)
        .map(|(nth, (name, own)): (u32, _)| Joint {
            name: (*name).to_owned(),
            under: nth.checked_sub(1),
            rows: rows_of(own),
        });
    let below = rig.joints.into_iter().map(|joint| match joint.under {
        Some(under) => Joint {
            under: Some(under + by),
            ..joint
        },

        None => Joint {
            under: by.checked_sub(1),
            rows: rows_of(&(into * super::affine_of(&joint.rows))),
            ..joint
        },
    });

    Rig {
        joints: above.chain(below).collect(),
        ..Rig::default()
    }
}

#[test]
fn a_worn_clip_moves_the_hips_of_themselves_under_what_both_skeletons_hang_from() {
    const HIPS: usize = 2;
    const TWICE_AS_TALL: f32 = 2.0;

    let laid_down = Affine3A::from_scale_rotation_translation(
        Vec3::splat(0.01),
        Quat::from_rotation_x(-FRAC_PI_2),
        Vec3::ZERO,
    );

    let mut own = hung_in(
        &[("Armature", Affine3A::IDENTITY)],
        someone(0.0, 0.0, Quat::from_rotation_x(0.7)),
    );
    let mut theirs = hung_in(
        &[("armature", laid_down), ("root", Affine3A::IDENTITY)],
        someone(0.0, 0.0, Quat::IDENTITY),
    );

    own.joints[0].rows = rows_of(&Affine3A::from_scale(Vec3::splat(TWICE_AS_TALL)));

    let hips = Vec3::from(super::affine_of(&theirs.joints[HIPS].rows).translation);
    let turned = Quat::from_rotation_y(0.6) * turn(&[laid_down], 0);
    let goes = |joint: usize, places: [Vec3; 2]| {
        track(
            joint as u32,
            Between::Straight,
            &[0.0, 1.0],
            Keys::Places(places.map(|at| at.to_array()).to_vec()),
        )
    };

    theirs.clips = vec![clip(
        "crouches",
        vec![
            goes(0, [Vec3::ZERO, Vec3::new(0.0, 0.0, 1.0)]),
            goes(1, [Vec3::ZERO, Vec3::new(30.0, 0.0, 0.0)]),
            goes(HIPS, [hips, hips + Vec3::new(0.0, 5.0, -40.0)]),
            track(
                0,
                Between::Straight,
                &[0.0, 1.0],
                Keys::Turns(vec![turn(&[laid_down], 0).to_array(), turned.to_array()]),
            ),
        ],
    )];

    let pairing = own.paired_with(&theirs);
    let worn = own.worn(&theirs, &pairing, 0).expect("a clip");

    own.clips = vec![worn];

    assert_eq!(pairing.unpaired, []);

    for seconds in [0.0, 0.5, 1.0] {
        let playing = [playing(0, seconds, 1.0)];
        let [found, wanted] = [&own, &theirs].map(|rig| rig.stands(&playing));

        for joint in HIPS..wanted.len() {
            let wanted = at(&wanted, joint) * TWICE_AS_TALL;
            let found = at(&found, joint - 1);

            assert!(
                found.distance(wanted) < 5e-3,
                "{seconds} {joint}: {found} {wanted}"
            );
        }
    }

    assert!(own.clips[0].tracks.iter().all(|track| {
        matches!(track.keys, Keys::Turns(_))
            || ["Armature", "hips"].contains(&own.joints[track.joint as usize].name.as_str())
    }));
}

#[test]
fn joints_that_cannot_be_paired_are_named_and_the_others_go_on() {
    let own = someone(0.0, 0.0, Quat::IDENTITY);

    let mut others = own.clone();
    let mut crossed = own.clone();
    let mut upside_down = own.clone();

    for joint in &mut others.joints {
        joint.name.push_str(" of another");
    }

    for (left, right) in [(3, 6), (4, 7), (5, 8)] {
        let name = crossed.joints[left].name.clone();

        crossed.joints[left].name = crossed.joints[right].name.clone();
        crossed.joints[right].name = name;
    }

    upside_down.joints[3].name = "forearm.l".to_owned();
    upside_down.joints[4].name = "arm.l".to_owned();

    let others = own.paired_with(&others);
    let crossed = own.paired_with(&crossed);
    let upside_down = own.paired_with(&upside_down);

    assert_eq!(others.unpaired, [Unpaired::NoNameInCommon]);
    assert!(others.pairs.iter().all(Option::is_none));
    assert!(
        upside_down.unpaired.contains(&Unpaired::HangsOtherwise {
            joint: "forearm.l".to_owned()
        }),
        "{:?}",
        upside_down.unpaired
    );
    assert!(
        crossed.unpaired.iter().any(|unpaired| matches!(
            unpaired,
            Unpaired::PointsElsewhere { joint, .. } if joint == "foot.l"
        )),
        "{:?}",
        crossed.unpaired
    );
    assert!(crossed.unpaired.contains(&Unpaired::HangsFromAnUnpaired {
        joint: "toes.r".to_owned()
    }));
    assert!(crossed.pairs[..9].iter().all(Option::is_some));
}

fn morphing(name: &str, joint: u32) -> Morphing {
    Morphing {
        name: name.to_owned(),
        at_rest: 0.0,
        joint,
    }
}

fn weighing(morph: u32, between: Between, seconds: &[f32], keys: &[f32]) -> Weighing {
    Weighing {
        morph,
        between,
        seconds: seconds.to_vec(),
        keys: keys.to_vec(),
    }
}

#[test]
fn a_clip_of_another_model_weighs_the_morphs_that_share_its_names() {
    let mut own = someone(0.0, 0.0, Quat::IDENTITY);
    let mut theirs = someone(0.0, 0.0, Quat::IDENTITY);

    raises_an_arm(&mut theirs);
    own.morphs = vec![morphing("blink", 0), morphing("smile", 0)];
    theirs.morphs = vec![morphing("smile", 0), morphing("sneer", 0)];
    theirs.clips[0].weighings = vec![
        weighing(0, Between::Straight, &[0.0, 1.0], &[0.0, 1.0]),
        weighing(1, Between::Straight, &[0.0, 1.0], &[1.0, 0.0]),
    ];

    let pairing = own.paired_with(&theirs);
    let worn = own.worn(&theirs, &pairing, 0).expect("a clip");

    assert_eq!(
        worn.weighings,
        [weighing(1, Between::Straight, &[0.0, 1.0], &[0.0, 1.0])]
    );
}

#[test]
fn a_layer_weighs_the_morphs_that_go_with_its_branch_alone() {
    let mut rig = arm();

    rig.morphs = vec![morphing("shrug", 0), morphing("flex", 1)];
    rig.clips[0].weighings = vec![
        weighing(0, Between::Held, &[0.0], &[1.0]),
        weighing(1, Between::Held, &[0.0], &[1.0]),
    ];

    let playing = [playing(0, 0.0, 1.0)];
    let over = Above {
        playing: &playing,
        below: Some(1),
        adds: false,
        from: None,
        share: 0.25,
        nudged: &[],
        weighs_besides: &[],
    };

    assert_eq!(rig.weights_under(&[], &[over]), [0.0, 0.25]);
    assert_eq!(rig.weights_under(&playing, &[]), [1.0, 1.0]);
}

#[test]
fn keys_that_say_nothing_new_are_dropped_and_the_curve_stays_what_it_was() {
    let seconds: Vec<f32> = (0..8_u8).map(f32::from).collect();

    for (between, keys, kept) in [
        (
            Between::Straight,
            &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0][..],
            5,
        ),
        (Between::Held, &[0.0, 0.0, 0.0, 1.0, 1.0, 1.0, 0.0, 0.0], 3),
        (Between::Straight, &[0.5; 8], 1),
        (Between::Curved, &[0.0, 0.25, 0.0].repeat(8), 1),
        (Between::Curved, &[0.0, 0.25, 1.0].repeat(8), 24),
    ] {
        let whole = weighing(0, between, &seconds, keys);
        let thin = whole.clone().thinned();

        assert_eq!(thin.keys.len(), kept, "{between:?} {keys:?}");
        assert!(thin.is_whole(1));

        for step in 0..=80_u8 {
            let at = f32::from(step) / 10.0 - 0.5;

            assert_eq!(whole.at(at), thin.at(at), "{between:?} {at}");
        }
    }
}

#[test]
fn a_weight_is_eased_by_what_is_laid_beside_it_where_a_layer_plays_it() {
    let mut rig = arm();

    rig.morphs = vec![morphing("shrug", 0), morphing("flex", 1)];
    rig.clips[0].weighings = vec![weighing(1, Between::Held, &[0.0], &[1.0])];

    let playing = [playing(0, 0.0, 1.0)];
    let over = Above {
        playing: &playing,
        below: None,
        adds: false,
        from: None,
        share: 0.5,
        nudged: &[],
        weighs_besides: &[0.5, -0.5],
    };

    assert_eq!(
        rig.weights_nudged(&playing, &[0.25, -0.75], &[]),
        [0.25, 0.25]
    );
    assert_eq!(rig.weights_nudged(&[], &[], &[over]), [0.0, 0.25]);
}

#[test]
fn a_skin_turns_about_where_its_joints_stood_when_it_was_bound() {
    let mut rig = arm();

    let bound = Affine3A::from_rotation_translation(Quat::from_rotation_z(0.5), Vec3::splat(2.0));

    rig.skins = vec![Skin {
        joints: vec![1],
        into_the_joints: vec![rows_of(&bound.inverse())],
    }];

    let pivots = rig.pivots(0);

    assert!(pivots[0].distance(Vec3::splat(2.0)) < 1e-5, "{pivots:?}");
    assert!(rig.pivots(1).is_empty());
}

fn dimmed() -> Rig {
    let dial = |material, at_rest| Dial {
        turns: Turns::Material {
            material,
            what: OfAMaterial::Metalness,
        },
        at_rest,
        joint: None,
    };
    let turned_to = |key: f32| Clip {
        turnings: vec![Weighing {
            morph: 0,
            between: Between::Straight,
            seconds: vec![0.0, 1.0],
            keys: vec![0.0, key],
        }],
        ..clip("turns", Vec::new())
    };

    Rig {
        clips: vec![turned_to(1.0), turned_to(0.5)],
        dials: vec![
            dial(0, 0.2),
            Dial {
                joint: Some(1),
                ..dial(1, 0.7)
            },
        ],
        ..arm()
    }
}

#[test]
fn dials_are_blended_from_where_they_rest_as_weights_are() {
    let rig = dimmed();
    let playing = |clip, share| Playing {
        clip,
        seconds: 1.0,
        share,
    };

    let faded = rig.dials_under(&[playing(0, 0.5)], &[]);
    let blended = rig.dials_under(&[playing(0, 0.5), playing(1, 0.5)], &[]);

    assert!((faded[0] - 0.6).abs() < 1e-6 && (faded[1] - 0.7).abs() < 1e-6);
    assert!((blended[0] - 0.75).abs() < 1e-6);
}

#[test]
fn a_layer_below_a_joint_turns_no_dial_that_is_not_below_it() {
    let rig = dimmed();
    let playing = [Playing {
        clip: 0,
        seconds: 1.0,
        share: 1.0,
    }];
    let above = |below| Above {
        playing: &playing,
        share: 1.0,
        below,
        adds: false,
        from: None,
        nudged: &[],
        weighs_besides: &[],
    };

    let everywhere = rig.dials_under(&[], &[above(None)]);
    let on_the_arm = rig.dials_under(&[], &[above(Some(0))]);

    assert!((everywhere[0] - 1.0).abs() < 1e-6);
    assert!((on_the_arm[0] - 0.2).abs() < 1e-6);
}

#[test]
fn how_far_a_dial_goes_is_told_over_every_clip_and_its_rest() {
    let rig = dimmed();

    assert!((rig.farthest_a_dial_goes(0) - 1.0).abs() < f32::EPSILON);
    assert!((rig.farthest_a_dial_goes(1) - 0.7).abs() < f32::EPSILON);
}

#[test]
fn a_joint_swings_with_the_nearest_a_clip_moves_and_not_with_one_a_clip_only_holds_at_rest() {
    let quarter = Quat::from_rotation_y(FRAC_PI_2).to_array();
    let still = [0.0, 0.0, 0.0, 1.0];
    let turned = |joint, keys: [[f32; 4]; 2]| {
        track(
            joint,
            Between::Straight,
            &[0.0, 1.0],
            Keys::Turns(keys.to_vec()),
        )
    };

    let gate = Rig {
        joints: vec![
            placed("frame", None, Vec3::Y),
            placed("hinge", Some(0), Vec3::X),
            placed("plank", Some(1), Vec3::X),
            placed("latch", Some(2), Vec3::X),
        ],
        clips: vec![clip(
            "opens",
            vec![
                turned(0, [still, still]),
                turned(1, [still, quarter]),
                turned(2, [still, still]),
                track(
                    3,
                    Between::Straight,
                    &[0.0],
                    Keys::Places(vec![[1.0, 0.5, 0.0]]),
                ),
            ],
        )],
        ..Rig::default()
    };

    assert_eq!(
        gate.what_each_swings_with(),
        [None, Some(1), Some(1), Some(3)]
    );
    assert_eq!(gate.are_of_a_skeleton(), [false; 4]);
    assert_eq!(arm().are_of_a_skeleton(), [true; 2]);
}

fn off_the_line(of: Vec3, from: Vec3, to: Vec3) -> Vec3 {
    (of - from).reject_from_normalized((to - from).normalize())
}

fn bent_leg(toward: Option<Vec3>, share: f32) -> (Vec<Affine3A>, [Vec3; 2]) {
    let rig = leg();
    let mut stands = rig.stands(&[]);

    let ends = [at(&stands, 1), Vec3::new(0.3, 0.6, 0.2)];

    rig.reaches(&mut stands, 3, ends[1], None, share, toward);

    (stands, ends)
}

#[test]
fn a_knee_points_at_what_it_is_told_to_on_every_side_and_the_leg_stays_as_long() {
    let (plain, [top, end]) = bent_leg(None, 1.0);
    let long = |stands: &[Affine3A], joint| at(stands, joint).distance(at(stands, joint - 1));

    for toward in [Vec3::X, Vec3::NEG_X, Vec3::Z, Vec3::NEG_Z] {
        let toward = top + toward * 2.0;
        let (stands, _) = bent_leg(Some(toward), 1.0);

        let knee = off_the_line(at(&stands, 2), top, end).normalize();
        let wanted = off_the_line(toward, top, end).normalize();

        assert!(knee.dot(wanted) > 0.9999, "{toward}: {knee} {wanted}");
        assert!(is_near(at(&stands, 3), end), "{}", at(&stands, 3));
        assert!((long(&stands, 2) - long(&plain, 2)).abs() < 1e-5);
        assert!((long(&stands, 3) - long(&plain, 3)).abs() < 1e-5);
    }
}

#[test]
fn a_knee_told_of_something_on_the_line_of_its_leg_bends_as_if_told_of_nothing() {
    let (plain, [top, end]) = bent_leg(None, 1.0);

    let (on_the_line, _) = bent_leg(Some(top.lerp(end, 1.7)), 1.0);
    let (at_the_top, _) = bent_leg(Some(top), 1.0);
    let (unshared, _) = bent_leg(Some(top + Vec3::X), 0.0);
    let (unshared_and_untold, _) = bent_leg(None, 0.0);

    assert_eq!(on_the_line, plain);
    assert_eq!(at_the_top, plain);
    assert_eq!(unshared, unshared_and_untold);
}

#[test]
fn a_knee_goes_over_smoothly_as_what_it_points_at_crosses_the_line_of_its_leg() {
    let (plain, [top, end]) = bent_leg(None, 1.0);

    let ahead = (end - top).normalize();
    let resting = off_the_line(at(&plain, 2), top, end).normalize();

    let side = ahead.cross(resting);

    for degrees in [0.0_f32, 30.0, 90.0, 150.0, 180.0] {
        let turned = degrees.to_radians();
        let way = resting * turned.cos() + side * turned.sin();
        let knee = |step: i16| {
            let toward = top + ahead * 0.7 + way * (f32::from(step) * 0.001);

            at(&bent_leg(Some(toward), 1.0).0, 2)
        };

        let farthest = (-400..400)
            .map(|step| knee(step).distance(knee(step + 1)))
            .fold(0.0, f32::max);

        assert!(farthest < 0.1, "{degrees}: {farthest}");
        assert!(is_near(knee(0), at(&plain, 2)), "{degrees}");
    }
}

fn back() -> Rig {
    Rig {
        joints: vec![
            placed("hips", None, Vec3::Y),
            placed("chest", Some(0), Vec3::Y * 0.4),
            placed("neck", Some(1), Vec3::Y * 0.4),
            placed("head", Some(2), Vec3::Y * 0.2),
        ],
        ..Rig::default()
    }
}

fn gazing(rig: &Rig, along: &[usize], to: Vec3, most: f32) -> Vec<Affine3A> {
    let mut stands = rig.stands(&[]);

    let by = rig
        .turn_to_see_along(&stands, 3, along, Vec3::Z, to, most)
        .expect("a joint");

    rig.turns_along(&mut stands, 3, along, by);
    stands
}

fn facing(stands: &[Affine3A], joint: usize) -> Vec3 {
    stands[joint].transform_vector3(Vec3::Z)
}

#[test]
fn a_gaze_shared_along_a_back_points_as_exactly_as_one_joint_does() {
    let rig = back();

    for to in [Vec3::new(3.0, 2.0, 1.0), Vec3::new(-1.0, 0.5, 0.8)] {
        for along in [&[][..], &[1], &[1, 2]] {
            let stands = gazing(&rig, along, to, 3.2);
            let off = facing(&stands, 3).angle_between(to - at(&stands, 3));

            assert!(off < 1e-3, "{along:?} {to}: {off}");
        }
    }
}

#[test]
fn how_far_a_shared_gaze_may_turn_holds_for_the_sum_and_each_joint_takes_an_even_share() {
    let rig = back();
    let stands = gazing(&rig, &[1, 2], Vec3::new(9.0, 2.0, 0.0), 0.6);

    for (joint, turned) in [(1, 0.2), (2, 0.4), (3, 0.6)] {
        let found = facing(&stands, joint).angle_between(Vec3::Z);

        assert!((found - turned).abs() < 1e-3, "{joint}: {found}");
    }
}

#[test]
fn a_gaze_that_is_not_shared_is_to_the_bit_the_turn_of_its_joint() {
    let rig = back();
    let to = Vec3::new(2.0, 3.0, 1.0);
    let at_rest = rig.stands(&[]);

    let by = rig
        .turn_to_see(&at_rest, 3, Vec3::Z, to, 1.0)
        .expect("a joint");

    let mut alone = at_rest.clone();

    rig.turns(&mut alone, 3, by);

    assert_eq!(gazing(&rig, &[], to, 1.0), alone);
}

#[test]
fn a_shared_gaze_is_finite_whatever_it_is_told_to_see() {
    let rig = back();
    let head = Vec3::Y * 2.0;

    for to in [
        head,
        head + Vec3::NEG_Z,
        head + Vec3::Y,
        head + Vec3::Y * 1e-9,
        Vec3::Y,
    ] {
        for most in [0.0, 1.0, 3.2] {
            let stands = gazing(&rig, &[1, 2], to, most);

            assert!(
                stands.iter().all(|stands| stands.is_finite()),
                "{to} {most}"
            );
        }
    }
}

#[test]
fn only_joints_a_joint_hangs_from_share_its_turn_the_nearest_the_root_first() {
    let rig = back();

    assert_eq!(rig.hung_from_among(3, &[2, 3, 1, 2]), [1, 2]);
    assert_eq!(rig.hung_from_among(1, &[2, 3]), [0_usize; 0]);
}
