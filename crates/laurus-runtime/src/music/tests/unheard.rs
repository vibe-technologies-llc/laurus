use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use laurus_scene::Scene;
use toml::Table;

use super::{TWO_PIECES, come_back, entity, kept, read, steady, with_the_band};
use crate::{
    game::Game,
    music::{Music, Unheard},
    roots::Roots,
};

const A_SECOND: Duration = Duration::from_secs(1);
const RATES: [u32; 3] = [30, 60, 144];

pub struct Served {
    pub game: Game,
    music: Unheard,
    rate: u32,
}

impl Served {
    pub fn of(scene: &str, files: &[&str], rate: u32) -> Self {
        let mut game = with_the_band(Game::default());

        let scene = read(scene, &game);

        game.begin(&scene).expect("it begins");

        Self::around(game, files, rate)
    }

    pub fn come_back(section: &Table, scene: Scene, files: &[&str]) -> Self {
        Self::around(come_back(section, scene), files, 60)
    }

    fn around(game: Game, files: &[&str], rate: u32) -> Self {
        let mut music = Unheard::within(
            PathBuf::from("nowhere/library"),
            Roots::of(Path::new("nowhere/scene.toml"), None, Path::new("")),
        );

        let sounds = music.sounds_mut();

        for file in files {
            sounds.lends(file, &steady(0.1));
        }

        for file in ["low.wav", "high.wav", "fight.wav"] {
            sounds.asks_for(file);
        }

        sounds.wait_for_what_is_being_read();

        Self { game, music, rate }
    }

    pub fn seconds(&mut self, seconds: f64) {
        let a_frame = A_SECOND / self.rate;

        for _ in 0..(seconds * f64::from(self.rate)).round() as usize {
            self.game.advance(a_frame);
            self.music.counts(&mut self.game.world, a_frame);
        }
    }

    pub fn music_of(&self, id: &str) -> Music {
        self.game
            .world
            .get::<Music>(entity(&self.game, id))
            .cloned()
            .expect("music")
    }

    fn changes(&mut self, id: &str, how: impl FnOnce(&mut Music)) {
        let of = entity(&self.game, id);

        how(&mut self.game.world.get_mut::<Music>(of).expect("music"));
    }
}

#[test]
fn a_served_game_goes_over_on_the_bar_and_comes_round_as_one_that_is_heard() {
    for rate in RATES {
        let mut served = Served::of(TWO_PIECES, &["low.wav", "high.wav", "fight.wav"], rate);

        served.seconds(4.5);

        let round = served.music_of("calm").seconds;

        served.changes("fight", |music| music.plays = true);
        served.seconds(1.0);

        let waits = served.music_of("calm").plays;

        served.seconds(1.0);

        let fight = served.music_of("fight");

        assert!((round - 0.5).abs() < 0.04, "{rate}: {round}");
        assert!(waits, "{rate}");
        assert!(!served.music_of("calm").plays, "{rate}");
        assert!((fight.seconds - 0.5).abs() < 0.04, "{rate}: {fight:?}");
        assert!(
            kept(&served.game, "heard").contains("calm:2.4 calm:1.1 "),
            "{rate}"
        );
    }
}

#[test]
fn a_piece_of_a_served_game_that_does_not_loop_ends_with_its_files() {
    let mut served = Served::of(TWO_PIECES, &["low.wav", "high.wav"], 60);

    served.changes("calm", |music| music.loops = false);
    served.seconds(3.9);

    assert!(served.music_of("calm").plays);

    served.seconds(0.2);

    assert!(!served.music_of("calm").plays);
    assert_eq!(kept(&served.game, "over"), "calm ");
}

#[test]
fn a_served_game_without_the_files_of_its_music_goes_on_counting_it() {
    let mut served = Served::of(TWO_PIECES, &[], 60);

    served.changes("calm", |music| music.loops = false);
    served.seconds(6.0);

    let calm = served.music_of("calm");

    assert!(calm.plays);
    assert!((calm.seconds - 6.0).abs() < 0.04, "{calm:?}");
}
