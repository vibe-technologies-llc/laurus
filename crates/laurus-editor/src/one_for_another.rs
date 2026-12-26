use std::path::{Path, PathBuf};

use laurus_runtime::NamedAs;
use tracing::Level;

use crate::{
    bench::Bench, document::Replaced, files::Kind, filing::Shelves,
    panels::inspector::kind_taken_as,
};

pub const REPLACES_IT: &str = "Replace in the scene…";

#[derive(Clone, Debug, PartialEq)]
pub struct ToReplace {
    pub named: Vec<(String, Kind)>,
    pub of: Option<(String, Kind)>,
    pub by: Option<String>,
    pub found: Option<Found>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Found {
    pub would: Replaced,
    pub others: Vec<String>,
}

impl ToReplace {
    pub fn chooses(&mut self, file: &str, kind: Kind) {
        self.of = Some((file.to_owned(), kind));
        self.by = None;
        self.found = None;
    }
}

impl Bench {
    fn shelves_of_the_scene(&self) -> Option<Shelves> {
        let document = self.document.as_ref()?;
        let beside = document.path().parent().unwrap_or(Path::new("."));
        let project = self
            .project
            .as_ref()
            .map_or(beside, |project| project.folder.as_path());

        Some(Shelves::of(document, project))
    }

    fn kind_of_named(&self, shelves: &Shelves, file: &str, takes: Option<NamedAs>) -> Option<Kind> {
        takes.map(kind_taken_as).or_else(|| {
            let path = shelves.path_of(file).unwrap_or_else(|| PathBuf::from(file));
            let is_placed = || {
                path.extension()
                    .is_some_and(|extension| extension == "toml")
                    .then_some(Kind::Scene)
            };

            Kind::of(&path).or_else(is_placed)
        })
    }

    pub fn would_ask_to_replace(&mut self, of: Option<&str>) -> Option<ToReplace> {
        if self.refuses_at_an_earlier_moment() {
            return None;
        }

        let shelves = self.shelves_of_the_scene()?;
        let named = self.document.as_ref()?.files_named();

        let named: Vec<(String, Kind)> = self
            .tried(named)?
            .into_iter()
            .filter_map(|(file, takes)| {
                let kind = self.kind_of_named(&shelves, &file, takes)?;

                Some((file, kind))
            })
            .collect();

        let of = of.and_then(|of| {
            let is_named = named
                .iter()
                .find(|(file, _)| file == of)
                .map(|(_, kind)| *kind);
            let kind = is_named.or_else(|| self.kind_of_named(&shelves, of, None))?;

            Some((of.to_owned(), kind))
        });

        Some(ToReplace {
            named,
            of,
            by: None,
            found: None,
        })
    }

    pub fn looks_through_for(&mut self, asked: &mut ToReplace) {
        let Some((of, kind)) = &asked.of else {
            return;
        };

        if asked.found.is_some() {
            return;
        }

        let (Some(shelves), Some(document)) = (self.shelves_of_the_scene(), &self.document) else {
            return;
        };

        let would = document.would_replace(&shelves, of);
        let is_open = |file: &str| {
            *kind == Kind::Scene
                && shelves.path_of(file).is_some_and(|path| {
                    shelves.path_of(&document.path().display().to_string()) == Some(path)
                })
        };
        let others = self
            .files
            .of(*kind)
            .map(|found| found.file.clone())
            .filter(|file| shelves.instead(file, of, of).is_none() && !is_open(file))
            .collect();

        if let Some(would) = self.tried(would) {
            asked.found = Some(Found { would, others });
        }
    }

    pub fn replaces_a_file(&mut self, of: &str, by: &str) {
        if self.refuses_at_an_earlier_moment() {
            return;
        }

        let Some(shelves) = self.shelves_of_the_scene() else {
            return;
        };
        let replaced = self
            .document
            .as_mut()
            .map(|document| document.replaces_file(&shelves, of, by));

        let Some(replaced) = replaced.and_then(|replaced| self.tried(replaced)) else {
            return;
        };

        let said = match replaced.fields {
            0 => format!("nothing in the scene names {of}"),
            _ => format!(
                "{by} took the place of {of}: {}",
                said_of_what_changes(&replaced)
            ),
        };

        self.messages.say(Level::INFO, said);

        if replaced.prefabs > 0 {
            self.messages
                .say(Level::WARN, names_it_too(replaced.prefabs, of));
        }

        for amiss in &replaced.amiss {
            self.messages.say(Level::WARN, amiss.to_string());
        }
    }
}

pub fn said_of_what_changes(replaced: &Replaced) -> String {
    let fields = match replaced.fields {
        1 => "1 field".to_owned(),
        fields => format!("{fields} fields"),
    };

    match replaced.entities {
        0 => format!("{fields} of the scene itself"),
        1 => format!("{fields}, of 1 entity"),
        entities => format!("{fields}, of {entities} entities"),
    }
}

pub fn names_it_too(prefabs: usize, file: &str) -> String {
    match prefabs {
        1 => format!("1 prefab of the scene names {file} too, and is not looked into"),

        prefabs => {
            format!("{prefabs} prefabs of the scene name {file} too, and are not looked into")
        }
    }
}

#[cfg(test)]
mod tests;
