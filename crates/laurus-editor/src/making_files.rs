use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
};

use laurus_asset::write_whole;
use laurus_runtime::{is_a_table_of_words, language_made_in};
use laurus_scene::{CastFile, Id, Person};
use tracing::Level;

use crate::{
    bench::{Ask, Bench},
    dragging::Refused,
    error::Error,
    filing::Shelves,
    over_a_game::is_there,
};

const SCRIPTS: &str = "scripts";
const CASTS: &str = "stories";
const TABLES: &str = "words";
const SCRIPT_BEGINS: &str = "fn begins() {\n}\n";
const SOMEONE: &str = "someone";
const SOMEONES_NAME: &str = "Someone";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Begun {
    Script,
    Words,
    Cast,
}

impl Begun {
    pub const ALL: [Self; 3] = [Self::Script, Self::Words, Self::Cast];

    pub const fn menu(self) -> &'static str {
        match self {
            Self::Script => "New script",
            Self::Words => "New table of words",
            Self::Cast => "New cast",
        }
    }

    pub const fn asked(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Script => (
                "New script",
                "It begins with one hook that does nothing yet",
                "Script name",
            ),
            Self::Words => (
                "New table of words",
                "A table is named by its language, and begins with one key",
                "Language, as en or pl",
            ),
            Self::Cast => ("New cast", "It begins with one person", "Cast name"),
        }
    }

    const fn extension(self) -> &'static str {
        match self {
            Self::Script => "rhai",
            Self::Words | Self::Cast => "toml",
        }
    }

    fn text(self) -> String {
        match self {
            Self::Script => SCRIPT_BEGINS.to_owned(),
            Self::Words => "laurus = \"words\"\nversion = 1\nhello = \"Hello\"\n".to_owned(),
            Self::Cast => a_cast_of_one().written(),
        }
    }
}

fn a_cast_of_one() -> CastFile {
    let someone = Person {
        name: SOMEONES_NAME.to_owned(),
        ..Person::default()
    };

    CastFile {
        people: BTreeMap::from([(Id::new(SOMEONE).expect("a fixed id that is one"), someone)]),
    }
}

fn may_name_a_file(stem: &str) -> bool {
    !stem.is_empty()
        && !stem.starts_with('.')
        && !stem.contains(['/', '\\'])
        && !stem.chars().any(char::is_control)
}

fn path_of_the_new(
    shelves: &Shelves,
    of: Begun,
    within: Option<&str>,
    typed: &str,
) -> Result<PathBuf, Refused> {
    let extension = of.extension();
    let typed = typed.trim();

    let stem = typed
        .strip_suffix(extension)
        .and_then(|stem| stem.strip_suffix('.'))
        .unwrap_or(typed);

    if !may_name_a_file(stem) {
        return Err(Refused::NoFileCalledThat(typed.to_owned()));
    }

    let folder = match of {
        Begun::Words => shelves.project.join(TABLES),

        Begun::Script | Begun::Cast => match within {
            Some(_) => shelves.folder(within)?,

            None => shelves.project.join(match of {
                Begun::Script => SCRIPTS,
                Begun::Words | Begun::Cast => CASTS,
            }),
        },
    };
    let path = folder.join(format!("{stem}.{extension}"));

    if of == Begun::Words && !is_a_table_of_words(&path) {
        return Err(Refused::NotALanguage(stem.to_owned()));
    }

    if is_there(&path) {
        return Err(Refused::NameIsTaken(shelves.name_in_the_project(&path)));
    }

    Ok(path)
}

fn written(path: &Path, text: &str) -> crate::error::Result<()> {
    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(|source| Error::MakingAFolder {
            path: folder.to_owned(),
            source,
        })?;
    }

    write_whole(path, &[text.as_bytes()]).map_err(|source| Error::MakingAFile {
        path: path.to_owned(),
        source,
    })
}

impl Bench {
    pub fn suggested_for_a_new(&self, of: Begun) -> String {
        match of {
            Begun::Words => language_made_in(self.project.as_ref()).to_string(),
            Begun::Script | Begun::Cast => String::new(),
        }
    }

    pub fn makes_a_new_file(&mut self, of: Begun, within: Option<&str>, typed: &str) {
        let place = self.shelves().and_then(|shelves| {
            let path = path_of_the_new(&shelves, of, within, typed)?;

            Ok((path, shelves))
        });
        let (path, shelves) = match place {
            Ok(place) => place,

            Err(refused) => {
                self.messages.say(Level::WARN, refused.to_string());

                return;
            }
        };

        if self.tried(written(&path, &of.text())).is_none() {
            return;
        }

        self.files.look_again();
        self.versions.looks_again();
        self.messages.say(
            Level::INFO,
            format!("Made {}", shelves.name_in_the_project(&path)),
        );

        let Some(file) = shelves.named_by_the_scene(&path) else {
            return;
        };

        self.asks.push(match of {
            Begun::Script => Ask::OpenScript(file),
            Begun::Words | Begun::Cast => Ask::Reveal(file),
        });
    }
}

#[cfg(test)]
mod tests;
