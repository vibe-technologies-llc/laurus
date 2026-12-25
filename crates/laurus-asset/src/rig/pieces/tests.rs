use glam::{Affine3A, Vec3};

use super::{
    Above, Clip, PictureOfAPiece, Piece, Playing, Rig, Spread, Swapping, Swaps, Worn, depths,
    moved_and_shown, seen_from_behind,
};
use crate::rig::{Joint, Skin, Stretch, rows_of};

const LAYER: f32 = 0.01;
const LEVEL: f32 = 0.001;

fn picture(name: &str, first: u32) -> PictureOfAPiece {
    PictureOfAPiece {
        name: name.to_owned(),
        first,
        rows: 1,
    }
}

fn piece(name: &str, joint: u32, order: i32, first: u32) -> Piece {
    Piece {
        name: name.to_owned(),
        joint,
        order,
        pictures: vec![picture("itself", first), picture("open", first + 1)],
    }
}

fn swapped(piece: u32, seconds: &[f32], swaps: Swaps) -> Swapping {
    Swapping {
        piece,
        seconds: seconds.to_vec(),
        swaps,
    }
}

fn clip(name: &str, swappings: Vec<Swapping>) -> Clip {
    Clip {
        swappings,
        ..Clip::at_rest(name, 2.0)
    }
}

fn person() -> Rig {
    let joint = |name: &str, under| Joint {
        name: name.to_owned(),
        under,
        rows: rows_of(&Affine3A::from_translation(Vec3::Y)),
    };
    let straight = rows_of(&Affine3A::IDENTITY);

    Rig {
        joints: vec![
            joint("hips", None),
            joint("arm_l", Some(0)),
            joint("arm_r", Some(0)),
        ],
        skins: vec![Skin {
            joints: vec![0, 0, 1, 1, 2, 2],
            into_the_joints: vec![straight; 6],
        }],
        clips: vec![
            clip(
                "wave",
                vec![
                    swapped(1, &[0.0, 1.0], Swaps::Orders(vec![-1, 5])),
                    swapped(1, &[0.5, 1.5], Swaps::Pictures(vec![Some(1), None])),
                ],
            ),
            clip("walk", Vec::new()),
        ],
        pieces: vec![
            piece("body", 0, 0, 0),
            piece("hand_l", 1, -1, 2),
            piece("hand_r", 2, 1, 4),
        ],
        ..Rig::default()
    }
}

const fn playing(clip: usize, seconds: f32, share: f32) -> Playing {
    Playing {
        clip,
        seconds,
        share,
    }
}

const fn over(playing: &[Playing], below: Option<usize>, share: f32) -> Above<'_> {
    Above {
        playing,
        below,
        adds: false,
        from: None,
        share,
        nudged: &[],
        weighs_besides: &[],
    }
}

fn ordered(orders: &[i32]) -> Vec<Worn> {
    orders
        .iter()
        .map(|order| Worn {
            order: *order,
            picture: Some(0),
        })
        .collect()
}

#[track_caller]
fn lie_at(depths: &[f32], wanted: &[f32]) {
    assert_eq!(depths.len(), wanted.len());

    for (depth, wanted) in depths.iter().zip(wanted) {
        assert!((depth - wanted).abs() < 1e-7, "{depths:?} for {wanted:?}");
    }
}

#[test]
fn pieces_share_their_layer_out_by_their_order_and_none_lies_on_its_edge() {
    let worn = ordered(&[3, -2, 3]);

    let within = depths(&worn, &worn, Spread::Within { layer: LAYER });

    lie_at(&within, &[0.005, 0.0025, 0.0075]);
}

#[test]
fn as_many_pieces_as_there_may_be_stay_within_their_layer_and_apart() {
    let worn = ordered(&(0..super::MOST_PIECES_OF_A_FIGURE as i32).collect::<Vec<_>>());

    let within = depths(&worn, &worn, Spread::Within { layer: LAYER });

    assert!(within.is_sorted_by(|one, next| next - one > 0.00015));
    assert!(within.iter().all(|depth| (0.0..LAYER).contains(depth)));
}

#[test]
fn among_tiles_pieces_lie_together_until_a_clip_lays_one_before_another() {
    let at_rest = ordered(&[0, 1, 2]);
    let among = |orders: &[i32]| depths(&at_rest, &ordered(orders), Spread::Among { level: LEVEL });

    lie_at(&among(&[0, 1, 2]), &[0.0; 3]);
    lie_at(&among(&[1, 0, 2]), &[LEVEL, 0.0, LEVEL]);
    lie_at(&among(&[2, 1, 0]), &[LEVEL, 0.0, -LEVEL]);
}

#[test]
fn a_swap_holds_from_its_key_until_the_next_and_is_never_between_two() {
    let rig = person();
    let hand = |seconds| rig.worn_under(&[playing(0, seconds, 1.0)], &[])[1];

    let worn = |order, picture| Worn { order, picture };

    assert_eq!(hand(0.0), worn(-1, Some(1)));
    assert_eq!(hand(0.999), worn(-1, Some(1)));
    assert_eq!(hand(1.0), worn(5, Some(1)));
    assert_eq!(hand(1.5), worn(5, None));
    assert_eq!(hand(9.0), worn(5, None));
}

