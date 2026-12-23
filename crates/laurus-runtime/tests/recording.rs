use std::{
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use laurus_runtime::{Folders, Game, Makes, Music, Record, Server, Stage};
use laurus_scene::Id;
use laurus_script::Said;

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu},
    telling::a_hum,
};

const A_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
const COUNTS: &str = r#"
laurus = "scene"
version = 1

[entities.counter]
script.file = "counter.rhai"
"#;
const COUNTER: &str = r#"
fn begins() {
    record("begun", if recorded("begun") == () { 1 } else { recorded("begun") + 1 });
}
"#;

fn counting() -> Scratch {
    let scratch = Scratch::with_a_scene();

    fs::write(scratch.path("scene.toml"), COUNTS).expect("a scene");
    fs::write(scratch.path("other.toml"), COUNTS).expect("a scene");
    fs::write(scratch.path("counter.rhai"), COUNTER).expect("a script");

    scratch
}

fn game_kept(scratch: &Scratch) -> Game {
    let mut game = Game::default();

    game.keeps_the_record_of_this_person(&scratch.path("scene.toml"), &scratch.folders());

    game
}

fn begun(game: &Game) -> Option<Said> {
    game.world.resource::<Record>().of("begun").cloned()
}

fn records(folders: &Folders) -> Vec<PathBuf> {
    fs::read_dir(&folders.saves)
        .into_iter()
        .flatten()
        .flatten()
        .flat_map(|game| fs::read_dir(game.path()).expect("a folder"))
        .flatten()
        .map(|file| file.path())
        .filter(|path| path.ends_with("_record.toml"))
        .collect()
}

#[test]
fn what_is_recorded_stays_as_a_scene_starts_over_as_one_is_loaded_and_as_another_is_opened() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = counting();
    let gpu = gpu();
    let slot = Id::new("first").expect("an id");
    let makes = Makes::from(|| Ok(Game::default()));

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        game_kept(&scratch),
    )
    .expect("a stage");

    stage.save(&slot, None).expect("it is being saved");
    stage.start_over(Game::default()).expect("it starts over");

    assert_eq!(begun(&stage.game), Some(Said::Count(2)));

    stage
        .go_to(
            "other.toml",
            makes.another_after(&stage.game).expect("a game"),
        )
        .expect("another scene");

    assert_eq!(begun(&stage.game), Some(Said::Count(3)));

    stage.load(&slot, Game::default()).expect("it comes back");

    assert_eq!(begun(&stage.game), Some(Said::Count(3)));

    drop(stage);

    assert_eq!(begun(&game_kept(&scratch)), Some(Said::Count(3)));
}

const A_THEME: &str = r#"
laurus = "scene"
version = 1

[entities.theme]
music.carries = true

[entities.theme-bass]
parent = "theme"
layer.file = "bass.ogg"
"#;

fn plays_the_theme(stage: &mut Stage) -> bool {
    let mut pieces = stage.game.world.query::<&Music>();

    let view = stage.view(None).expect("a view");

    for _ in 0..30 {
        stage.advance(A_FRAME);
        stage.hear(None, &view, A_FRAME);
    }

    pieces.iter(&stage.game.world).any(|music| music.plays)
}

#[test]
fn music_that_carries_goes_on_as_another_scene_is_opened_and_started_over_and_not_as_one_is_loaded()
{
    if gpu_is_skipped() {
        return;
    }

    let scratch = counting();
    let slot = Id::new("silent").expect("an id");
    let bass =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/sounds/tunes/calm-bass.ogg");
    let folders = scratch.folders();

    fs::copy(bass, scratch.path("bass.ogg")).expect("a sound");
    fs::write(scratch.path("scene.toml"), A_THEME).expect("a scene");

    let open = |scene: &str| {
        Stage::open(&gpu(), &scratch.path(scene), &folders, Game::default()).expect("a stage")
    };

    let mut silent = open("other.toml");

    silent.save(&slot, None).expect("it is being saved");
    silent.wait_for_its_saves().expect("it is saved");

    let mut stage = open("scene.toml");

    assert!(plays_the_theme(&mut stage));

    stage
        .go_to("other.toml", Game::default())
        .expect("another scene");

    assert!(plays_the_theme(&mut stage));

    stage.start_over(Game::default()).expect("it starts over");

    assert!(plays_the_theme(&mut stage));

    stage.load(&slot, Game::default()).expect("it comes back");

    assert!(!plays_the_theme(&mut stage));
}

#[test]
fn a_game_played_in_the_editor_records_for_as_long_as_it_is_open_there_and_leaves_the_persons_alone()
 {
    if gpu_is_skipped() {
        return;
    }

    let scratch = counting();
    let gpu = gpu();
    let path = scratch.path("scene.toml");

    let persons = Stage::open(&gpu, &path, &scratch.folders(), game_kept(&scratch));

    drop(persons.expect("a stage"));

    let kept = records(&scratch.folders());
    let written = fs::read_to_string(&kept[0]).expect("a record");

    let mut edited =
        Stage::open_to_edit(&gpu, &path, &scratch.folders(), Game::default()).expect("a stage");

    for run in 1..=2 {
        edited.play(Game::default()).expect("it is played");
        edited.advance(A_FRAME);

        assert_eq!(begun(&edited.game), Some(Said::Count(run)));

        edited.stop();
    }

    drop(edited);

    assert_eq!(fs::read_to_string(&kept[0]).expect("a record"), written);
}

#[test]
fn a_stage_played_by_itself_as_for_a_picture_neither_reads_nor_writes_a_record() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = counting();
    let gpu = gpu();
    let path = scratch.path("scene.toml");

    drop(Stage::open(&gpu, &path, &scratch.folders(), game_kept(&scratch)).expect("a stage"));

    let kept = records(&scratch.folders());
    let written = fs::read_to_string(&kept[0]).expect("a record");

    let by_itself = Stage::open(&gpu, &path, &scratch.folders(), Game::default()).expect("a stage");

    assert_eq!(begun(&by_itself.game), Some(Said::Count(1)));

    drop(by_itself);

    assert_eq!(fs::read_to_string(&kept[0]).expect("a record"), written);
}

#[test]
fn a_game_served_without_a_window_keeps_what_it_records() {
    let scratch = counting();

    for _ in 0..2 {
        let mut server =
            Server::open(&scratch.path("scene.toml"), 0, &scratch.folders()).expect("a server");

        server.steps();
    }

    assert_eq!(begun(&game_kept(&scratch)), Some(Said::Count(2)));
}

const A_PIECE_THAT_ENDS: &str = r#"
laurus = "scene"
version = 1

[entities.theme]
music = { loops = false }
script.file = "notes.rhai"

[entities.theme-short]
parent = "theme"
layer.file = "short.wav"
"#;
const NOTES_ITS_END: &str = r#"fn ends(what) { record("over", 1); }"#;

#[test]
fn the_music_of_a_game_served_without_a_window_ends_as_long_as_its_files_are() {
    let scratch = counting();

    fs::write(scratch.path("scene.toml"), A_PIECE_THAT_ENDS).expect("a scene");
    fs::write(scratch.path("notes.rhai"), NOTES_ITS_END).expect("a script");
    fs::write(scratch.path("short.wav"), a_hum(14_400)).expect("a sound");

    let mut server =
        Server::open(&scratch.path("scene.toml"), 0, &scratch.folders()).expect("a server");

    for _ in 0..90 {
        server.steps();
    }

    drop(server);

    let record = game_kept(&scratch).world.resource::<Record>().clone();

    assert_eq!(record.of("over"), Some(&Said::Count(1)));
}
