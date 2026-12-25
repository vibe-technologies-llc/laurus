mod costs;
mod drafted;
mod puppet;

use std::{f32::consts::PI, sync::Arc, time::Duration};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf};
use glam::{DVec3, Mat3, Vec3};
use laurus_asset::{Clip, Joint, PictureOfAPiece, Piece, Rig, Skin, Swapping, Swaps};
use laurus_scene::{Figure, Model, Place, Scene, Standing};
use laurus_script::{Faults, Script, Scripts};

use super::{CutOut, METRES_A_LEVEL_AMONG_TILES};
use crate::{
    game::Game,
    motion::{Motion, Over, Posture, Rigs},
    sprites::METRES_A_LAYER,
};

const FILE: &str = "person.figure";
const STRAIGHT: [[f32; 4]; 3] = [
    [1.0, 0.0, 0.0, 0.0],
    [0.0, 1.0, 0.0, 0.0],
    [0.0, 0.0, 1.0, 0.0],
];
const GONE: [[f32; 4]; 3] = [[0.0; 4]; 3];
const LAYER: f32 = METRES_A_LAYER as f32;

pub fn person() -> Arc<Rig> {
    let piece = |name: &str, order: i32, first: u32| Piece {
        name: name.to_owned(),
        joint: 0,
        order,
        pictures: [("itself", first), ("open", first + 1)]
            .map(|(name, first)| PictureOfAPiece {
                name: name.to_owned(),
                first,
                rows: 1,
            })
            .to_vec(),
    };

    Arc::new(Rig {
        joints: vec![Joint {
            name: "hips".to_owned(),
            under: None,
            rows: STRAIGHT,
        }],
        skins: vec![Skin {
            joints: vec![0; 4],
            into_the_joints: vec![STRAIGHT; 4],
        }],
        clips: vec![
            Clip {
                swappings: vec![
                    Swapping {
                        piece: 1,
                        seconds: vec![0.0],
                        swaps: Swaps::Orders(vec![-5]),
                    },
                    Swapping {
                        piece: 1,
                        seconds: vec![0.0],
                        swaps: Swaps::Pictures(vec![Some(1)]),
                    },
                ],
                ..Clip::at_rest("waves", 1.0)
            },
            Clip {
                swappings: vec![Swapping {
                    piece: 0,
                    seconds: vec![0.0, 0.5],
                    swaps: Swaps::Pictures(vec![Some(0), Some(1)]),
                }],
                ..Clip::at_rest("turns", 1.0)
            },
        ],
        pieces: vec![piece("body", 0, 0), piece("hand", 1, 2)],
        ..Rig::default()
    })
}

fn standing(turned: Mat3) -> Standing {
    Standing {
        at: DVec3::new(3.0, 4.0, 0.5),
        turned,
    }
}

fn depth_of(rows: &[[[f32; 4]; 3]], row: usize) -> f32 {
    rows[row][2][3]
}

fn near(one: f32, other: f32) -> bool {
    (one - other).abs() < 1e-6
}

#[test]
fn a_model_of_no_pieces_is_laid_out_as_it_always_was() {
    let plain = CutOut::default().laid(&Rig::default(), None, &standing(Mat3::IDENTITY));

    assert!(plain.is_none());
}

#[test]
fn a_figure_spreads_its_pieces_within_its_layer_whatever_its_size() {
    let rig = person();
    let part = Figure {
        layer: -2,
        ..Figure::default()
    };
    let cut_out = CutOut {
        part: Some(&part),
        among: None,
        is_flat: true,
        slab: None,
    };

    for size in [1.0, 4.0] {
        let laid = cut_out
            .laid(
                &rig,
                None,
                &standing(Mat3::from_diagonal(Vec3::splat(size))),
            )
            .expect("a figure");

        assert!(near(depth_of(&laid.rows, 0) * size, LAYER / 3.0));
        assert!(near(depth_of(&laid.rows, 2) * size, LAYER * 2.0 / 3.0));
        assert_eq!([laid.rows[1], laid.rows[3]], [GONE; 2]);
        assert!((laid.moved - DVec3::Z * (-2.0 * METRES_A_LAYER)).length() < 1e-9);
    }
}

#[test]
fn a_figure_turned_round_is_seen_from_behind_with_its_light_and_its_order_as_they_were() {
    let rig = person();
    let cut_out = CutOut {
        is_flat: true,
        ..CutOut::default()
    };
    let turned = standing(Mat3::from_rotation_y(PI));

    let rows = cut_out.laid(&rig, None, &turned).expect("a figure").rows;
    let depth_in_the_world = |row| (turned.turned * Vec3::Z).z * depth_of(&rows, row);
    let across = turned.turned * Vec3::X;
    let toward_the_eye = turned.turned * Vec3::new(0.0, 0.0, rows[0][2][2]);

    assert!((across - Vec3::NEG_X).length() < 1e-6);
    assert!((toward_the_eye - Vec3::Z).length() < 1e-6);
    assert!(near(depth_in_the_world(0), LAYER / 3.0));
    assert!(near(depth_in_the_world(2), LAYER * 2.0 / 3.0));
}

