mod carried;
mod cued;
mod told;
mod turning;
mod unheard;
mod voiced;

use std::{fs, path::Path, sync::Arc, time::Duration};

use bevy_ecs::entity::Entity;
use laurus_audio::{Clip, Desk, Mixer, Piece, desk_and_mixer};
use laurus_interface::Interface;
use laurus_scene::{Clock, Id, Known, Place, Resting, Scene};
use laurus_script::{Faults, Said, Script, Scripts, script_keeps_the};
use toml::Table;

use super::{Heard, HeardOfMusic, Layer, Music, Playing};
use crate::{
    game::Game,
    minds::Mind,
    regions::with_the_regions,
    roots::Roots,
    saves::{changes_in, comes_back_in, names_what_has_none, section_of},
    sound::Sounds,
    watch::Watcher,
};

const A_TWENTIETH: Duration = Duration::from_millis(50);
const FRAMES_OF_A_TWENTIETH: usize = 2400;
const RATE: u32 = 48_000;
const SECONDS_OF_A_PIECE: usize = 4;
const LOW: f32 = 0.1;
const HIGH: f32 = 0.2;
const FIGHT: f32 = 0.4;
const NEAR: f32 = 2e-3;

const TWO_PIECES: &str = r#"
laurus = "scene"
version = 1

[entities.calm]
music = { tempo = 120.0 }
script.file = "band.rhai"

[entities.calm-low]
parent = "calm"
layer = { file = "low.wav", over = 0.0 }

[entities.calm-high]
parent = "calm"
layer = { file = "high.wav", over = 0.0 }
follows = { variable = "danger" }

[entities.threat]
place.at = [0.0, 0.0, 0.0]

[entities.fight]
music = { tempo = 120.0, plays = false }

[entities.fight-all]
parent = "fight"
layer = { file = "fight.wav", over = 0.0 }
"#;

const BAND: &str = r#"
let danger = 0.0;
let heard = "";
let over = "";
let asked = "";

fn each_frame(seconds) { danger = find("threat").place.at.x; }

fn beats(music, bar, beat) {
    heard += `${music.id}:${bar}.${beat} `;

    let at = beat_of(music);

    asked = `${at.bar}.${at.beat} ${at.into < 0.2}`;
}

fn ends(what) { over += `${what.id} `; }
"#;

struct Hall {
    game: Game,
    sounds: Sounds,
    music: Playing,
    desk: Desk,
    mixer: Mixer,
    heard: Vec<f32>,
}

fn steady(level: f32) -> Piece {
    let frames = RATE as usize * SECONDS_OF_A_PIECE;

    Piece::Clip(Arc::new(
        Clip::of(RATE, 2, vec![level; frames * 2]).expect("a clip"),
    ))
}

fn read(scene: &str, game: &Game) -> Scene {
    Scene::read(scene, game.registry()).expect("a scene")
}

fn with_the_band(mut game: Game) -> Game {
    game.world
        .resource_mut::<Scripts>()
        .read("band.rhai", BAND)
        .expect("a script");
    game
}

fn entity(game: &Game, id: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is known")
}

impl Hall {
    fn of(scene: &str) -> Self {
        let mut game = with_the_band(Game::default());

        let scene = read(scene, &game);

        game.begin(&scene).expect("it begins");
        Self::around(game)
    }

    fn around(game: Game) -> Self {
        Self::within(
            game,
            Roots::of(Path::new("nowhere/scene.toml"), None, Path::new("")),
        )
    }

    fn within(game: Game, roots: Roots) -> Self {
        let watcher = Watcher::within(roots.clone());

        let mut sounds = Sounds::within(roots, &watcher);
        let (desk, mixer) = desk_and_mixer();

        for (file, level) in [("low.wav", LOW), ("high.wav", HIGH), ("fight.wav", FIGHT)] {
            sounds.lends(file, &steady(level));
        }

        Self {
            game,
            sounds,
            music: Playing::default(),
            desk,
            mixer,
            heard: Vec::new(),
        }
    }

