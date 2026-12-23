use std::{path::Path, sync::Arc};

use laurus_audio::{Clip, Piece, RATE};
use laurus_scene::{Id, Known, Scene};

use super::{A_FRAME, all_until, game_of, hosted, joins};
use crate::{
    game::Game,
    music::{Heard, HeardOfMusic, Music, Playing},
    net::Net,
    roots::Roots,
    sound::Sounds,
    watch::Watcher,
};

const TWO_PIECES: &str = r#"
laurus = "scene"
version = 1

[entities.calm]
music = { tempo = 120.0 }

[entities.calm-all]
parent = "calm"
layer.file = "four-seconds.wav"

[entities.fight]
music = { tempo = 120.0, plays = false }

[entities.fight-all]
parent = "fight"
layer.file = "four-seconds.wav"
"#;
const SECONDS_OF_A_PIECE: usize = 4;
const HEARD_APART: f64 = 0.3;

struct Hears {
    sounds: Sounds,
    music: Playing,
}

impl Hears {
    fn nothing_yet() -> Self {
        let roots = Roots::of(Path::new("nowhere/scene.toml"), None, Path::new(""));
        let watcher = Watcher::within(roots.clone());

        let mut sounds = Sounds::within(roots, &watcher);

        let silence = vec![0.0; RATE as usize * SECONDS_OF_A_PIECE];
        let clip = Clip::of(RATE, 1, silence).expect("a clip");

        sounds.lends("four-seconds.wav", &Piece::Clip(Arc::new(clip)));

        Self {
            sounds,
            music: Playing::default(),
        }
    }

    fn a_frame_of(&mut self, game: &mut Game) {
        self.music.hears(
            &mut game.world,
            &mut self.sounds,
            None,
            Heard {
                volume: 1.0,
                passed: A_FRAME,
                is_held: false,
            },
        );
    }
}

fn music_of(game: &Game, id: &str) -> Option<Music> {
    let entity = game
        .world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))?;

    game.world.get::<Music>(entity).cloned()
}

fn leads(game: &Game) -> Option<Id> {
    let leads = game.world.resource::<HeardOfMusic>().leads?;

    game.world.get::<Id>(leads).cloned()
}

fn apart(host: &Game, client: &Game, id: &str) -> f64 {
    let [here, there] =
        [host, client].map(|game| music_of(game, id).map_or(f64::INFINITY, |music| music.seconds));

    let apart = (here - there).rem_euclid(SECONDS_OF_A_PIECE as f64);

    apart.min(SECONDS_OF_A_PIECE as f64 - apart)
}

#[test]
fn who_joins_hears_the_piece_that_plays_from_where_it_is_and_goes_over_with_the_host() {
    let mut host = Game::default();
    let mut client = game_of(Vec::new());
    let [mut heard_here, mut heard_there] = [Hears::nothing_yet(), Hears::nothing_yet()];

    let scene = Scene::read(TWO_PIECES, host.registry()).expect("a scene");
    let at = {
        host.begin(&scene).expect("it begins");
        hosted(&mut host)
    };

    for _ in 0..70 {
        host.advance(A_FRAME);
        heard_here.a_frame_of(&mut host);
    }

    joins(&mut client, at);

    let mut frames = 0;

    let plays_there = all_until(&mut [&mut host, &mut client], |games| {
        heard_here.a_frame_of(games[0]);
        heard_there.a_frame_of(games[1]);
        frames += 1;

        games[1].world.resource::<Net>().is_joined()
            && leads(games[1]).is_some_and(|leads| leads.as_str() == "calm")
            && frames > 60
    });

    assert!(plays_there);
    assert!(
        apart(&host, &client, "calm") < HEARD_APART,
        "{:?} {:?}",
        music_of(&host, "calm"),
        music_of(&client, "calm")
    );

    let fight = host
        .world
        .resource::<Known>()
        .entity(&Id::new("fight").expect("an id"))
        .expect("the fight");

    host.world.get_mut::<Music>(fight).expect("music").plays = true;

    let mut frames_of_the_fight = 0;

    let goes_over = all_until(&mut [&mut host, &mut client], |games| {
        heard_here.a_frame_of(games[0]);
        heard_there.a_frame_of(games[1]);

        let both_lead = games
            .iter()
            .all(|game| leads(game).is_some_and(|leads| leads.as_str() == "fight"));

        frames_of_the_fight += u32::from(both_lead);
        frames_of_the_fight > 60
    });

    assert!(goes_over);
    assert!(
        apart(&host, &client, "fight") < HEARD_APART,
        "{:?} {:?}",
        music_of(&host, "fight"),
        music_of(&client, "fight")
    );

    for game in [&host, &client] {
        assert!(!music_of(game, "calm").expect("music").plays);
        assert!(music_of(game, "fight").expect("music").plays);
    }
}
