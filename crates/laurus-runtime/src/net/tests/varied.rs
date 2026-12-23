use std::{collections::BTreeMap, path::Path, sync::Arc};

use glam::{DVec3, Vec3};
use laurus_audio::{Clip, Ears, Piece, RATE};
use laurus_scene::{Id, Known, Scene};

use super::{A_FRAME, all_until, game_of, hosted, joins};
use crate::{
    game::Game,
    roots::Roots,
    sound::{Sound, Sounds},
    watch::Watcher,
};

const STEPS: &str = r#"
laurus = "scene"
version = 1

[entities.steps]
place = {}
sound = { file = "one.wav\ntwo.wav\nthree.wav\nfour.wav", loops = true, pitch_strays = 0.1 }
"#;
const EARS: Ears = Ears {
    at: DVec3::ZERO,
    ahead: Vec3::NEG_Z,
    up: Vec3::Y,
};

struct Hears {
    sounds: Sounds,
    is_unheard: bool,
    taken: BTreeMap<u32, String>,
}

impl Hears {
    fn nothing_yet(is_unheard: bool) -> Self {
        let roots = Roots::of(Path::new("nowhere/scene.toml"), None, Path::new(""));
        let mut sounds = Sounds::within(roots.clone(), &Watcher::within(roots));

        for (file, hundredths) in [("one", 31), ("two", 45), ("three", 38), ("four", 52)] {
            let silence = vec![0.0; RATE as usize * hundredths / 100];
            let clip = Clip::of(RATE, 1, silence).expect("a clip");

            sounds.lends(&format!("{file}.wav"), &Piece::Clip(Arc::new(clip)));
        }

        Self {
            sounds,
            is_unheard,
            taken: BTreeMap::new(),
        }
    }

    fn a_frame_of(&mut self, game: &mut Game) {
        if self.is_unheard {
            self.sounds.counts(&mut game.world, A_FRAME);
        } else {
            self.sounds
                .hear(&mut game.world, None, (&EARS, 1.0), &[], A_FRAME);
        }

        let steps = game
            .world
            .resource::<Known>()
            .entity(&Id::new("steps").expect("an id"));
        let taken = steps.and_then(|steps| {
            let heard = self.sounds.playing_of(steps)?;

            Some((game.world.get::<Sound>(steps)?.turn, heard))
        });

        self.taken.extend(taken);
    }
}

#[test]
fn who_joined_hears_the_same_file_each_time_as_the_host_and_as_a_host_that_nobody_hears() {
    for is_unheard in [false, true] {
        let mut host = Game::default();
        let mut client = game_of(Vec::new());
        let mut heard_here = Hears::nothing_yet(is_unheard);
        let mut heard_there = Hears::nothing_yet(false);

        let scene = Scene::read(STEPS, host.registry()).expect("a scene");
        let at = {
            host.begin(&scene).expect("it begins");
            hosted(&mut host)
        };

        for _ in 0..100 {
            host.advance(A_FRAME);
            heard_here.a_frame_of(&mut host);
        }

        joins(&mut client, at);

        let has_heard_many = all_until(&mut [&mut host, &mut client], |games| {
            heard_here.a_frame_of(games[0]);
            heard_there.a_frame_of(games[1]);

            heard_there.taken.len() > 8
        });

        let begun_there = heard_there.taken.keys().next().copied();
        let alike = heard_there
            .taken
            .iter()
            .filter(|(turn, _)| heard_here.taken.contains_key(turn))
            .all(|(turn, file)| heard_here.taken[turn] == *file);

        assert!(has_heard_many, "{:?}", heard_there.taken);
        assert!(begun_there > Some(1), "{:?}", heard_there.taken);
        assert!(alike, "{:?} {:?}", heard_here.taken, heard_there.taken);
    }
}
