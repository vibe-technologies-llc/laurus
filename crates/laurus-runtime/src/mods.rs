mod chosen;
mod fits;
mod found;
mod making;
mod reckoned;
#[cfg(test)]
pub(crate) mod tests;

use std::{
    collections::{BTreeMap, BTreeSet},
    fmt,
    path::{self, Path, PathBuf},
    sync::Arc,
};

use bevy_ecs::resource::Resource;
use laurus_scene::{Id, Met, Registry, is_a_title};
use parking_lot::Mutex;
use toml::Value;

use self::making::needed_by;
pub use self::{
    chosen::{Choice, Chosen},
    fits::{GameIs, LeftOut, Row, left_out_by_what_they_say},
    found::{Found, MOST_MODS, WhatLies},
    making::{
        GameToMod, KeptAs, game_beneath, holds_whole, is_a_mods_folder, is_made_over_a_game,
        lets_go_of_the_game, looks_again_at_what_it_changes, may_be_changed_over_a_game,
        notes_of_the_mod, saved_over_a_game,
    },
    reckoned::met_by_a_folder,
};
use crate::{
    error::{Error, Result},
    export::{ADDED, GAME, words_of},
    project::Opened,
    saves::{game_named, settings_of_the_game},
    stage::Folders,
};

const FILE: &str = "mods.toml";

static TRIED: Mutex<Option<PathBuf>> = Mutex::new(None);
static PLAYED: Mutex<BTreeMap<PathBuf, ModsPlayed>> = Mutex::new(BTreeMap::new());

