use std::{
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    path::{self, Path, PathBuf},
};

use laurus_asset::{files, write_whole};
use laurus_runtime::{Folders, Opened, PrefabFiles, Roots, SaveText, Saves};
use laurus_scene::{Id, Registry, Scene};

use crate::{
    document::{Document, Told, Unfollowed, called_anew},
    error::{Error, Result},
    files::{Files, Kind, relative},
    versions::refuses_what_wants_a_lock,
};

const PLACES: &str = "from";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Follows {
    pub path: PathBuf,
    pub named: String,
    pub is_a_save: bool,
    pub lines: usize,
    pub is_laid_out_anew: bool,
    was: String,
    becomes: String,
}

#[derive(Debug)]
enum Why {
    NotRead(Box<laurus_runtime::Error>),
    NoSave(Box<laurus_scene::Error>),
    Names(Unfollowed),
    Places { left: String },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Left {
    pub named: String,
    pub why: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Following {
    pub called: Vec<[Id; 2]>,
    pub follows: Vec<Follows>,
    pub left: Vec<Left>,
}

struct Followed {
    before: Scene,
    becomes: Scene,
    lacks: BTreeSet<Id>,
    called: Vec<[Id; 2]>,
}

enum Seen {
    PlacesNoneOfIt,
    Follows(Box<Followed>),
    Stays,
}

struct Looking<'a> {
    registry: &'a Registry,
    folders: &'a Folders,
    folder: PathBuf,
    itself: PathBuf,
    called: &'a [[Id; 2]],
    seen: BTreeMap<PathBuf, Seen>,
    following: Following,
}

impl Followed {
    fn once_there(&self) -> impl Iterator<Item = &Id> {
        self.before.entities.keys().chain(&self.lacks)
    }
}

type Followable<T> = std::result::Result<T, Why>;

impl fmt::Display for Why {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NotRead(source) => match &**source {
                laurus_runtime::Error::Scene {
                    source: laurus_scene::Error::NotText { .. },
                    ..
                } => formatter.write_str("it does not read as a scene"),

                laurus_runtime::Error::Save {
                    source: laurus_scene::Error::NotText { .. },
                    ..
                } => formatter.write_str("it does not read as a saved game"),

                laurus_runtime::Error::Scene { source, .. }
                | laurus_runtime::Error::Save { source, .. } => source.fmt(formatter),

                source => source.fmt(formatter),
            },

            Self::NoSave(source) => source.fmt(formatter),
            Self::Names(unfollowed) => unfollowed.fmt(formatter),
            Self::Places { left } => write!(formatter, "it places {left}, which stays as it is"),
        }
    }
}

impl From<laurus_runtime::Error> for Why {
    fn from(source: laurus_runtime::Error) -> Self {
        Self::NotRead(Box::new(source))
    }
}

impl From<laurus_scene::Error> for Why {
    fn from(source: laurus_scene::Error) -> Self {
        Self::NoSave(Box::new(source))
    }
}

impl From<Unfollowed> for Why {
    fn from(unfollowed: Unfollowed) -> Self {
        Self::Names(unfollowed)
    }
}

impl Why {
    fn is_that_it_is_no_such_file(&self) -> bool {
        matches!(
            self,
            Self::NotRead(source) if matches!(
                &**source,
                laurus_runtime::Error::Scene {
                    source: laurus_scene::Error::NotOfItsKind { .. },
                    ..
                } | laurus_runtime::Error::Save {
                    source: laurus_scene::Error::NotOfItsKind { .. },
                    ..
                }
            )
        )
    }
}

fn whole(path: &Path) -> PathBuf {
    path::absolute(path).unwrap_or_else(|_| path.to_owned())
}

fn lines_apart(before: &str, after: &str) -> usize {
    let mut held: BTreeMap<&str, usize> = BTreeMap::new();

    for line in before.lines() {
        *held.entry(line).or_default() += 1;
    }

    after
        .lines()
        .filter(|line| match held.get_mut(line) {
            Some(left) if *left > 0 => {
                *left -= 1;

                false
            }

            _ => true,
        })
        .count()
}

fn within(called: &[[Id; 2]], deepest_first: &[Id]) -> Followable<Vec<[Id; 2]>> {
    let mut all = Vec::with_capacity(called.len() * deepest_first.len());

    for outer in deepest_first {
        for [from, to] in called {
            let too_long = || Unfollowed::TooLong { id: to.clone() };

            all.push([
                from.within(outer).ok_or_else(too_long)?,
                to.within(outer).ok_or_else(too_long)?,
            ]);
        }
    }

    Ok(all)
}

