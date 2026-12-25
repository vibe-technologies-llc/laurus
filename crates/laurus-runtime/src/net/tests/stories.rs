use bevy_ecs::entity::Entity;
use laurus_core::Asks;
use laurus_interface::Button;
use laurus_net::Conditions;
use laurus_scene::Scene;

use super::{
    middle::{FAIR, FOUL},
    played::{A_FRAME, Played, entity, id},
};
use crate::{
    Wound,
    course::Kept,
    cutscenes::AtTheScreen,
    game::{Bound, Game},
    interface::Wishes,
    net::{Net, input::Answered},
    rehearsal::tape::Tape,
    stories::{
        Chooses, Story,
        tests::played::{
            A_LOCKED_ROOM, A_ROOM, button, buttons, changes, knows_its_stories, story, words_shown,
        },
    },
};

const SOMEONE_ELSE: &str = r#"
[entities.someone-1]
place = {}
walker = {}
person.is_played = true

[entities.eyes-1]
parent = "someone-1"
place.at = [0.0, 1.6, 0.0]
view = {}

[entities.someone-2]
place.at = [3.0, 0.0, 0.0]
walker = {}
person.player = 2

[entities.eyes-2]
parent = "someone-2"
place.at = [0.0, 1.6, 0.0]
view = {}
"#;

fn a_room() -> Game {
    a_room_of(A_ROOM)
}

fn a_locked_room() -> Game {
    a_room_of(A_LOCKED_ROOM)
}

