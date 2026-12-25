use laurus_core::SharedKind;
use laurus_scene::{SharedFile, SharedIs, SharedValue};
use tracing::Level;

use crate::{
    bench::Bench,
    document::{Hand, OwnFile as _, Stands},
    filing,
};

const ADDS_A_VALUE: &str = "add a shared value";
const CHANGES_A_VALUE: &str = "change a shared value";
const RENAMES_A_VALUE: &str = "rename a shared value";
const REMOVES_A_VALUE: &str = "remove a shared value";
pub const VALUES_BEGIN_AS: &str = "values.toml";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotShared {
    NoProject,
    ComesFromAnother,
}

impl NotShared {
    pub const fn said(self) -> &'static str {
        match self {
            Self::NoProject => "Only a project shares values: open one, or make one of the scene",

            Self::ComesFromAnother => {
                "The project takes its shared values from another file, which its settings name"
            }
        }
    }
}

impl Bench {
    pub fn stands_of_what_is_shared(&self) -> Option<Stands> {
        let project = self.project.as_ref()?;
        let file = project.project.values.clone()?;

        Some(Stands {
            path: project.folder.join(&file),
            file,
        })
    }

    pub fn why_not_shared_in(&self, file: Option<&str>) -> Option<NotShared> {
        let Some(project) = &self.project else {
            return Some(NotShared::NoProject);
        };
        let is_another = project
            .project
            .values
            .as_deref()
            .zip(file.and_then(|file| self.stands_of(file)))
            .is_some_and(|(listed, asked)| project.folder.join(listed) != asked.path);

        is_another.then_some(NotShared::ComesFromAnother)
    }

    pub fn makes_a_file_of_shared_values(&mut self) -> Option<String> {
        let project = self.project.as_ref()?;
        let place = filing::free_beside(&project.folder, VALUES_BEGIN_AS);

        let path = match place {
            Ok(path) => path,

            Err(refused) => {
                self.messages.say(Level::WARN, refused.to_string());

                return None;
            }
        };
        let named = path.file_name()?.to_str()?.to_owned();

        self.tried(SharedFile::default().writes(&path))?;
        self.files.look_again();
        self.versions.looks_again();
        self.messages.say(Level::INFO, format!("Made {named}"));

        Some(named)
    }

    pub fn opens_what_is_shared(&mut self) {
        let Some(stands) = self.stands_of_what_is_shared() else {
            return;
        };
        let taken_in = self
            .document
            .as_mut()
            .map(|document| document.takes_in_shared_values(&stands));

        if let Some(taken_in) = taken_in
            && self.tried(taken_in).is_some()
        {
            self.key = None;
            self.closes_what_is_shown_of_a_file();
            self.shows_what_is_shared = true;
        }
    }

    pub const fn closes_what_is_shared(&mut self) {
        self.shows_what_is_shared = false;
    }

    pub fn what_is_shared(&self) -> Option<&SharedFile> {
        let stands = self.stands_of_what_is_shared()?;

        self.document.as_ref()?.shared_values(&stands.file)
    }

    fn has_what_is_shared_become(
        &mut self,
        (named, hand): (&'static str, Option<Hand>),
        becomes: impl FnOnce(&mut SharedFile) -> laurus_scene::Result<()>,
    ) -> bool {
        let Some((stands, mut says)) = self
            .stands_of_what_is_shared()
            .zip(self.what_is_shared().cloned())
        else {
            return false;
        };

        if let Err(refused) = becomes(&mut says) {
            self.messages.say(Level::WARN, refused.to_string());

            return false;
        }

        if let Some(document) = &mut self.document {
            document.has_shared_values_say(named, hand, &stands.file, &says);
        }

        true
    }

    pub fn adds_a_shared_value(&mut self, kind: SharedKind) -> Option<String> {
        let name = self.what_is_shared()?.a_free_name();
        let value = SharedValue::of(SharedIs::beginning_as(kind));

        self.has_what_is_shared_become((ADDS_A_VALUE, None), |says| says.set(&name, value))
            .then_some(name)
    }

    pub fn has_a_shared_value_be(&mut self, name: &str, value: SharedValue, hand: Option<Hand>) {
        self.has_what_is_shared_become((CHANGES_A_VALUE, hand), |says| says.set(name, value));
    }

    pub fn calls_a_shared_value(&mut self, name: &str, anew: &str) -> bool {
        self.has_what_is_shared_become((RENAMES_A_VALUE, None), |says| says.calls_anew(name, anew))
    }

    pub fn removes_a_shared_value(&mut self, name: &str) {
        self.has_what_is_shared_become((REMOVES_A_VALUE, None), |says| {
            says.takes_out(name);

            Ok(())
        });
    }
}
