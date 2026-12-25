use std::{
    path::{Path, PathBuf, absolute},
    time::{Duration, Instant},
};

use laurus_runtime::{
    Game, GameToMod, LeftOut, MadeAPack, Opened, is_a_mods_folder, is_made_over_a_game,
    lets_go_of_the_game, looks_again_at_what_it_changes, manifest_of,
};
use tracing::Level;

use super::Editor;
use crate::{
    dialog::{Dialog, Sought, ToMod},
    error::{Error, Result},
};

const LOOKS_AT_ITS_CHANGES_EVERY: Duration = Duration::from_millis(500);
const HIGHEST: usize = 32;
const KIND_OF_A_PACK: &str = "laurus";
const BETWEEN_CAUSES: &str = ": ";

fn runtime(source: laurus_runtime::Error) -> Error {
    Error::Runtime {
        source: Box::new(source),
    }
}

fn mod_around(path: &Path) -> Option<PathBuf> {
    absolute(path)
        .ok()?
        .ancestors()
        .take(HIGHEST)
        .find(|folder| is_a_mods_folder(folder))
        .map(Path::to_owned)
}

fn game_it_names(folder: &Path) -> String {
    manifest_of(folder)
        .ok()
        .and_then(|manifest| manifest.modifies)
        .map_or_else(|| "the game".to_owned(), |modifies| modifies.game)
}

fn with_its_causes(error: &laurus_runtime::Error) -> String {
    let mut said = error.to_string();
    let mut cause = std::error::Error::source(error);

    while let Some(beneath) = cause {
        said.push_str(BETWEEN_CAUSES);
        said.push_str(&beneath.to_string());
        cause = beneath.source();
    }

    said
}

const fn is_of_the_game_itself(why: &LeftOut) -> bool {
    matches!(
        why,
        LeftOut::ForAnotherGame { .. } | LeftOut::ForOtherReleases { .. }
    )
}

impl Editor {
    fn lays_beneath(&self, folder: &Path, game: &Path) -> laurus_runtime::Result<Vec<LeftOut>> {
        let registry = Game::default().registry().clone();

        GameToMod::in_folder(game)?.is_laid_beneath(folder, &self.bench.folders, &registry)
    }

    fn says_what_is_amiss(&self, amiss: &[LeftOut]) {
        for why in amiss {
            self.bench
                .messages
                .say(Level::WARN, format!("The mod does not fit: {why}"));
        }
    }

    fn asks_where_its_game_is(
        &mut self,
        (folder, then): (PathBuf, &Path),
        game: Option<PathBuf>,
        why: Option<String>,
    ) {
        self.dialog = Some(Dialog::WhereTheGameIs(Sought {
            of: game_it_names(&folder),
            folder,
            then: then.to_owned(),
            game: game
                .map(|game| game.display().to_string())
                .unwrap_or_default(),
            why,
        }));
    }

    pub(super) fn lies_over_its_game(&mut self, path: &Path) -> bool {
        let Some(folder) = mod_around(path) else {
            return true;
        };
        let game = self.memory.game_of(&folder).map(Path::to_owned);

        let Some(game) = game else {
            self.asks_where_its_game_is((folder, path), None, None);

            return false;
        };

        let was_laid = is_made_over_a_game(&folder);

        match self.lays_beneath(&folder, &game) {
            Ok(amiss) => {
                let of_another = amiss.iter().find(|why| is_of_the_game_itself(why));

                if let Some(why) = of_another.filter(|_| !was_laid) {
                    let why = format!("The game there is not the one it is made for: {why}");

                    self.asks_where_its_game_is((folder, path), Some(game), Some(why));

                    return false;
                }

                self.says_what_is_amiss(&amiss);

                true
            }

            Err(error) => {
                let why = with_its_causes(&error);

                self.asks_where_its_game_is((folder, path), Some(game), Some(why));

                false
            }
        }
    }

    pub(super) fn is_told_where_the_game_is(&mut self, sought: Sought) {
        let game = PathBuf::from(sought.game.trim());

        match self.lays_beneath(&sought.folder, &game) {
            Ok(amiss) => {
                self.says_what_is_amiss(&amiss);
                self.memory.is_over_a_game(&sought.folder, &game);

                let kept = self.memory.keep();

                self.bench.tried(kept);
                self.goes_to(&sought.then);
            }

            Err(error) => {
                self.dialog = Some(Dialog::WhereTheGameIs(Sought {
                    why: Some(with_its_causes(&error)),
                    ..sought
                }));
            }
        }
    }

