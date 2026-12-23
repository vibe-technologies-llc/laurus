use std::{collections::BTreeSet, f32::consts::FRAC_PI_2, f64::consts::PI};

use glam::{DVec2, DVec3, Mat3, Mat4, Vec3};
use laurus_asset::{
    Block, Chip, Cutting, Error, InLevels, Library, MOST_CHIPS, MOST_CHIPS_IN_ALL, Made, Model,
    Placing, Uncut, imported,
};
use laurus_core::{BYTES_OF_A_CORNER, Further, Through};

use crate::Scratch;

const WALL: [f32; 3] = [4.0, 2.5, 0.3];
const MOST_SUNK: f64 = 2e-3;

struct Measured {
    cubic_metres: f64,
    left_open: f64,
    square_metres: f64,
}

fn block(size: [f32; 3]) -> Block {
    Block {
        size,
        is_round: false,
        colour: [140, 130, 120],
        top: None,
        glows: 0.0,
    }
}

fn made(scratch: &Scratch, block: &Block) -> Model {
    let path = scratch.write("block.glb", &block.as_glb());

    imported(&path, &library(scratch)).expect("a block").it
}

fn library(scratch: &Scratch) -> Library {
    Library::in_folder(scratch.path("library"))
}

fn chips_of(scratch: &Scratch, model: &Model, pieces: u32, seed: u32) -> Model {
    library(scratch)
        .chips_of(model, Cutting::into(pieces, seed))
        .expect("it is cut")
        .it
}

fn placings_of(model: &Model, chip: usize) -> &[Placing] {
    let before: u32 = model.chips[..chip].iter().map(|chip| chip.placings).sum();

    &model.placings[before as usize..][..model.chips[chip].placings as usize]
}

fn triangles_of(model: &Model, placings: &[Placing]) -> Vec<[DVec3; 3]> {
    placings
        .iter()
        .flat_map(|placing| {
            let mesh = &model.meshes[placing.mesh as usize];
            let [x, y, z] = placing.rows;

            let placed = Mat4::from_cols_array_2d(&[x, y, z, [0.0, 0.0, 0.0, 1.0]]).transpose();
            let turns_over = placed.determinant() < 0.0;

            let places: Vec<DVec3> = mesh
                .corners
                .as_chunks::<BYTES_OF_A_CORNER>()
                .0
                .iter()
                .map(|corner| {
                    placed
                        .transform_point3(Vec3::from(mesh.grid.unpacked(corner).position))
                        .as_dvec3()
                })
                .collect();

            mesh.indices
                .as_chunks::<3>()
                .0
                .iter()
                .map(|corners| {
                    let [a, b, c] = corners.map(|corner| places[corner as usize]);

                    if turns_over { [a, c, b] } else { [a, b, c] }
                })
                .collect::<Vec<_>>()
        })
        .collect()
}

fn measured(triangles: &[[DVec3; 3]]) -> Measured {
    let mut cubic_metres = 0.0;
    let mut faces = DVec3::ZERO;
    let mut square_metres = 0.0;

    for [a, b, c] in triangles {
        let face = (b - a).cross(c - a) / 2.0;

        cubic_metres += a.dot(b.cross(*c)) / 6.0;
        faces += face;
        square_metres += face.length();
    }

    Measured {
        cubic_metres,
        left_open: faces.length() / square_metres,
        square_metres,
    }
}

fn holds_together(whole: &Model, cut: &Model, wide: f64) {
    let whole = measured(&triangles_of(whole, &whole.placings));
    let mut together = 0.0;

    for (number, chip) in cut.chips.iter().enumerate() {
        let one = measured(&triangles_of(cut, placings_of(cut, number)));

        assert!(one.left_open < 1e-3, "chip {number}: {}", one.left_open);
        assert!(
            (one.cubic_metres - f64::from(chip.cubic_metres)).abs() < whole.cubic_metres * 1e-4,
            "chip {number}: {} and {}",
            one.cubic_metres,
            chip.cubic_metres
        );

        together += one.cubic_metres;
    }

    assert!(
        (together - whole.cubic_metres).abs() < whole.square_metres * wide * 1e-3,
        "{together} of {}",
        whole.cubic_metres
    );
}

