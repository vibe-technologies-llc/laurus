use std::{
    env, fs,
    path::{Path, PathBuf},
};

use serde_json::{Value, json};

use super::mcp::{Client, STREET, Scratch};

const ROOFS_ON_A_TAPE: [(u32, &str); 7] = [
    (0, "walk"),
    (98, "press"),
    (104, "release"),
    (174, "press"),
    (180, "release"),
    (268, "press"),
    (274, "release"),
];
const RUNNER: &str = "runner/body";

fn samples() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes")
}

fn copies(from: &Path, to: &Path) {
    if from.is_dir() {
        fs::create_dir_all(to).expect("a folder");

        for entry in fs::read_dir(from).expect("a folder") {
            let entry = entry.expect("an entry");

            copies(&entry.path(), &to.join(entry.file_name()));
        }
    } else {
        fs::create_dir_all(to.parent().expect("a folder")).expect("a folder");
        fs::copy(from, to).expect("a copy");
    }
}

fn with_the_sample(files: &[(&str, &str)]) -> Scratch {
    let scratch = Scratch::made();

    for (from, to) in files {
        copies(&samples().join(from), &scratch.project().join(to));
    }

    scratch
}

fn seconds(step: u32) -> f64 {
    f64::from(step) / 60.0
}

fn the_roofs_by_hand() -> Vec<Value> {
    ROOFS_ON_A_TAPE
        .iter()
        .map(|&(step, does)| match does {
            "walk" => json!({ "at": seconds(step), "stick": "walk", "by": [0, 1] }),
            does => json!({ "at": seconds(step), does: "leap" }),
        })
        .map(|mut hand| {
            if hand.get("press").is_some() {
                hand["for"] = json!(seconds(6));
            }

            hand
        })
        .filter(|hand| hand.get("release").is_none())
        .collect()
}

fn played_over_the_roofs(client: &mut Client) -> Value {
    client.does(
        "play",
        json!({
            "scene": "course.toml",
            "seconds": 6,
            "read": [RUNNER],
            "hands": the_roofs_by_hand(),
            "looks": [{ "at": 2 }],
        }),
    )
}

#[test]
fn a_sample_walked_in_by_its_hands_ends_where_the_same_tape_leaves_it_in_a_rehearsal() {
    let scratch = with_the_sample(&[("parkour", "")]);
    let mut client = scratch.client_without_a_card();

    let played = played_over_the_roofs(&mut client);
    let again = played_over_the_roofs(&mut client);

    let ends = &played["entities_after"][0]["parts"]["place"]["at"];

    assert_eq!(played["ended"], "after the seconds asked for", "{played}");
    assert!(ends[2].as_f64().expect("along") < -9.0, "{played}");
    assert_eq!(again["entities_after"], played["entities_after"], "{again}");
    assert_eq!(again["at_the_end"], played["at_the_end"]);
    assert_eq!(&played["at_the_end"]["stands"]["at"], ends, "{played}");
    assert!(played["looks"][0]["eye"].is_array(), "{played}");
    assert_eq!(played["looks"][0]["at"], 2.0);

    fs::write(
        scratch.project().join("tests/handed.rhai"),
        format!(
            "let scene = \"course.toml\";\n\nfn the_tape_ends_where_the_hands_did() {{\n    begin_tape(\"roofs.tape\");\n    wait(6.0);\n\n    claim_near(find(\"{RUNNER}\").place.at, vec({}, {}, {}), 0.001);\n}}\n",
            ends[0], ends[1], ends[2]
        ),
    )
    .expect("a test");

    let rehearsed = client.does("run_tests", json!({ "name": "handed" }));

    assert_eq!(rehearsed["how_many"], 1, "{rehearsed}");
    assert_eq!(rehearsed["how_many_fail"], 0, "{rehearsed}");

    client.ends_well();
}

#[test]
fn a_door_opens_by_an_action_of_its_script() {
    let scratch = with_the_sample(&[
        ("lock.toml", "scenes/lock.toml"),
        ("scripts/lock.rhai", "scripts/lock.rhai"),
        ("scripts/goes-out.rhai", "scripts/goes-out.rhai"),
    ]);
    let mut client = scratch.client();
    let play = |client: &mut Client, hands: Value| {
        let played = client.does(
            "play",
            json!({ "scene": "scenes/lock.toml", "seconds": 2, "read": ["door"], "hands": hands }),
        );

        played["entities_after"][0]["parts"]["place"]["at"][1]
            .as_f64()
            .expect("a height")
    };

    let shut = play(&mut client, json!([{ "at": 0, "press": "sluices" }]));
    let opened = play(&mut client, json!([{ "at": 0.5, "press": "door" }]));

    assert!((shut + 2.95).abs() < 0.01, "{shut}");
    assert!(opened > -2.4, "{opened}");

    client.ends_well();
}

