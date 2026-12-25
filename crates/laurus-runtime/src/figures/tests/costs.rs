use std::{
    f32::consts::TAU,
    hint::black_box,
    sync::Arc,
    time::{Duration, Instant},
};

use bevy_ecs::entity::Entity;
use glam::{Mat3, Quat};
use laurus_asset::{
    Between, Clip, Joint, Keys, PictureOfAPiece, Piece, Rig, Skin, Swapping, Swaps, Track,
};
use laurus_scene::{Model, Place, Scene, Standing};

use super::{FILE, STRAIGHT, standing};
use crate::{
    figures::CutOut,
    game::Game,
    motion::{Motion, Posture, Rigs},
};

const PIECES: u32 = 15;
const KEYS: usize = 9;
const FRAMES: u32 = 600;
const A_FRAME: Duration = Duration::from_micros(16_667);

fn limbs() -> Rig {
    let joints = (0..PIECES).map(|joint| Joint {
        name: format!("joint {joint}"),
        under: joint.checked_sub(1).map(|above| above / 2),
        rows: STRAIGHT,
    });
    let seconds: Vec<f32> = (0..KEYS).map(|key| key as f32 / 8.0).collect();
    let tracks = (0..PIECES).map(|joint| Track {
        joint,
        between: Between::Straight,
        seconds: seconds.clone(),
        keys: Keys::Turns(
            seconds
                .iter()
                .map(|at| Quat::from_rotation_z((at * TAU).sin() * 0.5).to_array())
                .collect(),
        ),
    });

    Rig {
        joints: joints.collect(),
        skins: vec![Skin {
            joints: (0..PIECES).collect(),
            into_the_joints: vec![STRAIGHT; PIECES as usize],
        }],
        clips: vec![Clip {
            tracks: tracks.collect(),
            ..Clip::at_rest("walks", 1.0)
        }],
        ..Rig::default()
    }
}

fn cut_out() -> Rig {
    let limbs = limbs();
    let pieces = (0..PIECES).map(|piece| Piece {
        name: format!("piece {piece}"),
        joint: piece,
        order: piece.cast_signed(),
        pictures: vec![PictureOfAPiece {
            name: "itself".to_owned(),
            first: piece,
            rows: 1,
        }],
    });
    let swappings = (0..2).map(|piece| Swapping {
        piece,
        seconds: vec![0.0, 0.5],
        swaps: Swaps::Orders(vec![0, 20]),
    });

    Rig {
        pieces: pieces.collect(),
        clips: vec![Clip {
            swappings: swappings.collect(),
            ..limbs.clips[0].clone()
        }],
        ..limbs
    }
}

fn many(rig: Rig, count: usize) -> (Game, Vec<Entity>) {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep(FILE, &mut Arc::new(rig));
    game.begin(&Scene::default()).expect("it begins");

    let figures = (0..count)
        .map(|_| {
            game.world
                .spawn((
                    Model {
                        file: FILE.to_owned(),
                        ..Model::default()
                    },
                    Place::default(),
                    Standing::default(),
                    Motion {
                        clip: "walks".to_owned(),
                        ..Motion::default()
                    },
                ))
                .id()
        })
        .collect();

    game.advance(A_FRAME);
    (game, figures)
}

fn microseconds_a_frame(rig: &Rig, count: usize) -> [f64; 2] {
    let (mut game, figures) = many(rig.clone(), count);
    let cut_out = CutOut {
        is_flat: true,
        ..CutOut::default()
    };
    let stands = standing(Mat3::IDENTITY);
    let mut moving = Duration::ZERO;
    let mut laying = Duration::ZERO;

    for _ in 0..FRAMES {
        let began = Instant::now();

        game.advance(A_FRAME);
        moving += began.elapsed();

        let began = Instant::now();

        for figure in &figures {
            let posture = game.world.get::<Posture>(*figure);

            black_box(cut_out.laid(rig, posture, &stands));
        }

        laying += began.elapsed();
    }

    [moving, laying].map(|spent| spent.as_secs_f64() * 1e6 / f64::from(FRAMES))
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_figure_of_fifteen_pieces_and_a_hundred_of_them_cost_a_frame() {
    let [alone, _] = microseconds_a_frame(&limbs(), 0);

    for count in [1, 100] {
        for (what, rig) in [("models", limbs()), ("figures", cut_out())] {
            let [moving, laying] = microseconds_a_frame(&rig, count);

            println!(
                "{count} {what}: moved in {:.1} us, laid out in {laying:.1} us",
                moving - alone
            );
        }
    }
}
