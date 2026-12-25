use std::{
    fs::{self, File},
    path::{Path, PathBuf},
    sync::mpsc::{Receiver, TryRecvError, channel},
    thread::Builder,
};

use laurus_asset::files;
use tracing::Level;

use crate::{
    bench::Bench,
    document::Moved,
    dragging::Refused,
    error::{Error, Result},
    files::Kind,
    filing::{Shelves, with_the_clips_beside},
    over_a_game::{is_of_the_game_alone, is_there},
};

const MOST_TURNS: u32 = 1000;
const PARTIAL: &str = "partial";

#[derive(Debug)]
struct Made {
    named: String,
    done: Result<()>,
}

#[derive(Default)]
pub struct Doubling {
    waited_for: Vec<Receiver<Made>>,
}

fn turned(path: &Path, turn: u32) -> Option<PathBuf> {
    let name = path.file_name()?.to_str()?;
    let (stem, extension) = name
        .rsplit_once('.')
        .filter(|(stem, _)| !stem.is_empty())
        .map_or((name, None), |(stem, extension)| (stem, Some(extension)));
    let anew = match extension {
        Some(extension) => format!("{stem}-{turn}.{extension}"),
        None => format!("{stem}-{turn}"),
    };

    Some(path.with_file_name(anew))
}

impl Shelves {
    pub fn doubling(&self, name: &str) -> std::result::Result<Vec<Moved>, Refused> {
        let not_here = || Refused::NotInTheProject(name.to_owned());
        let from = self.path_of(name).ok_or_else(not_here)?;

        if is_of_the_game_alone(&from) {
            return Err(Refused::OfTheGame(name.to_owned()));
        }

        if files::pack_around(&from).is_some() {
            return Err(Refused::IsOfAPack);
        }

        if from.is_dir() {
            return Err(Refused::FoldersAreNotDoubled);
        }

        if Kind::of(&from) == Some(Kind::Words) {
            return Err(Refused::IsNamedByItsLanguage);
        }

        let about = fs::symlink_metadata(&from).map_err(|_| not_here())?;

        if !from.starts_with(&self.project) || about.is_symlink() {
            return Err(not_here());
        }

        (2..=MOST_TURNS)
            .filter_map(|turn| turned(&from, turn))
            .map(|to| with_the_clips_beside(&[from.clone(), to]))
            .find(|pairs| pairs.iter().all(|[_, to]| !is_there(to)))
            .map(|pairs| {
                pairs
                    .into_iter()
                    .filter(|[from, _]| from.exists())
                    .collect()
            })
            .ok_or_else(|| Refused::NameIsTaken(name.to_owned()))
    }
}

fn beside_it(path: &Path) -> PathBuf {
    let name = path
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or_default();

    path.with_file_name(format!(".{name}.{PARTIAL}"))
}

fn copies_a_file(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::copy(from, to)?;

    File::open(to)?.sync_all()
}

fn copies_a_folder(from: &Path, to: &Path) -> std::io::Result<()> {
    fs::create_dir(to)?;

    for entry in fs::read_dir(from)? {
        let entry = entry?;

        if entry.file_type()?.is_file() {
            copies_a_file(&entry.path(), &to.join(entry.file_name()))?;
        }
    }

    Ok(())
}

fn taken_back(path: &Path) {
    let removed = if path.is_dir() {
        fs::remove_dir_all(path)
    } else {
        fs::remove_file(path)
    };

    if let Err(error) = removed
        && error.kind() != std::io::ErrorKind::NotFound
    {
        tracing::warn!(
            error = &error as &dyn std::error::Error,
            path = %path.display(),
            "what was half copied is left"
        );
    }
}

fn copies_one([from, to]: &Moved) -> std::io::Result<()> {
    let partial = beside_it(to);

    taken_back(&partial);

    let copied = if from.is_dir() {
        copies_a_folder(from, &partial)
    } else {
        copies_a_file(from, &partial)
    };
    let placed = copied.and_then(|()| {
        if is_there(to) {
            Err(std::io::ErrorKind::AlreadyExists.into())
        } else {
            fs::rename(&partial, to)
        }
    });

    if placed.is_err() {
        taken_back(&partial);
    }

    placed
}

pub fn copies(pairs: &[Moved]) -> Result<()> {
    let mut made: Vec<&Path> = Vec::new();

    for pair in pairs.iter().rev() {
        if let Err(source) = copies_one(pair) {
            made.iter().for_each(|path| taken_back(path));

            return Err(Error::Doubling {
                path: pair[0].clone(),
                source,
            });
        }

        made.push(&pair[1]);
    }

    Ok(())
}

impl Bench {
    pub fn doubles(&mut self, names: &[String]) {
        let shelves = match self.shelves() {
            Ok(shelves) => shelves,

            Err(refused) => {
                self.messages.say(Level::WARN, refused.to_string());

                return;
            }
        };

        for name in names {
            let pairs = match shelves.doubling(name) {
                Ok(pairs) => pairs,

                Err(refused) => {
                    self.messages.say(Level::WARN, refused.to_string());

                    continue;
                }
            };
            let Some([_, to]) = pairs.first() else {
                continue;
            };
            let named = shelves.name_in_the_project(to);
            let (tells, told) = channel();

            let begun = Builder::new().name("doubling".to_owned()).spawn(move || {
                let done = copies(&pairs);
                let _ = tells.send(Made { named, done });
            });

            match begun {
                Ok(_) => self.doubling.waited_for.push(told),

                Err(source) => {
                    self.tried::<()>(Err(Error::StartingAThread { source }));
                }
            }
        }
    }

    pub fn hears_of_what_was_doubled(&mut self) {
        let mut ended = Vec::new();

        self.doubling
            .waited_for
            .retain(|waited| match waited.try_recv() {
                Ok(made) => {
                    ended.push(made);
                    false
                }

                Err(TryRecvError::Empty) => true,
                Err(TryRecvError::Disconnected) => false,
            });

        for Made { named, done } in ended {
            if self.tried(done).is_some() {
                self.files.look_again();
                self.versions.looks_again();
                self.messages.say(Level::INFO, format!("Made {named}"));
            }
        }
    }
}
