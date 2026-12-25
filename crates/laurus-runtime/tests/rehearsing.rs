use std::{
    collections::BTreeSet,
    env, fs,
    num::NonZeroUsize,
    path::{Path, PathBuf},
    time::Duration,
};

use glam::DVec3;
use laurus_input::{Acts, TurnsBy};
use laurus_platform::{Motion, PadId, Position};
use laurus_runtime::{
    Bound, Came, Deck, Error, Event, Fell, Game, Key, Opened, Press, Rehearsal, Rehearsed, Result,
    Scenario, Stops, Tape, TestTurn, TestsChosen, block_into,
};
use laurus_scene::{Id, Known, Standing};
use laurus_script::{Claimed, VERBS_OF_TESTS};

use crate::staging::Scratch;

const AS_NEAR_AS_TURNING_ROUNDS: f64 = 1e-3;

const PROJECT: &str = r#"
laurus = "project"
version = 2
name = "Tested"
opens = "yard.toml"
flight = false
"#;

const YARD: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.someone]
place.at = [0.0, 0.02, 10.0]
walker = {}
person.is_played = true

[entities.eyes]
parent = "someone"
place.at = [0.0, 1.6, 0.0]
view = {}
carried = {}

[entities.gate]
place.at = [0.0, 0.0, -6.0]
script.file = "gate.rhai"
"#;

const A_FLOOR: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
solid.size = [40.0, 1.0, 40.0]
"#;

const GATE: &str = r#"
let opened = 0;

fn begins() { asks("open", "KeyG"); }

fn told(what, about) {
    if what == "break" { this_is_not_there(); }

    me.name = what;
}

fn each_step(seconds) {
    if pressed("open") { opened += 1; me.place.bearing = 90.0 * opened; }
    if player() != () && player().place.at.z < 5.0 { me.name = "someone came"; }
}
"#;

const HOLDS: &str = r#"
use "tests/helps/walks.rhai";

fn the_gate_opens() {
    let gate = find("gate");

    claim_near(gate.place.bearing, 0.0, 0.01);
    tap("open");
    claim_near(gate.place.bearing, 90.0, 0.01);
}

fn who_walks_there_is_met() {
    let someone = find("someone");

    walks_ahead();

    let took = wait_until(find("gate").name == "someone came", 10.0);

    claim(took > 1.0);
    claim_near(someone.place.at.x, 0.0, 0.01);
    wait(1.0);
    claim(someone.place.at.z < 5.0);
}
"#;

const HELPS: &str = r#"
fn walks_ahead() { stick("walk", 0.0, 1.0); }

fn is_right(number) { claim_equal(number, 3); }
"#;

struct Project {
    scratch: Scratch,
}

impl Project {
    fn holding(files: &[(&str, &str)]) -> Self {
        let project = Self {
            scratch: Scratch::with_a_scene(),
        };

        for (file, text) in [
            ("project.toml", PROJECT),
            ("yard.toml", YARD),
            ("gate.rhai", GATE),
        ]
        .into_iter()
        .chain(files.iter().copied())
        {
            project.holds(file, text);
        }

        project
    }

    fn holds(&self, file: &str, text: &str) {
        let path = self.scratch.path(file);

        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, text).expect("a file");
    }

    fn rehearsal(&self) -> Rehearsal {
        let opened = Opened::at(&self.scratch.path("")).expect("a project");

        Rehearsal::of(opened, &self.scratch.folders(), || Ok(Game::default())).expect("a rehearsal")
    }

    fn plays(&self, named: Option<&str>) -> Result<Vec<Rehearsed>> {
        self.rehearsal().plays(named, |_| {})
    }

    fn only(&self) -> Rehearsed {
        let mut all = self.plays(None).expect("tests");

        assert_eq!(all.len(), 1);
        all.remove(0)
    }
}

fn why(rehearsed: &Rehearsed) -> String {
    rehearsed
        .came
        .fell()
        .map_or_else(String::new, ToString::to_string)
}

fn fell_of(files: &[(&str, &str)]) -> Rehearsed {
    let rehearsed = Project::holding(files).only();

    assert!(rehearsed.came.fell().is_some(), "it held");
    rehearsed
}

#[test]
fn what_holds_is_said_to_hold_case_by_case_in_the_order_it_is_written() {
    let project = Project::holding(&[
        ("tests/gate.rhai", HOLDS),
        ("tests/helps/walks.rhai", HELPS),
    ]);

    let all = project.plays(None).expect("tests");

    for rehearsed in &all {
        assert!(rehearsed.came.fell().is_none(), "{}", why(rehearsed));
    }

    assert!(
        all.iter()
            .map(|rehearsed| (rehearsed.file.as_str(), rehearsed.case.as_deref()))
            .eq([
                ("tests/gate.rhai", Some("the_gate_opens")),
                ("tests/gate.rhai", Some("who_walks_there_is_met")),
            ])
    );
    assert!(all[1].seconds > 2.0);
}