    fn passes_with(&mut self, has_a_desk: bool, is_held: bool) -> f32 {
        let mut samples = vec![0.0; FRAMES_OF_A_TWENTIETH * 2];

        self.game.advance(A_TWENTIETH);
        self.music.hears(
            &mut self.game.world,
            &mut self.sounds,
            has_a_desk.then_some(&mut self.desk),
            Heard {
                volume: 1.0,
                passed: A_TWENTIETH,
                is_held,
            },
        );
        self.mixer.fill(&mut samples);
        self.heard.extend(samples.iter().step_by(2));

        samples[samples.len() - 2]
    }

    fn passes(&mut self) -> f32 {
        self.passes_with(true, false)
    }

    fn seconds(&mut self, seconds: f64) -> f32 {
        (0..(seconds * 20.0).round() as usize)
            .map(|_| self.passes())
            .last()
            .unwrap_or_default()
    }

    fn music_of(&self, id: &str) -> Music {
        self.game
            .world
            .get::<Music>(entity(&self.game, id))
            .cloned()
            .expect("music")
    }

    fn changes(&mut self, id: &str, how: impl FnOnce(&mut Music)) {
        let entity = entity(&self.game, id);

        how(&mut self.game.world.get_mut::<Music>(entity).expect("music"));
    }

    fn shares(&mut self, id: &str, how: impl FnOnce(&mut Layer)) {
        let entity = entity(&self.game, id);

        how(&mut self.game.world.get_mut::<Layer>(entity).expect("a layer"));
    }

    fn is_kept(&self, variable: &str) -> String {
        kept(&self.game, variable)
    }

    fn does(&mut self, script: &str) {
        self.game
            .world
            .resource_mut::<Scripts>()
            .read("asks.rhai", &format!("fn begins() {{ {script} }}"))
            .expect("a script");
        self.game.world.spawn(Script {
            file: "asks.rhai".to_owned(),
            ..Script::default()
        });
    }
}

fn kept(game: &Game, variable: &str) -> String {
    match script_keeps_the(&game.world, entity(game, "calm"), variable) {
        Some(Said::Text(text)) => text,
        other => panic!("{other:?}"),
    }
}

fn is_near(heard: f32, wanted: f32) -> bool {
    (heard - wanted).abs() < NEAR
}

fn threatens(hall: &mut Hall, by: f64) {
    let threat = entity(&hall.game, "threat");

    hall.game
        .world
        .get_mut::<Place>(threat)
        .expect("a place")
        .at[0] = by;
}

#[test]
fn a_layer_comes_in_by_what_a_script_keeps_as_a_bar_is_filled_by_it() {
    let mut hall = Hall::of(TWO_PIECES);

    let alone = hall.seconds(0.5);

    threatens(&mut hall, 0.5);

    let half = hall.seconds(0.5);

    threatens(&mut hall, 1.0);

    let whole = hall.seconds(0.5);

    assert!(is_near(alone, LOW), "{alone}");
    assert!(is_near(half, LOW + 0.5 * HIGH), "{half}");
    assert!(is_near(whole, LOW + HIGH), "{whole}");
}

#[test]
fn a_layer_is_heard_by_the_share_written_in_it_and_comes_over_the_time_it_says() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(0.5);
    hall.shares("calm-low", |layer| {
        layer.share = 0.0;
        layer.over = 1.0;
    });

    let on_its_way = hall.seconds(0.5);
    let gone = hall.seconds(0.6);

    assert!(
        on_its_way > 0.2 * LOW && on_its_way < 0.8 * LOW,
        "{on_its_way}"
    );
    assert!(is_near(gone, 0.0), "{gone}");
}

#[test]
fn a_layer_is_heard_while_a_mind_is_in_the_state_it_names() {
    let mut hall = Hall::of(&format!(
        "{TWO_PIECES}{}",
        r#"
[entities.guard]
mind = {}

[entities.guard-watches]
parent = "guard"
intent = { name = "watches", begins = true }

[entities.guard-chases]
parent = "guard"
intent = { name = "chases" }

[entities.calm-chase]
parent = "calm"
layer = { file = "fight.wav", over = 0.0, mind = "guard", state = "chases" }
"#
    ));

    let watching = hall.seconds(0.5);
    let guard = entity(&hall.game, "guard");

    hall.game
        .world
        .get_mut::<Mind>(guard)
        .expect("a mind")
        .state = "chases".to_owned();

    let chasing = hall.seconds(0.5);

    assert!(is_near(watching, LOW), "{watching}");
    assert!(is_near(chasing, LOW + FIGHT), "{chasing}");
}

