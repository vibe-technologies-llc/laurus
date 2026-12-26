use std::{
    fmt::Write as _,
    time::{Duration, Instant},
};

use toml::Value;

use super::{Became, Delta, EntityDifference, SceneDifference};
use crate::{
    id::Id,
    merge::{Over, Stand},
    registry::Registry,
    scene::Scene,
};

const ENTITIES_OF_A_LARGE_SCENE: usize = 10_000;
const LONGEST_A_LARGE_SCENE_TAKES: Duration = Duration::from_secs(5);

struct Case {
    says: &'static str,
    before: &'static str,
    after: &'static str,
    finds: &'static [(&'static str, Became, &'static [&'static str])],
}

const CASES: &[Case] = &[
    Case {
        says: "a scene left as it was",
        before: "[sky]\nlux = 5\n[entities.a]\nlamp.lumens = 1",
        after: "[sky]\nlux = 5\n[entities.a]\nlamp.lumens = 1",
        finds: &[],
    },
    Case {
        says: "what is only written another way",
        before: "[entities.a]\nplace.at = [2, 0, 0]\nlamp = {}",
        after: "[entities.a]\nlamp = {}\nplace = { at = [2.0, 0.0, 0.0], bearing = 0 }",
        finds: &[],
    },
    Case {
        says: "an entity added and one taken out",
        before: "[entities.a]\n[entities.b]\nname = \"B\"\nlamp.lumens = 1",
        after: "[entities.a]\n[entities.c]\nlamp = {}",
        finds: &[
            ("b", Became::Removed, &["name", "lamp"]),
            ("c", Became::Added, &["lamp"]),
        ],
    },
    Case {
        says: "a name, a field, a part and a prefab changed",
        before: "[entities.a]\nname = \"A\"\nfrom = \"one.toml\"\nlamp = { lumens = 1, kelvin = 2000 }\nplace = {}",
        after: "[entities.a]\nname = \"B\"\nfrom = \"two.toml\"\nlamp = { lumens = 2, kelvin = 2000 }\nmodel.file = \"a.glb\"",
        finds: &[(
            "a",
            Became::Changed,
            &["name", "from", "lamp.lumens", "model", "place"],
        )],
    },
    Case {
        says: "an entity hung elsewhere, its place among its new siblings with it",
        before: "[entities.a]\n[entities.b]\n[entities.c]\norder = \"0\"",
        after: "[entities.a]\n[entities.b]\n[entities.c]\nparent = \"b\"\norder = \"q\"",
        finds: &[("c", Became::Changed, &["parent"])],
    },
    Case {
        says: "an entity put in another order where it hung",
        before: "[entities.a]\n[entities.b]",
        after: "[entities.a]\norder = \"c\"\n[entities.b]",
        finds: &[("a", Became::Changed, &["order"])],
    },
    Case {
        says: "the parts of the scene as a whole",
        before: "[sky]\nsun_height = 10\n[fog]\nvisibility = 100",
        after: "[sky]\nsun_height = 20\n[wind]\nspeed = 3",
        finds: &[("", Became::Changed, &["fog", "sky.sun_height", "wind"])],
    },
    Case {
        says: "a field of what a prefab holds changed and one taken away",
        before: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 1",
        after: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nwithout = [\"lamp.kelvin\"]\nlamp.lumens = 2",
        finds: &[(
            "gate/flame",
            Became::Changed,
            &["lamp.kelvin", "lamp.lumens"],
        )],
    },
    Case {
        says: "what a prefab holds taken out of this instance",
        before: "[entities.gate]\nfrom = \"gate.toml\"",
        after: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/arm\"]\ngone = true",
        finds: &[("gate/arm", Became::Removed, &[])],
    },
    Case {
        says: "a change to what a prefab holds taken back",
        before: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 1",
        after: "[entities.gate]\nfrom = \"gate.toml\"",
        finds: &[("gate/flame", Became::Changed, &["lamp"])],
    },
    Case {
        says: "a prefab placed with what differs in it",
        before: "",
        after: "[entities.gate]\nfrom = \"gate.toml\"\n[entities.\"gate/flame\"]\nlamp.lumens = 2",
        finds: &[
            ("gate", Became::Added, &["from"]),
            ("gate/flame", Became::Changed, &["lamp"]),
        ],
    },
    Case {
        says: "a part nothing here knows",
        before: "[entities.a]\nswing = { by = \"the wind\", times = [1, nan] }",
        after: "[entities.a]\nswing = { by = \"a hand\", times = [1, nan] }",
        finds: &[("a", Became::Changed, &["swing.by"])],
    },
];

fn read(body: &str) -> Scene {
    let text = format!("laurus = \"scene\"\nversion = 1\n{body}");

    Scene::read(&text, &Registry::default()).unwrap_or_else(|error| panic!("{error:?} in {body}"))
}

fn between(before: &str, after: &str) -> SceneDifference {
    SceneDifference::between(&read(before), &read(after), &Registry::default())
}

fn over(over: &Over) -> String {
    match over {
        Over::Entity => "entity".to_owned(),
        Over::Ring => "ring".to_owned(),
        Over::Name => "name".to_owned(),
        Over::Parent => "parent".to_owned(),
        Over::Order => "order".to_owned(),
        Over::From => "from".to_owned(),
        Over::Part(part) => part.clone(),
        Over::Field { part, field } => format!("{part}.{field}"),
    }
}

fn found(difference: &SceneDifference) -> Vec<(String, Became, Vec<String>)> {
    let each = |deltas: &[Delta]| deltas.iter().map(|delta| over(&delta.over)).collect();
    let whole = (!difference.whole.is_empty())
        .then(|| (String::new(), Became::Changed, each(&difference.whole)));

    whole
        .into_iter()
        .chain(
            difference
                .entities
                .iter()
                .map(|entity| (entity.id.to_string(), entity.became, each(&entity.deltas))),
        )
        .collect()
}

fn turned_about(difference: &SceneDifference) -> SceneDifference {
    let deltas = |deltas: &[Delta]| {
        deltas
            .iter()
            .map(|delta| Delta {
                over: delta.over.clone(),
                before: delta.after.clone(),
                after: delta.before.clone(),
            })
            .collect()
    };

    SceneDifference {
        whole: deltas(&difference.whole),
        called: difference.no_longer_called.clone(),
        no_longer_called: difference.called.clone(),
        entities: difference
            .entities
            .iter()
            .map(|entity| EntityDifference {
                id: entity.id.clone(),
                became: match entity.became {
                    Became::Added => Became::Removed,
                    Became::Removed => Became::Added,
                    Became::Changed => Became::Changed,
                },
                deltas: deltas(&entity.deltas),
            })
            .collect(),
    }
}

fn many(count: usize, lumens: usize) -> String {
    let mut scene = String::new();

    for number in 0..count {
        writeln!(
            scene,
            "[entities.lamp-{number}]\nname = \"Lamp {number}\"\nplace.at = [{number}, 0, 0]\nlamp.lumens = {lumens}"
        )
        .expect("text");
    }

    scene
}

#[test]
fn what_changed_between_two_scenes_is_told_by_entity_part_and_field() {
    for case in CASES {
        let expected: Vec<(String, Became, Vec<String>)> = case
            .finds
            .iter()
            .map(|(entity, became, overs)| {
                let overs = overs.iter().map(|over| (*over).to_owned()).collect();

                ((*entity).to_owned(), *became, overs)
            })
            .collect();

        assert_eq!(
            found(&between(case.before, case.after)),
            expected,
            "{}",
            case.says
        );
    }
}

#[test]
fn swapping_the_sides_swaps_what_was_added_with_what_was_removed() {
    for case in CASES {
        assert_eq!(
            between(case.after, case.before),
            turned_about(&between(case.before, case.after)),
            "{}",
            case.says
        );
    }
}

#[test]
fn nothing_applied_is_nothing_told() {
    let registry = Registry::default();

    for case in CASES {
        for side in [case.before, case.after] {
            let scene = read(side);
            let written = Scene::read(&scene.written(&registry), &registry).expect("a scene");

            assert!(between(side, side).is_empty(), "{}", case.says);
            assert!(
                SceneDifference::between(&scene, &written, &registry).is_empty(),
                "{}",
                case.says
            );
        }
    }
}

#[test]
fn what_is_said_before_and_after_is_as_each_side_says_it() {
    let difference = between(
        "[entities.a]\nparent = \"b\"\nlamp.lumens = 1\n[entities.b]",
        "[entities.a]\n[entities.b]\n[entities.c]\nname = \"C\"",
    );
    let [a, c] = difference.entities.as_slice() else {
        panic!("{difference:?}");
    };
    let text = |text: &str| Stand::Said(Value::String(text.to_owned()));

    assert_eq!(
        (&a.deltas[0].before, &a.deltas[0].after),
        (&text("b"), &Stand::Unsaid)
    );
    assert_eq!(a.deltas[1].after, Stand::Unsaid);
    assert_eq!(
        (&c.deltas[0].before, &c.deltas[0].after),
        (&Stand::Unsaid, &text("C"))
    );
}

#[test]
fn a_line_of_what_something_is_called_anew_is_told() {
    let before = "called_anew = [[\"lamp\", \"lantern\"]]\n[entities.lantern]";
    let after = "called_anew = [[\"lamp\", \"lantern\"], [\"post\", \"pole\"]]\n[entities.lantern]";

    let difference = between(before, after);
    let id = |text: &str| Id::new(text).expect("an id");

    assert_eq!(difference.called, [[id("post"), id("pole")]]);
    assert!(difference.no_longer_called.is_empty() && difference.entities.is_empty());
    assert!(!difference.is_empty());
    assert_eq!(between(after, before), turned_about(&difference));
}

#[test]
fn a_scene_of_ten_thousand_entities_is_compared_within_five_seconds() {
    let registry = Registry::default();
    let before = read(&many(ENTITIES_OF_A_LARGE_SCENE, 1));
    let after = read(&many(ENTITIES_OF_A_LARGE_SCENE, 2));

    let started = Instant::now();
    let difference = SceneDifference::between(&before, &after, &registry);
    let taken = started.elapsed();

    assert_eq!(difference.entities.len(), ENTITIES_OF_A_LARGE_SCENE);
    assert!(taken < LONGEST_A_LARGE_SCENE_TAKES, "{taken:?}");
}
