use std::{fs, time::Duration};

use laurus_asset::files;
use laurus_scene::{Id, Known, Lamp, Met, Place};

use super::{FIRST, Played, changes, names, project, said_of};
use crate::{
    course::Kept,
    export::{exported, packed_beside},
    game::Game,
    mods::{
        AmissOver, FoundOver, LeftOut, ModsOfAGame, ModsPlayed, Named, Note, lays_the_mods_of,
        met_by_a_folder, mods_checked_over,
    },
    project::Opened,
    saves::{Head, Saved},
    scenario::Scenario,
};

const WORDS: &str = "[greet]\nhello = \"Hello\"\nbye = \"Goodbye\"\n";
const PLAIN: &str =
    "laurus = \"scene\"\nversion = 1\n\n[entities.post]\nplace.at = [0.0, 0.0, 0.0]\n";

fn opened(played: &Played, saved: Option<Saved>) -> Scenario {
    let mut scenario =
        Scenario::open_undrawn(&played.scene(), &played.folders(), saved, Game::default())
            .expect("the game opens");

    scenario.advance(Duration::from_millis(17), &[]);

    scenario
}

fn is_there(scenario: &Scenario, text: &str) -> bool {
    scenario
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new(text).expect("an id"))
        .is_some()
}

fn part<T: bevy_ecs::component::Component + Clone>(scenario: &Scenario, text: &str) -> T {
    let world = &scenario.game.world;
    let entity = world
        .resource::<Known>()
        .entity(&Id::new(text).expect("an id"))
        .expect("it is there");

    world.get::<T>(entity).expect("the part").clone()
}

fn notes<'a>(played: &'a ModsPlayed, name: &str) -> &'a [Note] {
    &played
        .all()
        .iter()
        .find(|one| one.named.name == name)
        .expect("it is played")
        .notes
}

#[test]
fn two_mods_of_one_scene_both_hold_and_the_later_wins_where_they_meet() {
    let played = Played::with_mods();
    let bright = changes(
        "[entities.lamp.lamp]\nlumens = 90.0\n\n[added.fire]\nplace.at = [3.0, 0.0, 0.0]\n",
    );
    let dim = changes(
        "[entities.lamp.lamp]\nlumens = 5.0\nkelvin = 3000.0\n\n[entities.chest]\ngone = true\n\n[entities.nobody]\ngone = true\n",
    );

    played.adds("Bright", "", &[("first.changes.toml", &bright)]);
    played.adds("Dim", "", &[("first.changes.toml", &dim)]);
    played.turns_on_all();

    let mods = played.begins_well();
    let scenario = opened(&played, None);
    let lamp: Lamp = part(&scenario, "lamp");

    assert!(is_there(&scenario, "fire"));
    assert!(!is_there(&scenario, "chest"));
    assert!((lamp.lumens - 5.0).abs() < 1e-6);
    assert!((lamp.kelvin - 3000.0).abs() < 1e-6);
    assert!(notes(&mods, "Bright").is_empty());
    assert_eq!(
        notes(&mods, "Dim"),
        [
            Note::Met {
                file: "first.toml".to_owned(),
                met: Met::ByBoth {
                    at: "entities.lamp.lamp.lumens".to_owned(),
                    earlier: "Bright".to_owned()
                }
            },
            Note::Met {
                file: "first.toml".to_owned(),
                met: Met::NotThere {
                    at: "entities.nobody".to_owned(),
                    taken_by: None
                }
            },
        ]
    );
}

#[test]
fn whole_files_and_tables_of_words_are_laid_over_the_game() {
    let played = Played::of(
        &project("takes_mods = true\n"),
        &[("words/en.toml", WORDS), ("notes.txt", "of the game")],
    );
    let says = changes("[greet]\nhello = \"Well met\"\n");

    played.adds(
        "One",
        "",
        &[("notes.txt", "of one"), ("new.txt", "of one alone")],
    );
    played.adds(
        "Two",
        "",
        &[("notes.txt", "of two"), ("words/en.changes.toml", &says)],
    );
    played.turns_on_all();

    let mods = played.begins_well();
    let read = |file: &str| files::read_to_string(&played.game().join(file)).unwrap_or_default();
    let words: toml::Table = read("words/en.toml").parse().expect("a table");

    assert_eq!(read("notes.txt"), "of two");
    assert_eq!(read("new.txt"), "of one alone");
    assert_eq!(words["greet"]["hello"].as_str(), Some("Well met"));
    assert_eq!(words["greet"]["bye"].as_str(), Some("Goodbye"));
    assert_eq!(
        notes(&mods, "Two"),
        [Note::AlsoBroughtBy {
            file: "notes.txt".to_owned(),
            other: "One".to_owned()
        }]
    );
}

