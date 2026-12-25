use super::{Altered, Alters, Met, altered_by};
use crate::{error::Error, registry::Registry, scene::Scene};

const START: &str = r#"laurus = "scene"
version = 1

[sky]
sun_height = 2.0

[entities.hut]
name = "A hut"
place = { at = [1.0, 0.0, 0.0] }

[entities.lamp]
parent = "hut"
place = { at = [0.0, 2.0, 0.0] }
lamp = { lumens = 40.0, kelvin = 2000.0 }

[entities.gate]
from = "gate.toml"
place = { at = [4.0, 0.0, 0.0] }
"#;

const WORDS: &str = r#"[greet]
hello = "Hello"
bye = "Goodbye"

[menu]
play = "Play"
"#;

fn alters(text: &str) -> Alters {
    Alters::read(&format!("laurus = \"changes\"\nversion = 1\n{text}")).expect("changes")
}

fn altered(file: &str, by: &[(&str, &str)]) -> (Altered, Vec<Vec<Met>>) {
    let registry = Registry::default();
    let mut altered = Altered::read(file, &registry).expect("a file");

    let met = by
        .iter()
        .map(|(who, text)| altered.is_altered_by(&alters(text), who, &registry))
        .collect();

    (altered, met)
}

fn table(altered: &Altered) -> toml::Table {
    altered.written().parse().expect("a table")
}

fn not_there(at: &str, taken_by: Option<&str>) -> Met {
    Met::NotThere {
        at: at.to_owned(),
        taken_by: taken_by.map(str::to_owned),
    }
}

fn by_both(at: &str, earlier: &str) -> Met {
    Met::ByBoth {
        at: at.to_owned(),
        earlier: earlier.to_owned(),
    }
}

#[test]
fn a_file_of_changes_names_the_file_beside_it() {
    assert_eq!(
        altered_by("scenes/start.changes.toml").as_deref(),
        Some("scenes/start.toml")
    );

    for none in [
        "scenes/start.toml",
        ".changes.toml",
        "scenes/.changes.toml",
        "start.changes",
    ] {
        assert_eq!(altered_by(none), None, "{none}");
    }
}

#[test]
fn two_that_change_other_fields_of_one_lamp_both_hold() {
    let (altered, met) = altered(
        START,
        &[
            ("Bright", "[entities.lamp.lamp]\nlumens = 90.0"),
            ("Far", "[entities.lamp.lamp]\nkelvin = 4000.0"),
        ],
    );
    let table = table(&altered);
    let lamp = &table["entities"]["lamp"]["lamp"];

    assert_eq!(met, [vec![], vec![]]);
    assert_eq!(lamp["lumens"].as_float(), Some(90.0));
    assert_eq!(lamp["kelvin"].as_float(), Some(4000.0));
}

#[test]
fn the_later_of_two_that_change_one_field_wins_and_it_is_said() {
    let (altered, met) = altered(
        START,
        &[
            (
                "Bright",
                "[entities.lamp.lamp]\nlumens = 90.0\n[sky]\nsun_height = 1.0",
            ),
            (
                "Dim",
                "[entities.lamp.lamp]\nlumens = 5.0\n[sky]\nsun_height = 1.0",
            ),
        ],
    );
    let table = table(&altered);

    assert_eq!(
        table["entities"]["lamp"]["lamp"]["lumens"].as_float(),
        Some(5.0)
    );
    assert_eq!(
        met,
        [vec![], vec![by_both("entities.lamp.lamp.lumens", "Bright")]]
    );
}

#[test]
fn an_entity_is_added_and_a_later_one_builds_on_it() {
    let (altered, met) = altered(
        START,
        &[
            ("Camp", "[added.fire]\nplace = { at = [9.0, 0.0, 0.0] }"),
            ("Smoke", "[entities.fire]\nname = \"A fire\""),
        ],
    );
    let scene = Scene::read(&altered.written(), &Registry::default()).expect("a scene");
    let table = table(&altered);

    assert_eq!(met, [vec![], vec![]]);
    assert_eq!(scene.entities.len(), 4);
    assert_eq!(table["entities"]["fire"]["name"].as_str(), Some("A fire"));
    assert_eq!(altered.added().values().collect::<Vec<_>>(), ["Camp"]);
}

#[test]
fn what_is_gone_goes_with_all_that_belongs_to_it() {
    let (altered, met) = altered(
        START,
        &[
            ("Clear", "[entities.hut]\ngone = true"),
            (
                "Bright",
                "[entities.lamp.lamp]\nlumens = 90.0\n[entities.hut]\nname = \"Mine\"",
            ),
        ],
    );
    let left: Vec<String> = altered.entities().iter().map(ToString::to_string).collect();

    assert_eq!(left, ["gate"]);
    assert_eq!(
        met,
        [
            vec![],
            vec![
                not_there("entities.hut", Some("Clear")),
                not_there("entities.lamp", None)
            ]
        ]
    );
}

