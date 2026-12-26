use std::{
    collections::BTreeMap,
    path::{Path, PathBuf},
};

use laurus_asset::{Around, Library, SoundCut, SoundKept, SoundOnItsShelf, Tailored, Uncooked};
use laurus_audio::{Tailoring, tailored};
use laurus_core::span;

use crate::{
    error::{Error, Result},
    sound::recorded_at,
    voices::voices_of_films,
};

#[derive(Clone, Default)]
pub(crate) struct Tailor(Option<Library>);

pub(crate) struct Fitted {
    pub path: PathBuf,
    pub begins_after: f64,
}

pub(crate) const fn asked_of_a_sound(says: &Tailored) -> Option<Tailoring> {
    let asked = Tailoring {
        mono: matches!(says.mono, Some(true)),
        silence_under: says.silence_under,
        loops_over: says.loops_over,
    };

    if asked.asks_for_nothing() {
        None
    } else {
        Some(asked)
    }
}

pub(crate) fn sound_cooked(
    path: &Path,
    says: &Tailored,
    library: &Library,
) -> Result<SoundOnItsShelf> {
    let asked = asked_of_a_sound(says).unwrap_or_default();

    library
        .sound(path, says, |file| {
            let _cooks = span("cook a sound");
            let cut = tailored((path, recorded_at), &asked, file)?;

            if cut.is_all_quiet {
                tracing::warn!(
                    path = %path.display(),
                    decibels = asked.silence_under,
                    "a sound is quieter all through than what is cut as silence, and next to nothing is left of it"
                );
            }

            Ok(SoundCut {
                rate: cut.rate,
                frames: cut.frames,
                cut_before: cut.cut_before,
                is_all_quiet: cut.is_all_quiet,
            })
        })
        .map_err(|error| match error {
            Uncooked::Library(source) => Error::Asset { source },
            Uncooked::Sound(source) => Error::Sound {
                path: path.to_owned(),
                source,
            },
        })
}

pub(crate) fn sounds_asked_of(
    files: &BTreeMap<String, PathBuf>,
) -> Vec<(&String, &PathBuf, Tailored)> {
    let names = files.keys().cloned().collect();
    let of_films = voices_of_films(&names);
    let mut around = Around::default();

    files
        .iter()
        .filter(|(name, _)| !of_films.contains(*name))
        .map(|(name, path)| (name, path, around.tailored(path)))
        .filter(|(.., says)| asked_of_a_sound(says).is_some())
        .collect()
}

impl Tailor {
    pub fn kept_in(library: PathBuf) -> Self {
        Self(Some(Library::in_folder(library)))
    }

    pub fn fitted(&self, path: PathBuf) -> Result<Fitted> {
        let says = Tailored::of(&path);

        let path = match (asked_of_a_sound(&says), &self.0) {
            (Some(_), Some(library)) => sound_cooked(&path, &says, library)?.path,
            _ => path,
        };
        let begins_after = SoundKept::at(&path)
            .ok()
            .and_then(|kept| kept.cut)
            .map_or(0.0, |cut| cut.begins_after());

        Ok(Fitted { path, begins_after })
    }
}

#[cfg(test)]
mod tests;
