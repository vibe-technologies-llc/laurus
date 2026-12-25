use std::path::PathBuf;

use laurus_asset::{Bumps, Cooked, FinishTimes, Levels, Library, ReadAs, Since};

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Pictured<F> {
    pub file: F,
    pub read_as: ReadAs,
    pub over: Option<(F, Bumps)>,
    pub laid_by: Option<F>,
}

impl<'a> Pictured<&'a str> {
    pub fn alone(file: &'a str, read_as: impl Into<ReadAs>) -> Self {
        Self {
            file,
            read_as: read_as.into(),
            over: None,
            laid_by: None,
        }
    }

    pub fn laid_by(self, colour: Option<&'a str>) -> Self {
        Self {
            laid_by: colour,
            ..self
        }
    }

    pub fn over(self, relief: &'a str, stands_out: f32, roughness: f32) -> Self {
        let bumps = Bumps::that_stand_out(stands_out, FinishTimes::Roughness(roughness));

        Self {
            over: bumps
                .filter(|_| !relief.is_empty())
                .map(|bumps| (relief, bumps)),
            ..self
        }
    }

    pub fn owned(self) -> Pictured<String> {
        Pictured {
            file: self.file.to_owned(),
            read_as: self.read_as,
            over: self.over.map(|(relief, bumps)| (relief.to_owned(), bumps)),
            laid_by: self.laid_by.map(str::to_owned),
        }
    }
}

impl<F: AsRef<str>> Pictured<F> {
    pub fn found<E>(
        &self,
        find: impl Fn(&str) -> Result<PathBuf, E>,
    ) -> Result<Pictured<PathBuf>, E> {
        Ok(Pictured {
            file: find(self.file.as_ref())?,
            read_as: self.read_as,
            over: self
                .over
                .as_ref()
                .and_then(|(relief, bumps)| Some((find(relief.as_ref()).ok()?, *bumps))),
            laid_by: self
                .laid_by
                .as_ref()
                .map(|colour| find(colour.as_ref()))
                .transpose()?,
        })
    }
}

impl Pictured<PathBuf> {
    pub fn cooked(&self, library: &Library, since: Since) -> laurus_asset::Result<Cooked<Levels>> {
        if let Some((relief, bumps)) = &self.over
            && let Ok(cooked) = library.levels_of_a_finish(&self.file, (relief, *bumps), since)
        {
            return Ok(cooked);
        }

        match &self.laid_by {
            Some(colour) => {
                library.levels_of_a_loose_sheet(&self.file, colour, self.read_as, since)
            }

            None => library.levels_of_a_picture(&self.file, self.read_as, since),
        }
    }
}