#[test]
fn of_two_clips_going_over_into_one_another_the_heavier_says_what_is_worn() {
    let rig = person();
    let order = |waves: f32| {
        rig.worn_under(&[playing(0, 1.0, waves), playing(1, 1.0, 1.0 - waves)], &[])[1].order
    };

    assert_eq!(order(0.6), 5);
    assert_eq!(order(0.4), -1);
}

#[test]
fn a_clip_that_weighs_less_than_what_rests_says_nothing() {
    let rig = person();
    let order = |share| rig.worn_under(&[playing(0, 1.0, share)], &[])[1].order;

    assert_eq!(order(0.3), -1);
    assert_eq!(order(0.7), 5);
}

#[test]
fn a_layer_swaps_what_hangs_below_its_joint_once_it_weighs_half() {
    let rig = person();
    let walks = [playing(1, 1.0, 1.0)];
    let waves = [playing(0, 1.0, 1.0)];

    let order = |below, share| rig.worn_under(&walks, &[over(&waves, Some(below), share)])[1].order;

    assert_eq!(order(1, 1.0), 5);
    assert_eq!(order(0, 0.5), 5);
    assert_eq!(order(1, 0.4), -1);
    assert_eq!(order(2, 1.0), -1);
}

#[test]
fn what_is_not_shown_is_drawn_together_and_what_is_lies_at_its_depth() {
    let rig = person();
    let straight = rows_of(&Affine3A::IDENTITY);

    let mut rows = vec![straight; 6];
    let worn = [
        Worn {
            order: 0,
            picture: Some(1),
        },
        Worn {
            order: 0,
            picture: None,
        },
        Worn {
            order: 0,
            picture: Some(0),
        },
    ];

    moved_and_shown(&mut rows, &rig.pieces, &worn, &[0.25, 0.5, 0.75]);

    let nothing = [[0.0; 4]; 3];
    let raised = |by| rows_of(&Affine3A::from_translation(Vec3::Z * by));

    assert_eq!(
        rows,
        [
            nothing,
            raised(0.25),
            nothing,
            nothing,
            raised(0.75),
            nothing
        ]
    );
}

#[test]
fn seen_from_behind_a_piece_before_another_stays_before_it() {
    let half_a_turn = Affine3A::from_rotation_y(std::f32::consts::PI);
    let mut rows = [rows_of(&Affine3A::from_translation(Vec3::new(
        1.0, 2.0, 0.25,
    )))];

    seen_from_behind(&mut rows);

    let stands = half_a_turn * crate::rig::affine_of(&rows[0]);
    let [across, up, toward] =
        [Vec3::X, Vec3::Y, Vec3::Z].map(|axis| stands.transform_vector3(axis));

    assert!(
        stands
            .transform_point3(Vec3::ZERO)
            .abs_diff_eq(Vec3::new(-1.0, 2.0, 0.25), 1e-6)
    );
    assert!(across.abs_diff_eq(-Vec3::X, 1e-6));
    assert!(up.abs_diff_eq(Vec3::Y, 1e-6));
    assert!(toward.abs_diff_eq(Vec3::Z, 1e-6));
}

#[test]
fn a_clip_cut_from_its_middle_begins_with_what_was_worn_there() {
    let rig = person();

    let cut = rig.clips[0].stretched(Stretch {
        begins: 0.75,
        ends: 1.25,
        pace: 0.5,
    });

    assert_eq!(
        cut.swappings[0],
        swapped(1, &[0.0, 0.5], Swaps::Orders(vec![-1, 5]))
    );
    assert_eq!(
        cut.swappings[1],
        swapped(1, &[0.0], Swaps::Pictures(vec![Some(1)]))
    );
}

#[test]
fn the_other_side_swaps_the_piece_of_that_side() {
    let rig = person();

    let sides = rig.sides(&std::collections::BTreeMap::new());
    let mirrored = rig.mirrored(&rig.clips[0], &sides);

    assert!(rig.holds(&mirrored));
    assert_eq!(mirrored.swappings.len(), 2);
    assert!(
        mirrored
            .swappings
            .iter()
            .all(|swapping| swapping.piece == 2)
    );
}

#[test]
fn a_figure_worn_by_another_swaps_its_pieces_by_their_names() {
    let clips_of = person();
    let mut other = person();

    other.pieces.rotate_left(1);
    other.pieces[2].pictures.pop();

    let worn = other.worn_swappings(&clips_of, &clips_of.clips[0]);

    assert_eq!(worn.len(), 2);
    assert!(worn.iter().all(|swapping| swapping.piece == 0));

    other.pieces[0].pictures.pop();

    assert_eq!(other.worn_swappings(&clips_of, &clips_of.clips[0]).len(), 1);
}

#[test]
fn a_swap_of_what_is_not_there_or_out_of_time_is_not_whole() {
    let rig = person();

    let holds = |swapping| rig.holds(&clip("odd", vec![swapping]));

    assert!(holds(swapped(0, &[0.0], Swaps::Pictures(vec![Some(1)]))));

    for broken in [
        swapped(3, &[0.0], Swaps::Orders(vec![1])),
        swapped(0, &[0.0], Swaps::Pictures(vec![Some(2)])),
        swapped(0, &[], Swaps::Orders(Vec::new())),
        swapped(0, &[1.0, 1.0], Swaps::Orders(vec![1, 2])),
        swapped(0, &[f32::NAN], Swaps::Orders(vec![1])),
        swapped(0, &[0.0, 1.0], Swaps::Orders(vec![1])),
    ] {
        assert!(!holds(broken));
    }
}
