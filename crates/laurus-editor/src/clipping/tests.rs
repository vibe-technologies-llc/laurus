mod followed;

use laurus_asset::{
    Joint, NO_PICTURE, PICTURE_AT_REST, PictureOfAPiece, Piece, Rig, Skin, rows_of,
};
use laurus_scene::{Began, Bend, Channel, Curve, Key, Keyed, MadeClip, Onward, Swapped};

use super::{
    Clipping, Whose, adds_a_mark, changes_a_mark, copied_from, eases_keys, is_added_or_not,
    keeps_the_other_channels, keying::moments_of, moment_of, moves_keys, moves_to, pastes_keys,
    pictures_of, removes_a_mark, removes_keys, sets_a_key, sets_a_weight, stands_kept,
    swapping::Wears, swaps_a_picture, swaps_an_order, takes_otherwise, thousandths, value_shown,
    wears_at, wears_on, weight_shown,
};

const ARM: &str = "left arm";
const HIPS: &str = "hips";
const HAND: &str = "near hand";

fn of(joint: &str) -> Whose {
    Whose::Joint(joint.to_owned())
}

fn keyed() -> MadeClip {
    let mut clip = MadeClip::from_nothing(2.0);

    sets_a_key(&mut clip, (ARM, Channel::Turn), 0.0, [0.0, 0.0, 0.0]);
    sets_a_key(&mut clip, (ARM, Channel::Turn), 1.0, [0.0, 0.0, 80.0]);
    sets_a_key(&mut clip, (HIPS, Channel::Place), 1.0, [0.0, 0.2, 0.0]);
    sets_a_key(&mut clip, (HIPS, Channel::Turn), 1.5, [0.0, 30.0, 0.0]);

    clip
}

#[test]
fn the_row_of_all_has_a_key_wherever_any_joint_has_one_and_a_joint_only_its_own() {
    let clip = keyed();

    assert_eq!(moments_of(&clip, &Whose::All), [0.0, 1.0, 1.5]);
    assert_eq!(moments_of(&clip, &of(ARM)), [0.0, 1.0]);
    assert_eq!(moments_of(&clip, &of(HIPS)), [1.0, 1.5]);
    assert!(moments_of(&clip, &of("tail")).is_empty());
}

#[test]
fn moving_a_key_of_all_moves_every_joints_and_one_of_a_joint_only_its_own() {
    let mut all = keyed();
    let mut one = keyed();

    moves_keys(&mut all, &Whose::All, 1000, 1.2);
    moves_keys(&mut one, &of(ARM), 1000, 1.2);

    assert_eq!(moments_of(&all, &Whose::All), [0.0, 1.2, 1.5]);
    assert_eq!(moments_of(&one, &Whose::All), [0.0, 1.0, 1.2, 1.5]);
    assert_eq!(moments_of(&one, &of(HIPS)), [1.0, 1.5]);
}

#[test]
fn a_key_moved_onto_another_of_its_channel_takes_its_place_and_none_is_moved_before_the_start() {
    let mut clip = keyed();

    moves_keys(&mut clip, &of(ARM), 1000, -3.0);

    let turned = &clip.joints[ARM].turn;

    assert_eq!(turned.count(), 1);
    assert_eq!(
        turned.get(0).map(|key| (key.at, key.is.clone())),
        Some((0.0, Keyed::Three([0.0, 0.0, 80.0])))
    );

    let kept = clip.clone();

    moves_keys(&mut clip, &of(ARM), 0, 0.0);

    assert_eq!(clip, kept);
}

#[test]
fn a_key_is_eased_as_told_and_the_next_set_after_it_goes_on_as_it_does() {
    let mut clip = keyed();

    eases_keys(&mut clip, &of(ARM), 1000, Onward::Holds);
    sets_a_key(&mut clip, (ARM, Channel::Turn), 1.4, [10.0, 0.0, 0.0]);

    assert_eq!(moment_of(&clip, &of(ARM), 1000), Some(Onward::Holds));
    assert_eq!(moment_of(&clip, &of(ARM), 1400), Some(Onward::Holds));
    assert_eq!(moment_of(&clip, &of(ARM), 0), Some(Onward::default()));
    assert_eq!(moment_of(&clip, &of(ARM), 700), None);
}