#[test]
fn nothing_of_a_mod_that_is_off_is_read_and_turning_it_off_takes_it_away() {
    let played = Played::with_mods();

    played.adds("One", "", &[("first.toml", PLAIN)]);

    assert!(names(&played.begins_well()).is_empty());
    assert!(is_there(&opened(&played, None), "lamp"));

    played.turns("One");
    played.begins_well();

    assert!(is_there(&opened(&played, None), "post"));

    played.turns("One");
    played.begins_well();

    assert!(is_there(&opened(&played, None), "lamp"));
}

#[test]
fn code_for_the_card_and_the_project_itself_are_not_let_in() {
    let played = Played::with_mods();
    let renamed = project("takes_mods = false\n");
    let changed = changes("name = \"Run\"\n");

    played.adds(
        "Shiny",
        "",
        &[
            ("materials/glow.slang", "nothing"),
            ("cooked/surfaces/abc", "nothing"),
            ("project.toml", &renamed),
            ("project.changes.toml", &changed),
            ("notes.txt", "let in"),
        ],
    );
    played.turns_on_all();

    let mods = played.begins_well();
    let is_file = |file: &str| files::is_file(&played.game().join(file));

    assert!(!is_file("materials/glow.slang"));
    assert!(!is_file("cooked/surfaces/abc"));
    assert!(is_file("notes.txt"));
    assert!(ModsOfAGame::around(&played.scene(), &played.folders()).is_some());
    assert_eq!(
        notes(&mods, "Shiny"),
        [
            Note::BringsCodeForTheCard,
            Note::BringsAProject,
            Note::CannotBeChanged {
                file: "project.toml".to_owned()
            }
        ]
    );
}

#[test]
fn a_game_that_takes_no_mods_lays_none_and_what_is_added_to_it_as_before() {
    let played = Played::of(&project(""), &[("notes.txt", "of the game")]);

    played.adds("Camp", "", &[("notes.txt", "of a mod")]);
    played.packs("walk/added/patch.laurus", &[("new.txt", "of the patch")]);
    fs::write(played.0.path("walk/walk"), "a program").expect("a program");

    let game = packed_beside(&played.0.path("walk/walk")).expect("the game");

    lays_the_mods_of(&played.scene(), &played.folders(), || {
        Ok(Game::default().registry().clone())
    })
    .expect("nothing to lay")
    .went_well();

    assert!(ModsOfAGame::around(&played.scene(), &played.folders()).is_none());
    assert!(ModsPlayed::over(&played.game()).is_none());
    assert_eq!(
        files::read_to_string(&game.join("notes.txt"))
            .ok()
            .as_deref(),
        Some("of the game")
    );
    assert_eq!(
        files::read_to_string(&game.join("new.txt")).ok().as_deref(),
        Some("of the patch")
    );
}

#[test]
fn mods_lie_over_what_is_added_without_a_word_of_being_one() {
    let played = Played::with_mods();

    played.packs(
        "walk/added/z-patch.laurus",
        &[("notes.txt", "of the patch"), ("new.txt", "of the patch")],
    );
    played.packs(
        "walk/added/garbled.laurus",
        &[
            ("pack.toml", "model = [\nno manifest"),
            ("old.txt", "of a garbled one"),
        ],
    );
    played.adds("Camp", "", &[("notes.txt", "of a mod")]);
    played.turns_on_all();
    played.begins_well();

    let read = |file: &str| files::read_to_string(&played.game().join(file)).ok();

    assert_eq!(read("notes.txt").as_deref(), Some("of a mod"));
    assert_eq!(read("new.txt").as_deref(), Some("of the patch"));
    assert_eq!(read("old.txt").as_deref(), Some("of a garbled one"));
}

#[test]
fn a_mod_that_breaks_the_first_scene_locks_nobody_out() {
    let played = Played::with_mods();

    played.adds(
        "Broken",
        "",
        &[("first.toml", "laurus = \"scene\"\nversion = 1\n[entities")],
    );
    played.turns_on_all();

    let (_trying, with) = played.begins();
    let fails = Scenario::open_undrawn(&played.scene(), &played.folders(), None, Game::default());

    assert_eq!(names(&with), ["Broken"]);
    assert!(fails.is_err());

    let without = played.begins_well();

    assert!(names(&without).is_empty());
    assert!(played.mods().has_failed());
    assert!(is_there(&opened(&played, None), "lamp"));
}

