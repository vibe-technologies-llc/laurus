use laurus_vk::Switches;

use crate::{
    error::Result, eye::Readied, uncommonly::KNOWS_NOTHING_UNCOMMON, weather::KNOWS_NO_WEATHER,
};

const KNOWS_NO_PATTERN: Switches = Switches::on(6);

pub(crate) struct Patterned<T> {
    within: T,
    without: T,
}

pub(crate) struct Spared<T> {
    whole: T,
    of_patterns_alone: T,
    of_none: T,
}

impl<T> Patterned<T> {
    pub fn made(make: impl Fn(Switches) -> Result<T>) -> Result<Self> {
        Ok(Self {
            within: make(Switches::NONE)?,
            without: make(KNOWS_NO_PATTERN)?,
        })
    }

    pub const fn by(&self, readied: &Readied) -> &T {
        if readied.throws_patterns {
            &self.within
        } else {
            &self.without
        }
    }
}

impl<T> Spared<T> {
    pub fn made(make: impl Fn(Switches) -> Result<T>) -> Result<Self> {
        let nothing_but_patterns = KNOWS_NO_WEATHER.and(KNOWS_NOTHING_UNCOMMON);

        Ok(Self {
            whole: make(Switches::NONE)?,
            of_patterns_alone: make(nothing_but_patterns)?,
            of_none: make(nothing_but_patterns.and(KNOWS_NO_PATTERN))?,
        })
    }

    pub const fn by(&self, readied: &Readied) -> &T {
        if readied.lookout.is_some() || readied.shows.sheens || readied.shows.seeps {
            &self.whole
        } else if readied.throws_patterns {
            &self.of_patterns_alone
        } else {
            &self.of_none
        }
    }
}

#[cfg(test)]
mod tests {
    use std::{collections::BTreeSet, fs, path::Path};

    use laurus_vk::Switches;

    use super::KNOWS_NO_PATTERN;

    const ITS_NAME: &str = "KNOWS_NO_PATTERN";

    fn constants_in(folder: &Path, found: &mut BTreeSet<(u32, String)>) {
        for entry in fs::read_dir(folder).expect("a folder of shaders") {
            let path = entry.expect("an entry").path();

            if path.is_dir() {
                constants_in(&path, found);
                continue;
            }

            let source = fs::read_to_string(&path).expect("a shader");

            found.extend(source.lines().filter_map(|line| {
                let (number, rest) = line
                    .strip_prefix("[vk::constant_id(")?
                    .split_once(")] const bool ")?;
                let (name, _) = rest.split_once(" = ")?;

                Some((number.parse().ok()?, name.to_owned()))
            }));
        }
    }

    #[test]
    fn what_spares_a_scene_its_patterns_is_known_to_the_shaders_by_a_number_of_its_own() {
        let mut found = BTreeSet::new();

        constants_in(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("shaders"),
            &mut found,
        );

        let numbers: Vec<u32> = found
            .iter()
            .filter(|(_, name)| name == ITS_NAME)
            .map(|(number, _)| *number)
            .collect();

        assert_eq!(numbers.len(), 1, "{found:?}");
        assert_eq!(KNOWS_NO_PATTERN, Switches::on(numbers[0]));
        assert!(
            found
                .iter()
                .all(|(number, name)| *number != numbers[0] || name == ITS_NAME),
            "{found:?}"
        );
    }
}
