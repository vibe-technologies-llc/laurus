use std::{
    fs,
    path::{Path, PathBuf},
};

use toml::{Table, Value};

use super::super::{Altered, Alters, Met};
use crate::{registry::Registry, scene::Scene};

const SAMPLES: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../scenes");

const BASE: &str = r#"laurus = "scene"
version = 1

[sky]
sun_height = 2

[entities.hut]
name = "A hut"
place = { at = [1, 0, 0] }

[entities.lamp]
parent = "hut"
place = { at = [0.0, 2.0, 0.0] }
lamp = { lumens = 40.0, kelvin = 2000.0 }

[entities.gate]
from = "gate.toml"
place = { at = [4.0, 0.0, 0.0] }

[entities."gate/bar"]
without = ["spot"]
lamp = { lumens = 3.0, kelvin = 2500.0 }

[entities."gate/bolt"]
gone = true
"#;

fn leading(base: &str, wanted: &str) -> Option<Alters> {
    Alters::leading(base, wanted, None, &Registry::default()).expect("both are read")
}

fn says(alters: &Alters) -> Table {
    let mut says: Table = alters.written().parse().expect("a table");

    says.remove("laurus");
    says.remove("version");
    says
}

fn table(text: &str) -> Table {
    text.parse().expect("a table")
}

fn led(base: &str, wanted: &str) -> Table {
    let registry = Registry::default();
    let alters = leading(base, wanted).expect("changes can say it");
    let mut altered = Altered::read(base, &registry).expect("a file");

    let met = altered.is_altered_by(&alters, "", &registry);

    assert_eq!(met, [], "{}", alters.written());

    if altered.is_a_scene() {
        let read = |text: &str| Scene::read(text, &registry).expect("a scene");

        assert_eq!(
            read(&altered.written()).entities.len(),
            read(wanted).entities.len()
        );
    }

    says(&alters)
}

fn is_read(text: &str) -> bool {
    Scene::is_one(text) && Scene::read(text, &Registry::default()).is_ok()
}

fn samples_under(folder: &Path, found: &mut Vec<PathBuf>) {
    for entry in fs::read_dir(folder).expect("the samples").flatten() {
        let path = entry.path();

        if path.is_dir() {
            samples_under(&path, found);
        } else if path
            .extension()
            .is_some_and(|extension| extension == "toml")
        {
            found.push(path);
        }
    }
}

fn every_sample() -> Vec<(PathBuf, String)> {
    let mut found = Vec::new();

    samples_under(Path::new(SAMPLES), &mut found);
    found.sort();

    found
        .into_iter()
        .map(|path| {
            let text = fs::read_to_string(&path).expect("a sample");

            (path, text)
        })
        .collect()
}

#[test]
fn nothing_is_said_where_nothing_differs_in_any_sample() {
    let samples = every_sample();

    assert!(samples.len() > 100);

    for (path, text) in samples {
        let Ok(alters) = Alters::leading(&text, &text, None, &Registry::default()) else {
            assert!(!is_read(&text), "{}", path.display());

            continue;
        };

        assert!(
            alters.is_some_and(|alters| alters.says_nothing()),
            "{}",
            path.display()
        );
    }
}

#[test]
fn changes_lead_from_any_sample_scene_to_the_next_and_back() {
    let scenes: Vec<(PathBuf, String)> = every_sample()
        .into_iter()
        .filter(|(_, text)| is_read(text))
        .collect();

    assert!(scenes.len() > 60);

    for pair in scenes.windows(2) {
        let [(one_at, one), (other_at, other)] = pair else {
            continue;
        };

        for (base, wanted) in [(one, other), (other, one)] {
            let has_called = |text: &str| text.contains("called_anew");

            assert!(
                has_called(base) || leading(base, wanted).is_some(),
                "{} and {}",
                one_at.display(),
                other_at.display()
            );
        }
    }
}

#[test]
fn one_field_that_differs_is_all_that_is_said() {
    let wanted = BASE.replace("lumens = 40.0", "lumens = 90.0");

    assert_eq!(
        led(BASE, &wanted),
        table("[entities.lamp.lamp]\nlumens = 90.0")
    );
}

#[test]
fn a_number_written_another_way_is_no_change() {
    let wanted = BASE
        .replace("at = [1, 0, 0]", "at = [1.0, 0.0, 0.0]")
        .replace("sun_height = 2\n", "sun_height = 2.0\n");

    assert_eq!(led(BASE, &wanted), Table::new());
}

#[test]
fn what_is_taken_out_is_named_and_what_hung_from_it_goes_unsaid() {
    let wanted = "laurus = \"scene\"\nversion = 1\n[entities.sign]\nname = \"New\"\n";
    let says = led(BASE, wanted);

    assert_eq!(
        says,
        table(
            r#"without = ["sky"]
            [entities]
            gate.gone = true
            hut.gone = true
            [added.sign]
            name = "New""#
        )
    );
}

