use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
    time::Duration,
};

use laurus_net::Key;
use laurus_scene::{Id, Known, Name, Place, Scene, Written};
use laurus_script::{Faults, Script, Scripts};

use super::{
    Answer, Given, LineAsked, Lines, Typed,
    typed::{FILE, LONGEST_LINE, MOST_KEPT},
    what_helps,
};
use crate::{
    game::{Game, Taped},
    net::{Net, Role},
};

const A_FRAME: Duration = Duration::from_millis(16);
const COUNTS: &str = "
let steps = 0;

fn each_step(seconds) { steps += 1; }

fn doubled(number) { number * 2 }
";

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn scratch(named: &str) -> Scratch {
    let folder = env::temp_dir().join(format!("laurus-{named}-{}", process::id()));

    fs::create_dir_all(&folder).expect("a folder");

    Scratch(folder)
}

fn id(name: &str) -> Id {
    Id::new(name).expect("an id")
}

fn at(place: [f64; 3]) -> Written {
    Written::default().with(&Place {
        at: place,
        ..Place::default()
    })
}

fn scene() -> Scene {
    Scene {
        entities: [
            (
                id("counter"),
                at([1.0, 0.0, 0.0]).with(&Script {
                    file: "counts.rhai".into(),
                    ..Script::default()
                }),
            ),
            (id("door"), at([0.0, 0.0, -6.0])),
        ]
        .into(),
        ..Scene::default()
    }
}

fn played() -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("counts.rhai", COUNTS)
        .expect("a script");
    game.begin(&scene()).expect("a scene");
    game.advance(A_FRAME);

    game
}

fn asks(game: &mut Game, says: &str, to: Option<&str>) {
    game.world.resource_mut::<Lines>().asks(LineAsked {
        says: says.to_owned(),
        to: to.map(id),
    });
}

fn answered(game: &mut Game, says: &str, to: Option<&str>) -> Answer {
    asks(game, says, to);
    game.advance(A_FRAME);

    let mut answers = game.world.resource_mut::<Lines>().take_answers();

    assert_eq!(answers.len(), 1);

    answers.remove(0)
}

fn gives(game: &mut Game, says: &str, to: Option<&str>) -> Given {
    answered(game, says, to).gives
}

fn value(says: &str) -> Given {
    Given::Value(says.to_owned())
}

fn place_of(game: &Game, name: &str) -> [f64; 3] {
    let entity = game
        .world
        .resource::<Known>()
        .entity(&id(name))
        .expect("it stands");

    game.world.get::<Place>(entity).expect("a place").at
}

fn typed(settings: &Path, lines: &[&str]) -> Typed {
    let mut typed = Typed::by_this_person(settings);

    for line in lines {
        typed.adds(line);
    }

    typed
}

#[test]
fn a_line_reads_and_changes_the_world_as_a_script_of_whom_it_is_for() {
    let mut game = played();

    assert_eq!(
        gives(&mut game, "me.place.at.z", Some("door")),
        value("-6.0")
    );
    assert_eq!(
        gives(&mut game, "doubled(21)", Some("counter")),
        value("42")
    );
    assert_eq!(
        gives(
            &mut game,
            "me.place.at.y = 3; let one = find(\"counter\"); one.name = \"told\";",
            Some("door")
        ),
        Given::Nothing
    );
    assert_eq!(place_of(&game, "door"), [0.0, 3.0, -6.0]);

    let counter = game.world.resource::<Known>().entity(&id("counter"));

    assert_eq!(
        counter.and_then(|counter| game.world.get::<Name>(counter)),
        Some(&Name("told".to_owned()))
    );
}

#[test]
fn a_line_for_no_one_or_for_who_is_gone_is_the_scenes_own() {
    let mut game = played();

    assert_eq!(
        gives(
            &mut game,
            "let door = find(\"door\"); door.place.at.x = 2;",
            None
        ),
        Given::Nothing
    );
    assert_eq!(place_of(&game, "door"), [2.0, 0.0, -6.0]);
    assert_eq!(gives(&mut game, "1 + 1", Some("no-one")), value("2"));
}

#[test]
fn what_a_line_lets_and_prints_is_there_for_the_next() {
    let mut game = played();

    let printed = answered(
        &mut game,
        "let door = find(\"door\"); print(\"found\");",
        None,
    );

    assert_eq!(printed.printed, ["found"]);
    assert_eq!(printed.gives, Given::Nothing);
    assert_eq!(gives(&mut game, "door.place.at.z", None), value("-6.0"));
}

#[test]
fn an_endless_line_is_stopped_and_a_wrong_one_told_with_its_place_while_the_game_goes_on() {
    let mut game = played();

    let Given::Wrong(endless) = gives(&mut game, "loop { }", Some("counter")) else {
        panic!("it is stopped");
    };
    let Given::Wrong(misspelt) = gives(&mut game, "1 + ;", None) else {
        panic!("it cannot be read");
    };
    let Given::Wrong(unknown) = gives(&mut game, "let a = 1; nobody()", None) else {
        panic!("it goes wrong");
    };

    assert!(endless.starts_with("console:1:"), "{endless}");
    assert!(misspelt.starts_with("console:1:5: "), "{misspelt}");
    assert!(unknown.starts_with("console:1:12: "), "{unknown}");

    let steps = gives(&mut game, "steps", Some("counter"));

    for _ in 0..5 {
        game.advance(A_FRAME);
    }

    assert_ne!(gives(&mut game, "steps", Some("counter")), steps);
    assert!(game.world.resource::<Faults>().0.is_empty());
}

