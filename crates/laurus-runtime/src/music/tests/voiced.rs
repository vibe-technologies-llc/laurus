use std::f32::consts::FRAC_1_SQRT_2;

use super::{Hall, read, with_the_band};
use crate::{
    game::Game,
    voices::tests::{Folder, a_wave_of, asked},
};

const FRAMES: usize = 4 * 48_000;
const HIGHEST: f32 = 0.5;
const STEPS_OF_SIXTEEN_BITS: f32 = 40.0;
const SUNG: &str = r#"
laurus = "scene"
version = 1

[entities.song]
music = { tempo = 120.0 }

[entities.song-tune]
parent = "song"
layer = { file = "tune.wav", over = 0.0 }

[entities.song-voice]
parent = "song"
layer = { file = "sung.wav", over = 0.0 }

[entities.song-chorus]
parent = "song"
layer = { file = "chorus.wav", over = 0.0 }
"#;

fn climbs_to(highest: f32, frames: usize) -> Vec<u8> {
    a_wave_of((0..frames).map(|frame| frame as f32 / FRAMES as f32 * highest))
}

fn silent() -> Vec<u8> {
    a_wave_of((0..FRAMES).map(|_| 0.0))
}

fn frames_into_it(heard: f32, highest: f32) -> f32 {
    heard / FRAC_1_SQRT_2 / highest * FRAMES as f32
}

fn hall_with(files: impl IntoIterator<Item = (&'static str, Vec<u8>)>) -> (Folder, Hall) {
    let folder = Folder::holding(files);
    let mut game = with_the_band(Game::default());

    let scene = read(SUNG, &game);

    game.world.insert_resource(asked(None));
    game.begin(&scene).expect("it begins");

    let hall = Hall::within(game, folder.roots());

    (folder, hall)
}

#[test]
fn what_is_sung_in_another_language_goes_on_from_the_same_sample_as_the_piece() {
    let (_folder, mut hall) = hall_with([
        ("tune.wav", silent()),
        ("sung.wav", climbs_to(HIGHEST, FRAMES)),
        ("sung.de.wav", climbs_to(-HIGHEST, FRAMES)),
        ("chorus.wav", silent()),
        ("chorus.de.wav", climbs_to(HIGHEST, FRAMES / 2)),
    ]);

    hall.passes();
    hall.sounds.wait_for_what_is_being_read();

    let as_made = hall.seconds(1.0);
    let before = hall.heard.len();

    hall.sounds.is_heard_in(asked(Some("de")));
    hall.passes();
    hall.sounds.wait_for_what_is_being_read();

    let in_german = hall.seconds(0.5);
    let passed = (hall.heard.len() - before) as f32;
    let went_on = frames_into_it(in_german, -HIGHEST) - frames_into_it(as_made, HIGHEST);

    assert!(as_made > 0.05, "{as_made}");
    assert!(in_german < -0.05, "{in_german}");
    assert!(
        (went_on - passed).abs() < STEPS_OF_SIXTEEN_BITS,
        "{went_on} {passed}"
    );
    assert_eq!(hall.sounds.heard_in_of("sung.wav"), Some("de"));
    assert_eq!(hall.sounds.heard_in_of("chorus.wav"), None);
}
