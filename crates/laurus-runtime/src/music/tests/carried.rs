use std::{path::Path, sync::Arc};

use laurus_audio::{Clip, Piece};
use laurus_scene::Place;

use super::{
    A_TWENTIETH, FIGHT, FRAMES_OF_A_TWENTIETH, HIGH, Hall, LOW, RATE, SECONDS_OF_A_PIECE,
    TWO_PIECES, come_back, entity, is_near, kept, read, saved, steady, with_the_band,
};
use crate::{
    game::Game,
    music::{HeardOfMusic, Layer, Music, Playing, meter_changes},
    prefabs::PrefabFiles,
    roots::Roots,
    sound::Sounds,
    stage::begun_or_come_back,
    watch::Watcher,
};

const A_THEME: &str = r#"
laurus = "scene"
version = 1

[entities.theme]
music = { tempo = 120.0, carries = true, stinger = "fight.wav" }
script.file = "band.rhai"

[entities.theme-climbs]
parent = "theme"
layer = { file = "climbs.wav", over = 0.0 }

[entities.theme-high]
parent = "theme"
layer = { file = "high.wav", over = 0.0, decibels = 6.0 }
follows = { variable = "danger" }

[entities.threat]
place.at = [0.0, 0.0, 0.0]
"#;
const A_SILENT_SCENE: &str = "laurus = \"scene\"\nversion = 1\n";
const A_SCENE_WITH_NAMES_TAKEN: &str = r#"
laurus = "scene"
version = 1

[entities.theme]
place.at = [1.0, 2.0, 3.0]
"#;
const SECONDS_IT_OPENS_FOR: f64 = 1.3;
pub const A_STEP_OF_THE_CLIMB: f32 = 0.5 / (RATE as usize * SECONDS_OF_A_PIECE) as f32;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Into {
    AnotherStage,
    TheSameStage,
}

pub fn climbs() -> Piece {
    let frames = RATE as usize * SECONDS_OF_A_PIECE;
    let samples = (0..frames).flat_map(|frame| [frame as f32 * A_STEP_OF_THE_CLIMB; 2]);

    Piece::Clip(Arc::new(
        Clip::of(RATE, 2, samples.collect()).expect("a clip"),
    ))
}

fn nowhere() -> Roots {
    Roots::of(Path::new("nowhere/scene.toml"), None, Path::new(""))
}

fn begun_after(before: &Game, scene: &str) -> Game {
    let mut game = with_the_band(Game::default());
    let files = PrefabFiles::within(nowhere());

    let scene = read(scene, &game);
    let began = files.to_play(&scene, game.registry()).expect("a scene");

    game.world.insert_resource(files.clone());
    game.has_the_music_of(before);
    begun_or_come_back(&mut game, &began, files, None).expect("it begins");
    game
}

impl Hall {
    fn with_the_climb(scene: &str) -> Self {
        let mut hall = Self::of(scene);

        hall.sounds.lends("climbs.wav", &climbs());
        hall
    }

    fn nobody_listens(&mut self, seconds: f64) {
        for _ in 0..(seconds / A_TWENTIETH.as_secs_f64()).round() as usize {
            let mut samples = vec![0.0; FRAMES_OF_A_TWENTIETH * 2];

            self.mixer.fill(&mut samples);
            self.heard.extend(samples.iter().step_by(2));
        }
    }

    fn goes_to(&mut self, scene: &str, into: Into) {
        let game = begun_after(&self.game, scene);

        self.game = game;

        if into == Into::TheSameStage {
            self.music
                .is_of_another_scene(&self.game.world, Some(&mut self.desk));

            return;
        }

        let goes_on = self.music.lets_go_of_what_leads();

        self.nobody_listens(SECONDS_IT_OPENS_FOR);
        self.music = Playing::default();
        self.music.goes_on_from(goes_on);
        self.sounds = Sounds::within(nowhere(), &Watcher::within(nowhere()));
        self.sounds.lends("climbs.wav", &climbs());

        for (file, level) in [("low.wav", LOW), ("high.wav", HIGH), ("fight.wav", FIGHT)] {
            self.sounds.lends(file, &steady(level));
        }
    }
}

fn furthest_from_a_steady_climb(heard: &[f32]) -> f32 {
    heard
        .windows(2)
        .map(|pair| pair[1] - pair[0] - A_STEP_OF_THE_CLIMB)
        .filter(|off| *off > -0.4)
        .map(f32::abs)
        .fold(0.0, f32::max)
}

#[test]
fn music_that_carries_plays_on_into_the_next_scene_and_misses_no_sample_however_long_it_opens() {
    for into in [Into::AnotherStage, Into::TheSameStage] {
        let mut hall = Hall::with_the_climb(A_THEME);

        hall.seconds(1.0);

        let already_heard = hall.heard.len();

        hall.goes_to(A_SILENT_SCENE, into);
        hall.seconds(1.0);

        let opened_for = if into == Into::AnotherStage {
            SECONDS_IT_OPENS_FOR
        } else {
            0.0
        };
        let off = furthest_from_a_steady_climb(&hall.heard[already_heard - 1000..]);
        let theme = hall.music_of("theme");
        let gone_by = 2.0 + opened_for;

        assert!(off < 1e-3, "{into:?}: {off}");
        assert!(theme.plays, "{into:?}");
        assert!(
            (theme.seconds - gone_by).abs() < 0.11,
            "{into:?}: {}",
            theme.seconds
        );
    }
}