fn taken(played: &Played, scenario: &mut Scenario) -> std::path::PathBuf {
    let save = played.0.path("midway.toml");

    scenario
        .taken("first.toml", &Kept::default())
        .written_to(&save)
        .expect("a save");

    save
}

fn read(save: &std::path::Path) -> Saved {
    let game = Game::default();

    Saved::read(save, game.registry(), game.world.resource()).expect("a save")
}

#[test]
fn a_save_made_with_a_mod_loads_without_it_and_lets_go_of_what_it_brought() {
    let played = Played::with_mods();
    let brings = changes("[added.fire]\nplace.at = [3.0, 0.0, 0.0]\n");

    played.adds("Camp", "", &[("first.changes.toml", &brings)]);
    played.turns_on_all();
    played.begins_well();

    let mut scenario = opened(&played, None);

    for (text, x) in [("fire", 7.0), ("chest", 8.0)] {
        let entity = scenario
            .game
            .world
            .resource::<Known>()
            .entity(&Id::new(text).expect("an id"))
            .expect("it is there");

        scenario
            .game
            .world
            .get_mut::<Place>(entity)
            .expect("a place")
            .at[0] = x;
    }

    let save = taken(&played, &mut scenario);
    let camp = Named::said("Camp", "1.0").expect("a name");

    assert_eq!(Head::read(&save).mods, Some(vec![camp]));

    let with = opened(&played, Some(read(&save)));

    assert!((part::<Place>(&with, "fire").at[0] - 7.0).abs() < 1e-6);

    played.turns("Camp");
    played.begins_well();

    let mut without = opened(&played, Some(read(&save)));

    assert!(!is_there(&without, "fire"));
    assert!((part::<Place>(&without, "chest").at[0] - 8.0).abs() < 1e-6);

    let save = taken(&played, &mut without);

    assert_eq!(Head::read(&save).mods, Some(Vec::new()));

    played.turns("Camp");
    played.begins_well();

    assert!(is_there(&opened(&played, Some(read(&save))), "fire"));
}

#[test]
fn a_save_from_before_there_were_mods_loads_with_them() {
    let played = Played::with_mods();
    let save = played.0.write(
        "old.toml",
        b"laurus = \"save\"\nversion = 1\nscene = \"first.toml\"\n\n[changes]\n",
    );

    played.adds("Camp", "", &[]);
    played.turns_on_all();
    played.begins_well();

    assert_eq!(Head::read(&save).mods, None);
    assert!(is_there(&opened(&played, Some(read(&save))), "lamp"));
}

#[test]
fn an_exported_game_is_played_with_a_mod_put_beside_it() {
    let played = Played::with_mods();
    let from = played.0.path("project");
    let into = played.0.path("export");
    let program = played.0.write("program", b"a program");

    fs::create_dir_all(&from).expect("a folder");
    fs::write(from.join("project.toml"), project("takes_mods = true\n")).expect("a project");
    fs::write(from.join("first.toml"), FIRST).expect("a scene");
    exported(&from, &into, &played.folders(), &program).expect("an export");

    let brings = changes("[added.fire]\nplace.at = [3.0, 0.0, 0.0]\n");

    played.adds("Camp", "", &[("first.changes.toml", &brings)]);
    fs::create_dir_all(into.join("added")).expect("a folder");
    fs::copy(
        played.0.path("walk/added/Camp.laurus"),
        into.join("added/Camp.laurus"),
    )
    .expect("a mod");

    let game = packed_beside(&into.join("walk")).expect("the game");
    let scene = game.join("first.toml");
    let mut mods = ModsOfAGame::around(&scene, &played.folders()).expect("it takes mods");

    mods.turns(0);
    lays_the_mods_of(&scene, &played.folders(), || {
        Ok(Game::default().registry().clone())
    })
    .expect("the mods, laid")
    .went_well();

    let scenario = Scenario::open_undrawn(&scene, &played.folders(), None, Game::default())
        .expect("the game opens");

    assert!(is_there(&scenario, "fire"));
}