#[test]
fn a_line_is_run_while_the_game_is_paused_and_may_let_it_go_on() {
    let mut game = played();

    assert_eq!(gives(&mut game, "pause()", None), Given::Nothing);

    let steps = gives(&mut game, "steps", Some("counter"));

    assert_eq!(gives(&mut game, "steps", Some("counter")), steps);
    assert_eq!(gives(&mut game, "is_paused()", None), value("true"));
    assert_eq!(gives(&mut game, "go_on()", None), Given::Nothing);

    game.advance(A_FRAME);

    assert_ne!(gives(&mut game, "steps", Some("counter")), steps);
}

#[test]
fn a_game_played_back_runs_the_lines_that_were_typed_into_it() {
    let mut game = played();

    game.record();

    for (frame, line) in [
        "",
        "me.place.at.x += 1;",
        "",
        "wrong(",
        "me.place.at.y = steps;",
    ]
    .into_iter()
    .enumerate()
    {
        if !line.is_empty() {
            asks(&mut game, line, Some("counter"));
        }

        game.advance(A_FRAME * (1 + frame as u32));
    }

    let tape: Vec<Taped> = game.recorded();
    let mut again = played();

    for taped in &tape {
        again.replay(taped);
    }

    assert_eq!(place_of(&game, "counter")[0], 2.0);
    assert_eq!(place_of(&game, "counter"), place_of(&again, "counter"));
}

#[test]
fn a_line_of_one_who_joined_is_refused_unless_the_game_says_so() {
    let mut game = played();

    game.world.insert_resource(
        Net::of(
            Role::Joins {
                at: ([127, 0, 0, 1], 9).into(),
                expects: None,
            },
            Key::new().expect("a key"),
        )
        .expect("joining"),
    );

    assert_eq!(
        gives(
            &mut game,
            "let door = find(\"door\"); door.place.at.x = 2;",
            None
        ),
        Given::RefusedToWhoJoined
    );
    assert_eq!(place_of(&game, "door"), [0.0, 0.0, -6.0]);

    game.world
        .resource_mut::<Lines>()
        .are_also_of_who_joined(true);

    assert_eq!(gives(&mut game, "1 + 1", None), value("2"));
}

#[test]
fn a_value_is_written_on_one_line_and_a_long_one_is_cut_short() {
    let mut game = played();

    let Given::Value(list) = gives(&mut game, "[1, #{ near: 2 }, \"three\"]", None) else {
        panic!("a list");
    };
    let Given::Value(long) = gives(
        &mut game,
        "let long = \"\"; for one in 0..2000 { long += \"é\"; } long",
        None,
    ) else {
        panic!("a text");
    };

    assert!(list.contains("near: 2"), "{list}");
    assert!(!list.contains('\n'));
    assert!(long.chars().count() < 700);
    assert!(long.ends_with('…'));
}

#[test]
fn what_helps_offers_the_verbs_and_what_whom_the_line_is_for_holds() {
    let mut game = played();

    let scripting = game.scripting();

    let mut labels = |line: &str| -> Vec<String> {
        what_helps(
            &mut game.world,
            &scripting,
            (line, line.len()),
            Some(&id("counter")),
        )
        .offers
        .offers
        .into_iter()
        .map(|offer| offer.label)
        .collect()
    };

    assert!(labels("draw_l").contains(&"draw_line".to_owned()));
    assert!(labels("ste").contains(&"steps".to_owned()));
    assert!(labels("doub").contains(&"doubled".to_owned()));
    assert!(labels("me.pla").contains(&"place".to_owned()));
    assert!(labels("").is_empty());
}

#[test]
fn lines_typed_come_back_another_day_with_one_typed_again_last() {
    let scratch = scratch("typed");

    typed(
        &scratch.0,
        &["say(\"\\\"hé\\\"\")", "1 + 1", " ", "say(\"\\\"hé\\\"\")"],
    );

    let again = typed(&scratch.0, &[]);

    assert_eq!(again.lines(), ["1 + 1", "say(\"\\\"hé\\\"\")"]);

    let left: Vec<_> = fs::read_dir(&scratch.0)
        .expect("a folder")
        .map(|entry| entry.expect("a file").file_name())
        .collect();

    assert_eq!(left, [FILE]);
}

#[test]
fn only_so_many_lines_of_so_many_letters_are_kept() {
    let scratch = scratch("typed-many");
    let too_long = "1".repeat(LONGEST_LINE + 1);

    let mut typed = typed(&scratch.0, &[&too_long]);

    assert!(typed.lines().is_empty());

    for number in 0..MOST_KEPT + 5 {
        typed.adds(&number.to_string());
    }

    assert_eq!(typed.lines().len(), MOST_KEPT);
    assert_eq!(typed.lines()[0], "5");

    let one_more = format!(
        "laurus = \"console\"\nversion = 1\nlines = [{}]\n",
        "\"a\", ".repeat(MOST_KEPT + 1)
    );

    assert_eq!(Typed::read(&one_more).expect("a file").len(), MOST_KEPT);
}

#[test]
fn a_damaged_file_of_lines_is_passed_over_and_left_as_it_is() {
    let scratch = scratch("typed-damaged");
    let file = scratch.0.join(FILE);

    for damaged in [
        "lines = [",
        "laurus = \"scene\"\nversion = 1\n",
        "laurus = \"console\"\nversion = 99\n",
    ] {
        fs::write(&file, damaged).expect("a file");

        let mut typed = typed(&scratch.0, &[]);

        assert!(typed.lines().is_empty());

        typed.adds("1 + 1");

        assert_eq!(typed.lines(), ["1 + 1"]);
        assert_eq!(fs::read_to_string(&file).expect("a file"), damaged);
    }
}