#[test]
fn a_claim_that_does_not_hold_is_told_by_its_file_its_line_both_values_and_the_moment() {
    let project = Project::holding(&[
        (
            "tests/gate.rhai",
            "use \"helps/walks.rhai\";\n\nfn fails() {\n    wait(1.5);\n    claim_near(find(\"gate\").place.bearing, 90.0, 0.5);\n    wait(100.0);\n}\n\nfn holds() { claim(true); }\n\nfn fails_afar() { is_right(4); }",
        ),
        ("tests/helps/walks.rhai", HELPS),
    ]);

    let all = project.plays(None).expect("tests");
    let [near, holds, afar] = all.as_slice() else {
        panic!("{all:?}");
    };

    assert_eq!(
        why(near),
        "tests/gate.rhai:5:5, 1.50 seconds in\nclaim_near(find(\"gate\").place.bearing, 90.0, 0.5);\nfound  0.0\nwanted 90.0, within 0.5"
    );
    assert!(holds.came.fell().is_none());
    assert!(
        matches!(
            afar.came.fell(),
            Some(Fell::Missed(missed))
                if missed.file == "helps/walks.rhai"
                    && missed.at.line == 4
                    && matches!(missed.claimed, Claimed::Another { .. })
        ),
        "{afar:?}"
    );
}

#[test]
fn a_fault_of_the_games_own_script_fails_the_case_with_the_place_it_is_at() {
    let fell = fell_of(&[(
        "tests/gate.rhai",
        "fn it_breaks() {\n    tell(find(\"gate\"), \"break\");\n    wait(3.0);\n    claim(false);\n}",
    )]);

    let told = why(&fell);

    assert!(told.starts_with("gate.rhai:7:"), "{told}");
    assert!(told.contains("this_is_not_there();"), "{told}");
    assert!(fell.seconds < 0.1);
}

#[test]
fn a_fault_as_the_scene_begins_or_a_script_that_cannot_be_read_fails_the_case_too() {
    let begins = fell_of(&[
        ("gate.rhai", "fn begins() {\n    nobody.place;\n}"),
        ("tests/gate.rhai", "fn it_begins() { wait(1.0); }"),
    ]);
    let unread = fell_of(&[
        ("gate.rhai", "fn begins() {"),
        ("tests/gate.rhai", "fn it_begins() { wait(1.0); }"),
    ]);

    assert!(why(&begins).starts_with("gate.rhai:2:"), "{}", why(&begins));
    assert!(
        matches!(unread.came.fell(), Some(Fell::NotBegun { .. })),
        "{unread:?}"
    );
    assert!(why(&unread).contains("gate.rhai"), "{}", why(&unread));
}

#[test]
fn a_test_that_goes_wrong_itself_or_never_ends_is_ended_and_the_others_go_on() {
    let project = Project::holding(&[
        ("yard.toml", A_FLOOR),
        (
            "tests/gate.rhai",
            "fn asks_for_nothing() {\n    press(\"fly-away\");\n}\nfn leans_a_button() { stick(\"leap\", 0, 1); }\nfn never_ends() {\n    loop { wait(1.0); wait(599.5); }\n}\nfn turns() {\n    let x = 0;\n    loop { x += 1; }\n}\nfn goes_on() { claim(true); }",
        ),
    ]);

    let all = project.plays(None).expect("tests");
    let told: Vec<String> = all.iter().map(why).collect();

    assert!(told[0].starts_with("tests/gate.rhai:2:"), "{}", told[0]);
    assert!(
        told[0].contains("fly-away") && told[0].contains("leap"),
        "{}",
        told[0]
    );
    assert!(told[1].contains("leap is a button"), "{}", told[1]);
    assert!(told[2].contains("at most 600 seconds"), "{}", told[2]);
    assert!(told[3].starts_with("tests/gate.rhai:8:"), "{}", told[3]);
    assert_eq!(told[4], "");
    assert_eq!(all[2].seconds.round(), 1.0);
}

#[test]
fn a_test_comes_to_the_same_twice_and_at_any_number_of_frames_a_second() {
    let project = Project::holding(&[
        ("tests/gate.rhai", HOLDS),
        ("tests/helps/walks.rhai", HELPS),
        (
            "tests/where.rhai",
            "fn where_it_comes_to() {\n    stick(\"walk\", 0.3, 1.0);\n    wait(0.7);\n    tap(\"leap\");\n    wait(1.3);\n    let at = find(\"someone\").place.at;\n    print(`${at.x} ${at.y} ${at.z}`);\n}",
        ),
    ]);
    let at = |frames: Option<u32>| {
        let mut rehearsal = project.rehearsal();

        if let Some(frames) = frames {
            rehearsal = rehearsal.in_frames_of(Duration::from_secs(1) / frames);
        }

        let all = rehearsal.plays(None, |_| {}).expect("tests");

        assert!(
            all.iter().all(|rehearsed| rehearsed.came.fell().is_none()),
            "{frames:?} {all:?}"
        );
        all.last().expect("the last").printed.clone()
    };

    let once = at(None);

    assert_eq!(once.len(), 1);
    assert_eq!(at(None), once);

    for frames in [30, 60, 144, 250] {
        assert_eq!(at(Some(frames)), once, "{frames}");
    }
}