impl Looking<'_> {
    fn named(&self, path: &Path) -> String {
        relative(&self.folder, path).unwrap_or_else(|| path.display().to_string())
    }

    fn leaves(&mut self, path: &Path, named: String, why: &Why) {
        if why.is_that_it_is_no_such_file() {
            return;
        }

        let names_it = files::read_to_string(path).is_ok_and(|text| {
            self.called
                .iter()
                .any(|[from, _]| text.contains(from.as_str()))
        });

        if names_it {
            self.following.left.push(Left {
                named,
                why: why.to_string(),
            });
        }
    }

    fn follows_all(
        &self,
        mut told: Told,
        called: &[[Id; 2]],
    ) -> std::result::Result<Scene, Unfollowed> {
        for [from, to] in called {
            told.follows_one_called_anew(self.registry, [from, to])?;
        }

        Ok(told.scene)
    }

    fn lacked_by(&self, scene: &Scene, placed: &[(String, PathBuf)]) -> BTreeSet<Id> {
        let followed = |file: &str| {
            let (_, path) = placed.iter().find(|(named, _)| named == file)?;

            match self.seen.get(path)? {
                Seen::Follows(followed) => Some(followed),
                Seen::PlacesNoneOfIt | Seen::Stays => None,
            }
        };

        scene
            .entities
            .iter()
            .filter_map(|(outer, written)| Some((outer, followed(written.from.as_deref()?)?)))
            .flat_map(|(outer, followed)| followed.once_there().filter_map(|id| id.within(outer)))
            .filter(|id| !scene.entities.contains_key(id))
            .collect()
    }

    fn looks_at_itself(&mut self) -> Followable<()> {
        let mut prefabs = PrefabFiles::beside(&self.itself, self.folders);

        let before = prefabs.looked_into(&self.itself, self.registry)?;
        let after = self.follows_all(
            Told {
                scene: before.clone(),
                said: BTreeSet::new(),
                lacks: BTreeSet::new(),
            },
            self.called,
        )?;

        let followed = Followed {
            becomes: prefabs.folded(&after, self.registry)?,
            before,
            lacks: BTreeSet::new(),
            called: self.called.to_vec(),
        };

        self.seen
            .insert(self.itself.clone(), Seen::Follows(Box::new(followed)));

        Ok(())
    }

    fn looks_at(&mut self, path: &Path) {
        if self.seen.contains_key(path) {
            return;
        }

        self.seen.insert(path.to_owned(), Seen::PlacesNoneOfIt);

        let seen = self.seen_in(path).unwrap_or_else(|why| {
            self.leaves(path, self.named(path), &why);

            Seen::Stays
        });

        self.seen.insert(path.to_owned(), seen);
    }

    fn seen_in(&mut self, path: &Path) -> Followable<Seen> {
        let was = files::read_to_string(path).map_err(|source| {
            Why::from(laurus_runtime::Error::ReadingAScene {
                path: path.to_owned(),
                source,
            })
        })?;

        if !was.contains(PLACES) {
            return Ok(Seen::PlacesNoneOfIt);
        }

        let mut prefabs = PrefabFiles::beside(path, self.folders);

        let before = prefabs.looked_into(path, self.registry)?;
        let placed: Vec<(String, PathBuf)> = prefabs
            .placed_files()
            .map(|(file, path)| (file.to_owned(), whole(&path)))
            .collect();

        for (_, path) in &placed {
            if path.starts_with(&self.folder) && files::pack_around(path).is_none() {
                self.looks_at(path);
            }
        }

        let mut prefabs_after = prefabs.clone();
        let mut places_any = false;

        for (file, path) in &placed {
            match self.seen.get(path) {
                Some(Seen::Follows(followed)) => {
                    prefabs_after.holds_instead(file, followed.becomes.clone());
                    places_any = true;
                }

                Some(Seen::Stays) => {
                    return Err(Why::Places {
                        left: self.named(path),
                    });
                }

                Some(Seen::PlacesNoneOfIt) | None => {}
            }
        }

        if !places_any {
            return Ok(Seen::PlacesNoneOfIt);
        }

        let is_itself = |file: &str| {
            placed
                .iter()
                .any(|(named, path)| named == file && *path == self.itself)
        };
        let stands_deepest_first: Vec<Id> = before
            .entities
            .iter()
            .rev()
            .filter(|(_, written)| written.from.as_deref().is_some_and(is_itself))
            .map(|(id, _)| id.clone())
            .collect();
        let called = within(self.called, &stands_deepest_first)?;

        let said: BTreeSet<Id> = Scene::read(&was, self.registry)?
            .entities
            .into_keys()
            .filter(Id::is_inside)
            .collect();
        let lacks = self.lacked_by(&before, &placed);

        let after = self.follows_all(
            Told {
                scene: before.clone(),
                said,
                lacks: lacks.clone(),
            },
            &called,
        )?;

        let laid_out = prefabs.copied(&before, self.registry)?;
        let becomes = prefabs_after.folded(&after, self.registry)?;
        let text = becomes.written(self.registry);

        self.takes(path, false, [was, laid_out, text]);

        Ok(Seen::Follows(Box::new(Followed {
            before,
            becomes,
            lacks,
            called,
        })))
    }

    fn takes(&mut self, path: &Path, is_a_save: bool, [was, laid_out, becomes]: [String; 3]) {
        if laid_out == becomes {
            return;
        }

        self.following.follows.push(Follows {
            path: path.to_owned(),
            named: if is_a_save {
                path.file_stem()
                    .unwrap_or_default()
                    .to_string_lossy()
                    .into_owned()
            } else {
                self.named(path)
            },
            is_a_save,
            lines: lines_apart(&laid_out, &becomes),
            is_laid_out_anew: laid_out != was,
            was,
            becomes,
        });
    }

    fn looks_at_a_save(&mut self, path: &Path, roots: &Roots) -> Followable<()> {
        let (was, save) = SaveText::opened(path)?;
        let Ok(scene) = roots.found(save.scene()) else {
            return Ok(());
        };
        let scene = whole(&scene);

        self.looks_at(&scene);

        let followed = match self.seen.get(&scene) {
            Some(Seen::Follows(followed)) => followed,

            Some(Seen::Stays) => {
                return Err(Why::Places {
                    left: self.named(&scene),
                });
            }

            Some(Seen::PlacesNoneOfIt) | None => return Ok(()),
        };

        let scene = save.made_of(followed.before.clone(), self.registry)?;
        let lacks = followed
            .once_there()
            .filter(|id| !scene.entities.contains_key(id))
            .cloned()
            .collect();

        let told = Told {
            scene,
            said: save.names(self.registry)?,
            lacks,
        };

        let after = self.follows_all(told, &followed.called)?;

        let anew = |id: &Id| {
            followed.called.iter().fold(id.clone(), |id, [from, to]| {
                called_anew(&id, [from, to]).unwrap_or(id)
            })
        };
        let laid_out = save.written();
        let becomes = save.called_anew(anew, &after, self.registry)?.written();

        self.takes(path, true, [was, laid_out, becomes]);

        Ok(())
    }
}

