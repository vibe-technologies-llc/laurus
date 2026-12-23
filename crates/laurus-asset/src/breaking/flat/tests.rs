use glam::Vec2;

use super::{Cutout, FlatChip};
use crate::breaking::{Cutting, Uncut};

const SQUARE: [[f32; 2]; 4] = [[-1.0, -0.5], [1.0, -0.5], [1.0, 0.5], [-1.0, 0.5]];
const NEAR: f32 = 1e-3;

fn cutting() -> Cutting {
    Cutting::into(12, 5)
}

fn square_metres_drawn(chip: &FlatChip) -> f32 {
    chip.triangles
        .iter()
        .map(|triangle| {
            let [a, b, c] = triangle.map(|corner| Vec2::from(chip.corners[corner as usize]));

            (b - a).perp_dot(c - a) / 2.0
        })
        .sum()
}

fn holds(chip: &FlatChip, at: Vec2) -> bool {
    let at = at - Vec2::from(chip.middle);

    chip.triangles.iter().any(|triangle| {
        let corners = triangle.map(|corner| Vec2::from(chip.corners[corner as usize]));

        (0..3).all(|side| {
            let [from, to] = [corners[side], corners[(side + 1) % 3]];

            (to - from).perp_dot(at - from) > 0.0
        })
    })
}

fn all(of: &[FlatChip], what: impl Fn(&FlatChip) -> f32) -> f32 {
    of.iter().map(what).sum()
}

fn is_in_a_ring([right, up]: [f32; 2]) -> bool {
    let away = Vec2::new(right - 0.5, up - 0.5).length();

    (0.25..0.5).contains(&away)
}

#[test]
fn a_flat_outline_is_cut_into_pieces_that_fill_it_and_do_not_lie_over_one_another() {
    let pieces = Cutout::outlined(&SQUARE, &[[0, 1, 2], [0, 2, 3]])
        .in_pieces(cutting())
        .expect("pieces");

    assert_eq!(pieces.len(), 12);
    assert!((all(&pieces, |chip| chip.square_metres) - 2.0).abs() < NEAR);
    assert!((all(&pieces, square_metres_drawn) - 2.0).abs() < NEAR);

    for right in 0..40_u8 {
        for up in 0..20_u8 {
            let at =
                Vec2::new(f32::from(right), f32::from(up)) * 0.0499 + Vec2::new(-0.991, -0.491);
            let holding = pieces.iter().filter(|chip| holds(chip, at)).count();

            assert!(holding <= 1, "{at} lies in {holding} pieces");
        }
    }
}

#[test]
fn an_outline_wound_the_other_way_is_cut_into_the_same_pieces() {
    let cut = |triangles: &[[u32; 3]]| Cutout::outlined(&SQUARE, triangles).in_pieces(cutting());

    let one = cut(&[[0, 1, 2], [0, 2, 3]]).expect("pieces");
    let other = cut(&[[0, 2, 1], [0, 3, 2]]).expect("pieces");

    assert_eq!(one.len(), other.len());
    assert!(
        one.iter()
            .zip(&other)
            .all(|(one, other)| (one.square_metres - other.square_metres).abs() < NEAR)
    );
    assert!(all(&other, square_metres_drawn) > 1.9);
}

#[test]
fn pieces_of_a_picture_are_as_large_as_what_is_seen_of_it() {
    let reach = [[0.0, 0.0], [2.0, 2.0]];
    let pieces = Cutout::pictured(reach, is_in_a_ring)
        .in_pieces(cutting())
        .expect("pieces");
    let seen = std::f32::consts::PI * (1.0 - 0.25);
    let square_metres = all(&pieces, |chip| chip.square_metres);

    assert!((square_metres - seen).abs() < 0.02, "{square_metres}");
    assert!(all(&pieces, square_metres_drawn) > seen);

    for chip in &pieces {
        let shown: f32 = chip.square_metres;

        assert!(shown > 0.0 && shown <= square_metres_drawn(chip) + NEAR);
        assert!(
            !chip.borders.is_empty(),
            "each touches what lies beside it in a ring"
        );
    }
}