#[test]
fn one_piece_goes_over_into_another_on_the_bar_and_what_it_left_is_told_to_be_over() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(0.7);
    hall.changes("fight", |music| music.plays = true);
    hall.seconds(0.7);

    assert!(hall.music_of("calm").plays && hall.music_of("fight").plays);

    hall.seconds(1.0);

    let until_the_bar = RATE as usize * 2;
    let went = hall
        .heard
        .iter()
        .position(|sample| *sample > (LOW + FIGHT) / 2.0)
        .expect("it went over");

    assert!((went - until_the_bar) < 200, "{went}");
    assert!(is_near(hall.passes(), FIGHT));
    assert!(!hall.music_of("calm").plays && hall.music_of("fight").plays);
    assert_eq!(hall.music_of("calm").seconds, 0.0);
    assert!((hall.music_of("fight").seconds - 0.45).abs() < 0.06);
    assert_eq!(hall.is_kept("over"), "calm ");
}

#[test]
fn a_script_sends_the_music_over_and_a_piece_that_waited_gives_way() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(0.6);
    hall.does(r#"go_over(find("fight"), "beat", 0.0);"#);

    let after = hall.seconds(0.8);
    let fight = hall.music_of("fight");

    assert!(is_near(after, FIGHT), "{after}");
    assert_eq!((fight.comes.as_str(), fight.over), ("beat", 0.0));

    hall.changes("calm", |music| {
        music.plays = true;
        music.comes = "end".to_owned();
    });
    hall.seconds(0.2);
    hall.does(r#"go_over(find("fight"), "now", 0.0);"#);
    hall.seconds(0.2);

    assert!(!hall.music_of("calm").plays && hall.music_of("fight").plays);

    hall.seconds(4.0);

    assert!(is_near(hall.passes(), FIGHT));
}

#[test]
fn a_music_that_is_no_music_and_a_time_that_is_none_are_refused_to_a_script() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(0.1);
    hall.does(
        r#"
let refused = "";
        let threat = find("threat");

        try { go_over(threat, "bar", 0.0); } catch { refused += "threat "; }
        try { go_over(find("fight"), "soon", 0.0); } catch { refused += "soon "; }
        try { beat_of(threat); } catch { refused += "beat"; }
        if beat_of(find("fight")) == () { refused += " nothing"; }

        threat.name = refused;
        "#,
    );
    hall.seconds(0.1);

    let threat = entity(&hall.game, "threat");
    let name = hall.game.world.get::<laurus_scene::Name>(threat);

    assert_eq!(
        name.map(|name| name.0.as_str()),
        Some("threat soon beat nothing")
    );
    assert!(!hall.music_of("fight").plays);
}

#[test]
fn music_goes_on_at_its_own_pace_while_the_game_is_slowed_and_while_it_is_paused() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(0.5);
    hall.does("slow_down(0.2, 60.0, 0.0);");
    hall.seconds(1.0);

    let slowed = hall.music_of("calm").seconds;

    hall.game.world.resource_mut::<Clock>().is_paused = true;

    let paused = hall.seconds(1.0);
    let after = hall.music_of("calm").seconds;

    assert!((slowed - 1.5).abs() < 0.06, "{slowed}");
    assert!((after - 2.5).abs() < 0.06, "{after}");
    assert!(is_near(paused, LOW), "{paused}");
}

#[test]
fn music_that_rests_in_a_pause_goes_on_from_where_it_was_once_the_game_does() {
    let mut hall =
        Hall::of(&TWO_PIECES.replace("tempo = 120.0 }", "tempo = 120.0, rests = true }"));

    hall.seconds(0.5);
    hall.game.world.resource_mut::<Clock>().is_paused = true;

    let paused = hall.seconds(1.0);
    let rested = hall.music_of("calm").seconds;

    hall.game.world.resource_mut::<Clock>().is_paused = false;

    let goes_on = hall.seconds(0.5);
    let after = hall.music_of("calm").seconds;

    assert!(is_near(paused, 0.0), "{paused}");
    assert!((rested - 0.5).abs() < 0.08, "{rested}");
    assert!(is_near(goes_on, LOW), "{goes_on}");
    assert!((after - 1.0).abs() < 0.12, "{after}");
}

