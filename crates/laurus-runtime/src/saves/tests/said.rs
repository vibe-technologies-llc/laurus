use std::{collections::BTreeMap, fs, time::Duration};

use bevy_ecs::world::World;
use glam::DVec3;
use laurus_fuzz::Scratch;
use laurus_scene::{Clock, Id, Registry};
use laurus_script::{DEEPEST_VALUE, Later, Said};

use super::waiting::Playing;
use crate::saves::{Head, PlayedBefore, Saved, Saves, time_played};

const STILL: &str = "fn told(what, with_it) {}\n";
const FRAMES: usize = 20;
const OF_THE_OLD_FORM: &str = r#"laurus = "save"
version = 1
dice = 4
later = [[2.0, "box", "once", "scene = no, it is text"]]
scene = "scene.toml"
seconds = 7.5

[changes]
"#;

fn said_table(entries: &[(&str, Said)]) -> BTreeMap<String, Said> {
    entries
        .iter()
        .map(|(name, said)| ((*name).to_owned(), said.clone()))
        .collect()
}

fn head_of(save: &[u8]) -> Head {
    let scratch = Scratch::made();

    scratch.write("save.toml", save);

    Head::read(&scratch.path("save.toml"))
}

fn saved_saying(says: Option<&BTreeMap<String, Said>>) -> String {
    Playing::begun(None, STILL).plays(FRAMES).saves_saying(says)
}

#[test]
fn a_save_says_at_its_start_the_scene_the_time_and_what_was_given() {
    let says = said_table(&[
        ("chapter", Said::Count(3)),
        ("where", Said::Text("the\nmill\nscene = \"x\"".to_owned())),
        ("at", Said::Vector(DVec3::new(1.0, 2.0, 3.0))),
        (
            "list",
            Said::List(vec![Said::Flag(true), Said::Number(0.5)]),
        ),
        ("within", Said::Table(said_table(&[("a b", Said::Nothing)]))),
    ]);

    let save = saved_saying(Some(&says));
    let head = head_of(save.as_bytes());

    assert_eq!(head.scene.as_deref(), Some("scene.toml"));
    assert_eq!(head.says, Some(says));

    let played = head.played.expect("how long");

    assert!(played >= Duration::from_secs(2), "{played:?}");
    assert!(save.find("says = ").expect("said") < save.find("[changes]").expect("changes"));
}

#[test]
fn what_is_said_as_deep_as_a_script_can_go_comes_back() {
    let mut deepest = Said::Count(1);

    for _ in 0..DEEPEST_VALUE - 2 {
        deepest = Said::Table(said_table(&[("in", deepest)]));
    }

    let says = said_table(&[("deep", deepest)]);
    let save = saved_saying(Some(&says));

    assert_eq!(head_of(save.as_bytes()).says, Some(says));
    assert!(Saved::understood(&save, &Registry::default()).is_ok());
}

#[test]
fn a_save_with_nothing_said_has_nothing_said() {
    let head = head_of(saved_saying(None).as_bytes());

    assert_eq!(head.says, None);
    assert!(head.scene.is_some() && head.played.is_some());
}

#[test]
fn a_save_whose_head_is_torn_is_listed_with_nothing_known_of_it() {
    let says = said_table(&[("name", Said::Text("long enough to be cut".to_owned()))]);
    let save = saved_saying(Some(&says));
    let cut = save.find("long enough").expect("it is there") + 4;

    let scratch = Scratch::made();
    let saves = Saves::of_the_game_of(
        &scratch.path("game/scene.toml"),
        None,
        &scratch.path("saves"),
    );
    let slot = Id::new("torn").expect("an id");

    fs::create_dir_all(saves.folder()).expect("a folder");
    fs::write(saves.path(&slot), &save.as_bytes()[..cut]).expect("a torn save");

    assert_eq!(saves.all().len(), 1);
    assert_eq!(saves.head_of(&slot), Head::default());
}

#[test]
fn a_head_larger_than_may_be_or_that_is_no_head_is_not_read() {
    let save = saved_saying(None);
    let declared = save
        .lines()
        .find(|line| line.starts_with("head_bytes"))
        .expect("declared");

    let unread = [
        save.replace(declared, "head_bytes = 40000"),
        save.replace(declared, "head_bytes = -1"),
        save.replace(declared, "head_bytes = 18446744073709551615"),
        save.replace(declared, "head_bytes = 3"),
        String::new(),
    ];

    for text in unread {
        assert_eq!(head_of(text.as_bytes()), Head::default(), "{text}");
    }

    let large = format!(
        "laurus = \"save\"\nversion = 1\nhead_bytes = 40000\nscene = \"a\"\nx = \"{}\"\n",
        "y".repeat(50_000)
    );

    assert_eq!(head_of(large.as_bytes()), Head::default());
}

#[test]
fn a_save_from_before_heads_is_listed_with_its_scene_and_nothing_else() {
    let head = head_of(OF_THE_OLD_FORM.as_bytes());

    assert_eq!(head.scene.as_deref(), Some("scene.toml"));
    assert_eq!((head.played, head.says), (None, None));

    let later_than_is_read = format!(
        "laurus = \"save\"\nversion = 1\nbig = \"{}\"\nscene = \"a.toml\"\n\n[changes]\n",
        "y".repeat(50_000)
    );

    assert_eq!(head_of(later_than_is_read.as_bytes()), Head::default());
}

#[test]
fn a_save_from_before_heads_counts_from_what_its_clock_says() {
    let back = Playing::begun(Some(OF_THE_OLD_FORM), STILL).plays(FRAMES);
    let clock = back.game.world.resource::<Clock>().since_the_start;

    assert!(clock >= Duration::from_secs_f64(9.5), "{clock:?}");
    assert_eq!(time_played(&back.game.world), clock);
    assert_eq!(back.game.world.resource::<Later>().waiting.len(), 0);
}

#[test]
fn time_played_is_summed_through_a_save_taken_up() {
    let mut before = Playing::begun(None, STILL).plays(FRAMES);

    before
        .game
        .world
        .insert_resource(PlayedBefore(Duration::from_secs(100)));

    let save = before.saves();
    let back = Playing::begun(Some(&save), STILL).plays(FRAMES);
    let played = time_played(&back.game.world);
    let expected = Duration::from_secs(104);

    assert!(
        played.abs_diff(expected) < Duration::from_millis(50),
        "{played:?}"
    );
}

#[test]
fn a_game_that_has_no_clock_to_add_to_has_played_nothing() {
    let mut world = World::new();

    world.init_resource::<Clock>();

    assert_eq!(time_played(&world), Duration::ZERO);
}
