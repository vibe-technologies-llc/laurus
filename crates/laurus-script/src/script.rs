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

impl Part for Script {
    const NAME: &'static str = "script";
    const FIELDS: &'static [Field] = &[Field {
        name: FILE,
        kind: Kind::Text,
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