#[test]
fn a_game_held_still_holds_its_music_though_it_does_not_rest_in_a_pause() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(0.5);

    for _ in 0..10 {
        hall.passes_with(true, true);
    }

    assert!(is_near(*hall.heard.last().expect("a sample"), 0.0));
    assert!((hall.music_of("calm").seconds - 0.5).abs() < 0.08);
}

#[test]
fn every_beat_is_told_once_with_its_bar_and_begins_again_with_the_piece() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(4.3);

    assert_eq!(
        hall.is_kept("heard"),
        "calm:1.1 calm:1.2 calm:1.3 calm:1.4 calm:2.1 calm:2.2 calm:2.3 calm:2.4 calm:1.1 "
    );
    assert_eq!(hall.is_kept("asked"), "1.1 true");
}

#[test]
fn no_beat_is_told_while_the_game_is_paused_nor_afterwards_for_the_time_it_was() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(0.7);
    hall.game.world.resource_mut::<Clock>().is_paused = true;
    hall.seconds(1.0);
    hall.game.world.resource_mut::<Clock>().is_paused = false;
    hall.seconds(0.5);

    assert_eq!(hall.is_kept("heard"), "calm:1.1 calm:1.2 calm:2.1 ");
}

#[test]
fn a_piece_changes_on_the_same_bar_though_nothing_can_be_heard() {
    let mut hall = Hall::of(TWO_PIECES);

    for _ in 0..12 {
        hall.passes_with(false, false);
    }

    hall.changes("fight", |music| music.plays = true);

    for _ in 0..24 {
        hall.passes_with(false, false);
    }

    assert!(hall.music_of("calm").plays);

    for _ in 0..12 {
        hall.passes_with(false, false);
    }

    assert!(!hall.music_of("calm").plays);
    assert!((hall.music_of("fight").seconds - 0.4).abs() < 0.11);
    assert_eq!(
        hall.is_kept("heard"),
        "calm:1.1 calm:1.2 calm:1.3 calm:1.4 fight:1.1 "
    );
}

#[test]
fn a_piece_that_is_stopped_or_does_not_loop_is_over_and_says_so() {
    let mut hall = Hall::of(&TWO_PIECES.replace(
        "tempo = 120.0, plays = false }",
        "tempo = 120.0, plays = false, loops = false, comes = \"now\" }",
    ));

    hall.seconds(0.5);
    hall.changes("calm", |music| music.plays = false);

    let stopped = hall.seconds(0.2);

    assert!(is_near(stopped, 0.0), "{stopped}");
    assert_eq!(hall.is_kept("over"), "calm ");

    hall.changes("fight", |music| music.plays = true);

    let plays = hall.seconds(1.0);
    let ended = hall.seconds(3.3);

    assert!(is_near(plays, FIGHT), "{plays}");
    assert!(is_near(ended, 0.0), "{ended}");
    assert!(!hall.music_of("fight").plays);
    assert_eq!(hall.is_kept("over"), "calm fight ");
}

#[test]
fn a_piece_sent_to_a_moment_goes_on_from_there() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(0.5);
    hall.changes("calm", |music| music.seconds = 3.0);
    hall.seconds(0.2);

    let sent = hall.music_of("calm").seconds;

    assert!((sent - 3.2).abs() < 0.08, "{sent}");
    assert!(
        hall.is_kept("heard").ends_with("calm:2.3 "),
        "{}",
        hall.is_kept("heard")
    );
}

#[test]
fn a_layer_hung_while_the_piece_plays_is_heard_with_the_rest_and_the_piece_goes_on() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(1.0);
    hall.shares("calm-high", |layer| layer.file = "fight.wav".to_owned());
    threatens(&mut hall, 1.0);

    let after = hall.seconds(0.5);
    let seconds = hall.music_of("calm").seconds;

    assert!(is_near(after, LOW + FIGHT), "{after}");
    assert!((seconds - 1.5).abs() < 0.06, "{seconds}");
}

