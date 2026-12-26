use std::{path::Path, sync::Arc};

use laurus_audio::{Clip, Desk, Piece, RATE, desk_and_mixer};
use laurus_scene::{Id, Known, Scene};

use super::{A_FRAME, all_until, game_of, hosted, joins};
use crate::{
    cutscenes::Cutscene,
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
        self.a_frame_with(game, None);
    }

    fn a_frame_with(&mut self, game: &mut Game, desk: Option<&mut Desk>) {
        self.music.hears(
            &mut game.world,
            &mut self.sounds,
            desk,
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

#[test]
fn a_piece_a_cutscene_cues_comes_in_and_goes_for_who_joined_as_for_the_host() {
    let mut host = Game::default();
    let mut client = game_of(Vec::new());
    let [mut heard_here, mut heard_there] = [Hears::nothing_yet(), Hears::nothing_yet()];

    let scene = format!(
        "{TWO_PIECES}\n[entities.ambush]\ncutscene = {{ lasts = 6 }}\n\n[entities.ambush-music]\n\
         parent = \"ambush\"\ncue = {{ begins = 0.5, lasts = 3, of = \"fight\" }}\n"
    );
    let scene = Scene::read(&scene, host.registry()).expect("a scene");
    let at = {
        host.begin(&scene).expect("it begins");
        hosted(&mut host)
    };

    joins(&mut client, at);

    let mut goes_on = |games: &mut [&mut Game; 2], until: &dyn Fn(&Game) -> bool| {
        all_until(games, |games| {
            heard_here.a_frame_of(games[0]);
            heard_there.a_frame_of(games[1]);

            games.iter().all(|game| until(game))
        })
    };
    let is_led_by =
        |id: &'static str| move |game: &Game| leads(game).is_some_and(|leads| leads.as_str() == id);

    let mut games = [&mut host, &mut client];

    assert!(goes_on(&mut games, &is_led_by("calm")));

    let ambush = games[0]
        .world
        .resource::<Known>()
        .entity(&Id::new("ambush").expect("an id"))
        .expect("the ambush");

    games[0]
        .world
        .get_mut::<Cutscene>(ambush)
        .expect("a cutscene")
        .plays = true;

    assert!(goes_on(&mut games, &is_led_by("fight")));
    assert!(goes_on(&mut games, &|game| {
        music_of(game, "fight").is_some_and(|music| music.seconds > 1.0)
    }));
    assert!(apart(games[0], games[1], "fight") < HEARD_APART);
    assert!(goes_on(&mut games, &|game| leads(game).is_none()));

    for game in games {
        assert!(!music_of(game, "fight").expect("music").plays);
    }
}

#[test]
fn who_joins_a_piece_that_goes_round_a_range_is_left_to_go_round_with_the_host() {
    let mut host = Game::default();
    let mut client = game_of(Vec::new());
    let [mut heard_here, mut heard_there] = [Hears::nothing_yet(), Hears::nothing_yet()];
    let (mut desk, mut mixer) = desk_and_mixer();

    let scene = TWO_PIECES.replace(
        "music = { tempo = 120.0 }",
        "music = { tempo = 120.0, loops_from = 1.0, loops_to = 2.5 }",
    );
    let scene = Scene::read(&scene, host.registry()).expect("a scene");
    let at = {
        host.begin(&scene).expect("it begins");
        hosted(&mut host)
    };

    joins(&mut client, at);

    let mut frames = 0;
    let mut led_by = Vec::new();

    let goes_round = all_until(&mut [&mut host, &mut client], |games| {
        heard_here.a_frame_of(games[0]);
        heard_there.a_frame_with(games[1], Some(&mut desk));

        let samples_of_a_frame = 2 * (A_FRAME.as_secs_f64() * f64::from(RATE)) as usize;

        mixer.fill(&mut vec![0.0; samples_of_a_frame]);

        frames += u32::from(leads(games[1]).is_some());

        if frames > 60 {
            led_by.push(desk.leads().map(|(id, _)| id));
        }

        frames > 420
    });

    assert!(goes_round);

    led_by.dedup();

    assert_eq!(led_by.len(), 1, "{led_by:?}");

    let [here, there] = [&host, &client]
        .map(|game| music_of(game, "calm").map_or(f64::INFINITY, |music| music.seconds));

    let apart = (here - there).rem_euclid(1.5);

    assert!(apart.min(1.5 - apart) < HEARD_APART, "{here} {there}");
}