#[test]
fn a_game_goes_from_scene_to_scene_saves_comes_back_and_is_left_and_none_of_it_reaches_the_person()
{
    let project = Project::holding(&[
        (
            "gate.rhai",
            "fn told(what, about) {\n    switch what {\n        \"cellar\" => { keep(\"crowns\", 3); go_to(\"cellar.toml\"); }\n        \"save\" => { record(\"best\", 4); me.place.bearing = 45.0; save(\"here\"); }\n        \"load\" => load(\"here\"),\n        \"load nothing\" => load(\"nowhere\"),\n        \"over\" => start_over(),\n        \"leave\" => leave(),\n        _ => { me.name = what; }\n    }\n}",
        ),
        (
            "cellar.toml",
            "laurus = \"scene\"\nversion = 1\n[entities.barrel]\nplace.at = [1, 0, 0]\n",
        ),
        (
            "tests/course.rhai",
            r#"
fn goes_down() {
    tell(find("gate"), "cellar");
    wait_until(find("barrel") != (), 1.0);
    claim_equal(find("gate"), ());
    claim_equal(kept("crowns"), 3);
}

fn comes_back() {
    let gate = find("gate");

    tell(gate, "save");
    wait_until(gate.name == "saved", 1.0);
    claim_equal(saves().len(), 1);
    gate.place.bearing = 10.0;
    tell(find("gate"), "load");
    wait(0.1);
    claim_near(find("gate").place.bearing, 45.0, 0.01);
    claim_equal(recorded("best"), 4);
}

fn knows_nothing_of_another_case() {
    claim_equal(saves().len(), 0);
    claim_equal(recorded("best"), ());
    tell(find("gate"), "load nothing");
    wait_until(find("gate").name == "not loaded", 1.0);
}

fn starts_over() {
    let gate = find("gate");

    gate.place.bearing = 10.0;
    tell(gate, "over");
    wait(0.1);
    claim_near(find("gate").place.bearing, 0.0, 0.01);
}

fn is_left() {
    tell(find("gate"), "leave");
    wait(0.1);
    claim(has_left());
}

fn is_left_and_waits() {
    tell(find("gate"), "leave");
    wait(0.1);
    wait(0.1);
}
"#,
        ),
    ]);
    let left_behind = || -> BTreeSet<PathBuf> {
        let mine = format!("laurus-test-{}-", std::process::id());

        fs::read_dir(env::temp_dir())
            .expect("a folder")
            .flatten()
            .map(|entry| entry.path())
            .filter(|path| path.to_string_lossy().contains(&mine))
            .collect()
    };

    let all = project.plays(None).expect("tests");
    let folders = project.scratch.folders();

    assert_eq!(all.len(), 6, "{}", why(&all[0]));

    for rehearsed in &all[..5] {
        assert!(rehearsed.came.fell().is_none(), "{}", why(rehearsed));
    }

    assert!(
        why(&all[5]).contains("the game was left"),
        "{}",
        why(&all[5])
    );
    assert!(!folders.saves.exists() && !folders.settings.exists());
    assert!(left_behind().is_empty(), "{:?}", left_behind());
}

#[test]
fn a_tape_of_what_was_played_ends_where_the_play_did() {
    let project = Project::holding(&[(
        "tests/run.rhai",
        "fn runs() {\n    let took = plays(\"run.tape\");\n    let at = find(\"someone\").place.at;\n    print(`${at.x} ${at.y} ${at.z}`);\n    claim(took > 1.0);\n}\nfn is_looked_at_on_the_way() {\n    let someone = find(\"someone\");\n    let stood = someone.place.at;\n    let lasts = begin_tape(\"run.tape\");\n    wait(0.1);\n    claim_near(someone.place.at, stood, 0.05);\n    let at = 0.1 + wait_until((someone.place.at - stood).length() > 1.0, 1.4);\n    claim(at < lasts);\n    wait(lasts - at);\n    let at = someone.place.at;\n    print(`${at.x} ${at.y} ${at.z}`);\n    wait(0.5);\n    claim_near(someone.place.at, at, 0.05);\n}\nfn finds_no_tape() { plays(\"walk.tape\"); }",
    )]);
    let key = |key, press| Event::Key { key, press };
    let deck = Deck::default();
    let mut game = Game::default();

    game.is_taped_on(&deck);

    let mut scenario = Scenario::open_undrawn(
        &project.scratch.path("yard.toml"),
        &project.scratch.folders(),
        None,
        game,
    )
    .expect("a scene");

    scenario.game.world.resource_mut::<Bound>().0.turns_by(
        "aim",
        TurnsBy {
            acts: Some(Acts::Always),
            ..TurnsBy::AS_MADE
        },
    );
    scenario.game.record();

    for frame in 0..300 {
        let events = match frame {
            20 => vec![key(Key::KeyW, Press::Pressed)],

            50..90 => vec![Event::PointerPushed {
                by: Position { x: 7.25, y: -0.5 },
            }],

            120 => vec![
                key(Key::Space, Press::Pressed),
                key(Key::Space, Press::Released),
            ],
            130..170 => vec![Event::PadMoved {
                pad: PadId(1),
                motion: Motion {
                    radians_a_second: [0.1, 0.8, 0.0],
                    gravity: [0.0, -1.0, 0.0],
                    lasts: Duration::from_micros(7_013),
                },
            }],
            200 => vec![key(Key::KeyW, Press::Released)],
            _ => Vec::new(),
        };

        scenario.advance(Duration::from_micros(7_013), &events);
    }

    let tape = Tape::of(
        &scenario.game.recorded(),
        &scenario.game.world.resource::<Bound>().0,
    );
    let world = &scenario.game.world;
    let ended = world
        .resource::<Known>()
        .entity(&Id::new("someone").expect("an id"))
        .and_then(|someone| world.get::<Standing>(someone))
        .expect("someone stands")
        .at;

    assert_eq!(deck.tape(), tape);
    assert!(
        tape.moments
            .values()
            .any(|moment| moment.pushes.contains_key("aim"))
    );

    tape.write(&project.scratch.path("tests/run.tape"))
        .expect("a tape");

    let all = project.plays(None).expect("tests");

    assert!(all[0].came.fell().is_none(), "{}", why(&all[0]));
    assert!(all[1].came.fell().is_none(), "{}", why(&all[1]));
    assert_eq!(all[1].printed, all[0].printed);

    let came_to: Vec<f64> = all[0].printed[0]
        .split(' ')
        .map(|along| along.parse().expect("a number"))
        .collect();

    assert!(
        ended.distance(DVec3::from_slice(&came_to)) < AS_NEAR_AS_TURNING_ROUNDS,
        "{ended} {came_to:?}"
    );
    assert!(ended.x.abs() > 0.5 && ended.z < 9.0, "{ended}");
    assert!(why(&all[2]).contains("walk.tape"), "{}", why(&all[2]));
}

