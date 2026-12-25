use laurus_net::Conditions;
use laurus_scene::Scene;

use super::{
    middle::{FAIR, FOUL},
    played::{Played, entity},
};
use crate::{
    game::Game,
    net::Net,
    stories::{
        Story,
        tests::played::{
            A_LOCKED_ROOM, A_ROOM, buttons, changes, knows_its_stories, story, words_shown,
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
