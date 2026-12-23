use laurus_runtime::{Opened, Roots, SharedValues};
use laurus_scene::{SharedFile, SharedIs, SharedValue};
use serde_json::{Map, Value, json};

use super::held::Held;

pub const NAME: &str = "values";
pub const IS_OF: &str =
    "a file of the project, which values = \"values.toml\" in project.toml names";
pub const SAYS: &str = "Values the whole project shares: how hard it rains, the colour of a team. Every material that reads one by its name changes with it at once.";
const AN_EXAMPLE: &str = r#"
[values.rain]
is = "number"
usual = 0.0
least = 0.0
most = 1.0
hint = "How hard it rains"

[values.team]
is = "colour"
usual = [0.8, 0.1, 0.05]

[values.is-night]
is = "switch"
usual = false
lights = false
"#;
const HOW_IT_IS_WRITTEN: [&str; 6] = [
    "[values.<name>] is a value and is says what it is: number, colour or switch. usual is what it is while nothing sets it, least and most hold a number.",
    "lights = false says that nothing is lit otherwise by it, so that the light gathered so far is kept as it changes.",
    "The code of a material reads one with [Shared(\"rain\")] float rain; among its Properties: a float, a float3 for a colour or a bool for a switch.",
    "A material of nodes reads one with a node of the sort shared, whose reads names it and whose of says what it is.",
    "A game sets one while it plays with the part sets on an entity, which a lane of a cutscene may lead, or with set_shared_value in a script. The file stays as it was.",
    "What a pack brings goes by <pack>/<name>.",
];

pub fn an_example() -> String {
    format!("{}{AN_EXAMPLE}", SharedFile::default().written())
}

pub fn described() -> Value {
    json!({
        "part": NAME,
        "is_of": IS_OF,
        "says": SAYS,
        "how_it_is_written": HOW_IT_IS_WRITTEN,
        "an_example": an_example(),
    })
}

fn one(shared: &SharedValue) -> Value {
    let mut told = Map::from_iter([
        ("is".to_owned(), json!(shared.is.kind().name())),
        ("lights".to_owned(), json!(shared.lights)),
    ]);

    match &shared.is {
        SharedIs::Number { usual, least, most } => {
            told.insert("usual".to_owned(), json!(usual));

            for (end, is) in [("least", least), ("most", most)] {
                told.extend(is.map(|is| (end.to_owned(), json!(is))));
            }
        }

        SharedIs::Colour(usual) => {
            told.insert("usual".to_owned(), json!(usual));
        }

        SharedIs::Switch(usual) => {
            told.insert("usual".to_owned(), json!(usual));
        }
    }

    if !shared.hint.is_empty() {
        told.insert("says".to_owned(), json!(shared.hint));
    }

    Value::Object(told)
}

pub fn shared_by(held: &Held) -> Value {
    let folder = &held.project.folder;
    let opened = Opened::at(folder).ok();

    let roots = Roots::of(&folder.join(""), opened.as_ref(), &held.folders.sources);
    let shared = SharedValues::of(&roots);

    shared
        .each()
        .map(|(name, shared)| (name.to_owned(), one(shared)))
        .collect::<Map<_, _>>()
        .into()
}

#[cfg(test)]
mod tests {
    use laurus_scene::Value;

    use super::*;

    #[test]
    fn the_example_told_is_a_file_of_values_that_is_read() {
        let example = SharedFile::read(&an_example()).expect("values");

        assert_eq!(example.values().count(), 3);
        assert_eq!(
            example.get("team").map(|shared| shared.is.usual()),
            Some(Value::Three([0.8, 0.1, 0.05]))
        );
    }
}