#[test]
fn a_test_is_found_by_its_file_or_its_case_and_none_by_another_name() {
    let project = Project::holding(&[
        ("tests/gate.rhai", "fn opens() {}\nfn closes() {}"),
        ("tests/deeper/walk.rhai", "fn walks() {}\nfn opens() {}"),
        ("tests/broken.rhai", "fn opens() {"),
    ]);
    let played = |named: &str| -> Vec<String> {
        project
            .plays(Some(named))
            .expect("tests")
            .into_iter()
            .map(|rehearsed| format!("{} {}", rehearsed.file, rehearsed.case.unwrap_or_default()))
            .collect()
    };

    assert_eq!(
        played("gate"),
        ["tests/gate.rhai opens", "tests/gate.rhai closes"]
    );
    assert_eq!(
        played("tests/deeper/walk.rhai"),
        [
            "tests/deeper/walk.rhai walks",
            "tests/deeper/walk.rhai opens"
        ]
    );
    assert_eq!(played("closes"), ["tests/gate.rhai closes"]);
    assert_eq!(played("broken"), ["tests/broken.rhai "]);
    assert_eq!(played("runs"), ["tests/broken.rhai "]);

    fs::remove_file(project.scratch.path("tests/broken.rhai")).expect("it was there");

    assert!(matches!(
        project.plays(Some("flies")),
        Err(Error::NoSuchTest { name }) if name == "flies"
    ));
    assert!(matches!(
        Project::holding(&[]).plays(None),
        Err(Error::NoTests { .. })
    ));
}

#[test]
fn a_test_says_the_scene_it_plays_and_a_project_the_folder_its_tests_are_in() {
    let project = Project::holding(&[
        (
            "project.toml",
            "laurus = \"project\"\nversion = 2\nname = \"Tested\"\ntests = \"checks\"\n",
        ),
        (
            "checks/floor.toml",
            "laurus = \"scene\"\nversion = 1\n[entities.slab]\nplace.at = [0, 0, 0]\nmodel.file = \"slab.glb\"\nsolid.shape = \"mesh\"\n[entities.someone]\nplace.at = [0, 2, 0]\nwalker = {}\n",
        ),
        (
            "checks/floor.rhai",
            "let scene = \"floor.toml\";\nfn is_stood_on() {\n    wait(2.0);\n    claim_near(find(\"someone\").place.at.y, 0.25, 0.05);\n}",
        ),
        (
            "checks/nowhere.rhai",
            "fn plays_what_the_project_opens() {}",
        ),
        (
            "checks/gone.rhai",
            "let scene = \"gone.toml\";\nfn plays() {}",
        ),
    ]);
    let slab = laurus_asset::Block {
        size: [4.0, 0.5, 4.0],
        is_round: false,
        colour: [150, 110, 70],
        top: None,
        glows: 0.0,
    };

    block_into(&project.scratch.path("slab.glb"), &slab).expect("a slab");

    let all = project.plays(None).expect("tests");
    let [floor, gone, nowhere] = all.as_slice() else {
        panic!("{all:?}");
    };

    assert!(floor.came.fell().is_none(), "{}", why(floor));
    assert!(why(gone).contains("gone.toml"), "{}", why(gone));
    assert!(matches!(
        nowhere.came.fell(),
        Some(Fell::NotBegun {
            error: Error::OpensNoScene { .. }
        })
    ));
}

