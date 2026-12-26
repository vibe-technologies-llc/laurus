use std::fmt::Write;

use toml::{Table, Value};

use crate::{
    error::{Error, Result},
    header::{headed, is_headed_as, undated},
    registry::Registry,
    scene::{Reading, VERSIONS_KEY, as_a_key},
    value::Step,
};

const KIND: &str = "part";

const STEPS: &[Step] = &[];

#[derive(Clone, Debug, PartialEq)]
pub struct CopiedPart {
    pub name: String,
    pub table: Table,
}

impl CopiedPart {
    pub fn is_one(text: &str) -> bool {
        is_headed_as(text, KIND)
    }

    pub fn read(text: &str, registry: &Registry) -> Result<Self> {
        let mut table = undated(text, KIND, STEPS)?;

        let versions = match table.remove(VERSIONS_KEY) {
            None => Table::new(),
            Some(Value::Table(versions)) => versions,
            Some(_) => return Err(Error::NotOfItsKind { kind: KIND }),
        };
        let reading = Reading::of(registry, versions, KIND)?;

        let mut said = table.into_iter();

        let (Some((name, written)), None) = (said.next(), said.next()) else {
            return Err(Error::NotOfItsKind { kind: KIND });
        };

        let table = reading.part(KIND, &name, written)?;

        Ok(Self { name, table })
    }

    pub fn written(&self, registry: &Registry) -> String {
        let mut text = headed(KIND, STEPS);

        if let Some(part) = registry.part(&self.name).filter(|part| part.version() > 1) {
            writeln!(
                text,
                "\n[{VERSIONS_KEY}]\n{} = {}",
                as_a_key(part.name),
                part.version()
            )
            .ok();
        }

        writeln!(text, "\n[{}]", as_a_key(&self.name)).ok();

        for (field, value) in &self.table {
            writeln!(text, "{} = {value}", as_a_key(field)).ok();
        }

        text
    }
}

#[cfg(test)]
mod tests {
    use super::CopiedPart;
    use crate::{error::Error, registry::Registry};

    fn copied(name: &str, table: &str) -> CopiedPart {
        CopiedPart {
            name: name.to_owned(),
            table: table.parse().expect("a table"),
        }
    }

    #[test]
    fn a_part_copied_is_read_back_as_it_was_written() {
        let registry = Registry::default();
        let lamp = copied("lamp", "lumens = 900.0\nkelvin = 2100.0");

        let text = lamp.written(&registry);
        let read = CopiedPart::read(&text, &registry).expect("a part");

        assert!(CopiedPart::is_one(&text));
        assert_eq!(read, lamp);
    }

    #[test]
    fn a_part_no_game_of_this_editor_has_is_read_as_it_lies() {
        let registry = Registry::default();
        let strange = copied(
            "door-of-another game",
            "\"is open\" = true\nsays = \"a\\nb\"",
        );

        let read = CopiedPart::read(&strange.written(&registry), &registry).expect("a part");

        assert_eq!(read, strange);
    }

    #[test]
    fn what_is_no_part_copied_is_refused() {
        let registry = Registry::default();
        let read = |text: &str| CopiedPart::read(text, &registry);

        let nothing = read("lamp = { lumens = 1.0 }");
        let a_scene = read("laurus = \"scene\"\nversion = 1\n");
        let two = read("laurus = \"part\"\nversion = 1\n[lamp]\n[place]\n");
        let none = read("laurus = \"part\"\nversion = 1\n");
        let out_of_range = read("laurus = \"part\"\nversion = 1\n[lamp]\nlumens = -1.0\n");
        let from_later = read("laurus = \"part\"\nversion = 2\n[lamp]\n");

        assert!(matches!(nothing, Err(Error::NotOfItsKind { kind: "part" })));
        assert!(matches!(a_scene, Err(Error::NotOfItsKind { kind: "part" })));
        assert!(matches!(two, Err(Error::NotOfItsKind { kind: "part" })));
        assert!(matches!(none, Err(Error::NotOfItsKind { kind: "part" })));
        assert!(matches!(out_of_range, Err(Error::Wrong { .. })));
        assert!(matches!(from_later, Err(Error::FromTheFuture { .. })));
    }
}