#[test]
fn a_joint_whose_last_key_is_removed_is_let_go_of() {
    let mut clip = keyed();

    removes_keys(&mut clip, &Whose::All, 1000);

    assert_eq!(moments_of(&clip, &Whose::All), [0.0, 1.5]);

    removes_keys(&mut clip, &of(ARM), 0);

    assert!(!clip.joints.contains_key(ARM));
    assert!(clip.joints.contains_key(HIPS));
}

#[test]
fn a_key_removed_from_the_channel_seen_leaves_those_of_the_others() {
    let mut clip = keyed();

    sets_a_key(&mut clip, (ARM, Channel::Place), 1.0, [0.0, 0.5, 0.0]);

    for at in [0, 1000] {
        keeps_the_other_channels(&mut clip, (ARM, Channel::Turn), |clip| {
            removes_keys(clip, &of(ARM), at);
        });
    }

    assert_eq!(clip.joints[ARM].turn.count(), 0);
    assert_eq!(moments_of(&clip, &of(ARM)), [1.0]);

    keeps_the_other_channels(&mut clip, (ARM, Channel::Place), |clip| {
        removes_keys(clip, &of(ARM), 1000);
    });

    assert!(!clip.joints.contains_key(ARM));
}

#[test]
fn between_two_keys_a_turn_goes_the_short_way_round_and_a_size_nothing_is_said_of_is_whole() {
    let mut clip = keyed();
    let at = |clip: &MadeClip, channel| value_shown(clip, (ARM, channel), 0.5, None);

    let half = at(&clip, Channel::Turn);

    assert!((half[2] - 40.0).abs() < 0.02, "{half:?}");
    assert_eq!(at(&clip, Channel::Size), [1.0; 3]);

    sets_a_key(&mut clip, (ARM, Channel::Turn), 0.0, [0.0, 0.0, 170.0]);
    sets_a_key(&mut clip, (ARM, Channel::Turn), 1.0, [0.0, 0.0, -170.0]);

    let about = at(&clip, Channel::Turn);

    assert!((about[2].abs() - 180.0).abs() < 0.02, "{about:?}");
}

#[test]
fn keeping_how_a_joint_stands_keys_what_is_keyed_of_it_and_a_turn_where_nothing_is() {
    let mut clip = keyed();

    stands_kept(&mut clip, &[HIPS.to_owned(), "neck".to_owned()], 0.5, None);

    let hips = &clip.joints[HIPS];
    let neck = &clip.joints["neck"];

    assert_eq!(
        [hips.turn.count(), hips.place.count(), hips.size.count()],
        [2, 2, 0]
    );
    assert_eq!(
        [neck.turn.count(), neck.place.count(), neck.size.count()],
        [1, 0, 0]
    );
}

#[test]
fn what_is_copied_of_a_moment_is_put_down_at_another_with_its_easing_and_read_from_text() {
    let mut clip = keyed();

    eases_keys(&mut clip, &Whose::All, 1000, Onward::Eases(Curve::Linear));

    let copied = copied_from(&clip, &Whose::All, 1000).expect("keys at one second");
    let read = MadeClip::read(&copied.written()).expect("a clip of what was copied");

    assert_eq!(read, copied);
    assert_eq!(copied_from(&clip, &Whose::All, 700), None);

    pastes_keys(&mut clip, &read, 1.8, None);

    let turned = clip.joints[ARM].turn.get(2).cloned();

    assert_eq!(
        turned,
        Some(Key {
            at: 1.8,
            is: Keyed::Three([0.0, 0.0, 80.0]),
            goes: Onward::Eases(Curve::Linear)
        })
    );
    assert_eq!(moments_of(&clip, &of(HIPS)), [1.0, 1.5, 1.8]);
}

