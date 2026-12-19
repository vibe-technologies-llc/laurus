use std::path::{Component, Path};

use toml::{Table, Value};

use crate::{
    error::{Error, Result},
    header::{headed, undated},
    value::Step,
};

const KIND: &str = "project";
const NAME: &str = "name";
const OPENS: &str = "opens";

const STEPS: &[Step] = &[];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Project {
    pub name: String,
    pub opens: Option<String>,
    besides: Table,
}

impl Project {
    pub fn named(name: &str, opens: &str) -> Self {
        Self {
            name: name.to_owned(),
            opens: Some(opens.to_owned()),
            ..Self::default()
        }
    }

    pub fn read(text: &str) -> Result<Self> {
        let mut table = undated(text, KIND, STEPS)?;

        let mut said = |key| match table.remove(key) {
            None => Ok(None),
            Some(Value::String(said)) => Ok(Some(said)),
            Some(_) => Err(Error::NotOfItsKind { kind: KIND }),
        };

        let name = said(NAME)?.unwrap_or_default();
        let opens = said(OPENS)?;

        if let Some(opens) = &opens {
            let stays = Path::new(opens)
                .components()
                .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));

            if !stays {
                return Err(Error::LeadsOut {
                    path: opens.clone(),
                });
            }
        }

        Ok(Self {
            name,
            opens,
            besides: table,
        })
    }

    pub fn written(&self) -> String {
        let mut said = Table::from_iter([(NAME.to_owned(), Value::String(self.name.clone()))]);

        if let Some(opens) = &self.opens {
            said.insert(OPENS.to_owned(), Value::String(opens.clone()));
        }

        said.extend(self.besides.clone());

        format!("{}\n{said}", headed(KIND, STEPS))
    }
}

#[cfg(test)]
mod tests {
    use super::Project;
    use crate::error::Error;

    #[test]
    fn a_project_is_read_as_it_was_written_with_what_is_not_known_of_it() {
        let text = "laurus = \"project\"\nversion = 1\n\nname = \"Night \\\"walk\\\"\"\nopens = \"scenes/start.toml\"\n\n[made]\nby = \"hand\"\n";

        let project = Project::read(text).expect("a project");

        assert_eq!(project.name, "Night \"walk\"");
        assert_eq!(project.opens.as_deref(), Some("scenes/start.toml"));
        assert_eq!(
            Project::read(&project.written()).expect("a project"),
            project
        );
        assert!(project.written().contains("by = \"hand\""));
    }

    #[test]
    fn what_is_no_project_or_leads_out_of_its_folder_is_refused() {
        let read =
            |text: &str| Project::read(&format!("laurus = \"project\"\nversion = 1\n{text}"));

        assert!(matches!(
            Project::read("laurus = \"scene\"\nversion = 1"),
            Err(Error::NotOfItsKind { kind: "project" })
        ));
        assert!(matches!(
            read("name = 4"),
            Err(Error::NotOfItsKind { kind: "project" })
        ));

        for opens in ["../other.toml", "/etc/scene.toml"] {
            assert!(matches!(
                read(&format!("opens = \"{opens}\"")),
                Err(Error::LeadsOut { path }) if path == opens
            ));
        }
    }
}