#[test]
fn a_button_of_the_interface_is_chosen_by_its_id_at_its_moment() {
    let scratch = with_the_sample(&[
        ("menu.toml", "scenes/menu.toml"),
        ("scripts/menu.rhai", "scripts/menu.rhai"),
    ]);
    let mut client = scratch.client();
    let play = |client: &mut Client, hands: Value| {
        client.does(
            "play",
            json!({ "scene": "scenes/menu.toml", "seconds": 1, "read": ["panel"], "hands": hands }),
        )
    };
    let is_shown = |played: &Value| played["entities_after"][0]["parts"]["panel"]["shown"] != false;

    let opened = play(&mut client, json!([{ "at": 0, "press": "menu" }]));
    let closed = play(
        &mut client,
        json!([{ "at": 0, "press": "menu" }, { "at": 0.5, "button": "go-on" }]),
    );
    let too_soon = play(&mut client, json!([{ "at": 0, "button": "go-on" }]));
    let wrong = client.is_refused(
        "play",
        json!({ "scene": "scenes/menu.toml", "seconds": 1, "hands": [{ "at": 0, "button": "go-onn" }] }),
    );

    assert!(is_shown(&opened), "{opened}");
    assert!(!is_shown(&closed), "{closed}");
    assert_eq!(closed["buttons_not_chosen"], Value::Null, "{closed}");
    assert_eq!(too_soon["buttons_not_chosen"], json!(["0.00s go-on"]));
    assert!(wrong.contains("near it: go-on"), "{wrong}");

    client.ends_well();
}

#[test]
fn a_wrong_action_or_hand_is_refused_with_what_there_is_and_bounds_are_held() {
    let scratch = Scratch::made();
    let mut client = scratch.client();
    let refused = |client: &mut Client, mut arguments: Value| {
        arguments["scene"] = json!(STREET);
        arguments["seconds"] = json!(1);

        client.is_refused("play", arguments)
    };

    for (arguments, says) in [
        (
            json!({ "hands": [{ "at": 0.5, "press": "leapt" }] }),
            "no action is called leapt; near it: leap",
        ),
        (
            json!({ "hands": [{ "at": 0.5, "press": "leapt" }] }),
            "walk (stick)",
        ),
        (
            json!({ "hands": [{ "at": 0, "press": "walk" }] }),
            "walk is leant",
        ),
        (
            json!({ "hands": [{ "at": 1, "press": "leap" }] }),
            "hands[0].at is not within",
        ),
        (
            json!({ "looks": [{ "at": 2 }] }),
            "looks[0].at is not within",
        ),
        (json!({ "looks": vec![json!({ "at": 0 }); 5] }), "1 to 4"),
        (
            json!({ "hands": vec![json!({ "at": 0, "press": "leap" }); 257] }),
            "1 to 256",
        ),
        (
            json!({ "looks": [{ "at": 0, "aspect": "nothing" }] }),
            "looks[0].aspect takes one of",
        ),
    ] {
        let why = refused(&mut client, arguments);

        assert!(why.contains(says), "{why}");
    }

    client.ends_well();
}

fn played_with_looks(client: &mut Client) -> Value {
    client.calls(
        "play",
        json!({
            "scene": STREET,
            "seconds": 1,
            "read": ["lamp"],
            "hands": [{ "at": 0.5, "press": "leap" }],
            "changes_after_seconds": 0.25,
            "changes": [{ "do": "set", "entities": ["lamp"], "parts": { "lamp": { "lumens": 7 } } }],
            "looks": [{ "at": 0 }, { "at": 1 }],
            "width": 96,
            "height": 64,
        }),
    )
}

fn pictures_in(result: &Value) -> usize {
    result["content"]
        .as_array()
        .expect("content")
        .iter()
        .filter(|content| content["type"] == "image")
        .count()
}

#[test]
fn hands_and_changes_go_together_by_time_and_a_look_without_a_card_is_said() {
    let scratch = Scratch::made();
    let mut client = scratch.client_without_a_card();

    let result = played_with_looks(&mut client);

    assert_eq!(result["isError"], false, "{result}");

    let told = &result["structuredContent"];
    let log = told["log"].to_string();

    assert_eq!(told["took_the_changes"], true, "{told}");
    assert_eq!(told["entities_after"][0]["parts"]["lamp"]["lumens"], 7);
    assert!(log.contains("0.00s info: the lamp is lit"), "{log}");
    assert_eq!(told["looks"][1]["at"], 1.0, "{told}");
    assert!(told["pictures_not_taken"].is_string(), "{told}");
    assert_eq!(pictures_in(&result), 0);

    client.ends_well();
}

#[test]
fn each_look_hands_back_a_picture_where_there_is_a_card() {
    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return;
    }

    let scratch = Scratch::made();
    let mut client = scratch.client();

    let result = played_with_looks(&mut client);

    assert_eq!(pictures_in(&result), 2, "{result}");
    assert_eq!(result["structuredContent"]["looks"][1]["picture_number"], 2);

    client.ends_well();
}