#[test]
fn a_clip_sped_up_or_cut_keeps_its_keys_and_marks_at_the_same_moment_of_what_it_came_of() {
    let mut clip = MadeClip::from_a_clip("walk");

    sets_a_key(&mut clip, (ARM, Channel::Turn), 0.2, [5.0, 0.0, 0.0]);
    sets_a_key(&mut clip, (ARM, Channel::Turn), 0.8, [9.0, 0.0, 0.0]);

    let mark = adds_a_mark(&mut clip, 0.6).expect("room for a mark");

    changes_a_mark(&mut clip, mark, |mark| mark.lasts = 0.2);

    let was = clip.clone();

    takes_otherwise(&mut clip, |taken| taken.pace = 2.0);

    assert_eq!(moments_of(&clip, &of(ARM)), [0.1, 0.4]);
    assert_eq!([clip.marks[0].seconds, clip.marks[0].lasts], [0.3, 0.1]);

    takes_otherwise(&mut clip, |taken| taken.pace = 1.0);

    assert_eq!(clip, was);

    takes_otherwise(&mut clip, |taken| taken.begins = 0.4);

    assert_eq!(moments_of(&clip, &of(ARM)), [0.4]);
    assert_eq!(clip.marks[0].seconds, 0.2);

    takes_otherwise(&mut clip, |taken| taken.mirrored = true);

    assert_eq!(moments_of(&clip, &of(ARM)), [0.4]);
    assert!(matches!(&clip.origin, Began::Clip(taken) if taken.mirrored));
}

#[test]
fn a_mark_is_moved_within_the_clip_told_otherwise_and_removed() {
    let mut clip = keyed();

    let first = adds_a_mark(&mut clip, 0.5).expect("room for a mark");
    let second = adds_a_mark(&mut clip, 1.0).expect("room for a mark");

    changes_a_mark(&mut clip, first, |mark| {
        mark.seconds = -4.0;
        mark.tells = "step".to_owned();
    });

    assert_eq!(
        (clip.marks[0].seconds, clip.marks[0].tells.as_str()),
        (0.0, "step")
    );

    removes_a_mark(&mut clip, second);
    removes_a_mark(&mut clip, 7);

    assert_eq!(clip.marks.len(), 1);
}

#[test]
fn a_joint_said_to_add_or_not_keeps_its_keys_where_nothing_is_beneath_them() {
    let mut clip = keyed();

    let before = clip.joints[ARM].turn.clone();

    is_added_or_not(&mut clip, ARM, true, None);

    assert!(clip.joints[ARM].adds);
    assert_eq!(clip.joints[ARM].turn, before);
}

#[test]
fn a_moment_is_held_to_a_thousandth_of_a_second() {
    assert_eq!(moves_to(0.123_456), 0.123);
    assert_eq!(thousandths(moves_to(0.123_456)), 123);
}

fn piece(name: &str) -> Whose {
    Whose::Piece(name.to_owned())
}

fn figure() -> Rig {
    let shown = |name: &str, first| PictureOfAPiece {
        name: name.to_owned(),
        first,
        rows: 1,
    };

    Rig {
        joints: vec![Joint {
            name: ARM.to_owned(),
            under: None,
            rows: rows_of(&glam::Affine3A::IDENTITY),
        }],
        skins: vec![Skin {
            joints: vec![0, 0],
            into_the_joints: vec![rows_of(&glam::Affine3A::IDENTITY); 2],
        }],
        pieces: vec![Piece {
            name: HAND.to_owned(),
            joint: 0,
            order: 4,
            pictures: vec![shown(PICTURE_AT_REST, 0), shown("open", 1)],
        }],
        ..Rig::default()
    }
}

fn swapping() -> MadeClip {
    let mut clip = keyed();

    swaps_an_order(&mut clip, HAND, 0.5, 9);
    swaps_a_picture(&mut clip, HAND, 1.0, "open");

    clip
}