#[derive(Clone, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct Named {
    pub name: String,
    pub release: String,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Note {
    AlsoBroughtBy { file: String, other: String },
    Met { file: String, met: Met },
    ChangesUnread { file: String },
    NothingToChange { file: String },
    CannotBeChanged { file: String },
    BringsCodeForTheCard,
    BringsAProject,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum AmissOver {
    LeftOut(LeftOut),
    Note(Note),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FoundOver {
    pub mod_name: String,
    pub is: AmissOver,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CheckedOver {
    pub files: usize,
    pub findings: Vec<FoundOver>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct PlayedMod {
    pub named: Named,
    pub digest: Option<[u8; 32]>,
    pub notes: Vec<Note>,
    pub brought: BTreeMap<String, BTreeSet<Id>>,
}

#[derive(Clone, Debug, Default, Resource)]
pub struct ModsPlayed {
    mods: Arc<Vec<PlayedMod>>,
    left_out: Arc<Vec<(Named, LeftOut)>>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct OthersThan {
    pub missing: Vec<Named>,
    pub new: Vec<Named>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goes {
    Earlier,
    Later,
}

#[derive(Debug)]
pub struct ModsOfAGame {
    root: PathBuf,
    game: GameIs,
    additions: Vec<PathBuf>,
    found: Vec<Found>,
    choice: Choice,
    rows: Vec<Row>,
}

#[derive(Debug, Default)]
#[must_use]
pub struct Trying(Option<PathBuf>);

impl fmt::Display for Named {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.release.is_empty() {
            formatter.write_str(&self.name)
        } else {
            write!(formatter, "{} {}", self.name, self.release)
        }
    }
}

impl Named {
    fn key(&self) -> String {
        words_of(&self.name)
    }

    pub fn written(&self) -> Value {
        vec![
            Value::from(self.name.clone()),
            Value::from(self.release.clone()),
        ]
        .into()
    }

    pub fn read(said: &Value) -> Option<Self> {
        let [name, release] = said.as_array()?.as_slice() else {
            return None;
        };

        Self::said(name.as_str()?, release.as_str()?)
    }

    pub fn said(name: &str, release: &str) -> Option<Self> {
        (is_a_title(name) && (release.is_empty() || is_a_title(release))).then(|| Self {
            name: name.to_owned(),
            release: release.to_owned(),
        })
    }
}

impl Note {
    pub fn file(&self) -> Option<&str> {
        match self {
            Self::AlsoBroughtBy { file, .. }
            | Self::Met { file, .. }
            | Self::ChangesUnread { file }
            | Self::NothingToChange { file }
            | Self::CannotBeChanged { file } => Some(file),

            Self::BringsCodeForTheCard | Self::BringsAProject => None,
        }
    }
}

impl fmt::Display for Note {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::AlsoBroughtBy { file, other } => {
                write!(formatter, "{file} lies over the one of {other}")
            }

            Self::Met { file, met } => match met {
                Met::NotThere {
                    at,
                    taken_by: Some(other),
                } => write!(formatter, "{at} of {file} was taken away by {other}"),

                Met::NotThere { at, taken_by: None } => {
                    write!(formatter, "{at} of {file} is not there")
                }

                Met::ByBoth { at, earlier } => {
                    write!(formatter, "{at} of {file} is changed by {earlier} too")
                }

                Met::AlreadyThere { at } => {
                    write!(formatter, "{at} of {file} was there and is another now")
                }

                Met::MakesNoSense { at } => {
                    write!(formatter, "{at} of {file} is nothing it can be")
                }

                Met::OfAnotherVersion {
                    at,
                    written_for,
                    is,
                } => write!(
                    formatter,
                    "{at} of {file} is written for version {written_for} and is of {is}"
                ),
            },

            Self::ChangesUnread { file } => write!(formatter, "{file} cannot be read"),
            Self::NothingToChange { file } => write!(formatter, "{file} is not there to change"),
            Self::CannotBeChanged { file } => write!(formatter, "{file} is not to be changed"),

            Self::BringsCodeForTheCard => {
                formatter.write_str("the code it brings for the graphics card is not let in")
            }

            Self::BringsAProject => {
                formatter.write_str("what it says of the whole project is not let in")
            }
        }
    }
}

impl FoundOver {
    pub const fn fails(&self) -> bool {
        match &self.is {
            AmissOver::LeftOut(_) => true,

            AmissOver::Note(
                Note::Met {
                    met: Met::ByBoth { .. },
                    ..
                }
                | Note::AlsoBroughtBy { .. },
            ) => false,

            AmissOver::Note(_) => true,
        }
    }
}

impl fmt::Display for FoundOver {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match &self.is {
            AmissOver::LeftOut(why) => write!(formatter, "{}: {why}", self.mod_name),

            AmissOver::Note(Note::Met {
                file,
                met: Met::ByBoth { at, earlier },
            }) => write!(
                formatter,
                "{}: {at} of {file} is changed by {earlier} too; {} wins",
                self.mod_name, self.mod_name
            ),

            AmissOver::Note(Note::AlsoBroughtBy { file, other }) => write!(
                formatter,
                "{}: {file} lies over the one of {other}; {} wins",
                self.mod_name, self.mod_name
            ),

            AmissOver::Note(note) => write!(formatter, "{}: {note}", self.mod_name),
        }
    }
}

impl CheckedOver {
    pub fn how_many_fail(&self) -> usize {
        self.findings
            .iter()
            .filter(|finding| finding.fails())
            .count()
    }
}

pub fn mods_checked_over(mods: &[PathBuf], game: &Opened, registry: &Registry) -> CheckedOver {
    let game_is = GameIs {
        key: words_of(&game.project.name),
        release: game.project.release.clone(),
    };

    reckoned::checked(mods, &game_is, &game.folder, registry)
}

impl ModsPlayed {
    pub fn of(mods: Vec<PlayedMod>, left_out: Vec<(Named, LeftOut)>) -> Self {
        Self {
            mods: Arc::new(mods),
            left_out: Arc::new(left_out),
        }
    }

    pub fn over(folder: &Path) -> Option<Self> {
        let folder = path::absolute(folder).ok()?;

        PLAYED.lock().get(&folder).cloned()
    }

    pub fn all(&self) -> &[PlayedMod] {
        &self.mods
    }

    pub fn left_out(&self) -> &[(Named, LeftOut)] {
        &self.left_out
    }

    pub fn named(&self) -> impl Iterator<Item = &Named> {
        self.mods.iter().map(|one| &one.named)
    }

    pub fn others_than(&self, saved: &[Named]) -> Option<OthersThan> {
        let now: Vec<Named> = self.named().cloned().collect();
        let but = |some: &[Named], others: &[Named]| -> Vec<Named> {
            some.iter()
                .filter(|one| !others.contains(one))
                .cloned()
                .collect()
        };

        let others = OthersThan {
            missing: but(saved, &now),
            new: but(&now, saved),
        };

        (others != OthersThan::default()).then_some(others)
    }

    pub fn has(&self, name: &str) -> bool {
        let key = words_of(name);

        self.mods.iter().any(|one| one.named.key() == key)
    }

    fn notes_of(&self, key: &str) -> &[Note] {
        self.mods
            .iter()
            .find(|one| one.named.key() == key)
            .map_or(&[], |one| &one.notes)
    }
}

fn exported_around(scene: &Path) -> Option<Opened> {
    let opened = Opened::around(scene)?;
    let is_a_game = opened.folder.file_name().is_some_and(|name| name == GAME);

    (is_a_game && opened.folder.is_file()).then_some(opened)
}

fn rows_of(order: &[Chosen], found: &[Found]) -> Vec<Row> {
    let found: BTreeMap<&str, &Found> = found.iter().map(|one| (one.key.as_str(), one)).collect();

    order
        .iter()
        .filter_map(|chosen| {
            let found = (*found.get(chosen.named.key().as_str())?).clone();
            let is_as_turned_on = chosen.named.release == found.named.release;

            Some(Row {
                is_on: chosen.is_on && is_as_turned_on,
                left_out: (chosen.is_on && !is_as_turned_on).then(|| LeftOut::TurnedOnAs {
                    release: chosen.named.release.clone(),
                }),
                found,
            })
        })
        .collect()
}

impl ModsOfAGame {
    pub fn around(scene: &Path, folders: &Folders) -> Option<Self> {
        let opened = exported_around(scene).filter(|opened| opened.project.takes_mods)?;
        let named = game_named(scene, Some(&opened));
        let root = path::absolute(&opened.folder).ok()?;

        let WhatLies { additions, mods } =
            WhatLies::of(&root.with_file_name(ADDED), &folders.mods_of(&named));
        let kept_at = settings_of_the_game(&folders.settings, &named).join(FILE);

        Some(Self::of(
            root,
            GameIs {
                key: words_of(&opened.project.name),
                release: opened.project.release,
            },
            WhatLies { additions, mods },
            Choice::kept_at(kept_at),
        ))
    }

    fn of(root: PathBuf, game: GameIs, lies: WhatLies, mut choice: Choice) -> Self {
        let mut remembered = BTreeSet::new();

        choice
            .order
            .retain(|chosen| remembered.insert(chosen.named.key()));

        let new = lies
            .mods
            .iter()
            .filter(|found| !remembered.contains(&found.key))
            .map(|found| Chosen {
                named: found.named.clone(),
                is_on: false,
            });

        choice.order.extend(new);

        let mut mods = Self {
            root,
            game,
            additions: lies.additions,
            found: lies.mods,
            choice,
            rows: Vec::new(),
        };

        mods.are_told_apart();

        mods
    }

    fn are_told_apart(&mut self) {
        self.rows = rows_of(&self.choice.order, &self.found);
        left_out_by_what_they_say(&mut self.rows, &self.game, self.choice.has_failed);
    }

    pub fn rows(&self) -> &[Row] {
        &self.rows
    }

    pub const fn has_failed(&self) -> bool {
        self.choice.has_failed
    }

    pub fn are_as_played(&self, played: &ModsPlayed) -> bool {
        let chosen = self.rows.iter().filter(|row| row.is_played());

        chosen.map(|row| &row.found.named).eq(played.named())
    }

    pub fn notes_of<'a>(&self, row: &Row, played: &'a ModsPlayed) -> &'a [Note] {
        if row.is_played() {
            played.notes_of(&row.found.key)
        } else {
            &[]
        }
    }

    fn place_of(&self, row: usize) -> Option<usize> {
        let key = &self.rows.get(row)?.found.key;

        self.choice
            .order
            .iter()
            .position(|chosen| chosen.named.key() == *key)
    }

    fn is_chosen_anew(&mut self) {
        self.choice.has_failed = false;
        self.choice.is_kept();
        self.are_told_apart();
    }

    pub fn turns(&mut self, row: usize) {
        let Some(place) = self.place_of(row) else {
            return;
        };

        self.choice.order[place] = Chosen {
            named: self.rows[row].found.named.clone(),
            is_on: !self.rows[row].is_on,
        };
        self.is_chosen_anew();
    }

    pub fn goes(&mut self, row: usize, goes: Goes) -> usize {
        let to = match goes {
            Goes::Earlier => row.checked_sub(1),
            Goes::Later => Some(row + 1),
        };

        let Some((to, (from_place, to_place))) =
            to.and_then(|to| Some((to, (self.place_of(row)?, self.place_of(to)?))))
        else {
            return row;
        };

        let moved = self.choice.order.remove(from_place);

        self.choice.order.insert(to_place, moved);
        self.is_chosen_anew();

        to
    }

    fn are_laid(mut self, registry: impl FnOnce() -> Result<Registry>) -> Result<Trying> {
        if self.choice.is_trying {
            tracing::error!(
                "the game did not open with its mods the last time, and is played without them"
            );
            self.choice.is_trying = false;
            self.choice.has_failed = true;
            self.choice.is_kept();
            self.are_told_apart();
        }

        let (played, off): (Vec<&Row>, Vec<&Row>) =
            self.rows.iter().partition(|row| row.is_played());
        let left_out: Vec<(Named, LeftOut)> = off
            .into_iter()
            .filter_map(|row| Some((row.found.named.clone(), row.left_out.clone()?)))
            .collect();
        let mods: Vec<(Named, PathBuf)> = played
            .into_iter()
            .map(|row| (row.found.named.clone(), row.found.pack.clone()))
            .collect();

        for (named, why) in &left_out {
            tracing::warn!(%named, %why, "a mod is left out");
        }

        let trying = if mods.is_empty() {
            Trying::default()
        } else {
            self.choice.is_trying = true;
            self.choice.is_kept();

            Trying(self.choice.is_kept_where().map(Path::to_owned))
        };
        let registry = if mods.is_empty() {
            Registry::default()
        } else {
            registry()?
        };

        self.lays_all(mods, left_out, &registry);

        Ok(trying)
    }

    fn lays_one_to_be_tried(
        self,
        pack: &Path,
        registry: impl FnOnce() -> Result<Registry>,
    ) -> Result<()> {
        let tried = found::mod_in(pack).ok_or_else(|| Error::ModifiesNoGame {
            path: pack.to_owned(),
        })?;
        let needs = tried
            .modifies
            .as_ref()
            .map_or(&[][..], |modifies| &modifies.needs);
        let (others, _) = needed_by(needs, self.found.clone());

        let mut rows: Vec<Row> = others
            .into_iter()
            .filter(|other| other.key != tried.key)
            .chain([tried.clone()])
            .map(|found| Row {
                found,
                is_on: true,
                left_out: None,
            })
            .collect();

        left_out_by_what_they_say(&mut rows, &self.game, false);

        if let Some(why) = rows.pop().and_then(|row| row.left_out) {
            return Err(Error::ModNotTried {
                named: tried.named,
                why,
            });
        }

        let mods = rows
            .into_iter()
            .filter(Row::is_played)
            .map(|row| row.found)
            .chain([tried])
            .map(|found| (found.named, found.pack))
            .collect();

        self.lays_all(mods, Vec::new(), &registry()?);

        Ok(())
    }

    fn lays_all(
        self,
        mods: Vec<(Named, PathBuf)>,
        left_out: Vec<(Named, LeftOut)>,
        registry: &Registry,
    ) {
        let laid = reckoned::laid(&self.root, &self.additions, mods, registry);

        for PlayedMod { named, notes, .. } in &laid {
            tracing::info!(%named, "a mod is played");

            for note in notes {
                tracing::warn!(%named, %note, "not all of a mod is as it was meant");
            }
        }

        PLAYED
            .lock()
            .insert(self.root, ModsPlayed::of(laid, left_out));
    }

    fn are_begun_anew(&mut self) {
        self.choice.has_failed = false;
        self.choice.is_trying = false;
        self.are_told_apart();
    }
}