#[test]
fn what_is_inside_something_placed_is_changed_without_being_written_there() {
    let (altered, met) = altered(
        START,
        &[(
            "Gates",
            "[entities.\"gate/bar\"]\nwithout = [\"lamp\"]\n[entities.\"gate/bolt\"]\ngone = true\n[entities.\"hut/bar\"]\ngone = true",
        )],
    );
    let table = table(&altered);

    assert_eq!(met, [vec![not_there("entities.hut/bar", None)]]);
    assert_eq!(table["entities"]["gate/bolt"]["gone"].as_bool(), Some(true));
    assert_eq!(
        table["entities"]["gate/bar"]["without"][0].as_str(),
        Some("lamp")
    );
    assert!(Scene::read(&altered.written(), &Registry::default()).is_ok());
}

#[test]
fn a_part_or_a_field_is_taken_out_of_an_entity_and_what_was_never_there_is_said() {
    let (altered, met) = altered(
        START,
        &[(
            "Plain",
            "[entities.lamp]\nwithout = [\"lamp.kelvin\", \"parent\", \"spot\"]\n[entities.nobody]\nname = \"No\"",
        )],
    );
    let table = table(&altered);
    let lamp = table["entities"]["lamp"].as_table().expect("a lamp");

    assert!(!lamp.contains_key("parent"));
    assert_eq!(lamp["lamp"].as_table().map(toml::Table::len), Some(1));
    assert_eq!(
        met,
        [vec![
            not_there("entities.lamp.spot", None),
            not_there("entities.nobody", None)
        ]]
    );
}

#[test]
fn an_entity_added_where_one_stands_takes_its_place_and_it_is_said() {
    let (_, met) = altered(START, &[("Camp", "[added.hut]\nname = \"Camp\"")]);

    assert_eq!(
        met,
        [vec![Met::AlreadyThere {
            at: "entities.hut".to_owned()
        }]]
    );
}

#[test]
fn words_are_changed_added_and_taken_out_key_by_key() {
    let (altered, met) = altered(
        WORDS,
        &[
            (
                "Polite",
                "[greet]\nhello = \"Good day\"\nthanks = \"Thank you\"",
            ),
            (
                "Curt",
                "without = [\"menu.play\", \"menu.quit\"]\n[greet]\nhello = \"Hey\"",
            ),
        ],
    );
    let table = table(&altered);

    assert_eq!(table["greet"]["hello"].as_str(), Some("Hey"));
    assert_eq!(table["greet"]["thanks"].as_str(), Some("Thank you"));
    assert_eq!(table["greet"]["bye"].as_str(), Some("Goodbye"));
    assert!(table["menu"].as_table().is_some_and(toml::Table::is_empty));
    assert_eq!(
        met,
        [
            vec![],
            vec![
                not_there("menu.quit", None),
                by_both("greet.hello", "Polite")
            ]
        ]
    );
}

#[test]
fn a_file_with_a_heading_keeps_it_and_is_not_changed_by_what_was_written_for_another_version() {
    let file = "laurus = \"material\"\nversion = 3\nrough = 0.5\n";
    let (kept, met) = altered(file, &[("Old", "rough = 0.1")]);
    let (changed, fits) = altered(file, &[("New", "of_version = 3\nrough = 0.1")]);

    assert_eq!(
        met,
        [vec![Met::OfAnotherVersion {
            at: "version".to_owned(),
            written_for: 1,
            is: 3
        }]]
    );
    assert_eq!(table(&kept)["rough"].as_float(), Some(0.5));

    assert_eq!(fits, [vec![]]);
    assert!(
        changed
            .written()
            .starts_with("laurus = \"material\"\nversion = 3\n")
    );
    assert_eq!(table(&changed)["rough"].as_float(), Some(0.1));
}

#[test]
fn neither_a_project_nor_a_pack_is_changed_and_no_table_nests_without_end() {
    let registry = Registry::default();
    let read = |text: &str| Altered::read(text, &registry);
    let nested = format!("a{} = 1", ".a".repeat(40));

    for kind in ["project", "pack"] {
        assert!(matches!(
            read(&format!("laurus = \"{kind}\"\nversion = 1")),
            Err(Error::NotToBeAltered { .. })
        ));
    }

    assert!(matches!(read(&nested), Err(Error::NestedTooDeep { .. })));
    assert!(matches!(
        Alters::read(&format!("laurus = \"changes\"\nversion = 1\n{nested}")),
        Err(Error::NestedTooDeep { .. })
    ));
    assert!(matches!(
        Alters::read("laurus = \"changes\"\nversion = 1\nof_version = 0"),
        Err(Error::SaysWrong { .. })
    ));
    assert!(matches!(
        Alters::read("laurus = \"changes\"\nversion = 2"),
        Err(Error::FromTheFuture { .. })
    ));
}

#[test]
fn a_change_that_makes_no_sense_is_passed_over_and_said() {
    let (altered, met) = altered(
        START,
        &[(
            "Odd",
            "sky = 3\n[entities]\nlamp = 4\n[added.\"a/b\"]\nname = \"No\"",
        )],
    );
    let sense: Vec<bool> = met[0]
        .iter()
        .map(|met| matches!(met, Met::MakesNoSense { .. }))
        .collect();

    assert_eq!(sense, [true; 3]);
    assert_eq!(altered.entities().len(), 3);
}
