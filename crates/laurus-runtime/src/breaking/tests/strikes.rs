use std::{collections::BTreeMap, time::Duration};

use laurus_physics::Breaks;
use laurus_scene::{Clock, Place, Scene};
use laurus_script::{Said, Scripts, script_keeps_the};

use super::{
    A_SIXTIETH, RATES, asks, entity, id, knows_its_pieces, lie, no_script_failed, plays_until,
    scene_of,
};
use crate::game::Game;

const HEARS: &str = r#"
let heard = [];

fn told(what, with_it) {
    if what == "strikes" || what == "struck" {
        heard.push(#{
            what: what,
            thing: with_it.thing.id,
            other: with_it.other.id,
            at: with_it.at,
            hard: with_it.hard,
            kilograms: with_it.kilograms
        });
    }
}
"#;

const YARD: &str = r#"
laurus = "scene"
version = 1

[entities.yard]
place = {}
script.file = "hears.rhai"

[entities.floor]
parent = "yard"
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.shelf]
place.at = [0.0, 0.5, 0.0]
solid.size = [3.0, 1.0, 3.0]
script.file = "hears.rhai"

[entities.crates]
place = {}
script.file = "hears.rhai"

[entities.dropped]
parent = "crates"
place = { at = [0.0, 5.0, 0.0], bearing = 30.0, pitch = 20.0 }
model.file = "models/crate.glb"
solid.density = 180.0
body = {}
breaks = { struck_over = 150.0, pieces = 12, seed = 8, goes_after = 0.0, tells_over = 30.0 }
script.file = "hears.rhai"
"#;

const ALL_LIES_AT: u64 = 400;
const TOLD_OVER: f64 = 30.0;
const MOST_TOLD_IN_A_STEP: usize = 16;

#[derive(Clone, Debug, PartialEq)]
struct Heard {
    what: String,
    thing: String,
    other: String,
    said: BTreeMap<String, Said>,
}

fn text(said: &BTreeMap<String, Said>, name: &str) -> String {
    match said.get(name) {
        Some(Said::Text(text)) => text.clone(),
        other => panic!("{name} is {other:?}"),
    }
}

impl Heard {
    fn number(&self, name: &str) -> f64 {
        match self.said.get(name) {
            Some(Said::Number(number)) => *number,
            other => panic!("{name} is {other:?}"),
        }
    }

    fn high(&self) -> f64 {
        match self.said.get("at") {
            Some(Said::Vector(at)) => at.y,
            other => panic!("at is {other:?}"),
        }
    }
}

fn begun(scene: &Scene) -> Game {
    let mut game = Game::default();

    knows_its_pieces(&mut game, scene);
    game.world
        .resource_mut::<Scripts>()
        .read("hears.rhai", HEARS)
        .expect("a script");
    game.begin(scene).expect("it begins");
    game
}

fn heard_by(game: &Game, who: &str) -> Vec<Heard> {
    let Some(Said::List(heard)) = script_keeps_the(&game.world, entity(game, who), "heard") else {
        panic!("{who} hears");
    };

    heard
        .into_iter()
        .map(|heard| {
            let Said::Table(said) = heard else {
                panic!("{heard:?} is a table");
            };

            Heard {
                what: text(&said, "what"),
                thing: text(&said, "thing"),
                other: text(&said, "other"),
                said,
            }
        })
        .collect()
}

fn all_heard(scene: &Scene, frame: Duration) -> [Vec<Heard>; 4] {
    let mut game = begun(scene);

    plays_until(&mut game, frame, ALL_LIES_AT);
    no_script_failed(&game);
    ["dropped", "crates", "shelf", "yard"].map(|who| heard_by(&game, who))
}

