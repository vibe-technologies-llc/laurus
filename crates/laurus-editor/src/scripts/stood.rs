use std::path::{Path, PathBuf};

use laurus_runtime::Roots;
use laurus_script::{Level, Standstill};

use crate::scripts::whole;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stood {
    pub still: Standstill,
    pub level: usize,
    pub in_the_game_of: Option<String>,
    places: Vec<Option<PathBuf>>,
}

impl Stood {
    pub fn of(still: Standstill, roots: Option<&Roots>) -> Self {
        let places = still
            .levels
            .iter()
            .map(|level| roots?.found(&level.file).ok().map(|path| whole(&path)))
            .collect();

        Self {
            still,
            level: 0,
            in_the_game_of: None,
            places,
        }
    }

    pub fn is_where(&self, still: &Standstill) -> bool {
        let places = |still: &Standstill| {
            still
                .levels
                .iter()
                .map(|level| (level.function.clone(), level.file.clone(), level.line))
                .collect::<Vec<_>>()
        };

        self.still.of == still.of
            && self.still.hook == still.hook
            && places(&self.still) == places(still)
    }

    pub fn looked_at(&self) -> Option<&Level> {
        self.still.levels.get(self.level)
    }

    pub fn place(&self) -> Option<&Path> {
        self.places.get(self.level)?.as_deref()
    }

    pub fn whose(&self) -> &str {
        &self.still.me.says
    }

    pub fn said(&self) -> String {
        let said = format!("{} of {}", self.still.hook.name(), self.whose());

        match &self.in_the_game_of {
            Some(named) => format!("{said}, in the game of {named}"),
            None => said,
        }
    }

    pub fn told(&self) -> String {
        let hook = self.still.hook.name();
        let elsewhere = self
            .in_the_game_of
            .as_ref()
            .map(|named| format!(", in the game of {named}"))
            .unwrap_or_default();

        let told = match self.still.levels.first() {
            Some(level) => format!(
                "Stands still at line {} of {}, in {hook} of {}",
                level.line,
                level.file,
                self.whose()
            ),
            None => format!("Stands still in {hook} of {}", self.whose()),
        };

        format!("{told}{elsewhere}")
    }
}