#[test]
fn a_folder_of_a_mod_is_checked_against_the_game() {
    let played = Played::with_mods();
    let folder = played.0.path("camp");
    let finds = changes("[entities.lamp.lamp]\nlumens = 3.0\n");
    let finds_nothing = changes("[entities.nobody]\ngone = true\n");

    fs::create_dir_all(folder.join("deeper")).expect("a folder");

    for (file, text) in [
        ("first.changes.toml", finds.as_str()),
        ("gone.changes.toml", finds.as_str()),
        ("garbled.changes.toml", "[["),
        ("deeper/first.changes.toml", finds_nothing.as_str()),
        ("deeper/first.toml", FIRST),
    ] {
        fs::write(folder.join(file), text).expect("a file");
    }

    let met = met_by_a_folder(&folder, &played.game(), Game::default().registry());

    assert_eq!(met["first.changes.toml"], Ok(Vec::new()));
    assert_eq!(
        met["gone.changes.toml"],
        Err(Note::NothingToChange {
            file: "gone.toml".to_owned()
        })
    );
    assert_eq!(
        met["garbled.changes.toml"],
        Err(Note::ChangesUnread {
            file: "garbled.changes.toml".to_owned()
        })
    );
    assert_eq!(
        met["deeper/first.changes.toml"],
        Ok(vec![Met::NotThere {
            at: "entities.nobody".to_owned(),
            taken_by: None
        }])
    );
}

#[test]
fn several_mods_checked_over_a_game_report_clashes_needs_odds_and_unfit_packs_beside_folders() {
    let played = Played::with_mods();
    let opened = Opened::at(&played.game()).expect("the game");
    let registry = Game::default().registry().clone();

    let bright = changes("[entities.lamp.lamp]\nlumens = 90.0\n");
    let dim = changes("[entities.lamp.lamp]\nlumens = 5.0\n");

    played.adds("Bright", "", &[("first.changes.toml", &bright)]);

    let bright_pack = played.0.path("walk/added/Bright.laurus");
    let dim_folder = played.0.path("dim");

    fs::create_dir_all(&dim_folder).expect("a folder");
    fs::write(dim_folder.join("pack.toml"), said_of("Dim", "1.0", "")).expect("a manifest");
    fs::write(dim_folder.join("first.changes.toml"), &dim).expect("changes");

    let clash = mods_checked_over(
        &[bright_pack.clone(), dim_folder.clone()],
        &opened,
        &registry,
    );

    assert_eq!(clash.files, 2);
    assert_eq!(clash.how_many_fail(), 0);
    assert_eq!(
        clash.findings,
        [FoundOver {
            mod_name: "Dim".to_owned(),
            is: AmissOver::Note(Note::Met {
                file: "first.changes.toml".to_owned(),
                met: Met::ByBoth {
                    at: "entities.lamp.lamp.lumens".to_owned(),
                    earlier: "Bright".to_owned(),
                },
            }),
        }]
    );
    assert_eq!(
        clash.findings[0].to_string(),
        "Dim: entities.lamp.lamp.lumens of first.changes.toml is changed by Bright too; Dim wins"
    );

    let needs_bright = played.0.path("needs-bright");

    fs::create_dir_all(&needs_bright).expect("a folder");
    fs::write(
        needs_bright.join("pack.toml"),
        said_of("Camp", "1.0", "needs = [\"Bright\"]\n"),
    )
    .expect("a manifest");

    let missing_need = mods_checked_over(std::slice::from_ref(&needs_bright), &opened, &registry);

    assert_eq!(missing_need.how_many_fail(), 1);
    assert_eq!(
        missing_need.findings,
        [FoundOver {
            mod_name: "Camp".to_owned(),
            is: AmissOver::LeftOut(LeftOut::Lacks {
                needs: "Bright".to_owned(),
            }),
        }]
    );

    for order in [
        [needs_bright.clone(), bright_pack.clone()],
        [bright_pack.clone(), needs_bright],
    ] {
        let met = mods_checked_over(&order, &opened, &registry);

        assert_eq!(met.how_many_fail(), 0, "{order:?}");
        assert!(met.findings.is_empty(), "{order:?}");
    }

    let dark_folder = played.0.path("dark");

    fs::create_dir_all(&dark_folder).expect("a folder");
    fs::write(
        dark_folder.join("pack.toml"),
        said_of("Dark", "1.0", "cannot_be_with = [\"Bright\"]\n"),
    )
    .expect("a manifest");

    let at_odds = mods_checked_over(&[bright_pack, dark_folder], &opened, &registry);

    assert_eq!(at_odds.how_many_fail(), 1);
    assert_eq!(
        at_odds.findings,
        [FoundOver {
            mod_name: "Dark".to_owned(),
            is: AmissOver::LeftOut(LeftOut::CannotBeWith {
                other: "Bright".to_owned(),
            }),
        }]
    );

    let missing_folder = played.0.path("ghost");
    let unread = mods_checked_over(&[missing_folder], &opened, &registry);

    assert_eq!(unread.how_many_fail(), 1);
    assert_eq!(
        unread.findings,
        [FoundOver {
            mod_name: "ghost".to_owned(),
            is: AmissOver::LeftOut(LeftOut::Unreadable),
        }]
    );
}
