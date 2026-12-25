use std::time::Duration;

use laurus_scene::{Clock, Place};

use super::{
    A_SIXTIETH, STEPS_A_SECOND, after_steps, apart, at, back_from, begun, entity, mind, read,
    saved, steps, until,
};
use crate::game::Game;

const A_BEAT: &str = r#"
[entities.beat]

[entities.third]
parent = "beat"
place.at = [4.0, 0.0, 4.0]
point.rank = 3

[entities.first]
parent = "beat"
place.at = [-4.0, 0.0, -4.0]
point.rank = 1

[entities.second]
parent = "beat"
place = { at = [4.0, 0.0, -4.0], bearing = 90.0 }
point.rank = 2

[entities.patrol]
place.at = [-4.0, 0.02, -1.0]
walker = {}
mind = {}

[entities.patrol-rounds]
parent = "patrol"
intent = { name = "rounds", does = "rounds", at = "beat", begins = true, speed = 3.0 }
"#;

const A_PEN: &str = r#"
[entities.north]
place.at = [4.0, 1.5, -5.5]
solid.size = [4.0, 3.0, 0.5]

[entities.south]
place.at = [4.0, 1.5, -2.5]
solid.size = [4.0, 3.0, 0.5]

[entities.west]
place.at = [2.5, 1.5, -4.0]
solid.size = [0.5, 3.0, 3.0]

[entities.east]
place.at = [5.5, 1.5, -4.0]
solid.size = [0.5, 3.0, 3.0]
"#;

const A_HALT: &str = r#"
[entities.patrol-halts]
parent = "patrol"
intent = { name = "halts", lasts = 0.5, then = "rounds" }

[entities.patrol-comes]
parent = "patrol"
turn = { from = "rounds", to = "halts", when = "reaches" }
"#;

fn beat(goes_round: &str, more: &str) -> String {
    A_BEAT.replace(
        "speed = 3.0 }",
        &format!("speed = 3.0, goes_round = \"{goes_round}\"{more} }}"),
    )
}

fn reached(game: &mut Game, many: usize, most_seconds: u64) -> Vec<String> {
    let mut points = Vec::new();
    let mut was_waiting = false;

    for _ in 0..most_seconds * STEPS_A_SECOND {
        steps(game, 1);

        let mind = mind(game, "patrol");
        let is_waiting = mind.waited.is_some();

        if is_waiting && !was_waiting {
            points.push(mind.point);
        }

        was_waiting = is_waiting;

        if points.len() == many {
            break;
        }
    }

    points
}

#[test]
fn rounds_go_round_there_and_back_or_once_through_points_in_their_order() {
    let mut round = begun(&beat("round", ", waits = 0.2"));
    let mut back = begun(&beat("back", ", waits = 0.2"));
    let mut once = begun(&beat("once", ", waits = 0.2"));

    assert_eq!(
        reached(&mut round, 5, 60),
        ["first", "second", "third", "first", "second"]
    );
    assert_eq!(
        reached(&mut back, 6, 60),
        ["first", "second", "third", "second", "first", "second"]
    );
    assert_eq!(reached(&mut once, 4, 40), ["first", "second", "third"]);
    assert!(apart(at(&once, "patrol"), at(&once, "third")) < 0.75);
}

#[test]
fn rounds_that_were_done_once_turn_to_what_comes_then() {
    let scene = format!(
        "{}\n[entities.patrol-rests]\nparent = \"patrol\"\nintent = {{ name = \"rests\" }}\n",
        beat("once", ", then = \"rests\"")
    );
    let mut game = begun(&scene);

    assert!(until(&mut game, 30, |game| mind(game, "patrol").state == "rests"));
    assert!(apart(at(&game, "patrol"), at(&game, "third")) < 0.75);
    assert_eq!(mind(&game, "patrol").point, "");
}

#[test]
fn rounds_wait_at_a_point_turned_as_it_looks() {
    let mut game = begun(&beat("round", ", waits = 3.0"));

    assert!(until(&mut game, 20, |game| {
        let mind = mind(game, "patrol");

        mind.point == "second" && mind.waited.is_some()
    }));

    steps(&mut game, 2 * STEPS_A_SECOND);

    let patrol = entity(&game, "patrol");
    let bearing = game.world.get::<Place>(patrol).expect("a place").bearing;

    assert_eq!(mind(&game, "patrol").point, "second");
    assert!((bearing - 90.0).abs() < 1.0, "{bearing}");

    steps(&mut game, 2 * STEPS_A_SECOND);

    assert_eq!(mind(&game, "patrol").point, "third");
}

