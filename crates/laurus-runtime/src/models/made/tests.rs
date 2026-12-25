use std::{collections::BTreeMap, sync::Arc};

use glam::{Affine3A, Quat, Vec3};
use laurus_asset::{
    Between, Clip, Joint, Keys as KeysOfATrack, Morphing, PictureOfAPiece, Piece, Plain, Playing,
    Rig, Skin, Stance, Swaps, Weighing, WornByAPiece,
};
use laurus_scene::{Channel, Curve, Key, Keyed, Keys, MadeClip, Onward};

use super::{
    ClipsOfAModel, HeldOver, Made, Unworn, in_degrees, key_for_a_stance, made, stance_by_a_key,
    turned_by_degrees,
};
use crate::{
    error::{Error, Result},
    models::heard::tests::model_of,
};

const FIGURE: &str = "models/figure.glb";
const HEADER: &str = "laurus = \"clip\"\nversion = 1\n";

pub fn figure() -> Arc<Rig> {
    model_of(Plain::Figure).rig
}

fn read(text: &str) -> MadeClip {
    MadeClip::read(&format!("{HEADER}{text}")).expect("a clip")
}

fn laid(own: &Rig, name: &str, text: &str) -> Result<Made> {
    made(name, &read(text), (FIGURE, own), None)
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
fn a_clip_made_from_one_with_nothing_changed_is_that_clip_to_the_bit() {
    let own = figure();
    let made = laid(&own, "strolls", "[from]\nclip = \"walk\"\n").expect("a clip");
    let walk = &own.clips[own.clip_named("walk").expect("a walk")];

    assert!(made.gone.is_empty());
    assert_eq!(
        made.clip,
        Clip {
            name: "strolls".to_owned(),
            ..walk.clone()
        }
    );
}

#[test]
fn what_is_keyed_goes_from_key_to_key_by_their_curves() {
    let own = figure();
    let head = own.joint_named("head").expect("a head");

    for curve in [Curve::Linear, Curve::In, Curve::Out, Curve::InOut] {
        let mut keys = Keys::default();

        for (at, turn) in [(0.25, [10.0, 0.0, 0.0]), (1.75, [-20.0, 60.0, 5.0])] {
            keys.put(Key {
                at,
                is: Keyed::Three(turn),
                goes: Onward::Eases(curve),
            });
        }

        let text = format!(
            "lasts = 2.0\n[joints.head]\nturn = \"\"\"\n{}\"\"\"",
            keys.written()
        );
        let clip = laid(&own, "nods", &text).expect("a clip").clip;
        let above = own.joints[head].under.expect("a neck") as usize;

        for at in (0..=200).map(|step| f64::from(step) / 100.0) {
            let stands = stands(&own, &clip, at as f32);
            let local = stands[above].inverse() * stands[head];
            let turned = Quat::from_mat3a(&local.matrix3);

            let share = curve.at(((at - 0.25) / 1.5).clamp(0.0, 1.0));
            let wanted = turned_by_degrees([10.0, 0.0, 0.0])
                .slerp(turned_by_degrees([-20.0, 60.0, 5.0]), share as f32);

            assert!(
                turned.angle_between(wanted) < 2e-3,
                "{curve:?} {at} {turned} {wanted}"
            );
        }
    }
}

#[test]
fn what_is_held_steps_at_the_next_key_and_no_sooner() {
    let own = figure();
    let hips = own.joint_named("hips").expect("hips");
    let clip = laid(
        &own,
        "drops",
        "lasts = 1.0\n[joints.hips]\nplace = \"0 0 1 0 hold\\n0.5 0 0.5 0\"\n",
    )
    .expect("a clip")
    .clip;

    let height = |at: f32| stands(&own, &clip, at)[hips].translation.y;

    assert!((height(0.499_99) - 1.0).abs() < 1e-6);
    assert!((height(0.5) - 0.5).abs() < 1e-6);
    assert!((height(1.0) - 0.5).abs() < 1e-6);
}

#[test]
fn a_joint_the_model_does_not_have_is_said_and_passed_over() {
    let own = figure();
    let of = "[from]\nclip = \"walk\"\n[joints.tail]\nturn = \"0 40 0 0\"\n";

    let made = laid(&own, "wags", of).expect("a clip");
    let walk = &own.clips[own.clip_named("walk").expect("a walk")];

    assert_eq!(made.gone.into_iter().collect::<Vec<_>>(), ["tail"]);
    assert_eq!(made.clip.tracks, walk.tracks);
}

#[test]
fn a_clip_cut_sped_up_mirrored_and_joined_goes_round_without_a_jump() {
    let own = figure();
    let clip = laid(
        &own,
        "limps",
        "joins_over = 0.2\n[from]\nclip = \"walk\"\nbegins = 0.1\nends = 0.8\npace = 0.5\nmirrored = true\n",
    )
    .expect("a clip")
    .clip;

    assert!((clip.seconds - 1.4).abs() < 1e-5);

    let steps = 280;
    let at = |step: i32| clip.seconds * step as f32 / steps as f32;

    let each: Vec<Vec<Affine3A>> = (0..=steps)
        .map(|step| stands(&own, &clip, at(step)))
        .collect();
    let farthest = each
        .windows(2)
        .map(|pair| off_by(&pair[0], &pair[1]))
        .fold(0.0, f32::max);

    assert!(off_by(&each[0], &each[steps as usize]) < 1e-5);
    assert!(farthest < 0.05, "{farthest}");
}

#[test]
fn keys_past_the_end_are_heard_up_to_it_and_no_further() {
    let own = figure();
    let clip = laid(
        &own,
        "turns",
        "lasts = 1.0\n[joints.hips]\nplace = \"0 0 0 0\\n2 0 2 0\"\n",
    )
    .expect("a clip")
    .clip;

    assert_eq!(clip.tracks.len(), 1);
    assert_eq!(clip.tracks[0].between, Between::Straight);
    assert_eq!(clip.tracks[0].seconds, [0.0, 1.0]);
    assert_eq!(
        clip.tracks[0].keys,
        KeysOfATrack::Places(vec![[0.0; 3], [0.0, 1.0, 0.0]])
    );
}

#[test]
fn what_a_clip_is_to_be_made_from_and_is_not_there_is_named() {
    let own = figure();
    let refused = laid(&own, "glides", "[from]\nclip = \"glide\"\n");

    assert!(matches!(
        refused,
        Err(Error::NoClipToMakeItFrom { model, clip }) if model == FIGURE && clip == "glide"
    ));

    let from = read("[from]\nfile = \"models/box.glb\"\nclip = \"spin\"\n");
    let one_that_spins = Rig {
        clips: vec![Clip::at_rest("spin", 1.0)],
        ..Rig::default()
    };

    let refused = made("spins", &from, (FIGURE, &own), Some(&one_that_spins));

    assert!(matches!(
        refused,
        Err(Error::NoJointInCommon { model, wearer }) if model == "models/box.glb" && wearer == FIGURE
    ));
}

#[test]
fn a_clip_made_from_one_of_another_model_is_worn_by_the_joints_of_its_own() {
    let own = figure();
    let other = model_of(Plain::Rover).rig;
    let from = read("[from]\nfile = \"models/rover.glb\"\nclip = \"walk\"\n");

    let made = made("roams", &from, (FIGURE, &own), Some(&other)).expect("a clip");

    assert!(own.holds(&made.clip));
    assert!(!made.clip.tracks.is_empty());
    assert_eq!(made.clip.name, "roams");
}

#[test]
fn what_is_held_over_the_files_stands_for_them_until_it_is_let_go() {
    let own = figure();
    let longer = read("lasts = 4.0\n");
    let shorter = Arc::new(read(
        "lasts = 1.0\n[[marks]]\nseconds = 0.5\ntells = \"stop\"\n",
    ));
    let stood_in = read("[from]\nclip = \"walk\"\npace = 2.0\n");

    let written = BTreeMap::from([
        ("rest".to_owned(), Ok(Arc::new(longer))),
        ("walk".to_owned(), Ok(Arc::new(stood_in))),
        (
            "stand".to_owned(),
            Err(Arc::new(Error::ClipOutOfBounds {
                clip: "stand".to_owned(),
            })),
        ),
    ]);
    let mut clips = ClipsOfAModel::of(FIGURE, Arc::clone(&own), written);
    let lasts = |clips: &ClipsOfAModel, name: &str| {
        let rig = clips.rig();

        rig.clip_named(name).map(|clip| rig.clips[clip].seconds)
    };

    let own_walk = lasts(&clips, "walk").expect("a walk");

    clips.lays(&HeldOver::new());

    assert_eq!(lasts(&clips, "rest"), Some(4.0));
    assert_eq!(lasts(&clips, "walk"), Some(own_walk / 2.0));
    assert_eq!(clips.rig().clips.len(), own.clips.len() + 1);
    assert_eq!(
        clips.rig().clips[own.clip_named("stand").expect("it stands")],
        own.clips[own.clip_named("stand").expect("it stands")]
    );
    assert!(clips.marks().is_empty());

    let over = HeldOver::from([
        ("rest".to_owned(), Some(shorter)),
        ("walk".to_owned(), None),
    ]);

    assert!(!clips.are_laid_with(&over));

    clips.lays(&over);

    assert!(clips.are_laid_with(&over));
    assert_eq!(lasts(&clips, "rest"), Some(1.0));
    assert_eq!(lasts(&clips, "walk"), Some(own_walk));
    assert_eq!(clips.marks()[0].tells, "stop");
    assert_eq!(clips.marks()[0].clip, "rest");

    clips.lays(&HeldOver::new());

    assert_eq!(lasts(&clips, "rest"), Some(4.0));
}

#[test]
fn a_turn_said_in_degrees_is_the_turn_it_was_said_of() {
    for turned in [
        Quat::IDENTITY,
        Quat::from_rotation_x(1.2),
        Quat::from_rotation_y(-3.0),
        Quat::from_xyzw(0.3, -0.5, 0.2, 0.7).normalize(),
    ] {
        let again = turned_by_degrees(in_degrees(turned));

        assert!(again.angle_between(turned) < 1e-3, "{turned} {again}");
    }
}

#[test]
fn a_key_for_a_stance_brings_it_back_whether_it_is_added_or_stands_in_place() {
    let beneath = Stance {
        place: Vec3::new(0.1, 1.2, -0.3),
        turn: turned_by_degrees([20.0, -35.0, 70.0]),
        size: Vec3::new(1.0, 2.0, 0.5),
    };
    let wanted = Stance {
        place: Vec3::new(0.4, 1.0, 0.2),
        turn: turned_by_degrees([-80.0, 15.0, 160.0]),
        size: Vec3::new(1.5, 1.0, 0.5),
    };

    for adds in [false, true] {
        let back = Channel::ALL.into_iter().fold(beneath, |stance, channel| {
            let value = key_for_a_stance(channel, wanted, (beneath, adds));

            assert!(channel.may_be(value));

            stance_by_a_key(channel, value, (stance, adds))
        });

        assert!(back.place.abs_diff_eq(wanted.place, 1e-5), "{back:?}");
        assert!(back.turn.dot(wanted.turn).abs() > 1.0 - 1e-5, "{back:?}");
        assert!(back.size.abs_diff_eq(wanted.size, 1e-5), "{back:?}");
    }
}

fn cut_out() -> Rig {
    let straight = [
        [1.0, 0.0, 0.0, 0.0],
        [0.0, 1.0, 0.0, 0.0],
        [0.0, 0.0, 1.0, 0.0],
    ];
    let picture = |name: &str, first| PictureOfAPiece {
        name: name.to_owned(),
        first,
        rows: 1,
    };

    Rig {
        joints: vec![Joint {
            name: "arm".to_owned(),
            under: None,
            rows: straight,
        }],
        skins: vec![Skin {
            joints: vec![0; 2],
            into_the_joints: vec![straight; 2],
        }],
        pieces: vec![Piece {
            name: "hand".to_owned(),
            joint: 0,
            order: 3,
            pictures: vec![picture("itself", 0), picture("open", 1)],
        }],
        ..Rig::default()
    }
}

fn hand_worn(rig: &Rig, clip: &Clip, seconds: f32) -> WornByAPiece {
    let rig = Rig {
        clips: vec![clip.clone()],
        ..rig.clone()
    };

    rig.worn_under(
        &[Playing {
            clip: 0,
            seconds,
            share: 1.0,
        }],
        &[],
    )[0]
}

#[test]
fn a_piece_swaps_at_its_keys_and_never_between_them() {
    const OF: &str = r#"
lasts = 2.0

[pieces.hand]
order = "0.5 -2\n1 9"
shows = """
0 \"itself\"
1 \"open\"
1.5 \"nothing\"
"""
"#;

    let own = cut_out();
    let made = laid(&own, "waves", OF).expect("a clip");

    assert!(made.unworn.is_empty());

    for (seconds, order, picture) in [
        (0.0, -2, Some(0)),
        (0.999, -2, Some(0)),
        (1.0, 9, Some(1)),
        (1.499, 9, Some(1)),
        (1.5, 9, None),
        (2.0, 9, None),
    ] {
        assert_eq!(
            hand_worn(&own, &made.clip, seconds),
            WornByAPiece { order, picture },
            "{seconds}"
        );
    }
}

#[test]
fn a_piece_keyed_anew_forgets_what_the_clip_it_was_made_from_swapped() {
    let mut own = cut_out();

    let waves = "lasts = 1.0\n[pieces.hand]\norder = \"0 7\"\nshows = '0 \"open\"'\n";
    let points = "[from]\nclip = \"waves\"\n[pieces.hand]\norder = \"0 1\"\n";

    own.clips
        .push(laid(&own, "waves", waves).expect("a clip").clip);

    let from = laid(&own, "points", points).expect("a clip");

    assert_eq!(from.clip.swappings.len(), 2);
    assert_eq!(
        hand_worn(&own, &from.clip, 0.5),
        WornByAPiece {
            order: 1,
            picture: Some(1),
        }
    );
}

#[test]
fn a_piece_or_a_picture_the_figure_does_not_have_is_said_and_passed_over() {
    const OF: &str = r#"
lasts = 1.0
pieces.tail.order = "0 1"
pieces.hand.shows = "0 \"open\"\n0.5 \"fist\""
"#;

    let own = cut_out();
    let made = laid(&own, "waves", OF).expect("a clip");
    let unworn = |piece: &str, picture: Option<&str>| Unworn {
        piece: piece.to_owned(),
        picture: picture.map(str::to_owned),
    };

    assert_eq!(
        made.unworn.into_iter().collect::<Vec<_>>(),
        [unworn("hand", Some("fist")), unworn("tail", None)]
    );
    assert_eq!(made.clip.swappings.len(), 1);
    assert_eq!(made.clip.swappings[0].swaps, Swaps::Pictures(vec![Some(1)]));
}

fn faced() -> Rig {
    let own = figure();
    let head = own.joint_named("head").expect("a head") as u32;
    let walk = own.clip_named("walk").expect("a walk");
    let morph = |name: &str, at_rest: f32| Morphing {
        name: name.to_owned(),
        at_rest,
        joint: head,
    };

    let mut rig = Rig {
        morphs: vec![
            morph("smile", 0.0),
            morph("smile", 0.5),
            morph("blink", 0.25),
        ],
        ..Rig::clone(&own)
    };

    rig.clips[walk].weighings = vec![Weighing {
        morph: 0,
        between: Between::Straight,
        seconds: vec![0.0],
        keys: vec![0.75],
    }];

    rig
}

fn weights(rig: &Rig, clip: &Clip, seconds: f32) -> Vec<f32> {
    rig.weights_in(clip, seconds)
}

fn near(one: &[f32], other: &[f32]) -> bool {
    one.len() == other.len()
        && one
            .iter()
            .zip(other)
            .all(|(one, other)| (one - other).abs() < 1e-4)
}

#[test]
fn a_keyed_smile_weighs_every_morph_of_its_name_over_a_clip_with_weights_and_one_without() {
    let own = faced();
    let keys = "[shapes]\nsmile = \"0.25 0\\n0.75 1 hold\\n1.0 0.5\"\n";

    let walked = laid(&own, "grins", &format!("[from]\nclip = \"walk\"\n{keys}")).expect("a clip");
    let stood = laid(&own, "beams", &format!("lasts = 1.0\n{keys}")).expect("a clip");

    for (made, lacks) in [(&walked, 0.25), (&stood, 0.25)] {
        for (at, smile) in [(0.0, 0.0), (0.25, 0.0), (0.5, 0.5), (0.8, 1.0), (1.0, 0.5)] {
            let held = weights(&own, &made.clip, at);

            assert!(near(&held, &[smile, smile, lacks]), "{at} {held:?}");
        }
    }

    assert!(walked.unshaped.is_empty());
}

#[test]
fn a_shape_nothing_keys_keeps_what_the_clip_gave_it() {
    let own = faced();

    let made = laid(
        &own,
        "winks",
        "[from]\nclip = \"walk\"\n[shapes]\nblink = \"0 1\"\n",
    )
    .expect("a clip");

    assert!(near(&weights(&own, &made.clip, 0.5), &[0.75, 0.5, 1.0]));
}

#[test]
fn a_keyed_shape_is_joined_at_the_ends_and_laid_over_what_was_mirrored() {
    let own = faced();

    let made = laid(
        &own,
        "loops",
        "joins_over = 0.5\n[from]\nclip = \"walk\"\nmirrored = true\nends = 1.0\n\
         [shapes]\nblink = \"0 0\\n1 1\"\n",
    )
    .expect("a clip");

    let held = |at| weights(&own, &made.clip, at)[2];

    assert!((held(1.0) - held(0.0)).abs() < 1e-4, "{}", held(1.0));
    assert!((held(0.25) - 0.25).abs() < 1e-2, "{}", held(0.25));
}

#[test]
fn a_shape_the_model_does_not_have_is_said_and_passed_over() {
    let own = faced();

    let made = laid(&own, "frowns", "lasts = 1.0\n[shapes]\nfrown = \"0 1\"\n").expect("a clip");

    assert_eq!(made.unshaped.into_iter().collect::<Vec<_>>(), ["frown"]);
    assert!(made.clip.weighings.is_empty());
}

const SWINGS_PAST: &str = "bend 0.5 2 0.5 2";
const SHARE_HALFWAY: f32 = 1.625;

#[test]
fn a_turn_swung_past_its_keys_goes_on_along_the_same_arc() {
    let own = figure();
    let head = own.joint_named("head").expect("a head");

    let above = own.joints[head].under.expect("a neck") as usize;
    let text = format!("lasts = 1.0\n[joints.head]\nturn = \"0 0 0 0 {SWINGS_PAST}\\n1 0 0 60\"\n");

    let clip = laid(&own, "nods", &text).expect("a clip").clip;

    let stands = stands(&own, &clip, 0.5);
    let local = stands[above].inverse() * stands[head];
    let turned = Quat::from_mat3a(&local.matrix3);
    let wanted = turned_by_degrees([0.0, 0.0, 60.0 * f64::from(SHARE_HALFWAY)]);

    assert!(turned.angle_between(wanted) < 2e-3, "{turned} {wanted}");
}

#[test]
fn a_size_and_a_weight_swung_past_their_keys_stay_within_what_they_may_be() {
    let own = faced();
    let head = own.joint_named("head").expect("a head");
    let text = format!(
        "lasts = 1.0\n[joints.head]\nsize = \"0 1 1 1 {SWINGS_PAST}\\n1 0.1 0.1 0.1\"\n[shapes]\n\
         smile = \"0 0 {SWINGS_PAST}\\n1 3\"\n"
    );

    let clip = laid(&own, "swells", &text).expect("a clip").clip;

    let [x, _, _] = stands(&own, &clip, 0.5)[head]
        .to_scale_rotation_translation()
        .0
        .to_array();
    let weighed = weights(&own, &clip, 0.5);

    assert!((0.0..0.01).contains(&x), "{x}");
    assert!(near(&weighed, &[4.0, 4.0, 0.25]), "{weighed:?}");
}
