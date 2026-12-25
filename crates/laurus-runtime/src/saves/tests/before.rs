use std::{
    env, fs,
    path::Path,
    process,
    sync::atomic::{AtomicU32, Ordering},
};

use laurus_scene::{Id, headed};

use super::super::{
    KIND, STEPS, Saves,
    before::{before, next, written_over},
};
use crate::{error::Error, game::Game};

fn scratch_saves() -> Saves {
    static MADE: AtomicU32 = AtomicU32::new(0);

    let folder = env::temp_dir().join(format!(
        "laurus-kept-before-{}-{}",
        process::id(),
        MADE.fetch_add(1, Ordering::Relaxed)
    ));

    fs::remove_dir_all(&folder).ok();
    fs::create_dir_all(&folder).expect("a folder");

    Saves::of_the_game_of(Path::new("/game/first.toml"), None, &folder)
}

fn saved_in(scene: &str) -> String {
    format!("{}scene = \"{scene}\"\n\n[changes]\n", headed(KIND, STEPS))
}

fn slot() -> Id {
    Id::new("one").expect("an id")
}

fn writes(saves: &Saves, scene: &str) {
    written_over(&saves.path(&slot()), saved_in(scene).as_bytes()).expect("written");
}

fn scene_loaded(saves: &Saves) -> String {
    let game = Game::default();

    saves
        .read(&slot(), game.registry(), game.world.resource())
        .expect("a save that reads")
        .scene
}

fn listed(saves: &Saves) -> Vec<String> {
    saves.all().into_iter().map(|(name, _)| name).collect()
}

#[test]
fn a_save_written_over_is_kept_beside_it_one_deep_and_listed_once() {
    let saves = scratch_saves();
    let path = saves.path(&slot());

    writes(&saves, "first.toml");

    assert!(!before(&path).exists());

    writes(&saves, "second.toml");
    writes(&saves, "third.toml");

    assert_eq!(
        fs::read_to_string(&path).expect("the newest"),
        saved_in("third.toml")
    );
    assert_eq!(
        fs::read_to_string(before(&path)).expect("the one before"),
        saved_in("second.toml")
    );
    assert!(!next(&path).exists());
    assert_eq!(listed(&saves), ["one"]);
    assert_eq!(scene_loaded(&saves), "third.toml");
}

#[test]
fn the_one_before_is_listed_and_loaded_where_the_newest_is_cut_short_or_gone() {
    let saves = scratch_saves();
    let path = saves.path(&slot());

    writes(&saves, "first.toml");
    writes(&saves, "second.toml");

    let cut = &saved_in("second.toml")[..20];

    fs::write(&path, cut).expect("a save cut short");

    assert_eq!(scene_loaded(&saves), "first.toml");
    assert_eq!(listed(&saves), ["one"]);
    assert_eq!(saves.head_of(&slot()).scene.as_deref(), Some("first.toml"));

    fs::remove_file(&path).expect("no newest");

    assert_eq!(scene_loaded(&saves), "first.toml");
    assert_eq!(listed(&saves), ["one"]);
    assert_eq!(saves.head_of(&slot()).scene.as_deref(), Some("first.toml"));
}

#[test]
fn a_save_that_does_not_read_never_takes_the_place_of_the_one_before() {
    let saves = scratch_saves();
    let path = saves.path(&slot());

    writes(&saves, "first.toml");
    writes(&saves, "second.toml");
    fs::write(&path, "cut").expect("a save cut short");
    writes(&saves, "third.toml");

    assert_eq!(
        fs::read_to_string(before(&path)).expect("the one before"),
        saved_in("first.toml")
    );
    assert_eq!(scene_loaded(&saves), "third.toml");
}

#[test]
fn a_write_that_fails_midway_leaves_both_saves_as_they_were() {
    let saves = scratch_saves();
    let path = saves.path(&slot());
    let both = || [&path, &before(&path)].map(|save| fs::read_to_string(save).expect("a save"));

    writes(&saves, "first.toml");
    writes(&saves, "second.toml");

    let as_they_were = both();

    fs::create_dir(next(&path)).expect("a folder in the way");
    fs::write(next(&path).join("held"), "").expect("held");

    let refused = written_over(&path, saved_in("third.toml").as_bytes());

    assert!(matches!(refused, Err(Error::Asset { .. })), "{refused:?}");
    assert_eq!(both(), as_they_were);
}

#[test]
fn removing_a_save_removes_the_one_before_it() {
    let saves = scratch_saves();
    let path = saves.path(&slot());

    writes(&saves, "first.toml");
    writes(&saves, "second.toml");

    assert!(saves.forget(&slot()));
    assert!(!path.exists() && !before(&path).exists());
    assert!(listed(&saves).is_empty());

    writes(&saves, "first.toml");
    writes(&saves, "second.toml");
    fs::remove_file(&path).expect("no newest");

    assert!(saves.forget(&slot()));
    assert!(!before(&path).exists());
    assert!(!saves.forget(&slot()));
}