pub fn tries_the_mod(pack: &Path) {
    *TRIED.lock() = Some(pack.to_owned());
}

fn lays_the_one_tried(
    pack: &Path,
    scene: &Path,
    folders: &Folders,
    registry: impl FnOnce() -> Result<Registry>,
) -> Result<Trying> {
    let mods = ModsOfAGame::around(scene, folders).ok_or_else(|| Error::TakesNoMods {
        game: game_named(scene, Opened::around(scene).as_ref()),
    })?;

    mods.lays_one_to_be_tried(pack, registry)?;

    Ok(Trying::default())
}

pub fn lays_the_mods_of(
    scene: &Path,
    folders: &Folders,
    registry: impl FnOnce() -> Result<Registry>,
) -> Result<Trying> {
    let tried = TRIED.lock().clone();

    if let Some(pack) = tried {
        return lays_the_one_tried(&pack, scene, folders, registry);
    }

    ModsOfAGame::around(scene, folders)
        .map_or_else(|| Ok(Trying::default()), |mods| mods.are_laid(registry))
}

pub fn lays_the_mods_anew(
    scene: &Path,
    folders: &Folders,
    registry: impl FnOnce() -> Result<Registry>,
) -> Result<Trying> {
    let tried = TRIED.lock().clone();

    if let Some(pack) = tried {
        return lays_the_one_tried(&pack, scene, folders, registry);
    }

    let Some(mut mods) = ModsOfAGame::around(scene, folders) else {
        return Ok(Trying::default());
    };

    mods.are_begun_anew();
    mods.are_laid(registry)
}

pub(crate) fn is_a_mod(pack: &Path) -> bool {
    found::is_a_mod(pack)
}

impl Trying {
    pub fn went_well(&mut self) {
        let Some(path) = self.0.take() else {
            return;
        };
        let mut choice = Choice::kept_at(path);

        choice.is_trying = false;
        choice.is_kept();
    }
}
