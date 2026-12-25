use serde_json::{Value, json};

use super::{HAND, Hands, MOST_HANDS};
use crate::mcp::given::{Given, Kind, Takes};

const TAKES: &[Takes] = &[Takes::needed(
    "hands",
    Kind::Each {
        takes: HAND,
        most: MOST_HANDS,
    },
    "What is done.",
)];
const A_SECOND_AND_A_HALF: u32 = 90;

fn read(hands: Value) -> Result<Hands, String> {
    let given = json!({ "hands": hands });
    let given = given.as_object().expect("an object");

    Given::to(TAKES, given)
        .and_then(|given| Hands::read(&given.each("hands"), "hands", A_SECOND_AND_A_HALF))
        .map_err(|refusal| refusal.to_string())
}

fn steps_of(hands: &Hands) -> Vec<(u32, Vec<String>, Vec<String>)> {
    hands
        .tape
        .moments
        .iter()
        .map(|(step, moment)| {
            (
                *step,
                moment.holds.keys().cloned().collect(),
                moment.lets_go.iter().cloned().collect(),
            )
        })
        .filter(|(_, holds, lets_go): &(u32, Vec<String>, Vec<String>)| {
            !holds.is_empty() || !lets_go.is_empty()
        })
        .collect()
}

fn words(all: &[&str]) -> Vec<String> {
    all.iter().map(|word| (*word).to_owned()).collect()
}

#[test]
fn a_press_is_a_tap_or_held_as_long_as_said_and_a_stick_stays_leant() {
    let hands = read(json!([
        { "at": 1, "press": "leap", "for": 0.25 },
        { "at": 0, "stick": "walk", "by": [0, 3] },
        { "at": 0.5, "press": "use" },
    ]))
    .expect("hands");

    assert_eq!(hands.tape.steps, A_SECOND_AND_A_HALF);
    assert_eq!(hands.tape.moments[&0].holds["walk"], [0.0, 1.0]);
    assert_eq!(
        steps_of(&hands),
        [
            (0, words(&["walk"]), words(&[])),
            (30, words(&["use"]), words(&[])),
            (31, words(&[]), words(&["use"])),
            (60, words(&["leap"]), words(&[])),
            (75, words(&[]), words(&["leap"])),
        ]
    );
    assert_eq!(hands.asked.len(), 3);
}

#[test]
fn what_is_held_again_before_it_is_let_go_is_held_on_and_a_release_ends_it() {
    let hands = read(json!([
        { "at": 0, "press": "leap", "for": 0.5 },
        { "at": 0.5, "press": "leap", "for": 0.25 },
        { "at": 1, "stick": "walk", "by": [1, 0], "for": 0.5 },
        { "at": 1.25, "release": "walk" },
    ]))
    .expect("hands");

    assert_eq!(
        steps_of(&hands),
        [
            (0, words(&["leap"]), words(&[])),
            (30, words(&["leap"]), words(&[])),
            (45, words(&[]), words(&["leap"])),
            (60, words(&["walk"]), words(&[])),
            (75, words(&[]), words(&["walk"])),
        ]
    );
}

#[test]
fn pushes_of_one_step_are_summed_and_a_button_is_no_part_of_the_tape() {
    let hands = read(json!([
        { "at": 0, "push": "look", "by": [10, 0] },
        { "at": 0, "push": "look", "by": [5, -2] },
        { "at": 0, "button": "go-on" },
    ]))
    .expect("hands");

    assert_eq!(hands.tape.moments[&0].pushes["look"], [15.0, -2.0]);
    assert_eq!(hands.chooses.len(), 1);
    assert_eq!(hands.asked.len(), 2);
}

#[test]
fn a_hand_that_does_not_say_one_thing_in_time_is_refused_with_why() {
    for (hand, says) in [
        (json!({ "at": 0 }), "takes one of"),
        (
            json!({ "at": 0, "press": "a", "button": "b" }),
            "takes one of",
        ),
        (json!({ "at": 0, "stick": "walk" }), "hands[0].by is needed"),
        (
            json!({ "at": 0, "press": "a", "by": [0, 1] }),
            "hands[0].by is taken only with stick or push",
        ),
        (
            json!({ "at": 0, "release": "a", "for": 1 }),
            "hands[0].for is taken only with press or stick",
        ),
        (
            json!({ "at": 1.5, "press": "a" }),
            "hands[0].at is not within",
        ),
        (json!({ "at": 121, "press": "a" }), "hands[0].at takes"),
        (json!({ "press": "a" }), "hands[0].at is needed"),
        (
            json!({ "at": 0, "push": "a", "by": [0] }),
            "hands[0].by takes two numbers",
        ),
        (json!({ "at": 0, "press": "a", "when": 1 }), "hands[0].when"),
    ] {
        let refused = read(json!([hand])).expect_err("refused");

        assert!(refused.contains(says), "{refused}");
    }

    assert!(read(json!(vec![json!({ "at": 0, "press": "a" }); 257])).is_err());
}