#[test]
fn every_example_of_what_a_test_can_call_runs_in_a_test() {
    for verb in VERBS_OF_TESTS {
        let text = format!(
            "fn shows() {{\n{}\n}}",
            verb.example.replace("\"scripted\"", "\"gate\"")
        );

        let rehearsed = Project::holding(&[("tests/example.rhai", &text)]).only();

        assert!(
            rehearsed.came.fell().is_none(),
            "{}: {}",
            verb.name,
            why(&rehearsed)
        );
    }
}

const TWO_CASES: &str = r#"
fn holds() { wait(0.1); }

fn falls() { wait(0.2); claim_equal(1, 2); }
"#;

const WAITS_AT_LENGTH: &str = r#"
fn waits() { wait(600.0); }

fn waits_after() { wait(600.0); }
"#;

#[test]
fn the_cases_of_a_project_are_listed_and_one_or_a_file_of_them_is_chosen() {
    let project = Project::holding(&[
        ("tests/a.rhai", TWO_CASES),
        ("tests/b.rhai", "fn also() {}"),
    ]);
    let rehearsal = project.rehearsal();

    let listed = rehearsal.listed().expect("a listing");
    let names = listed.iter().map(|listed| {
        let cases = listed.cases.as_ref().expect("cases");

        (
            listed.file.clone(),
            cases
                .iter()
                .map(|case| case.name.clone())
                .collect::<Vec<_>>(),
        )
    });

    assert_eq!(
        names.collect::<Vec<_>>(),
        [
            (
                "tests/a.rhai".to_owned(),
                vec!["holds".to_owned(), "falls".to_owned()]
            ),
            ("tests/b.rhai".to_owned(), vec!["also".to_owned()]),
        ]
    );

    let mut begun = Vec::new();
    let one = TestsChosen::Case {
        file: "tests/a.rhai".to_owned(),
        case: "falls".to_owned(),
    };

    let fell = rehearsal
        .plays_chosen(&one, &Stops::default(), |turn| {
            if let TestTurn::Begins { case, .. } = turn {
                begun.push(case.to_owned());
            }
        })
        .expect("a run");

    assert_eq!(begun, ["falls"]);
    assert!(matches!(fell[0].came.fell(), Some(Fell::Missed(_))));

    let (path, at) = rehearsal.written_in(&fell[0]).expect("a place");

    assert!(path.ends_with("tests/a.rhai"));
    assert_eq!(at.line, 4);

    let whole = TestsChosen::File("tests/b.rhai".to_owned());
    let of_a_file = rehearsal
        .plays_chosen(&whole, &Stops::default(), |_| {})
        .expect("a run");

    assert_eq!(of_a_file.len(), 1);
    assert_eq!(of_a_file[0].case.as_deref(), Some("also"));
}

const LONG_THEN_SHORT: &str = r#"
fn takes_long() { wait(20.0); print("long"); }

fn takes_short() { print("short"); }

fn takes_none() {}
"#;

#[test]
fn cases_played_beside_one_another_are_told_in_the_order_they_are_written() {
    let project = Project::holding(&[("tests/a.rhai", LONG_THEN_SHORT)]);
    let threes = NonZeroUsize::new(3).expect("some");
    let mut told = Vec::new();

    let all = project
        .rehearsal()
        .on_threads(threes)
        .plays(None, |rehearsed| told.push(rehearsed.case.clone()))
        .expect("tests");

    let listed: Vec<_> = all.iter().map(|rehearsed| rehearsed.case.clone()).collect();

    assert_eq!(told, listed);
    assert_eq!(
        listed,
        ["takes_long", "takes_short", "takes_none"].map(|case| Some(case.to_owned()))
    );
}

#[test]
fn stopping_reaches_every_case_that_is_being_played() {
    let project = Project::holding(&[
        ("tests/a.rhai", WAITS_AT_LENGTH),
        ("tests/b.rhai", WAITS_AT_LENGTH),
    ]);
    let fours = NonZeroUsize::new(4).expect("some");
    let stops = Stops::default();
    let mut begun = 0;

    let all = project
        .rehearsal()
        .on_threads(fours)
        .plays_chosen(&TestsChosen::All, &stops, |turn| {
            if let TestTurn::Begins { .. } = turn {
                begun += 1;

                if begun == 4 {
                    stops.asks();
                }
            }
        })
        .expect("a run");

    assert_eq!(begun, 4);
    assert!(all.is_empty(), "{all:?}");
}

const TRIES_THE_NETWORK: &str = r#"
fn is_not_to_be_had() {
    for tried in 0..4 {
        switch tried {
            0 => host(),
            1 => host_by_code(),
            2 => join("127.0.0.1:7337"),
            _ => go_on_alone(),
        }

        wait(0.1);
        claim_equal(network(), "alone");
        claim_equal(network_ended(), "not-to-be-had");
        claim_equal(who_is_there().len(), 0);
    }
}
"#;

#[test]
fn a_game_that_is_rehearsed_neither_hosts_nor_joins_and_says_so() {
    let rehearsed = Project::holding(&[("tests/network.rhai", TRIES_THE_NETWORK)]).only();

    assert!(rehearsed.came.fell().is_none(), "{}", why(&rehearsed));
}