#[test]
fn music_that_is_carried_keeps_its_changes_of_tempo() {
    let theme = format!(
        "{A_THEME}\n[entities.theme-waltz]\nparent = \"theme\"\n\
         meter = {{ bar = 2, tempo = 90.0, beats = 3 }}\n"
    );

    let mut hall = Hall::with_the_climb(&theme);

    hall.seconds(1.0);
    hall.goes_to(A_SILENT_SCENE, Into::AnotherStage);
    hall.seconds(0.5);

    let changes = meter_changes(&hall.game.world, entity(&hall.game, "theme"));

    assert_eq!(
        changes
            .iter()
            .map(|change| (change.bar, change.tempo, change.beats))
            .collect::<Vec<_>>(),
        [(2, 90.0, 3)]
    );
}

#[test]
fn a_layer_that_is_carried_stays_as_loud_as_what_it_followed_had_it() {
    let mut hall = Hall::with_the_climb(A_THEME);

    let threat = entity(&hall.game, "threat");

    hall.game
        .world
        .get_mut::<Place>(threat)
        .expect("a place")
        .at[0] = 0.5;
    hall.seconds(0.5);
    hall.goes_to(A_SILENT_SCENE, Into::AnotherStage);
    hall.seconds(0.5);

    let layer = entity(&hall.game, "theme-high");
    let layer = hall.game.world.get::<Layer>(layer).expect("a layer");

    assert_eq!((layer.share, layer.decibels), (0.5, 6.0));
}

#[test]
fn a_piece_of_the_next_scene_takes_over_on_the_bar_of_the_one_carried_into_it() {
    let mut hall = Hall::with_the_climb(A_THEME);

    hall.seconds(1.0);
    hall.goes_to(TWO_PIECES, Into::AnotherStage);

    let come_to = hall.seconds(0.5);

    hall.seconds(1.0);

    let after = hall.seconds(0.5);

    assert!(come_to > 0.25, "{come_to}");
    assert!(is_near(after, LOW), "{after}");
    assert!(hall.music_of("calm").plays && !hall.music_of("theme").plays);
    assert_eq!(kept(&hall.game, "over"), "theme ");
    assert!(kept(&hall.game, "heard").starts_with("theme:2.2 theme:2.3 theme:2.4 calm:1.1 "));
}

#[test]
fn the_same_piece_in_the_next_scene_is_the_one_that_goes_on() {
    let mut hall = Hall::with_the_climb(A_THEME);

    hall.seconds(1.0);
    hall.goes_to(A_THEME, Into::TheSameStage);
    hall.seconds(0.5);

    let pieces = hall
        .game
        .world
        .query::<&Music>()
        .iter(&hall.game.world)
        .count();

    assert_eq!(pieces, 1);
    assert!((hall.music_of("theme").seconds - 1.5).abs() < 0.11);
}

#[test]
fn a_name_the_next_scene_has_for_something_else_stays_its_own() {
    let mut hall = Hall::with_the_climb(A_THEME);

    hall.seconds(1.0);
    hall.goes_to(A_SCENE_WITH_NAMES_TAKEN, Into::TheSameStage);
    hall.seconds(0.5);

    let theme = entity(&hall.game, "theme");
    let leads = hall.game.world.resource::<HeardOfMusic>().leads;

    assert!(hall.game.world.get::<Music>(theme).is_none());
    assert_eq!(leads, Some(entity(&hall.game, "brought-1")));
}

#[test]
fn music_that_does_not_carry_falls_silent_with_its_scene() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(1.0);
    hall.goes_to(A_SILENT_SCENE, Into::TheSameStage);

    let after = hall.seconds(0.2);

    assert_eq!(after, 0.0);
}

#[test]
fn a_carried_piece_whose_files_the_next_scene_lacks_is_over_and_heard_no_more() {
    let mut hall = Hall::with_the_climb(A_THEME);

    hall.seconds(4.5);
    hall.goes_to(A_SILENT_SCENE, Into::AnotherStage);
    hall.sounds = Sounds::within(nowhere(), &Watcher::within(nowhere()));

    for file in ["climbs.wav", "high.wav", "fight.wav"] {
        hall.sounds.asks_for(file);
    }

    hall.sounds.wait_for_what_is_being_read();

    let after = hall.seconds(0.5);

    assert_eq!(after, 0.0);
    assert!(!hall.music_of("theme").plays);
}

#[test]
fn a_save_of_a_scene_keeps_the_music_carried_into_it() {
    let mut hall = Hall::with_the_climb(A_THEME);

    hall.seconds(1.0);
    hall.goes_to(A_SILENT_SCENE, Into::TheSameStage);
    hall.seconds(0.5);

    let scene = read(A_SILENT_SCENE, &hall.game);
    let section = saved(&mut hall.game, &scene);

    let mut back = Hall::around(come_back(&section, scene));

    back.sounds.lends("climbs.wav", &climbs());
    back.seconds(0.5);

    assert!((back.music_of("theme").seconds - 2.0).abs() < 0.11);
}