#[test]
fn a_piece_whose_only_file_is_gone_is_over_and_one_with_a_layer_left_plays_that() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.shares("fight-all", |layer| layer.file = "nowhere.wav".to_owned());
    hall.shares("calm-high", |layer| layer.file = "nowhere.wav".to_owned());
    threatens(&mut hall, 1.0);
    hall.sounds.asks_for("nowhere.wav");
    hall.sounds.wait_for_what_is_being_read();
    hall.seconds(0.5);
    hall.changes("fight", |music| music.plays = true);

    let after = hall.seconds(2.5);

    assert!(is_near(after, LOW), "{after}");
    assert!(hall.music_of("calm").plays && !hall.music_of("fight").plays);
    assert_eq!(hall.is_kept("over"), "fight ");
}

fn saved(game: &mut Game, scene: &Scene) -> Table {
    with_the_regions(&mut game.world, |regions, world| {
        names_what_has_none(world, regions);
    });

    let everyone: Vec<Entity> = game
        .world
        .query::<(Entity, &Id)>()
        .iter(&game.world)
        .map(|(entity, _)| entity)
        .collect();

    section_of(&mut game.world, scene, &everyone)
}

fn come_back(section: &Table, scene: Scene) -> Game {
    let mut back = with_the_band(Game::default());

    let changed = changes_in(section, back.registry())
        .and_then(|changes| changes.made_to(scene))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, section);
    back.comes_to_life();
    back
}

#[test]
fn a_save_comes_back_to_the_piece_and_the_layers_and_where_in_it_it_was() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.changes("fight", |music| music.plays = true);
    hall.seconds(2.7);
    hall.shares("fight-all", |layer| layer.share = 0.5);
    hall.seconds(0.2);

    let was = hall.music_of("fight").seconds;
    let scene = read(TWO_PIECES, &hall.game);
    let section = saved(&mut hall.game, &scene);

    let mut back = Hall::around(come_back(&section, scene));

    let heard = back.seconds(0.2);
    let goes_on = back.music_of("fight").seconds;

    assert!((was - 0.9).abs() < 0.06, "{was}");
    assert!(is_near(heard, 0.5 * FIGHT), "{heard}");
    assert!((goes_on - was - 0.2).abs() < 0.06, "{was} {goes_on}");
    assert!(!back.music_of("calm").plays);
}

#[test]
fn a_save_made_while_a_piece_waits_for_the_bar_comes_back_and_goes_over_on_it() {
    let mut hall = Hall::of(TWO_PIECES);

    hall.seconds(1.0);
    hall.changes("fight", |music| music.plays = true);
    hall.seconds(0.3);

    let scene = read(TWO_PIECES, &hall.game);
    let section = saved(&mut hall.game, &scene);

    let mut back = Hall::around(come_back(&section, scene));

    let before = back.seconds(0.5);
    let after = back.seconds(0.5);

    assert!(is_near(before, LOW), "{before}");
    assert!(is_near(after, FIGHT), "{after}");
}