fn touch_one_another(chips: &[Chip]) {
    for (number, chip) in (0..).zip(chips) {
        assert!(!chip.touches.is_empty(), "{number}");

        for touch in &chip.touches {
            let back = chips[touch.chip as usize]
                .touches
                .iter()
                .find(|back| back.chip == number)
                .expect("what is touched touches back");

            assert!((back.square_metres - touch.square_metres).abs() < 1e-6);
        }
    }
}

#[test]
fn a_wall_is_cut_into_closed_pieces_that_fill_what_it_was() {
    let scratch = Scratch::made();
    let whole = made(&scratch, &block(WALL));

    let cut = chips_of(&scratch, &whole, 24, 7);

    assert_eq!(cut.chips.len(), 24);
    assert_eq!(cut.materials.len(), whole.materials.len() + 1);
    assert!(cut.meshes.iter().all(|mesh| !mesh.hierarchy.is_empty()));

    holds_together(&whole, &cut, 0.01);
    touch_one_another(&cut.chips);
}

#[test]
fn a_round_block_of_two_materials_is_cut_through_both() {
    let scratch = Scratch::made();
    let whole = made(
        &scratch,
        &Block {
            is_round: true,
            top: Some([20, 90, 30]),
            ..block([1.2, 0.9, 1.2])
        },
    );

    let cut = chips_of(&scratch, &whole, 12, 3);
    let worn: BTreeSet<u32> = cut.meshes.iter().map(|mesh| mesh.material).collect();

    let of_the_whole: BTreeSet<u32> = whole.meshes.iter().map(|mesh| mesh.material).collect();

    assert_eq!(of_the_whole.len(), 2);
    assert!(worn.is_superset(&of_the_whole));
    assert_eq!(worn.last(), Some(&(cut.materials.len() as u32 - 1)));

    holds_together(&whole, &cut, 0.01);
    touch_one_another(&cut.chips);
}

#[test]
fn what_is_hollow_stays_hollow_in_pieces() {
    let scratch = Scratch::made();
    let mut whole = made(&scratch, &block([1.0, 1.0, 1.0]));

    let turned_inside_out = Placing {
        rows: [
            [-0.8, 0.0, 0.0, 0.0],
            [0.0, 0.8, 0.0, 0.0],
            [0.0, 0.0, 0.8, 0.0],
        ],
        ..whole.placings[0]
    };

    whole.placings.push(turned_inside_out);

    let inside = whole.placings.len() - 1;
    let of_the_inside = whole.placings[inside].mesh as usize;
    let mut mesh = whole.meshes[of_the_inside].clone();

    for corners in mesh.indices.as_chunks_mut::<3>().0 {
        corners.swap(1, 2);
    }

    whole.placings[inside].mesh = whole.meshes.len() as u32;
    whole.meshes.push(mesh);

    let cut = chips_of(&scratch, &whole, 16, 1);
    let chips: f32 = cut.chips.iter().map(|chip| chip.cubic_metres).sum();

    assert!((chips - (1.0 - 0.8_f32.powi(3))).abs() < 0.02, "{chips}");

    holds_together(&whole, &cut, 0.01);
}

#[test]
fn a_wall_set_down_turned_over_is_cut_as_one_that_is_not() {
    let scratch = Scratch::made();
    let mut whole = made(&scratch, &block(WALL));

    whole.placings[0].rows = [
        [-2.0, 0.0, 0.0, 30.0],
        [0.0, 2.0, 0.0, 4.0],
        [0.0, 0.0, 2.0, -9.0],
    ];

    let cut = chips_of(&scratch, &whole, 10, 5);

    holds_together(&whole, &cut, 0.02);

    for chip in &cut.chips {
        assert!((chip.middle[0] - 30.0).abs() < 4.0);
    }
}

