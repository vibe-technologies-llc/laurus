use std::{
    collections::{BTreeMap, BTreeSet, btree_map::Entry},
    fmt::{self, Display, Formatter},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
};

use laurus_asset::write_whole;
use laurus_script::{LinesOfAFile, Reach, Scripts, lines_that_may_run};
use parking_lot::Mutex;
use serde_json::{Value, json};

use super::SCRIPT;
use crate::{
    error::{Error, Result},
    game::Game,
    gathered::{files_in, named_within},
    packs::PACKS,
    project::Opened,
    roots::Roots,
};

const DEFINITIONS: &str = ".d.rhai";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ReachedFile {
    pub file: String,
    pub path: PathBuf,
    pub text: Arc<str>,
    pub may_run: BTreeSet<usize>,
    pub reached: BTreeSet<usize>,
    pub is_loaded: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ReachedByTests {
    pub files: Vec<ReachedFile>,
}

#[derive(Clone, Default)]
pub(super) struct Tallies(Arc<Mutex<Vec<(PathBuf, Reach)>>>);

#[derive(Default)]
pub(super) struct Gathered(Mutex<BTreeMap<PathBuf, LinesOfAFile>>);

fn as_one(path: PathBuf) -> PathBuf {
    fs::canonicalize(&path).unwrap_or(path)
}

impl ReachedFile {
    pub fn not_reached(&self) -> impl Iterator<Item = usize> {
        self.may_run.difference(&self.reached).copied()
    }
}

impl ReachedByTests {
    pub fn lines(&self) -> (usize, usize) {
        self.files.iter().fold((0, 0), |(reached, all), file| {
            (reached + file.reached.len(), all + file.may_run.len())
        })
    }
}

impl Tallies {
    pub(super) fn counts(&self, scene: &Path, game: &mut Game) {
        let reach = Reach::default();

        game.world.resource_mut::<Scripts>().counts_into(&reach);
        self.0.lock().push((scene.to_owned(), reach));
    }
}

impl Gathered {
    pub(super) fn takes(&self, tallies: &Tallies, sources: &Path) {
        let mut files = self.0.lock();

        for (scene, reach) in tallies.0.lock().drain(..) {
            let roots = Roots::of(&scene, Opened::around(&scene).as_ref(), sources);

            for (name, lines) in reach.files() {
                let Ok(path) = roots.found(&name) else {
                    continue;
                };

                match files.entry(as_one(path)) {
                    Entry::Vacant(free) => {
                        free.insert(lines);
                    }

                    Entry::Occupied(mut held) => {
                        if held.get().text == lines.text {
                            held.get_mut().reached.extend(lines.reached);
                        }
                    }
                }
            }
        }
    }

    pub(super) fn told_of(&self, opened: &Opened) -> ReachedByTests {
        let folder = as_one(opened.folder.clone());
        let apart = [
            as_one(opened.tests()),
            as_one(opened.tools()),
            folder.join(PACKS),
        ];
        let loaded = self.0.lock();
        let mut all = Vec::new();

        if let Err(error) = files_in(&folder, None, 0, &mut all) {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "not every script of the project is found"
            );
        }

        let of_the_game = all.into_iter().filter(|path| {
            let name = path.as_os_str().to_string_lossy();

            path.extension()
                .is_some_and(|extension| extension == SCRIPT)
                && !name.ends_with(DEFINITIONS)
                && !apart.iter().any(|folder| path.starts_with(folder))
        });
        let every: BTreeSet<PathBuf> = of_the_game.chain(loaded.keys().cloned()).collect();

        let files = every
            .into_iter()
            .filter_map(|path| {
                let file = named_within(&folder, &path)
                    .unwrap_or_else(|| path.to_string_lossy().into_owned());

                let lines = loaded.get(&path).cloned();
                let is_loaded = lines.is_some();
                let lines = lines.or_else(|| {
                    let text: Arc<str> = fs::read_to_string(&path).ok()?.into();
                    let may_run = lines_that_may_run(&text)?;

                    Some(LinesOfAFile {
                        text,
                        may_run,
                        reached: BTreeSet::new(),
                    })
                })?;

                Some(ReachedFile {
                    file,
                    path,
                    text: lines.text,
                    may_run: lines.may_run,
                    reached: lines.reached,
                    is_loaded,
                })
            })
            .collect();

        ReachedByTests { files }
    }
}

fn as_runs(lines: impl Iterator<Item = usize>) -> String {
    let mut runs: Vec<(usize, usize)> = Vec::new();

    for line in lines {
        match runs.last_mut() {
            Some((_, last)) if *last + 1 == line => *last = line,
            _ => runs.push((line, line)),
        }
    }

    let said: Vec<String> = runs
        .into_iter()
        .map(|(first, last)| {
            if first == last {
                first.to_string()
            } else {
                format!("{first}-{last}")
            }
        })
        .collect();

    said.join(", ")
}

pub const fn share_reached(reached: usize, may_run: usize) -> usize {
    match (reached * 100).checked_div(may_run) {
        Some(share) => share,
        None => 100,
    }
}

fn counted(formatter: &mut Formatter<'_>, reached: usize, may_run: usize) -> fmt::Result {
    write!(
        formatter,
        "reached  {reached:>4} of {may_run:<4}  {:>3}%",
        share_reached(reached, may_run)
    )
}

impl Display for ReachedByTests {
    fn fmt(&self, formatter: &mut Formatter<'_>) -> fmt::Result {
        for file in &self.files {
            counted(formatter, file.reached.len(), file.may_run.len())?;
            write!(formatter, "  {}", file.file)?;

            if !file.is_loaded {
                write!(formatter, "  no case loaded it")?;
            } else if file.not_reached().next().is_some() {
                write!(formatter, "  not {}", as_runs(file.not_reached()))?;
            }

            writeln!(formatter)?;
        }

        let (reached, may_run) = self.lines();

        counted(formatter, reached, may_run)?;
        writeln!(formatter, "  in all")
    }
}

impl ReachedByTests {
    pub fn as_json(&self) -> Value {
        let files: Vec<Value> = self
            .files
            .iter()
            .map(|file| {
                json!({
                    "file": file.file,
                    "loaded": file.is_loaded,
                    "may_run": file.may_run,
                    "reached": file.reached,
                    "not_reached": file.not_reached().collect::<Vec<_>>(),
                })
            })
            .collect();
        let (reached, may_run) = self.lines();

        json!({ "files": files, "reached": reached, "may_run": may_run })
    }

    pub fn writes(&self, into: &Path) -> Result<()> {
        let text = format!("{:#}\n", self.as_json());

        write_whole(into, &[text.as_bytes()]).map_err(|source| Error::Asset { source })
    }
}