#[test]
fn a_figure_among_tiles_stands_where_their_rows_put_it() {
    let rig = person();
    let part = Figure {
        layer: 7,
        ..Figure::default()
    };
    let cut_out = CutOut {
        part: Some(&part),
        among: Some(0.25),
        is_flat: true,
        slab: None,
    };

    let laid = cut_out
        .laid(&rig, None, &standing(Mat3::IDENTITY))
        .expect("a figure");

    assert!((laid.moved - DVec3::Z * -0.25).length() < 1e-9);
    assert!((0..4).all(|row| depth_of(&laid.rows, row).abs() <= METRES_A_LEVEL_AMONG_TILES));
}

#[test]
fn what_is_shown_by_hand_stands_over_what_the_figure_shows_by_itself() {
    let rig = person();
    let posture = Posture::of(FILE, &rig);

    let shown = |shows: &str| {
        let part = Figure {
            shows: shows.to_owned(),
            ..Figure::default()
        };
        let cut_out = CutOut {
            part: Some(&part),
            ..CutOut::default()
        };

        cut_out
            .laid(&rig, Some(&posture), &standing(Mat3::IDENTITY))
            .expect("a figure")
            .rows
            .iter()
            .map(|rows| *rows != GONE)
            .collect::<Vec<_>>()
    };

    assert_eq!(shown(""), [true, false, true, false]);
    assert_eq!(shown("hand: open"), [true, false, false, true]);
    assert_eq!(
        shown("hand: nothing\nbody: open"),
        [false, true, false, false]
    );
    assert_eq!(shown("hand: fist\ntail: open"), [true, false, true, false]);
}

fn played(clip: &str) -> (Game, Entity) {
    let mut game = Game::default();

    game.world.resource_mut::<Rigs>().keep(FILE, &mut person());
    game.begin(&Scene::default()).expect("it begins");

    let figure = game
        .world
        .spawn((
            Model {
                file: FILE.to_owned(),
                ..Model::default()
            },
            Place::default(),
            Standing::default(),
            Motion {
                clip: clip.to_owned(),
                blends_over: 0.0,
                ..Motion::default()
            },
        ))
        .id();

    (game, figure)
}

fn pictures(game: &Game, figure: Entity) -> Vec<Option<u32>> {
    game.world
        .get::<Posture>(figure)
        .expect("a posture")
        .worn()
        .iter()
        .map(|worn| worn.picture)
        .collect()
}

#[test]
fn a_picture_is_swapped_at_the_same_moment_at_any_frame_rate() {
    for frames_a_second in [30, 60, 144, 240] {
        let (mut game, figure) = played("turns");
        let a_frame = Duration::from_secs(1) / frames_a_second;
        let frames = frames_a_second * 9 / 10;

        let first_seen = (1..=frames)
            .find(|_| {
                game.advance(a_frame);

                pictures(&game, figure)[0] == Some(1)
            })
            .expect("it turns");
        let at = f64::from(first_seen) / f64::from(frames_a_second);

        assert!(
            (0.5 - 1e-6..0.5 + 2.0 / f64::from(frames_a_second)).contains(&at),
            "{frames_a_second} {at}"
        );
    }
}

#[test]
fn a_layer_laid_over_swaps_what_it_says_and_leaves_the_rest() {
    let (mut game, figure) = played("waves");

    game.world.spawn((
        Over::default(),
        Motion {
            clip: "turns".to_owned(),
            blends_over: 0.0,
            ..Motion::default()
        },
        ChildOf(figure),
    ));

    for _ in 0..7 {
        game.advance(Duration::from_millis(100));
    }

    assert_eq!(pictures(&game, figure), [Some(1), Some(1)]);
}

#[test]
fn a_script_shows_a_piece_by_hand_and_gives_it_back() {
    const SHOWS: &str = r#"
fn begins() {
    if piece_shows(me, "tail") != () { throw "a piece there is not"; }
    if piece_shows(me, "hand") != "itself" && piece_shows(me, "hand") != "open" { throw "nothing"; }

    show_piece(me, "hand", "nothing");

    if piece_shows(me, "hand") != "nothing" { throw "it is not hidden"; }

    show_piece(me, "hand", "itself");
    show_piece(me, "body", "open");

    if me.figure.shows != "hand: itself\nbody: open" { throw me.figure.shows; }

    show_piece(me, "body", "");

    for wrong in [["tail", "open"], ["hand", "fist"]] {
        let is_refused = false;

        try { show_piece(me, wrong[0], wrong[1]); } catch { is_refused = true; }

        if !is_refused { throw wrong; }
    }
}
"#;

    let (mut game, figure) = played("waves");

    game.world
        .resource_mut::<Scripts>()
        .read("shows.rhai", SHOWS)
        .expect("a script");
    game.world.entity_mut(figure).insert(Script {
        file: "shows.rhai".to_owned(),
        ..Script::default()
    });

    for _ in 0..3 {
        game.advance(Duration::from_millis(100));
    }

    let faults = &game.world.resource::<Faults>().0;
    let part = game.world.get::<Figure>(figure).expect("a figure");

    assert!(faults.is_empty(), "{faults:?}");
    assert_eq!(part.shows, "hand: itself");
}