#[test]
fn a_piece_wears_what_its_last_key_says_and_what_it_does_at_rest_where_none_does() {
    let rig = figure();
    let clip = swapping();

    let worn = |clip: &MadeClip, at| wears_at(clip, &rig, HAND, at);
    let wears = |order, picture: &str| Wears {
        order,
        picture: picture.to_owned(),
    };

    assert_eq!(worn(&keyed(), 1.0), wears(4, PICTURE_AT_REST));
    assert_eq!(worn(&clip, 0.0), wears(9, "open"));
    assert_eq!(worn(&clip, 1.9), wears(9, "open"));
    assert_eq!(
        pictures_of(&rig, HAND),
        [PICTURE_AT_REST, "open", NO_PICTURE]
    );
}

#[test]
fn a_key_of_a_piece_holds_until_the_next_and_is_never_eased() {
    let mut clip = swapping();

    eases_keys(&mut clip, &Whose::All, 1000, Onward::Eases(Curve::In));

    let shows = clip.pieces[HAND].keys(Swapped::Picture);

    assert_eq!(shows.get(0).map(|key| key.goes), Some(Onward::Holds));
    assert_eq!(moments_of(&clip, &piece(HAND)), [0.5, 1.0]);
    assert_eq!(moments_of(&clip, &Whose::All), [0.0, 0.5, 1.0, 1.5]);
    assert_eq!(moments_of(&clip, &of(HAND)), [0.0; 0]);
}

#[test]
fn a_key_set_of_a_piece_keeps_what_it_wears_of_what_is_keyed_and_of_all_where_nothing_is() {
    let rig = figure();
    let mut of_nothing = keyed();
    let mut of_an_order = keyed();

    swaps_an_order(&mut of_an_order, HAND, 0.0, 7);
    wears_on(&mut of_nothing, &rig, HAND, 0.3);
    wears_on(&mut of_an_order, &rig, HAND, 0.3);

    let kept =
        |clip: &MadeClip| Swapped::ALL.map(|swapped| clip.pieces[HAND].keys(swapped).count());

    assert_eq!(kept(&of_nothing), [1, 1]);
    assert_eq!(kept(&of_an_order), [2, 0]);
    assert_eq!(wears_at(&of_an_order, &rig, HAND, 1.0).order, 7);
}

#[test]
fn keys_of_a_piece_are_moved_copied_put_down_and_removed_as_a_joints_are() {
    let mut clip = swapping();

    moves_keys(&mut clip, &piece(HAND), 500, 1.0);

    assert_eq!(moments_of(&clip, &piece(HAND)), [1.0]);

    let copied = copied_from(&clip, &piece(HAND), 1000).expect("keys");
    let read = MadeClip::read(&copied.written()).expect("a clip");

    pastes_keys(&mut clip, &read, 1.7, None);

    assert!(copied.joints.is_empty());
    assert_eq!(moments_of(&clip, &piece(HAND)), [1.0, 1.7]);

    removes_keys(&mut clip, &piece(HAND), 1000);
    removes_keys(&mut clip, &Whose::All, 1700);

    assert!(clip.pieces.is_empty());
    assert_eq!(clip.joints, keyed().joints);
}

#[test]
fn a_clip_sped_up_keeps_the_swaps_of_its_pieces_at_the_same_moment_of_what_it_came_of() {
    let mut clip = MadeClip::from_a_clip("walk");

    swaps_a_picture(&mut clip, HAND, 1.0, "open");
    takes_otherwise(&mut clip, |taken| taken.pace = 2.0);

    assert_eq!(moments_of(&clip, &piece(HAND)), [0.5]);
}

#[test]
fn either_a_joint_or_a_piece_is_stood_on_and_never_both() {
    let mut clipping = Clipping::default();

    clipping.stands_on(&of(ARM));
    clipping.stands_on(&piece(HAND));

    assert!(clipping.is_stood_on(&piece(HAND)));
    assert!(!clipping.is_stood_on(&of(ARM)));
    assert_eq!(clipping.whose_keys_are_set(), Some(piece(HAND)));

    clipping.stands_on(&of(ARM));

    assert_eq!(clipping.whose_keys_are_set(), Some(of(ARM)));

    clipping.stands_on_nothing();

    assert_eq!(clipping.whose_keys_are_set(), None);
}