    pub(super) fn asks_what_to_mod(&mut self) {
        let within = self
            .where_projects_are()
            .map(|within| within.display().to_string())
            .unwrap_or_default();

        self.dialog = Some(Dialog::NewMod(ToMod {
            within,
            ..ToMod::default()
        }));
    }

    pub(super) fn begins_a_mod(&mut self, asked: ToMod, folder: &Path) {
        let game = PathBuf::from(asked.game.trim());

        let begun = GameToMod::in_folder(&game)
            .and_then(|found| found.begins_a_mod(folder, asked.name.trim()));

        match begun {
            Ok(()) => {
                self.memory.is_over_a_game(folder, &game);

                let kept = self.memory.keep();

                self.bench.tried(kept);
                self.goes_to(folder);
            }

            Err(error) => {
                self.dialog = Some(Dialog::NewMod(ToMod {
                    why_not: Some(with_its_causes(&error)),
                    ..asked
                }));
            }
        }
    }

    pub fn begins_with(&mut self, asked_for: &Path) -> Result<Option<PathBuf>> {
        if !self.lies_over_its_game(asked_for) {
            return Ok(None);
        }

        self.scene_to_open(asked_for).map(Some)
    }

    pub(super) fn lets_its_game_go(&mut self) {
        if let Some(project) = &self.bench.project {
            lets_go_of_the_game(&project.folder);
        }
    }

    fn folder_of_the_mod(&self) -> Option<PathBuf> {
        self.bench
            .project
            .as_ref()
            .filter(|_| self.bench.is_of_a_mod())
            .map(|project| project.folder.clone())
    }

    fn game_of_the_mod(&self, folder: &Path) -> Result<GameToMod> {
        let game = self.memory.game_of(folder).ok_or(Error::NoGameSaid)?;

        GameToMod::in_folder(game).map_err(runtime)
    }

    pub(super) fn asks_where_to_pack(&mut self) -> bool {
        let Some(folder) = self.folder_of_the_mod() else {
            return false;
        };

        self.dialog = Some(Dialog::PackTheMod {
            typed: folder.with_extension(KIND_OF_A_PACK).display().to_string(),
        });

        true
    }

    pub(super) fn packs_the_mod_into(&mut self, typed: &str) {
        let Some(folder) = self.folder_of_the_mod() else {
            return;
        };

        let into = folder.parent().unwrap_or(&folder).join(typed);
        let folders = self.bench.folders.clone();
        let is_the_games = self
            .game_of_the_mod(&folder)
            .is_ok_and(|game| game.holds(&into));

        let begun = if is_the_games {
            Err(runtime(laurus_runtime::Error::WithinTheGame { path: into }))
        } else {
            self.bench.exporting.packs(folder, into, folders)
        };

        self.bench.tried(begun);
    }

    pub(super) fn says_what_was_packed(&self, made: &MadeAPack) {
        for file in &made.missing {
            self.bench.messages.say(
                Level::WARN,
                format!("{file} is asked for and is not in the mod: the game has to have it"),
            );
        }

        self.bench.messages.say(
            Level::INFO,
            format!(
                "Packed {} files of the mod into {}",
                made.manifest.files.len(),
                made.path.display()
            ),
        );
    }

    pub(super) fn tries_the_mod(&mut self) {
        let Some(folder) = self.folder_of_the_mod() else {
            return;
        };
        let folders = self.bench.folders.clone();

        let begun = self
            .game_of_the_mod(&folder)
            .and_then(|game| self.bench.exporting.tries(folder, &game, folders));

        self.bench.tried(begun);
    }

    pub(super) fn is_a_mod_that_cannot(&mut self) -> bool {
        let Some(folder) = self.folder_of_the_mod() else {
            return false;
        };

        let refused = Err(runtime(laurus_runtime::Error::ProjectOfTheGame {
            path: folder.join(super::PROJECT),
        }));

        self.bench.tried::<()>(refused);

        true
    }

    pub(super) fn follows_what_the_mod_changes(&mut self) {
        let is_due = self
            .looked_at_the_mod
            .is_none_or(|looked_at| looked_at.elapsed() >= LOOKS_AT_ITS_CHANGES_EVERY);

        if !is_due {
            return;
        }

        self.looked_at_the_mod = Some(Instant::now());

        let is_changed = self
            .bench
            .project
            .as_ref()
            .is_some_and(|Opened { folder, .. }| looks_again_at_what_it_changes(folder));

        if is_changed {
            self.bench.files.look_again();
            self.bench.versions.looks_again();
        }
    }
}
