use std::collections::BTreeMap;

use bevy_ecs::component::Component;
use laurus_scene::{Field, Kind, Part, Refused, Step, Value, Wrong};
use toml::Table;

const FILE: &str = "file";
const MOST_VARIABLES: usize = 256;

#[derive(Clone, Debug, Default, PartialEq, Component)]
pub struct Script {
    pub file: String,
    pub variables: BTreeMap<String, Value>,
}

fn is_finite(value: &Value) -> bool {
    match value {
        Value::Number(number) => number.is_finite(),
        Value::Three(three) => three.iter().all(|part| part.is_finite()),
        Value::Nothing | Value::Flag(_) | Value::Text(_) | Value::Texts(_) => true,
    }
}

impl Part for Script {
    const NAME: &'static str = "script";
    const SAYS: &'static str = "The script an entity runs: the file it is written in, and beside it the variables the script keeps, which the scene may start at other values.";
    const FIELDS: &'static [Field] = &[Field {
        name: FILE,
        kind: Kind::Text,
        says: "The script file to run, found beside the scene or among the sources.",
        may_be_nothing: false,
    }];
    const STEPS: &'static [Step] = &[];

    fn get(&self, field: &str) -> Option<Value> {
        if field == FILE {
            Some(Value::Text(self.file.clone()))
        } else {
            self.variables.get(field).cloned()
        }
    }

    fn set(&mut self, field: &str, value: &Value) -> Result<(), Wrong> {
        match (field, value) {
            (FILE, Value::Text(file)) => self.file.clone_from(file),

            (FILE, _) => {
                return Err(Wrong::Field {
                    field: FILE,
                    refused: Refused::OfAnotherKind,
                });
            }

            (_, Value::Texts(_)) => {
                return Err(Wrong::Field {
                    field: FILE,
                    refused: Refused::OfAnotherKind,
                });
            }

            (variable, Value::Nothing) => {
                self.variables.remove(variable);
            }

            (variable, _)
                if self.variables.len() >= MOST_VARIABLES
                    && !self.variables.contains_key(variable) =>
            {
                return Err(Wrong::NoSuchField {
                    field: variable.to_owned(),
                });
            }

            (variable, value) if !is_finite(value) => {
                return Err(Wrong::NotFinite {
                    field: variable.to_owned(),
                });
            }

            (variable, value) => {
                self.variables.insert(variable.to_owned(), value.clone());
            }
        }

        Ok(())
    }

    fn written(&self) -> Table {
        let variables = self
            .variables
            .iter()
            .filter_map(|(name, value)| Some((name.clone(), value.written()?)));

        [(FILE.to_owned(), toml::Value::String(self.file.clone()))]
            .into_iter()
            .chain(variables)
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use laurus_scene::{Part, Wrong};
    use toml::Table;

    use super::Script;

    #[test]
    fn a_script_told_to_who_joined_is_told_as_it_is_written_down() {
        let written = "file = \"\"\nspeed = 2.0"
            .parse::<Table>()
            .expect("a table");
        let script = Script::read(&written).expect("a script");

        assert_eq!(script.form().as_text(), written);
    }

    #[test]
    fn a_variable_that_is_no_number_is_refused() {
        let read = |text: &str| Script::read(&text.parse::<Table>().expect("a table"));

        let sound = read("file = \"a.rhai\"\nspeed = 2\nto = [1, 2, 3]");
        let endless = read("file = \"a.rhai\"\nspeed = inf");
        let nowhere = read("file = \"a.rhai\"\nto = [0, nan, 0]");

        assert_eq!(sound.map(|script| script.variables.len()), Ok(2));
        assert_eq!(
            endless,
            Err(Wrong::NotFinite {
                field: "speed".to_owned()
            })
        );
        assert_eq!(
            nowhere,
            Err(Wrong::NotFinite {
                field: "to".to_owned()
            })
        );
    }
}