fn smile() -> Whose {
    Whose::Shape("smile".to_owned())
}

#[test]
fn a_weight_is_keyed_shown_between_its_keys_and_held_to_its_bounds() {
    let mut clip = keyed();

    let unkeyed = weight_shown(&clip, "smile", 0.5, Some(0.3));

    sets_a_weight(&mut clip, "smile", 0.0, 0.0);
    sets_a_weight(&mut clip, "smile", 1.0, 1.0);
    sets_a_weight(&mut clip, "frown", 0.0, 9.0);
    sets_a_weight(&mut clip, "frown", 1.0, f64::NAN);

    assert_eq!(unkeyed, 0.3);
    assert_eq!(moments_of(&clip, &smile()), [0.0, 1.0]);
    assert_eq!(weight_shown(&clip, "smile", 0.5, Some(0.3)), 0.5);
    assert_eq!(moments_of(&clip, &Whose::Shape("frown".to_owned())), [0.0]);
    assert_eq!(weight_shown(&clip, "frown", 0.0, None), 4.0);
}

#[test]
fn keys_of_a_shape_are_moved_copied_put_down_and_removed_as_a_joints_are() {
    let mut clip = keyed();

    sets_a_weight(&mut clip, "smile", 0.5, 0.8);
    moves_keys(&mut clip, &smile(), 500, 1.0);

    assert_eq!(moments_of(&clip, &smile()), [1.0]);

    let copied = copied_from(&clip, &smile(), 1000).expect("keys");
    let read = MadeClip::read(&copied.written()).expect("a clip");

    pastes_keys(&mut clip, &read, 1.7, None);

    assert!(copied.joints.is_empty());
    assert_eq!(moments_of(&clip, &smile()), [1.0, 1.7]);
    assert_eq!(weight_shown(&clip, "smile", 1.7, None), 0.8);

    removes_keys(&mut clip, &smile(), 1000);
    removes_keys(&mut clip, &Whose::All, 1700);

    assert!(clip.shapes.is_empty());
    assert_eq!(clip.joints, keyed().joints);
}

#[test]
fn a_bend_is_kept_by_what_copies_and_mirrors_and_split_where_a_clip_is_cut_through_it() {
    let swung = Onward::Bends(Bend::held([0.4, -1.0, 0.6, 2.0]));
    let mut clip = MadeClip::from_a_clip("walk");

    sets_a_key(&mut clip, (ARM, Channel::Turn), 0.0, [0.0, 0.0, 0.0]);
    sets_a_key(&mut clip, (ARM, Channel::Turn), 1.0, [0.0, 0.0, 60.0]);
    eases_keys(&mut clip, &of(ARM), 0, swung);

    let whole = clip.clone();
    let copied = copied_from(&clip, &of(ARM), 0).expect("a key");
    let read = MadeClip::read(&copied.written()).expect("a clip of what was copied");

    pastes_keys(&mut clip, &read, 1.5, None);
    takes_otherwise(&mut clip, |taken| taken.mirrored = true);

    assert_eq!(moment_of(&clip, &of(ARM), 1500), Some(swung));
    assert_eq!(moment_of(&clip, &of(ARM), 0), Some(swung));

    let mut cut = whole.clone();

    takes_otherwise(&mut cut, |taken| taken.begins = 0.4);

    assert!(matches!(
        moment_of(&cut, &of(ARM), 0),
        Some(Onward::Bends(_))
    ));
    assert_eq!(moments_of(&cut, &of(ARM)), [0.0, 0.6]);

    for step in 0..=20 {
        let at = f64::from(step) * 0.03;
        let [was, is] = [(&whole, at + 0.4), (&cut, at)]
            .map(|(clip, at)| value_shown(clip, (ARM, Channel::Turn), at, None)[2]);

        assert!((was - is).abs() < 0.2, "{at}: {was} {is}");
    }
}