#[test]
fn a_tape_replayed_with_nothing_to_hear_it_by_tells_the_same_beats_and_changes() {
    let mut hall = Hall::of(TWO_PIECES);
    let mut again = with_the_band(Game::default());

    let scene = read(TWO_PIECES, &again);

    hall.game.record();
    hall.seconds(0.7);
    hall.does(r#"go_over(find("fight"), "bar", 0.0);"#);
    hall.seconds(3.0);
    again.begin(&scene).expect("it begins");

    let tape = hall.game.recorded();

    for (frame, taped) in tape.iter().enumerate() {
        again.replay(taped);

        if frame == 13 {
            assert_eq!(kept(&again, "heard"), "calm:1.1 calm:1.2 ");
        }
    }

    assert!(hall.is_kept("heard").contains("fight:1.1 "));
    assert_eq!(kept(&again, "heard"), hall.is_kept("heard"));
    assert_eq!(kept(&again, "over"), "calm ");
}

#[test]
fn a_game_nobody_hears_counts_its_music_and_goes_over_at_once() {
    let mut game = with_the_band(Game::default());

    let scene = read(TWO_PIECES, &game);

    game.begin(&scene).expect("it begins");

    for _ in 0..29 {
        game.advance(A_TWENTIETH);
    }

    let calm = entity(&game, "calm");
    let fight = entity(&game, "fight");
    let counted = game.world.get::<Music>(calm).expect("music").seconds;

    game.world.get_mut::<Music>(fight).expect("music").plays = true;
    game.advance(A_TWENTIETH);

    let went = game.world.get::<Music>(calm).expect("music").clone();

    assert!((counted - 1.45).abs() < 0.06, "{counted}");
    assert_eq!(game.world.resource::<HeardOfMusic>().leads, Some(fight));
    assert!(!went.plays && went.seconds == 0.0);
    assert_eq!(
        kept(&game, "heard"),
        "calm:1.1 calm:1.2 calm:1.3 fight:1.1 "
    );
}

#[test]
fn the_sample_brings_its_layers_in_by_where_one_walks_and_goes_over_to_the_storm() {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");
    let written = |file: &str| fs::read_to_string(folder.join(file)).expect("a sample");
    let mut game = Game::default();

    let scene = read(&written("tunes.toml"), &game);

    game.world
        .resource_mut::<Scripts>()
        .read("scripts/tunes.rhai", &written("scripts/tunes.rhai"))
        .expect("a script");
    game.begin(&scene).expect("it begins");

    let mut hall = Hall::within(
        game,
        Roots::of(&folder.join("tunes.toml"), None, Path::new("")),
    );

    for id in ["pad", "bass", "plucks", "bells"] {
        let layer = entity(&hall.game, &format!("calm-{id}"));
        let file = &hall.game.world.get::<Layer>(layer).expect("a layer").file;

        assert_eq!(hall.sounds.lasts_of(file), None);

        hall.sounds.asks_for(file);
        hall.sounds.wait_for_what_is_being_read();

        assert_eq!(hall.sounds.lasts_of(file), Some(19.2));
    }

    let stands = |hall: &mut Hall, at: [f64; 3]| {
        let someone = entity(&hall.game, "someone");

        hall.game
            .world
            .get_mut::<Place>(someone)
            .expect("a place")
            .at = at;
        hall.seconds(1.0);
    };
    let share = |hall: &Hall, of: &str| {
        hall.game
            .world
            .resource::<Interface>()
            .share_followed_by(entity(&hall.game, of))
    };

    stands(&mut hall, [-4.0, 0.02, 0.0]);

    assert_eq!(share(&hall, "calm-bass"), Some(1.0));
    assert_eq!(share(&hall, "calm-bells"), Some(0.0));

    stands(&mut hall, [4.0, 0.02, 0.0]);

    assert_eq!(share(&hall, "calm-bass"), Some(0.0));
    assert_eq!(share(&hall, "calm-bells"), Some(1.0));

    hall.sounds.wait_for_what_is_being_read();
    stands(&mut hall, [0.0, 0.02, -11.0]);
    hall.sounds.wait_for_what_is_being_read();
    hall.seconds(2.4);

    assert!(hall.music_of("storm").plays && !hall.music_of("calm").plays);

    stands(&mut hall, [0.0, 0.02, 7.0]);
    hall.seconds(1.6);

    assert!(hall.music_of("calm").plays && !hall.music_of("storm").plays);

    let faults = &hall.game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

#[test]
fn music_at_rest_is_silent_and_goes_on_from_the_beat_it_was_at() {
    let mut through = Hall::of(TWO_PIECES);
    let mut rested = Hall::of(TWO_PIECES);

    let calm = entity(&rested.game, "calm");

    for _ in 0..15 {
        through.passes();
        rested.passes();
    }

    rested
        .game
        .world
        .entity_mut(calm)
        .insert(Resting::default());
    rested.passes();

    let before = rested.is_kept("heard");
    let at_rest: Vec<f32> = (0..40).map(|_| rested.passes()).collect();
    let meanwhile = rested.is_kept("heard");

    rested.game.world.entity_mut(calm).remove::<Resting>();

    for _ in 0..30 {
        through.passes();
        rested.passes();
    }

    let heard = rested.passes();

    assert!(
        at_rest.iter().skip(1).all(|level| level.abs() < NEAR),
        "{at_rest:?}"
    );
    assert_eq!(meanwhile, before);
    assert!((heard - LOW).abs() < NEAR, "{heard}");
    assert_eq!(rested.is_kept("heard"), through.is_kept("heard"));
}