#[test]
fn what_a_loose_piece_strikes_is_told_to_what_broke_to_what_it_struck_and_to_all_above_them() {
    let scene = scene_of(YARD);

    let [slowest, sixtieth, fast] = RATES.map(|frame| all_heard(&scene, frame));
    let [dropped, crates, shelf, yard] = &sixtieth;

    let struck = |other: &str| -> Vec<Heard> {
        dropped
            .iter()
            .filter(|heard| heard.other == other)
            .cloned()
            .map(|heard| Heard {
                what: "struck".to_owned(),
                said: heard
                    .said
                    .into_iter()
                    .chain([("what".to_owned(), Said::Text("struck".to_owned()))])
                    .collect(),
                ..heard
            })
            .collect()
    };

    assert!(shelf.len() > 1 && yard.len() > 1, "{dropped:?}");
    assert_eq!(dropped.len(), shelf.len() + yard.len());
    assert_eq!(dropped, crates);
    assert_eq!(shelf, &struck("shelf"));
    assert_eq!(yard, &struck("floor"));

    for heard in dropped {
        let fell = (2.0 * 9.81 * (5.0 - heard.high())).sqrt();
        let [hard, kilograms] = ["hard", "kilograms"].map(|name| heard.number(name));

        assert_eq!(
            (heard.what.as_str(), heard.thing.as_str()),
            ("strikes", "dropped")
        );
        assert!(hard >= TOLD_OVER, "{hard}");
        assert!(hard < 2.0 * kilograms * fell, "{hard} by {kilograms}");
    }

    assert_eq!(slowest, sixtieth);
    assert_eq!(sixtieth, fast);
}

#[test]
fn nothing_is_told_of_strikes_unless_it_is_asked_for_and_asking_moves_no_piece() {
    let asked = scene_of(YARD);
    let mut unasked = asked.clone();

    asks(&mut unasked, "dropped", |breaks| breaks.tells_over = 0.0);

    let [told, silent] = [&asked, &unasked].map(|scene| {
        let mut game = begun(scene);

        plays_until(&mut game, A_SIXTIETH, ALL_LIES_AT);
        (heard_by(&game, "dropped").len(), lie(&mut game))
    });

    assert!(told.0 > 0);
    assert_eq!(silent.0, 0);
    assert_eq!(told.1, silent.1);
}

#[test]
fn a_piece_that_strikes_what_broke_already_tells_the_whole_that_was_and_never_a_piece() {
    let mut scene = scene_of(YARD);

    let other = scene.entities.get(&id("dropped")).expect("a crate").clone();
    let mut place = other.part::<Place>().expect("a place");
    let breaks = other.part::<Breaks>().expect("it breaks");

    place.at = [0.2, 7.0, 0.1];
    scene.entities.insert(
        id("after"),
        other.with(&place).with(&Breaks { seed: 9, ..breaks }),
    );

    let mut game = begun(&scene);

    plays_until(&mut game, A_SIXTIETH, ALL_LIES_AT);
    no_script_failed(&game);

    let wholes = ["dropped", "after", "shelf", "floor"];
    let heard = heard_by(&game, "after");
    let is_of = |what: &str, thing: &str, other: &str| {
        heard.iter().any(|heard| {
            (
                heard.what.as_str(),
                heard.thing.as_str(),
                heard.other.as_str(),
            ) == (what, thing, other)
        })
    };

    assert!(
        heard
            .iter()
            .all(|heard| wholes.contains(&heard.other.as_str()))
    );
    assert!(is_of("strikes", "after", "dropped"), "{heard:?}");
    assert!(is_of("struck", "dropped", "after"), "{heard:?}");
}

#[test]
fn of_many_strikes_in_one_step_the_hardest_few_are_told() {
    let mut scene = scene_of(&YARD.replace("bearing = 30.0, pitch = 20.0", "bearing = 0.0"));

    asks(&mut scene, "dropped", |breaks| {
        breaks.is_broken = true;
        breaks.pieces = 100;
        breaks.tells_over = 0.01;
    });

    let mut game = begun(&scene);
    let mut had = 0;
    let mut most = 0;

    for step in 1..=ALL_LIES_AT {
        plays_until(&mut game, A_SIXTIETH, step);

        let heard = heard_by(&game, "dropped");
        let hard: Vec<f64> = heard[had..]
            .iter()
            .map(|heard| heard.number("hard"))
            .collect();

        assert!(hard.is_sorted_by(|one, other| one >= other), "{hard:?}");
        assert!(hard.len() <= MOST_TOLD_IN_A_STEP, "{}", hard.len());

        had = heard.len();
        most = most.max(hard.len());
    }

    assert_eq!(game.world.resource::<Clock>().steps, ALL_LIES_AT);
    assert_eq!(most, MOST_TOLD_IN_A_STEP);
}