impl Following {
    pub fn of(document: &Document, project: Option<&Opened>, folders: &Folders) -> Self {
        let itself = whole(document.path());

        if document.called_since_it_was_saved().is_empty() || !itself.is_file() {
            return Self::default();
        }

        let folder = project.map_or_else(
            || itself.parent().unwrap_or(Path::new("/")).to_owned(),
            |project| whole(&project.folder),
        );
        let mut looking = Looking {
            registry: document.registry(),
            folders,
            folder: folder.clone(),
            itself: itself.clone(),
            called: document.called_since_it_was_saved(),
            seen: BTreeMap::new(),
            following: Self {
                called: document.called_since_it_was_saved().to_vec(),
                ..Self::default()
            },
        };

        if let Err(why) = looking.looks_at_itself() {
            looking.leaves(&itself, looking.named(&itself), &why);

            return looking.following;
        }

        for found in Files::within(&[&folder]).of(Kind::Scene) {
            let path = folder.join(&found.file);

            if files::pack_around(&path).is_none() {
                looking.looks_at(&path);
            }
        }

        let saves = Saves::of_the_game_of(&itself, project, &folders.saves);
        let roots = Roots::of(&itself, project, &folders.sources);

        for (slot, _) in saves.all() {
            let Some(slot) = Id::new(&slot) else {
                continue;
            };
            let path = saves.path(&slot);

            if let Err(why) = looking.looks_at_a_save(&path, &roots) {
                looking.leaves(&path, format!("the saved game {slot}"), &why);
            }
        }

        looking.following
    }

    pub fn is_nothing(&self) -> bool {
        self.follows.is_empty() && self.left.is_empty()
    }
}

impl Follows {
    pub fn is_written(&self) -> Result<()> {
        let is_as_it_was = fs::read_to_string(&self.path).is_ok_and(|text| text == self.was);

        if !is_as_it_was {
            return Err(Error::WrittenMeanwhile {
                path: self.path.clone(),
            });
        }

        refuses_what_wants_a_lock(&self.path)?;
        write_whole(&self.path, &[self.becomes.as_bytes()]).map_err(|source| Error::FollowingIds {
            path: self.path.clone(),
            source,
        })
    }
}

#[cfg(test)]
mod fuzzed;
#[cfg(test)]
mod tests;