#[test]
fn a_run_asked_to_stop_ends_within_the_case_it_plays() {
    let project = Project::holding(&[("tests/a.rhai", WAITS_AT_LENGTH)]);
    let rehearsal = project.rehearsal();
    let stops = Stops::default();
    let mut played = 0;

    let all = rehearsal
        .plays_chosen(&TestsChosen::All, &stops, |turn| match turn {
            TestTurn::Begins { .. } => stops.asks(),
            TestTurn::Played(_) => played += 1,
        })
        .expect("a run");

    assert!(all.is_empty());
    assert_eq!(played, 0);
}

const SLOTS: &str = r#"
fn told(what, about) {
    switch what {
        "one" => save("one", #{ chapter: 1, at: vec(1, 2, 3), names: ["a", "b"] }),
        "one again" => save("one"),
        "two" => save("two"),
        "who" => {
            try { save("who", #{ who: me }); } catch { me.name = "refused an entity"; }
        }
        "much" => {
            let much = "";

            for part in 0..600 { much += "0123456789"; }

            try { save("much", #{ much: much }); } catch { me.name = "refused so much"; }
        }
        "load" => load("one"),
        "over" => start_over(),
        "cellar" => go_to("cellar.toml"),
        "yard" => go_to("yard.toml"),
    }
}
"#;

const CELLAR: &str = r#"
laurus = "scene"
version = 1

[entities.gate]
script.file = "gate.rhai"
"#;

const SAID: &str = r#"
fn of_name(name) {
    for saved in saves() {
        if saved.name == name { return saved; }
    }
}

fn does(what) {
    tell(find("gate"), what);
    wait(0.1);
}

fn several_slots_each_say_their_own() {
    wait(2.0);
    does("one");
    does("cellar");
    wait(1.0);
    does("two");

    let one = of_name("one");
    let two = of_name("two");

    claim_equal(saves().len(), 2);
    claim_equal(one.scene, "yard.toml");
    claim_near(one.played, 2.0, 0.2);
    claim_equal(one.says.chapter, 1);
    claim_equal(one.says.names, ["a", "b"]);
    claim_equal(one.says.at.y, 2.0);
    claim_equal(two.scene, "cellar.toml");
    claim_near(two.played, 3.2, 0.3);
    claim_equal(two.says, ());

    does("one again");
    claim_equal(of_name("one").says, ());
}

fn time_goes_over_scenes_and_saves() {
    wait(2.0);
    does("cellar");
    claim_near(seconds_played(), 2.1, 0.2);
    claim_near(seconds_since_the_start(), 0.0, 0.2);
    wait(1.0);
    does("one");
    wait(5.0);
    does("yard");
    claim_near(seconds_played(), 8.3, 0.3);
    does("load");
    claim_near(seconds_played(), 3.2, 0.3);
    wait(1.0);
    does("yard");
    claim_near(seconds_played(), 4.4, 0.3);
}

fn starting_over_counts_from_where_the_scene_began() {
    wait(2.0);
    does("cellar");
    wait(5.0);
    does("over");
    claim_near(seconds_played(), 2.1, 0.3);
}

fn a_new_game_begins_at_nothing() {
    claim_near(seconds_played(), 0.0, 0.1);
}

fn what_may_not_be_said_saves_nothing() {
    does("who");
    claim_equal(find("gate").name, "refused an entity");
    does("much");
    claim_equal(find("gate").name, "refused so much");
    claim_equal(saves().len(), 0);
}
"#;

#[test]
fn what_saves_say_holds_through_scenes_loads_and_restarts() {
    let project = Project::holding(&[
        ("gate.rhai", SLOTS),
        ("cellar.toml", CELLAR),
        ("tests/said.rhai", SAID),
    ]);

    let all = project.plays(None).expect("tests");

    assert_eq!(all.len(), 5);

    for rehearsed in &all {
        assert!(rehearsed.came.fell().is_none(), "{}", why(rehearsed));
    }
}

const LEADS_DOWN: &str = r#"
fn told(what, scene) {
    switch what {
        "ready" => make_ready(scene),
        "drop" => let_scene_go(scene),
        "go" => go_to(scene),
        "both" => { make_ready(scene); go_to(scene); }
        "keep" => keep("crowns", scene),
        "over" => start_over(),
        "save" => save("here"),
        "load" => load("here"),
        "tells" => record("steps", 0),
    }
}
"#;

const SEES_WHAT_CAME: &str = r#"
fn begins() {
    keep("seen as it began", kept("crowns"));
    keep("played as it began", seconds_played());
    keep("begun", if kept("begun") == () { 1 } else { kept("begun") + 1 });
}
"#;

const A_THEME: &str = r#"
[entities.theme]
music = { carries = true }

[entities.theme-bass]
parent = "theme"
layer.file = "bass.ogg"
"#;

const GOES_AHEAD: &str = r#"
fn does(what, scene) {
    tell(find("gate"), what, scene);
    wait(0.1);
}

fn is_ready_and_nothing_of_it_began_until_it_is_gone_to() {
    claim_equal(how_ready("cellar.toml"), ());
    does("keep", 1);
    does("ready", "cellar.toml");

    let cellar = how_ready("cellar.toml");

    claim(cellar.is_ready);
    claim(!cellar.has_failed);
    claim_equal(cellar.share, 1.0);
    claim_equal(cellar.why, ());
    claim_equal(kept("begun"), ());
    claim(find("gate") != ());

    wait(1.0);
    does("keep", 3);
    does("ready", "cellar.toml");
    does("go", "cellar.toml");
    claim_equal(find("gate"), ());
    claim_equal(kept("seen as it began"), 3);
    claim_equal(kept("begun"), 1);
    claim(kept("played as it began") > 1.3);
    print(`${kept("played as it began")} ${seconds_since_the_start()}`);
    claim_equal(how_ready("cellar.toml"), ());
    claim_equal(find("barrel").place.at.x, 1.0);
}

fn is_gone_to_as_it_is_asked_for() {
    does("keep", 2);
    does("both", "cellar.toml");
    claim_equal(find("gate"), ());
    claim_equal(kept("seen as it began"), 2);
    claim_equal(kept("begun"), 1);
}

fn is_replaced_and_let_go() {
    does("ready", "cellar.toml");
    does("ready", "attic.toml");
    claim_equal(how_ready("cellar.toml"), ());
    claim(how_ready("attic.toml").is_ready);

    does("drop", "cellar.toml");
    claim(how_ready("attic.toml").is_ready);
    does("drop", "attic.toml");
    claim_equal(how_ready("attic.toml"), ());

    does("go", "cellar.toml");
    claim_equal(kept("begun"), 1);
}

fn fails_and_the_game_plays_on() {
    does("ready", "nowhere.toml");
    claim(how_ready("nowhere.toml").has_failed);
    claim(!how_ready("nowhere.toml").is_ready);
    claim_equal(how_ready("nowhere.toml").why, "no-such-scene");

    does("ready", "broken.toml");
    claim_equal(how_ready("broken.toml").why, "not-opened");

    does("ready", "cellar.toml");
    claim(how_ready("cellar.toml").is_ready);
}

fn is_let_go_as_the_game_begins_anew() {
    does("ready", "cellar.toml");
    does("over", ());
    claim_equal(how_ready("cellar.toml"), ());

    does("save", ());
    does("ready", "cellar.toml");
    does("load", ());
    claim_equal(how_ready("cellar.toml"), ());
}

fn hears_the_same_music_on() {
    let theme = find("theme");

    wait(1.0);

    let before = theme.music.seconds;

    does("ready", "cellar.toml");
    does("go", "cellar.toml");
    claim(before > 0.5);
    claim_near(find("theme").music.seconds, before + 0.2, 0.1);
}
"#;

fn a_yard_with_a_cellar_below() -> Project {
    let yard = format!("{YARD}{A_THEME}");
    let project = Project::holding(&[
        ("yard.toml", &yard),
        ("gate.rhai", LEADS_DOWN),
        ("sees.rhai", SEES_WHAT_CAME),
        (
            "cellar.toml",
            "laurus = \"scene\"\nversion = 1\n[entities.barrel]\nplace.at = [1, 0, 0]\nscript.file = \"sees.rhai\"\n",
        ),
        ("attic.toml", "laurus = \"scene\"\nversion = 1\n"),
        (
            "broken.toml",
            "laurus = \"scene\"\nversion = 1\n[entities.barrel\n",
        ),
        ("tests/ahead.rhai", GOES_AHEAD),
    ]);
    let bass =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/sounds/tunes/calm-bass.ogg");

    fs::copy(bass, project.scratch.path("bass.ogg")).expect("a sound");

    project
}

#[test]
fn a_scene_made_ready_is_gone_over_to_with_what_the_game_came_to_meanwhile() {
    let project = a_yard_with_a_cellar_below();

    for frames in [None, Some(30), Some(144)] {
        let rehearsal = project.rehearsal();
        let rehearsal = match frames {
            Some(frames) => rehearsal.in_frames_of(Duration::from_secs(1) / frames),
            None => rehearsal,
        };
        let all = rehearsal.plays(None, |_| {}).expect("tests");

        assert_eq!(all.len(), 6);
        assert!(
            all.iter().all(|rehearsed| rehearsed.came.fell().is_none()),
            "{frames:?} {all:?}"
        );
    }
}

#[test]
fn a_scene_made_ready_comes_to_the_same_whenever_it_is_played() {
    let project = a_yard_with_a_cellar_below();
    let played = || {
        let all = project.plays(None).expect("tests");

        all.into_iter()
            .map(|rehearsed| {
                (
                    rehearsed.case,
                    rehearsed.seconds.to_bits(),
                    rehearsed.printed,
                )
            })
            .collect::<Vec<_>>()
    };

    let once = played();

    assert!(once.iter().any(|(.., printed)| !printed.is_empty()));
    assert_eq!(played(), once);
}

const COURSES: &str = r#"
fn seven() { begin_chance(7); print(`${random()} ${random()}`); }
fn seven_again() { begin_chance(7); print(`${random()} ${random()}`); }
fn eight() { begin_chance(8); print(`${random()} ${random()}`); }
fn unsaid() { print(`${random()} ${random()}`); }
fn unsaid_again() { print(`${random()} ${random()}`); }
"#;

#[test]
fn one_number_begins_one_course_of_chance_and_another_number_another() {
    let project = Project::holding(&[("tests/gate.rhai", COURSES)]);

    let all = project.plays(None).expect("tests");
    let drawn: Vec<&str> = all
        .iter()
        .map(|rehearsed| rehearsed.printed[0].as_str())
        .collect();

    let [seven, seven_again, eight, unsaid, unsaid_again] = drawn[..] else {
        panic!("{drawn:?}");
    };

    assert_eq!(seven, seven_again);
    assert_ne!(seven, eight);
    assert_eq!(unsaid, unsaid_again);
    assert_ne!(unsaid, seven);
}

#[test]
fn a_course_of_chance_is_every_players_and_is_taken_along_to_the_next_scene() {
    let project = Project::holding(&[(
        "tests/gate.rhai",
        r#"
fn carries() {
    begin_chance(7);

    let friend = joins("none");
    let theirs = as_player(friend) { random() };

    claim_equal(theirs, random());
    start_over();
    wait(0.1);
    print(`${random()}`);
}

fn begins_there() { begin_chance(7); print(`${random()}`); }
"#,
    )]);

    let all = project.plays(None).expect("tests");

    for rehearsed in &all {
        assert!(rehearsed.came.fell().is_none(), "{}", why(rehearsed));
    }

    assert_eq!(all[0].printed, all[1].printed);
}

#[test]
fn a_case_passed_over_neither_holds_nor_falls_and_keeps_its_reason() {
    let project = Project::holding(&[(
        "tests/gate.rhai",
        "fn skips() {\n    wait(0.5);\n    pass_over(\"no second card\");\n    claim(false);\n}",
    )]);

    let all = project.plays(None).expect("tests");

    assert!(
        matches!(&all[0].came, Came::PassedOver(why) if why == "no second card"),
        "{:?}",
        all[0].came
    );
    assert!((all[0].seconds - 0.5).abs() < 0.02);
}

#[test]
fn what_is_done_before_each_case_is_done_in_its_game_and_counts_in_its_time() {
    let project = Project::holding(&[(
        "tests/gate.rhai",
        r#"
fn before_each() {
    wait(0.5);
    tap("open");
}

fn opened_already() { claim_near(find("gate").place.bearing, 90.0, 0.01); }
"#,
    )]);

    let held = project.only();

    assert!(held.came.fell().is_none(), "{}", why(&held));
    assert!(held.seconds > 0.55, "{}", held.seconds);
}

#[test]
fn a_fall_before_a_case_says_that_it_was_before_it() {
    let claims = fell_of(&[(
        "tests/gate.rhai",
        "fn before_each() {\n    claim(false);\n}\nfn one() {}",
    )]);
    let of_the_game = fell_of(&[(
        "tests/gate.rhai",
        "fn before_each() {\n    tell(find(\"gate\"), \"break\");\n    wait(0.5);\n}\nfn one() {}",
    )]);

    assert!(
        matches!(claims.came.fell(), Some(Fell::BeforeTheCase { .. })),
        "{}",
        why(&claims)
    );
    assert!(why(&claims).starts_with("before the case, in before_each:\ntests/gate.rhai:2:5"));
    assert!(
        matches!(of_the_game.came.fell(), Some(Fell::BeforeTheCase { .. })),
        "{}",
        why(&of_the_game)
    );
}

#[test]
fn a_case_lasts_no_longer_than_its_file_or_itself_says() {
    let project = Project::holding(&[(
        "tests/gate.rhai",
        r#"
let longest = 1.0;

fn runs_within() { wait(1.0); }
fn runs_past() { wait(1.1); }
fn waits_past() { wait_until(false, 5.0); }
fn says_more_for_itself() { may_last(3.0); wait(2.0); }
fn says_less_for_itself() { may_last(0.5); wait(0.8); }
fn says_too_much() { may_last(601.0); }
fn says_none() { may_last(0); }
"#,
    )]);

    let all = project.plays(None).expect("tests");
    let said: Vec<String> = all.iter().map(why).collect();

    let [within, past, waits, more, less, too_much, none] = &said[..] else {
        panic!("{said:?}");
    };

    assert_eq!(within, "");
    assert_eq!(more, "");
    assert!(past.contains("at most 1 seconds"), "{past}");
    assert!(waits.contains("at most 1 seconds"), "{waits}");
    assert!(less.contains("at most 0.5 seconds"), "{less}");
    assert!(too_much.contains("at most 600 seconds"), "{too_much}");
    assert!(none.contains("at most 600 seconds"), "{none}");
}

#[test]
fn a_longest_time_above_the_bound_is_refused_with_the_case() {
    let refused = fell_of(&[("tests/gate.rhai", "let longest = 601.0;\nfn one() {}")]);

    assert!(
        matches!(refused.came.fell(), Some(Fell::NotBegun { .. })),
        "{}",
        why(&refused)
    );
    assert!(why(&refused).contains("at most 600"), "{}", why(&refused));
}