#[test]
fn pieces_with_nothing_seen_between_them_do_not_touch() {
    let is_beside_a_gap = |[right, _]: [f32; 2]| !(0.4..0.6).contains(&right);
    let pieces = Cutout::pictured([[0.0; 2], [1.0; 2]], is_beside_a_gap)
        .in_pieces(cutting())
        .expect("pieces");
    let is_left = |chip: &FlatChip| {
        let reach = chip.outline.iter().map(|at| at[0] + chip.middle[0]);

        (
            reach.clone().fold(f32::INFINITY, f32::min) < 0.5,
            reach.fold(f32::NEG_INFINITY, f32::max) > 0.5,
        )
    };

    let across: Vec<bool> = pieces
        .iter()
        .map(|chip| is_left(chip) == (true, true))
        .collect();

    for (number, chip) in pieces
        .iter()
        .enumerate()
        .filter(|(number, _)| !across[*number])
    {
        for border in chip
            .borders
            .iter()
            .filter(|border| !across[border.chip as usize])
        {
            assert_eq!(
                is_left(chip),
                is_left(&pieces[border.chip as usize]),
                "{number} touches {} through the gap",
                border.chip
            );
        }
    }
}

#[test]
fn a_picture_that_is_seen_all_over_is_cut_as_its_outline_is() {
    let reach = [[-1.0, -0.5], [1.0, 0.5]];
    let pictured = Cutout::pictured(reach, |_| true).in_pieces(cutting());

    assert_eq!(
        pictured,
        Cutout::outlined(&SQUARE, &[[0, 1, 2], [0, 2, 3]]).in_pieces(cutting())
    );
}

#[test]
fn the_same_cutting_gives_the_same_flat_pieces_and_another_seed_others() {
    let cut = |seed| {
        Cutout::pictured([[0.0; 2], [1.0; 2]], is_in_a_ring)
            .in_pieces(Cutting::into(9, seed))
            .expect("pieces")
    };

    assert_eq!(cut(1), cut(1));
    assert_ne!(cut(1), cut(2));
}

#[test]
fn a_piece_as_deep_as_it_is_said_to_be_weighs_and_touches_by_that() {
    let pieces = Cutout::outlined(&SQUARE, &[[0, 1, 2], [0, 2, 3]])
        .in_pieces(cutting())
        .expect("pieces");

    let shallow = pieces[0].as_deep_as(0.5);
    let deep = pieces[0].as_deep_as(1.0);

    assert_eq!(shallow.cubic_metres * 2.0, deep.cubic_metres);
    assert_eq!(
        shallow.touches[0].square_metres * 2.0,
        deep.touches[0].square_metres
    );
    assert_eq!(deep.reach[1][2], 0.5);
}

#[test]
fn what_has_nothing_to_it_or_is_past_all_measure_is_not_cut() {
    let nothing_seen = Cutout::pictured([[0.0; 2], [1.0; 2]], |_| false);
    let without_height = Cutout::outlined(&[[0.0; 2], [1.0, 0.0], [2.0, 0.0]], &[[0, 1, 2]]);
    let too_large = Cutout::pictured([[0.0; 2], [1e9; 2]], |_| true);
    let not_a_number = Cutout::pictured([[0.0; 2], [f32::NAN; 2]], |_| true);
    let names_no_corner = Cutout::outlined(&SQUARE, &[[0, 1, 9]]);

    assert_eq!(nothing_seen.in_pieces(cutting()), Err(Uncut::HasNoInside));
    assert_eq!(without_height.in_pieces(cutting()), Err(Uncut::HasNoInside));
    assert!(matches!(
        too_large.in_pieces(cutting()),
        Err(Uncut::TooLarge { .. })
    ));
    assert!(not_a_number.in_pieces(cutting()).is_err());
    assert_eq!(
        names_no_corner.in_pieces(cutting()),
        Err(Uncut::HasNoInside)
    );
}