#[test]
fn the_same_cutting_gives_the_same_pieces_and_another_seed_others() {
    let scratch = Scratch::made();
    let whole = made(&scratch, &block(WALL));
    let cutting = Cutting::into(16, 9);

    let first = library(&scratch).chips_of(&whole, cutting).expect("cut");
    let again = library(&scratch).chips_of(&whole, cutting).expect("cut");
    let elsewhere = Library::in_folder(scratch.path("another"))
        .chips_of(&whole, cutting)
        .expect("cut");
    let other = chips_of(&scratch, &whole, 16, 10);

    assert_eq!((first.made, again.made), (Made::JustNow, Made::Before));
    assert_eq!(first.it, again.it);
    assert_eq!(first.it, elsewhere.it);
    assert_ne!(first.it.chips, other.chips);
}

fn sunk_into(one: &[DVec2], other: &[DVec2]) -> f64 {
    let reach = |of: &[DVec2], way: DVec2| {
        of.iter().fold(
            (f64::INFINITY, f64::NEG_INFINITY),
            |(least, most), corner| (least.min(corner.dot(way)), most.max(corner.dot(way))),
        )
    };

    (0..1800)
        .map(|step| DVec2::from_angle(f64::from(step) * PI / 1800.0))
        .map(|way| {
            let ((least, most), (from, to)) = (reach(one, way), reach(other, way));

            (most - from).min(to - least)
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
fn what_is_looked_through_is_cut_from_front_to_back_with_no_piece_before_another() {
    let scratch = Scratch::made();
    let round = Block {
        is_round: true,
        ..block([1.2, 0.9, 1.2])
    };

    for (whole, turned) in [
        (block([1.0; 3]), Mat3::IDENTITY),
        (block(WALL), Mat3::from_rotation_y(FRAC_PI_2)),
        (
            round,
            Mat3::from_rotation_x(0.4) * Mat3::from_rotation_y(0.7),
        ),
    ] {
        let whole = made(&scratch, &whole);
        let through = Through::along(turned.transpose() * Vec3::Z).expect("a way");
        let cutting = Cutting::into(16, 9).seen_through(Some(through));

        let first = library(&scratch).chips_of(&whole, cutting).expect("cut");
        let again = library(&scratch).chips_of(&whole, cutting).expect("cut");
        let in_depth = chips_of(&scratch, &whole, 16, 9);
        let cut = first.it;

        assert_eq!((first.made, again.made), (Made::JustNow, Made::Before));
        assert_eq!(cut, again.it);
        assert_ne!(cut.chips, in_depth.chips);
        assert_eq!(cut.chips.len(), 16);

        holds_together(&whole, &cut, 0.01);
        touch_one_another(&cut.chips);

        let way = through.way();
        let right = way.any_orthonormal_vector();

        let up = way.cross(right);

        let seen: Vec<Vec<DVec2>> = (0..cut.chips.len())
            .map(|chip| {
                let middle = Vec3::from(cut.chips[chip].middle).as_dvec3();

                triangles_of(&cut, placings_of(&cut, chip))
                    .into_iter()
                    .flatten()
                    .map(|corner| corner + middle)
                    .map(|corner| DVec2::new(corner.dot(right), corner.dot(up)))
                    .collect()
            })
            .collect();

        for (number, one) in seen.iter().enumerate() {
            for other in &seen[number + 1..] {
                let sunk = sunk_into(one, other);

                assert!(sunk < MOST_SUNK, "{sunk}");
            }
        }
    }
}

fn fills_what_it_is_of(cut: &Model, number: usize) {
    let of_one = |number: usize| measured(&triangles_of(cut, placings_of(cut, number)));

    let one = of_one(number);
    let [least, most] = cut.chips[number].reach.map(Vec3::from);
    let mut together = 0.0;

    for piece in cut.chips.pieces_of(number) {
        let chip = &cut.chips[piece];
        let measured = of_one(piece);
        let [from, to] = chip.reach.map(Vec3::from);

        assert!(measured.left_open < 2e-3, "{piece}: {}", measured.left_open);
        assert!(from.cmpge(least - 1e-4).all() && to.cmple(most + 1e-4).all());
        assert!(chip.touches.is_empty());

        together += f64::from(chip.cubic_metres);
    }

    assert!(
        (together / f64::from(cut.chips[number].cubic_metres) - 1.0).abs() < 1e-4,
        "{number}: {together} of {}",
        one.cubic_metres
    );
}

#[test]
fn pieces_cut_further_fill_the_piece_they_are_of_and_leave_the_first_cut_as_it_was() {
    let scratch = Scratch::made();
    let ball = Block {
        is_round: true,
        ..block([1.2, 0.9, 1.2])
    };
    let through = Through::along(Vec3::new(0.3, 0.1, 0.8));

    for (whole, through) in [
        (block(WALL), None),
        (ball, None),
        (block([1.0; 3]), through),
    ] {
        let whole = made(&scratch, &whole);
        let once = Cutting::into(12, 4).seen_through(through);
        let twice = once.breaking_further(Further::of(2, 4));

        let [once, twice] = [once, twice].map(|cutting| {
            library(&scratch)
                .chips_of(&whole, cutting)
                .expect("it is cut")
                .it
        });
        let again = Library::in_folder(scratch.path("another"))
            .chips_of(
                &whole,
                Cutting::into(12, 4)
                    .seen_through(through)
                    .breaking_further(Further::of(2, 4)),
            )
            .expect("it is cut")
            .it;

        assert!(twice == again);
        assert_eq!(twice.chips.of_the_whole().len(), once.chips.len());

        for (number, chip) in once.chips.iter().enumerate() {
            let further = &twice.chips[number];

            assert_eq!(further.breaks_into, 4);
            assert_eq!(
                Chip {
                    breaks_into: 0,
                    ..further.clone()
                },
                *chip
            );
            assert_eq!(
                triangles_of(&once, placings_of(&once, number)),
                triangles_of(&twice, placings_of(&twice, number))
            );
        }

        for number in 0..twice.chips.len() {
            if twice.chips[number].breaks_into > 0 {
                fills_what_it_is_of(&twice, number);
            }
        }

        assert!(twice.chips.len() > 12 * (1 + 4 + 12));
        assert!(twice.chips.last().is_some_and(|last| last.breaks_into == 0));
    }
}

#[test]
fn no_more_levels_are_cut_than_there_is_room_for() {
    let scratch = Scratch::made();
    let whole = made(&scratch, &block(WALL));

    let cutting = Cutting::into(MOST_CHIPS as u32, 4).breaking_further(Further::of(2, 8));
    let cut = library(&scratch)
        .chips_of(&whole, cutting)
        .expect("it is cut")
        .it;

    assert_eq!(cutting.times_there_is_room_for(), 1);
    assert!(cut.chips.len() <= MOST_CHIPS_IN_ALL);
    assert!(cut.chips.of_the_whole().len() > MOST_CHIPS / 2);
    assert!(cut.chips[0].breaks_into > 1);
}

#[test]
fn what_is_not_closed_is_not_cut() {
    let scratch = Scratch::made();
    let mut whole = made(&scratch, &block(WALL));

    let mesh = &mut whole.meshes[0];

    mesh.indices.truncate(mesh.indices.len() - 3);

    let refused = library(&scratch).chips_of(&whole, Cutting::into(8, 1));

    assert!(matches!(
        refused,
        Err(Error::Uncut(Uncut::NotClosed { open_edges: 3 }))
    ));
}

#[test]
fn the_whole_and_its_pieces_stand_in_one_model() {
    let scratch = Scratch::made();
    let whole = made(&scratch, &block(WALL));

    let cut = chips_of(&scratch, &whole, 6, 2);

    let both = whole.clone().beside_its_chips(cut.clone());
    let of_each: Vec<Option<u32>> = both.chip_of_each_placing().collect();

    assert_eq!(both.placed_whole(), whole.placings.len());
    assert_eq!(of_each[0], None);
    assert_eq!(of_each.last(), Some(&Some(5)));
    assert_eq!(
        Model::unpacked(&both.packed()).expect("a whole model"),
        both
    );
    assert_eq!(
        triangles_of(&both, &both.placings[whole.placings.len()..]),
        triangles_of(&cut, &cut.placings)
    );
}