fn a_room_of(room: &str) -> Game {
    let mut game = Game::default();

    knows_its_stories(&mut game);

    let scene = Scene::read(&format!("{room}{SOMEONE_ELSE}"), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn stands(game: &Game) -> (bool, String, u32, String) {
    let Story {
        plays,
        node,
        line,
        offers,
        ..
    } = story(game).clone();

    (plays, node, line, offers)
}

fn both_go_through_it(network: Conditions) {
    let mut played = Played::by(a_room(), a_room(), network);

    played.is_seated();

    assert!(entity(&played.guest, "talk").is_some());
    assert!(played.guest.world.contains_resource::<Net>());

    changes(&mut played.host, |story| story.plays = true);

    assert!(played.until(|played| story(&played.guest).line == 1));

    changes(&mut played.guest, |story| story.asked = "on".to_owned());
    played.frames(30);

    assert_eq!(stands(&played.host).1, "greets", "the host alone goes on");

    changes(&mut played.host, |story| story.asked = "on".to_owned());

    assert!(played.until(|played| story(&played.guest).node == "asks"));

    played.frames(4);

    assert_eq!(stands(&played.guest), stands(&played.host));
    assert_eq!(story(&played.guest).offers, "pays\nhelps");
    assert_eq!(buttons(&mut played.guest).len(), 2);

    changes(&mut played.host, |story| story.answered = "pays".to_owned());

    assert!(played.until(|played| story(&played.guest).node == "watches"));
    assert!(played.until(|played| !story(&played.guest).plays));
    assert!(!story(&played.host).plays);

    played.frames(4);

    assert!(buttons(&mut played.guest).is_empty());
}

#[test]
fn who_joined_sees_the_line_the_question_and_the_answer_of_the_host() {
    both_go_through_it(FAIR);
}

#[test]
fn a_story_is_the_same_there_over_a_bad_network() {
    both_go_through_it(FOUL);
}

#[test]
fn who_joined_sees_what_is_locked_as_the_host_does() {
    let mut played = Played::by(a_locked_room(), a_locked_room(), FAIR);

    played.is_seated();
    changes(&mut played.host, |story| story.plays = true);

    assert!(played.until(|played| !story(&played.guest).offers.is_empty()));

    played.frames(4);

    assert_eq!(
        words_shown(&mut played.guest),
        words_shown(&mut played.host)
    );
    assert!(words_shown(&mut played.guest).contains(&"Too poor.".to_owned()));
}

fn open_to_anyone(room: &str) -> String {
    room.replace("toml\" }", "toml\", chosen_by = \"anyone\" }")
}

fn two_in(room: &str, network: Conditions) -> Played {
    let mut played = Played::by(a_room_of(room), a_room_of(room), network);

    played.is_seated();
    played
}

fn comes_to_the_question(played: &mut Played) {
    changes(&mut played.host, |story| story.plays = true);

    assert!(played.until(|played| story(&played.guest).line == 1));

    changes(&mut played.host, |story| story.asked = "on".to_owned());

    assert!(played.until(|played| story(&played.guest).node == "asks"));

    played.frames(4);
}

fn chooses(game: &mut Game, answer: &str) {
    let of = button(game, &Chooses::Answer(id(answer)));

    game.world
        .resource_mut::<Wishes>()
        .asks(of, Asks::ChoosesIt);
}

fn crafts(played: &mut Played, story: &str, question: u32, answer: &str) {
    played.guest.world.resource_mut::<Net>().answers(Answered {
        story: id(story),
        question,
        answer: id(answer),
    });
    played.frames(12);
}

fn may_be_pressed(game: &mut Game) -> Vec<bool> {
    let of: Vec<Entity> = buttons(game).into_iter().map(|(of, _)| of).collect();

    of.into_iter()
        .map(|of| game.world.get::<Button>(of).expect("a button").is_on)
        .collect()
}

#[test]
fn with_anyone_an_answer_who_joined_presses_is_taken_and_who_gave_it_is_known() {
    let mut played = two_in(&open_to_anyone(A_ROOM), FAIR);

    comes_to_the_question(&mut played);

    assert_eq!(may_be_pressed(&mut played.guest), [true, true]);
    assert_eq!(story(&played.host).questions, 1);

    chooses(&mut played.guest, "helps");

    assert!(played.until(|played| story(&played.host).node != "asks"));
    assert_eq!(story(&played.host).answered_by, 2);
    assert!(played.until(|played| story(&played.guest).answered_by == 2));
}

#[test]
fn with_the_host_alone_who_joined_presses_nothing_and_what_they_send_is_dropped() {
    let mut played = two_in(A_ROOM, FAIR);

    comes_to_the_question(&mut played);

    assert_eq!(may_be_pressed(&mut played.guest), [false, false]);

    chooses(&mut played.guest, "helps");
    played.frames(12);
    crafts(&mut played, "talk", 1, "helps");

    assert_eq!(stands(&played.host).1, "asks");
    assert_eq!(story(&played.host).answered, "");
}

#[test]
fn an_answer_that_is_not_for_what_is_asked_now_is_not_taken() {
    let mut played = two_in(&open_to_anyone(A_LOCKED_ROOM), FAIR);

    changes(&mut played.host, |story| story.plays = true);

    assert!(played.until(|played| story(&played.guest).questions == 1));

    changes(&mut played.host, |story| story.answered = "stay".to_owned());

    assert!(played.until(|played| story(&played.host).questions == 2));

    played.frames(12);

    for (at, question, answer) in [
        ("talk", 1, "stay"),
        ("talk", 3, "stay"),
        ("talk", 2, "buy"),
        ("talk", 2, "hidden"),
        ("talk", 2, "nothing"),
        ("gone", 2, "stay"),
        ("someone-1", 2, "stay"),
    ] {
        crafts(&mut played, at, question, answer);

        assert_eq!(stands(&played.host).1, "asks", "{at} {question} {answer}");
        assert_eq!(story(&played.host).answered, "", "{at} {question} {answer}");
        assert_eq!(story(&played.host).questions, 2);
    }

    crafts(&mut played, "talk", 2, "stay");

    assert!(played.until(|played| story(&played.host).questions == 3));
    assert_eq!(story(&played.host).answered_by, 2);
}

#[test]
fn an_answer_over_a_bad_network_is_taken_exactly_once() {
    let mut played = two_in(&open_to_anyone(A_LOCKED_ROOM), FOUL);

    changes(&mut played.host, |story| story.plays = true);

    assert!(played.until(|played| !story(&played.guest).offers.is_empty()));

    played.frames(30);
    chooses(&mut played.guest, "stay");

    assert!(played.until(|played| story(&played.host).questions == 2));

    played.frames(300);

    assert_eq!(story(&played.host).questions, 2);
    assert_eq!(stands(&played.host).1, "asks");
    assert_eq!(story(&played.host).answered_by, 2);
}

#[test]
fn a_served_game_with_nobody_at_its_screen_waits_for_who_joined_to_answer() {
    let mut played = two_in(&open_to_anyone(A_ROOM), FAIR);

    played
        .host
        .world
        .insert_resource(AtTheScreen { is_nobody: true });
    changes(&mut played.host, |story| story.plays = true);

    assert!(played.until(|played| story(&played.guest).node == "asks"));

    played.frames(300);

    assert_eq!(stands(&played.host).1, "asks");

    chooses(&mut played.guest, "pays");

    assert!(played.until(|played| story(&played.host).node == "watches"));
}

fn ends(game: &Game) -> (Story, Kept) {
    (story(game).clone(), game.world.resource::<Kept>().clone())
}

fn answered_by_who_joined(frames_a_second: u32) -> ((Story, Kept), Tape) {
    let room = open_to_anyone(A_ROOM);
    let mut played =
        Played::by(a_room_of(&room), a_room_of(&room), FAIR).at_frames_a_second(frames_a_second);

    played.is_seated();
    changes(&mut played.host, |story| story.plays = true);
    played.host.record();

    assert!(played.until(|played| story(&played.guest).line == 1));

    let goes_on = button(&mut played.host, &Chooses::ToGoOn);

    played
        .host
        .world
        .resource_mut::<Wishes>()
        .asks(goes_on, Asks::ChoosesIt);

    assert!(played.until(|played| story(&played.guest).node == "asks"));

    played.frames(4);
    chooses(&mut played.guest, "pays");

    assert!(played.until(|played| !story(&played.host).plays));

    played.frames(4);

    let recorded = played.host.recorded();
    let tape = Tape::of(&recorded, &played.host.world.resource::<Bound>().0);

    (ends(&played.host), tape)
}

#[test]
fn what_who_joined_answered_is_on_the_hosts_tape_which_replays_the_talk_alone() {
    let room = open_to_anyone(A_ROOM);
    let [slow, usual, fast] = [30, 60, 144].map(answered_by_who_joined);
    let (ended, tape) = usual;
    let read = Tape::in_text(&tape.written())
        .expect("a text")
        .expect("a tape");

    let mut alone = a_room_of(&room);
    let mut wound = Wound::of(read);

    changes(&mut alone, |story| story.plays = true);

    for step in 0..tape.steps {
        wound.asks_what_is_due_at(step, &mut alone);
        alone.advance(A_FRAME);
    }

    assert_eq!(slow.0, ended);
    assert_eq!(fast.0, ended);
    assert_eq!(ended.0.answered_by, 2);
    assert_eq!(ends(&alone), ended);
    assert!(
        tape.written().contains("answers = [\"talk\", \"pays\", 2]"),
        "{}",
        tape.written()
    );
}