#[test]
fn what_leaves_a_parent_that_goes_stays_and_its_fields_go_one_by_one() {
    let wanted = r#"laurus = "scene"
version = 1
[sky]
sun_height = 2
[entities.lamp]
lamp = { lumens = 40.0 }
"#;

    assert_eq!(
        led(BASE, wanted),
        table(
            r#"[entities]
            gate.gone = true
            hut.gone = true
            lamp.without = ["parent", "place", "lamp.kelvin"]"#
        )
    );
}

#[test]
fn what_the_file_says_of_the_inside_of_a_prefab_is_changed_and_let_go_of() {
    let brighter = BASE.replace("lumens = 3.0", "lumens = 5.0");
    let lacks_more = BASE.replace("without = [\"spot\"]", "without = [\"spot\", \"name\"]");
    let as_the_prefab_has_it = BASE.replace(", kelvin = 2500.0", "");
    let let_go = &BASE[..BASE.find("[entities.\"gate/bar\"]").expect("a bar")];

    assert_eq!(
        led(BASE, &brighter),
        table("[entities.\"gate/bar\".lamp]\nlumens = 5.0")
    );
    assert_eq!(
        led(BASE, &lacks_more),
        table("[entities.\"gate/bar\"]\nwithout = [\"name\"]")
    );
    assert_eq!(
        led(BASE, &as_the_prefab_has_it),
        table(
            r#"as_placed = ["gate/bar"]
            [entities."gate/bar"]
            without = ["spot"]
            lamp = { lumens = 3.0 }"#
        )
    );
    assert_eq!(
        led(BASE, let_go),
        table("as_placed = [\"gate/bar\", \"gate/bolt\"]")
    );
}

#[test]
fn any_table_is_led_to_another_and_a_key_with_a_dot_is_spelt_apart() {
    let base = "kept = 1\n[a]\nb = 1\n\"c.d\" = 2\n[a.deep]\nx = [1, 2]\n[gone]\ny = 1\n";
    let wanted = "kept = 1\nnew = { z = 1 }\n[a]\nb = \"two\"\n[a.deep]\nx = [1, 3]\n";

    assert_eq!(
        led(base, wanted),
        table(
            r#"without = ["gone", ["a", "c.d"]]
            new = { z = 1 }
            [a]
            b = "two"
            deep.x = [1, 3]"#
        )
    );
}

#[test]
fn a_material_is_told_by_its_fields_and_not_by_how_it_was_spelt() {
    let base = "laurus = \"material\"\nversion = 1\nroughness = 1\nmetal = 0\n";
    let wanted = "laurus = \"material\"\nversion = 1\nroughness = 0.5\nmetal = 0.0\n";

    assert_eq!(led(base, wanted), table("roughness = 0.5"));
}

#[test]
fn what_changes_have_no_words_for_is_not_said_at_all() {
    let of_another_kind = "laurus = \"material\"\nversion = 1\n";
    let called = |text: &str| BASE.replace("version = 1\n", &format!("version = 1\n{text}\n"));

    assert_eq!(leading(BASE, of_another_kind), None);
    assert_eq!(leading("a = 1", "a = 1\nof_version = 3"), None);
    assert_eq!(leading("a = 1", "a = 1\nwithout = [\"a\"]"), None);
    assert_eq!(
        leading(&called("called_anew = [[\"shed\", \"hut\"]]"), BASE),
        None
    );
    assert_eq!(
        led(BASE, &called("called_anew = [[\"shed\", \"hut\"]]")),
        table("called_anew = [[\"shed\", \"hut\"]]")
    );
}

#[test]
fn what_found_nothing_before_is_kept_and_stays_without_effect() {
    let registry = Registry::default();
    let earlier = Alters::read(
        r#"laurus = "changes"
version = 1
as_placed = ["gate/nut"]
without = ["fog"]
[entities.nobody]
name = "No"
[entities.lamp]
name = "Old"
without = ["spot"]
"#,
    )
    .expect("changes");
    let wanted = BASE.replace("lumens = 40.0", "lumens = 90.0");

    let alters = Alters::leading(BASE, &wanted, Some(&earlier), &registry)
        .expect("both are read")
        .expect("changes can say it");
    let met = Altered::read(BASE, &registry)
        .expect("a scene")
        .is_altered_by(&alters, "", &registry);

    assert_eq!(
        says(&alters),
        table(
            r#"as_placed = ["gate/nut"]
            without = ["fog"]
            [entities.nobody]
            name = "No"
            [entities.lamp]
            without = ["spot"]
            lamp.lumens = 90.0"#
        )
    );
    assert_eq!(met.len(), 4);
    assert!(met.iter().all(|met| matches!(met, Met::NotThere { .. })));
}

#[test]
fn a_change_of_what_is_since_added_is_not_kept() {
    let registry = Registry::default();
    let earlier =
        Alters::read("laurus = \"changes\"\nversion = 1\n[entities.sign]\nname = \"Old\"\n")
            .expect("changes");
    let wanted = format!("{BASE}\n[entities.sign]\nname = \"New\"\n");

    let alters = Alters::leading(BASE, &wanted, Some(&earlier), &registry)
        .expect("both are read")
        .expect("changes can say it");

    assert_eq!(says(&alters), table("[added.sign]\nname = \"New\""));
    assert!(says(&alters).get("entities").is_none_or(Value::is_table));
}
