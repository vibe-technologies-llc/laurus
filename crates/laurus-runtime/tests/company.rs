use std::fs;

use laurus_runtime::{Fell, Game, Opened, Rehearsal, Rehearsed};

use crate::staging::Scratch;

const PROJECT: &str =
    "laurus = \"project\"\nversion = 2\nname = \"Company\"\nopens = \"yard.toml\"\n";

const YARD: &str = r#"
laurus = "scene"
version = 1

[entities.ground]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.someone-1]
place.at = [1.0, 0.01, 4.0]
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place.at = [-1.0, 0.01, 4.0]
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.button]
panel = { wide = 200.0, high = 60.0 }
button = { tells = "go" }
script.file = "told.rhai"
"#;

const TOLD: &str = "fn told(what, about) { let at = [1]; print(at[3]); }\n";

const WALKS: &str = r#"
fn who_joins_is_seen_to_walk() {
    asks_for_players(2);

    let friend = joins();

    as_player(friend) {
        stick("walk", 0.0, 1.0);
        wait(1.0);
        print(find("someone-2").place.at);
    }

    wait(0.5);
    print(find("someone-2").place.at);
    claim(find("someone-2").place.at.z < 3.0);
    claim_near(find("someone-1").place.at.z, 4.0, 0.01);
}

fn a_bad_network_repeats_exactly() {
    asks_for_players(2);

    let friend = joins("poor");

    as_player(friend) {
        stick("walk", 0.0, 1.0);
        wait(1.0);
        print(find("someone-2").place.at);
    }

    print(find("someone-2").place.at);
}
"#;

const COMES_AND_GOES: &str = r#"
fn three_at_most_join_and_one_who_left_makes_room() {
    asks_for_players(4);

    let first = joins();
    let second = joins();
    let third = joins();
    let why = "";

    try { joins(); } catch(error) { why = `${error}`; }

    claim(why.contains("3 players"));
    second.leaves();
    leaves(third);

    let again = joins();

    why = "";

    try { second.leaves(); } catch(error) { why = `${error}`; }

    claim(why.contains("no longer"));
    why = "";

    try { as_player(third) { wait(0.1); } } catch(error) { why = `${error}`; }

    claim(why.contains("no longer"));
    first.leaves();
    again.leaves();
}

fn a_network_that_is_none_is_refused() {
    let why = "";

    try { joins("splendid"); } catch(error) { why = `${error}`; }

    claim(why.contains("splendid"));
}
"#;

const FAULTS: &str = r#"
fn a_fault_of_who_joined() {
    let friend = joins();

    as_player(friend) {
        click(find("button"));
        wait(0.5);
    }
}
"#;

const ASKS: &str = r#"laurus = "story"
version = 1
begins = "asks"

[nodes.asks]
is = "question"
says = "Which way?"
answers = [{ id = "left", says = "Left." }, { id = "right", says = "Right." }]
"#;

const ASKED: &str = r#"
[entities.talk]
story = { file = "asks.toml", chosen_by = "anyone", plays = true }
"#;

const ANSWERS: &str = r#"
fn who_joins_answers_the_question_by_their_own_keys() {
    asks_for_players(2);

    let friend = joins();
    let talk = find("talk");

    as_player(friend) {
        wait(0.5);
        tap("go-down");
        tap("go-down");
        tap("choose");
    }

    wait_until(!story_plays(talk), 2.0);
    claim_equal(story_answered_by(talk), 2);
}
"#;

fn rehearsed(case: &str) -> Vec<Rehearsed> {
    rehearsed_in(YARD, case)
}

fn rehearsed_in(yard: &str, case: &str) -> Vec<Rehearsed> {
    let project = Scratch::with_a_scene();

    for (file, text) in [
        ("project.toml", PROJECT),
        ("yard.toml", yard),
        ("told.rhai", TOLD),
        ("asks.toml", ASKS),
        ("tests/company.rhai", case),
    ] {
        let path = project.path(file);

        fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
        fs::write(path, text).expect("a file");
    }

    let opened = Opened::at(&project.path("")).expect("a project");

    Rehearsal::of(opened, &project.folders(), || Ok(Game::default()))
        .expect("a rehearsal")
        .plays(None, |_| {})
        .expect("cases")
}

fn said(rehearsed: &[Rehearsed]) -> Vec<String> {
    rehearsed
        .iter()
        .flat_map(|case| {
            case.came
                .fell()
                .into_iter()
                .map(ToString::to_string)
                .chain(case.printed.iter().map(ToString::to_string))
        })
        .collect()
}

#[test]
fn who_joins_leads_their_own_and_the_host_sees_it_the_same_every_time() {
    let first = rehearsed(WALKS);
    let second = rehearsed(WALKS);

    assert!(
        first.iter().all(|case| case.came.fell().is_none()),
        "{:?}",
        said(&first)
    );
    assert_eq!(said(&first), said(&second));
}

#[test]
fn players_come_and_go_and_what_cannot_be_is_refused() {
    let all = rehearsed(COMES_AND_GOES);

    assert!(
        all.iter().all(|case| case.came.fell().is_none()),
        "{:?}",
        said(&all)
    );
}

#[test]
fn a_fault_in_the_game_of_who_joined_says_whose() {
    let all = rehearsed(FAULTS);

    assert!(
        matches!(all[0].came.fell(), Some(Fell::OfAJoiner { number: 1, .. })),
        "{:?}",
        said(&all)
    );
}

#[test]
fn who_joins_answers_a_story_by_the_presses_they_have() {
    let without_buttons = YARD
        .split_once("[entities.button]")
        .map_or(YARD, |(yard, _)| yard);
    let all = rehearsed_in(&format!("{without_buttons}{ASKED}"), ANSWERS);

    assert!(
        all.iter().all(|case| case.came.fell().is_none()),
        "{:?}",
        said(&all)
    );
}
