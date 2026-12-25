use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::{Path, PathBuf},
    time::SystemTime,
};

use laurus_script::{OwnTool, files_used_by};

use crate::{
    error::Error, gathered::named_within, project::Opened, roots::Roots, scripts::ScriptFiles,
    watch::Watcher,
};

const SCRIPT: &str = "rhai";
pub const MOST_TOOLS: usize = 100;
pub const MOST_BYTES_OF_A_TOOL: u64 = 1 << 20;

type Stamp = Option<(SystemTime, u64)>;

#[derive(Debug, thiserror::Error)]
pub enum Unusable {
    #[error(transparent)]
    NotRead { source: Box<Error> },
    #[error("{first} is called {name} too, and is the one that is run")]
    CalledAsAnother { name: String, first: String },
    #[error("a project has at most {most} tools, and the rest are left out")]
    PastTheMost { most: usize },
    #[error("a tool is at most {most} bytes long")]
    TooLarge { most: u64 },
}

pub struct ToolFile {
    pub file: String,
    pub path: PathBuf,
    pub is: Result<OwnTool, Unusable>,
}

#[derive(Default)]
pub struct OwnTools {
    pub all: Vec<ToolFile>,
    folder: PathBuf,
    roots: Option<Roots>,
    as_read: BTreeMap<PathBuf, Stamp>,
    names: BTreeSet<String>,
}

pub fn is_of_a_tool(path: &Path, tools: &Path) -> bool {
    path.starts_with(tools)
        && path
            .extension()
            .is_some_and(|extension| extension == SCRIPT)
}

fn stamp_of(path: &Path) -> Stamp {
    let about = fs::metadata(path).ok()?;

    Some((about.modified().ok()?, about.len()))
}

fn scripts_in(folder: &Path) -> BTreeSet<PathBuf> {
    fs::read_dir(folder)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|entry| entry.file_type().is_ok_and(|is| is.is_file()))
        .map(|entry| entry.path())
        .filter(|path| is_of_a_tool(path, folder))
        .collect()
}

fn are_called_alike(one: &str, other: &str) -> bool {
    one.to_lowercase() == other.to_lowercase()
}

impl OwnTools {
    pub fn of(opened: &Opened, sources: &Path) -> Self {
        let folder = opened.tools();
        let roots = Roots::of(&folder.join(SCRIPT), Some(opened), sources);
        let files = ScriptFiles::within(roots.clone(), &Watcher::default());
        let scripts = scripts_in(&folder);

        let as_read = scripts
            .iter()
            .map(|path| (path.clone(), stamp_of(path)))
            .collect::<BTreeMap<_, _>>();
        let mut tools = Self {
            all: Vec::new(),
            folder: folder.clone(),
            as_read,
            names: BTreeSet::new(),
            roots: Some(roots.clone()),
        };
        let mut found: Vec<(String, PathBuf, BTreeMap<String, String>)> = Vec::new();

        for path in scripts {
            let Some(file) = named_within(&opened.folder, &path) else {
                continue;
            };

            if tools.is_too_large(&path) {
                tools.all.push(ToolFile {
                    file,
                    path,
                    is: Err(Unusable::TooLarge {
                        most: MOST_BYTES_OF_A_TOOL,
                    }),
                });

                continue;
            }

            let texts = files.with_all_they_use([file.as_str()]);

            tools
                .names
                .extend(texts.values().flat_map(|text| files_used_by(text)));
            found.push((file, path, texts));
        }

        let help_others: BTreeSet<PathBuf> = tools
            .names
            .iter()
            .filter_map(|name| roots.found(name).ok())
            .collect();

        for path in &help_others {
            tools
                .as_read
                .entry(path.clone())
                .or_insert_with(|| stamp_of(path));
        }

        found.retain(|(_, path, _)| !help_others.contains(path));

        for (file, path, texts) in found {
            let is = tools.read(&file, &texts, &files);

            tools.all.push(ToolFile { file, path, is });
        }

        tools.all.sort_by(|one, other| one.file.cmp(&other.file));
        tools
    }

    fn is_too_large(&self, path: &Path) -> bool {
        matches!(self.as_read.get(path), Some(Some((_, bytes))) if *bytes > MOST_BYTES_OF_A_TOOL)
    }

    fn read(
        &self,
        file: &str,
        texts: &BTreeMap<String, String>,
        files: &ScriptFiles,
    ) -> Result<OwnTool, Unusable> {
        if self.usable().count() == MOST_TOOLS {
            return Err(Unusable::PastTheMost { most: MOST_TOOLS });
        }

        let not_read = |source| Unusable::NotRead {
            source: Box::new(source),
        };

        files.text(file).map_err(not_read)?;

        let tool =
            OwnTool::read(file, texts).map_err(|source| not_read(Error::Script { source }))?;

        match self
            .usable()
            .find(|(_, other)| are_called_alike(&other.about.name, &tool.about.name))
        {
            Some((first, _)) => Err(Unusable::CalledAsAnother {
                name: tool.about.name,
                first: first.file.clone(),
            }),
            None => Ok(tool),
        }
    }

    pub fn usable(&self) -> impl Iterator<Item = (&ToolFile, &OwnTool)> {
        self.all
            .iter()
            .filter_map(|found| Some((found, found.is.as_ref().ok()?)))
    }

    pub fn named(&self, name: &str) -> Option<&OwnTool> {
        self.usable()
            .map(|(_, tool)| tool)
            .find(|tool| are_called_alike(&tool.about.name, name))
    }

    pub fn path_of(&self, file: &str) -> PathBuf {
        self.all
            .iter()
            .find(|found| found.file == file)
            .map(|found| found.path.clone())
            .or_else(|| self.roots.as_ref()?.found(file).ok())
            .unwrap_or_else(|| self.folder.join(file))
    }

    pub fn are_as_read(&self) -> bool {
        let used = self
            .names
            .iter()
            .filter_map(|name| self.roots.as_ref()?.found(name).ok());

        scripts_in(&self.folder)
            .into_iter()
            .chain(used)
            .map(|path| {
                let stamp = stamp_of(&path);

                (path, stamp)
            })
            .collect::<BTreeMap<_, _>>()
            == self.as_read
    }
}
