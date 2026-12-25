use std::{
    path::{Path, PathBuf},
    time::{Duration, Instant},
};

use laurus_asset::{Around, BROUGHT, Field, SaidBy, Tailored, files};

use crate::{
    bench::Bench,
    document::{Hand, Stands},
    unsaved::stays_within,
};

const ASKS_SOMETHING: &str = "ask something of a file";
const LOOKS_EVERY: Duration = Duration::from_millis(500);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAsked {
    OfAPack,
    LiesOutside,
}

pub struct Asked {
    pub file: String,
    pub why_not: Option<NotAsked>,
    path: PathBuf,
    rules: Stands,
    around: Around,
    looked_at: Instant,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AsItStands {
    pub of_the_file: Tailored,
    pub by: Vec<SaidBy>,
}

impl NotAsked {
    pub const fn said(self) -> &'static str {
        match self {
            Self::OfAPack => {
                "It is of a pack: what its makers asked of it was done as the pack was made"
            }

            Self::LiesOutside => {
                "It lies in no project that is open: rules for it are written where it lies, by hand"
            }
        }
    }
}

impl AsItStands {
    pub fn who_says(&self, field: Field) -> Option<&SaidBy> {
        self.by.iter().find(|by| by.says.says(field))
    }
}

fn lies_in(project: &Path, path: &Path) -> bool {
    path.strip_prefix(project).is_ok_and(stays_within)
}

fn rules_beside(Stands { file, path }: &Stands) -> Stands {
    let folder = file.rsplit_once('/').map(|(folder, _)| folder);

    Stands {
        file: folder.map_or_else(
            || BROUGHT.to_owned(),
            |folder| format!("{folder}/{BROUGHT}"),
        ),
        path: path.with_file_name(BROUGHT),
    }
}

impl Asked {
    fn of(stands: Stands, project: Option<&Path>) -> Self {
        let why_not = if files::pack_around(&stands.path).is_some() {
            Some(NotAsked::OfAPack)
        } else if project.is_none_or(|project| !lies_in(project, &stands.path)) {
            Some(NotAsked::LiesOutside)
        } else {
            None
        };

        Self {
            rules: rules_beside(&stands),
            file: stands.file,
            path: stands.path,
            why_not,
            around: Around::default(),
            looked_at: Instant::now(),
        }
    }

    fn name(&self) -> Option<&str> {
        self.path.file_name()?.to_str()
    }
}

impl Bench {
    pub fn opens_what_is_asked_of(&mut self, file: &str) {
        let Some(stands) = self.stands_of(file) else {
            return;
        };
        let project = self.shelves().ok().map(|shelves| shelves.project);

        let asked = Asked::of(stands, project.as_deref());

        if asked.why_not.is_none() {
            let taken_in = self
                .document
                .as_mut()
                .map(|document| document.takes_in_rules(&asked.rules));

            if taken_in.and_then(|taken_in| self.tried(taken_in)).is_none() {
                return;
            }
        }

        self.key = None;
        self.closes_what_is_shown_of_a_file();
        self.asked = Some(asked);
    }

    pub fn closes_what_is_asked(&mut self) {
        self.asked = None;
    }

    pub fn what_is_asked(&mut self) -> Option<AsItStands> {
        let asked = self.asked.as_mut()?;
        let draft = self
            .document
            .as_ref()
            .and_then(|document| document.rules(&asked.rules.file));

        if asked.looked_at.elapsed() >= LOOKS_EVERY {
            asked.around = Around::default();
            asked.looked_at = Instant::now();
        }

        if let Some(draft) = draft {
            asked.around.says_instead(&asked.rules.path, draft);
        }

        Some(AsItStands {
            of_the_file: draft
                .zip(asked.name())
                .map(|(rules, name)| rules.says_of_one(name))
                .unwrap_or_default(),
            by: asked.around.said_of(&asked.path),
        })
    }

    pub fn asks_of_the_file(&mut self, says: Tailored, hand: Option<Hand>) {
        let Some((asked, document)) = self.asked.as_ref().zip(self.document.as_mut()) else {
            return;
        };

        let Some((mut rules, name)) = document
            .rules(&asked.rules.file)
            .cloned()
            .zip(asked.name())
            .filter(|_| asked.why_not.is_none())
        else {
            return;
        };

        rules.says_from_now_on_of_one(name, says);
        document.has_rules_say(ASKS_SOMETHING, hand, &asked.rules.file, &rules);
    }
}

#[cfg(test)]
mod tests;
