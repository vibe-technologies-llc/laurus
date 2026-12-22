use gix::{
    bstr::{BStr, ByteSlice},
    glob::{Pattern, pattern::Case, wildmatch::Mode},
};

use crate::{Repository, error::Result};

const ONLY: &str = "lfs.fetchinclude";
const NOT: &str = "lfs.fetchexclude";

#[derive(Default)]
pub(crate) struct Wanted {
    only: Vec<Pattern>,
    not: Vec<Pattern>,
}

fn patterns_in(said: &BStr) -> Vec<Pattern> {
    said.split_str(",")
        .filter_map(|pattern| Pattern::from_bytes_without_negation(pattern.trim()))
        .collect()
}

fn covers(pattern: &Pattern, file: &str) -> bool {
    let ends = file
        .match_indices('/')
        .map(|(at, _)| (at, true))
        .chain([(file.len(), false)]);

    ends.into_iter().any(|(end, is_a_folder)| {
        let path = &file[..end];

        pattern.matches_repo_relative_path(
            path.into(),
            path.rfind('/').map(|at| at + 1),
            Some(is_a_folder),
            Case::Sensitive,
            Mode::NO_MATCH_SLASH_LITERAL,
        )
    })
}

impl Wanted {
    fn of(only: Option<&BStr>, not: Option<&BStr>) -> Self {
        Self {
            only: only.map(patterns_in).unwrap_or_default(),
            not: not.map(patterns_in).unwrap_or_default(),
        }
    }

    pub(crate) fn has(&self, file: &str) -> bool {
        let is_among = |patterns: &[Pattern]| patterns.iter().any(|pattern| covers(pattern, file));

        (self.only.is_empty() || is_among(&self.only)) && !is_among(&self.not)
    }
}

impl Repository {
    pub(crate) fn wanted_large_files(&self) -> Result<Wanted> {
        let config = self.git.config_snapshot();
        let project = self.configured_by_the_project()?;

        let said = |key: &str| {
            config
                .string(key)
                .or_else(|| project.as_ref().and_then(|project| project.string(key)))
        };

        Ok(Wanted::of(
            said(ONLY).as_ref().map(|said| said.as_bstr()),
            said(NOT).as_ref().map(|said| said.as_bstr()),
        ))
    }
}

#[cfg(test)]
mod tests {
    use super::Wanted;

    #[test]
    fn a_file_is_wanted_where_it_is_included_and_not_excluded() {
        let wanted = Wanted::of(
            Some("models,*.png".into()),
            Some("models/old/, /models/draft*.glb , *.tmp.png".into()),
        );

        for file in ["models/rock.glb", "a/models/b/rock.glb", "a/b.png"] {
            assert!(wanted.has(file), "{file}");
        }

        for file in [
            "sounds/wind.wav",
            "models/old/rock.glb",
            "models/draft-2.glb",
            "a/b.tmp.png",
        ] {
            assert!(!wanted.has(file), "{file}");
        }

        assert!(Wanted::default().has("anything"));
        assert!(Wanted::of(Some("".into()), Some(" , ".into())).has("anything"));
    }
}