#[test]
fn a_turn_that_hears_reaches_and_comes_back_goes_on_to_the_next_point() {
    let mut game = begun(&format!("{}{A_HALT}", beat("round", "")));

    let mut halted_at = Vec::new();
    let mut state = String::new();

    for _ in 0..60 * STEPS_A_SECOND {
        steps(&mut game, 1);

        let now = mind(&game, "patrol").state;

        if now != state && now == "halts" {
            halted_at.push(at(&game, "patrol"));
        }

        state = now;

        if halted_at.len() == 4 {
            break;
        }
    }

    let posts = ["first", "second", "third", "first"];

    assert_eq!(halted_at.len(), 4);

    for (there, post) in halted_at.iter().zip(posts) {
        assert!(apart(*there, at(&game, post)) < 0.75, "{post}: {there:?}");
    }
}

#[test]
fn rounds_end_alike_over_even_and_uneven_frames() {
    const STEPS: u64 = 40 * STEPS_A_SECOND;

    let uneven = [
        Duration::from_nanos(1_000_000_000 / 30),
        Duration::from_nanos(1_000_000_000 / 144),
        Duration::from_nanos(1_000_000_000 / 47),
    ];

    for goes_round in ["round", "back", "once"] {
        let scene = beat(goes_round, ", waits = 0.7");
        let mut even = begun(&scene);
        let mut other = begun(&scene);

        after_steps(&mut even, STEPS, |_| A_SIXTIETH);
        after_steps(&mut other, STEPS - 4, |frame| {
            uneven[frame as usize % uneven.len()]
        });
        after_steps(&mut other, STEPS, |_| A_SIXTIETH);

        assert_eq!(
            even.world.resource::<Clock>().steps,
            other.world.resource::<Clock>().steps
        );
        assert_eq!(mind(&even, "patrol"), mind(&other, "patrol"));
        assert_eq!(at(&even, "patrol"), at(&other, "patrol"));
    }
}

#[test]
fn a_save_made_on_the_rounds_goes_on_to_the_same_point() {
    let scene_said = beat("back", ", waits = 0.2");
    let mut game = begun(&scene_said);

    let scene = read(&scene_said, &game);

    assert_eq!(reached(&mut game, 3, 40).len(), 3);

    steps(&mut game, STEPS_A_SECOND);

    let was = mind(&game, "patrol");
    let section = saved(&mut game, &scene);
    let mut back = back_from(&section, &scene);

    assert_eq!(mind(&back, "patrol"), was);
    assert_eq!(was.point, "second");
    assert!(was.heads_back);
    assert_eq!(reached(&mut back, 2, 40), ["second", "first"]);
}

#[test]
fn a_point_that_cannot_be_reached_is_passed_over() {
    let mut game = begun(&format!("{A_PEN}{}", beat("round", ", waits = 0.2")));

    assert_eq!(
        reached(&mut game, 4, 90),
        ["first", "third", "first", "third"]
    );
}

#[test]
fn rounds_that_can_reach_no_point_wait_and_stay_in_their_state() {
    let scene = format!(
        "{A_PEN}{}",
        A_BEAT
            .replace("place.at = [4.0, 0.0, 4.0]", "place.at = [4.0, 0.0, -4.0]")
            .replace(
                "place.at = [-4.0, 0.0, -4.0]",
                "place.at = [4.0, 0.0, -4.5]"
            )
    );
    let mut game = begun(&scene);

    steps(&mut game, 30 * STEPS_A_SECOND);

    let mind = mind(&game, "patrol");

    assert_eq!(mind.state, "rounds");
    assert_eq!(mind.passed_over, 3);
    assert_eq!(mind.waited, None);
}

#[test]
fn rounds_go_on_from_the_nearest_point_when_entered() {
    let mut game = begun(&beat("round", "").replace(
        "place.at = [-4.0, 0.02, -1.0]",
        "place.at = [4.0, 0.02, 1.0]",
    ));

    steps(&mut game, 2);

    assert_eq!(mind(&game, "patrol").point, "third");
}
