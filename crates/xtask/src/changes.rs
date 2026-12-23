use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    process::{Command, Output},
};

use serde_json::Value;

use crate::{
    Error, Result,
    inclusions::{self, Inclusion},
    lock::{self, Difference},
    manifests::{MANIFEST, MEMBERS_FOLDER},
    source::Tongue,
};

pub const READ_BY_ITS_OWN_TESTS: &str = "xtask";

const GIT: &str = "git";
const CARGO: &str = "cargo";
const LOCK: &str = "Cargo.lock";
const EVERYTHING_BY_NAME: [&str; 3] = [MANIFEST, "rust-toolchain.toml", "clippy.toml"];
const EVERYTHING_UNDER: [&str; 3] = [".cargo", ".config", "scenes"];
const READ_BY_NAME: [&str; 3] = ["CLAUDE.md", "README.md", "rust-formatter.toml"];
const READ_UNDER: [&str; 1] = [".claude"];
const NOTHING_BY_NAME: [&str; 5] = [
    "LICENSE",
    ".gitignore",
    "CONTRIBUTING.md",
    "CODE_OF_CONDUCT.md",
    "SECURITY.md",
];
const NOTHING_UNDER: [&str; 2] = ["docs", ".github"];

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Member {
    pub name: String,
    pub folder: PathBuf,
    pub depends_on: BTreeSet<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Graph {
    pub members: Vec<Member>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Scope {
    Nothing,
    Crates(BTreeSet<String>),
    Everything,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reach {
    pub scope: Scope,
    pub audit: bool,
}

impl Reach {
    pub const fn whole() -> Self {
        Self {
            scope: Scope::Everything,
            audit: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Changes {
    pub base: String,
    pub files: Vec<PathBuf>,
    pub lock_before: Option<String>,
}

impl Changes {
    pub fn lock_difference(&self, root: &Path, graph: &Graph) -> Difference {
        if !self.files.iter().any(|path| is_the_lock(path)) {
            return Difference::Crates(BTreeSet::new());
        }

        match fs::read_to_string(root.join(LOCK)) {
            Ok(now) => lock::difference(self.lock_before.as_deref(), &now, &graph.names()),
            Err(_) => Difference::Everything,
        }
    }
}

enum Touch<'graph> {
    Nothing,
    Everything,
    Crates(Vec<&'graph str>),
}

impl Graph {
    pub fn read(root: &Path) -> Result<Self> {
        let answer = Command::new(CARGO)
            .args(["metadata", "--no-deps", "--format-version", "1"])
            .arg("--manifest-path")
            .arg(root.join(MANIFEST))
            .output()
            .map_err(|source| Error::Spawn {
                program: CARGO,
                source,
            })?;

        if !answer.status.success() {
            return Err(Error::Metadata {
                code: answer.status.code(),
            });
        }

        Self::parsed(&answer.stdout, root)
    }

    pub fn parsed(metadata: &[u8], root: &Path) -> Result<Self> {
        let answer: Value =
            serde_json::from_slice(metadata).map_err(|source| Error::MetadataNotJson { source })?;
        let packages = answer
            .get("packages")
            .and_then(Value::as_array)
            .ok_or(Error::MetadataShape { field: "packages" })?;

        let names = packages
            .iter()
            .map(|package| text_of(package, "name"))
            .collect::<Result<BTreeSet<_>>>()?;

        let members = packages
            .iter()
            .map(|package| {
                let manifest = Path::new(text_of(package, "manifest_path")?);
                let folder = manifest
                    .parent()
                    .and_then(|parent| parent.strip_prefix(root).ok())
                    .ok_or(Error::MetadataShape {
                        field: "a manifest_path inside the workspace",
                    })?;
                let dependencies = package
                    .get("dependencies")
                    .and_then(Value::as_array)
                    .ok_or(Error::MetadataShape {
                        field: "dependencies",
                    })?;

                Ok(Member {
                    name: text_of(package, "name")?.to_owned(),
                    folder: folder.to_path_buf(),
                    depends_on: dependencies
                        .iter()
                        .filter(|dependency| {
                            dependency.get("path").is_some_and(|path| !path.is_null())
                        })
                        .filter_map(|dependency| text_of(dependency, "name").ok())
                        .filter(|name| names.contains(name))
                        .map(str::to_owned)
                        .collect(),
                })
            })
            .collect::<Result<Vec<_>>>()?;

        Ok(Self { members })
    }

    fn names(&self) -> BTreeSet<String> {
        self.members
            .iter()
            .map(|member| member.name.clone())
            .collect()
    }

    pub(crate) fn owner_of(&self, path: &Path) -> Option<&Member> {
        self.members
            .iter()
            .find(|member| path.starts_with(&member.folder))
    }

    fn with_dependants(&self, seeds: BTreeSet<String>) -> BTreeSet<String> {
        let mut reached = seeds;

        loop {
            let nearer: Vec<String> = self
                .members
                .iter()
                .filter(|member| !reached.contains(&member.name))
                .filter(|member| member.depends_on.iter().any(|name| reached.contains(name)))
                .map(|member| member.name.clone())
                .collect();

            if nearer.is_empty() {
                return reached;
            }

            reached.extend(nearer);
        }
    }
}

pub fn reached(
    changed: &[PathBuf],
    graph: &Graph,
    lock: &Difference,
    inclusions: &[Inclusion],
) -> Reach {
    let mut everything = false;
    let mut seeds = BTreeSet::new();

    for path in changed {
        seeds.extend(
            inclusions::takers_of(path, inclusions)
                .into_iter()
                .filter_map(|taker| graph.owner_of(taker))
                .map(|member| member.name.clone()),
        );

        if is_the_lock(path) {
            match lock {
                Difference::Everything => everything = true,
                Difference::Crates(names) => seeds.extend(names.iter().cloned()),
            }

            continue;
        }

        match touch(path, graph) {
            Touch::Nothing => {}
            Touch::Everything => everything = true,
            Touch::Crates(names) => seeds.extend(names.into_iter().map(str::to_owned)),
        }
    }

    let scope = if everything {
        Scope::Everything
    } else if seeds.is_empty() {
        Scope::Nothing
    } else {
        Scope::Crates(graph.with_dependants(seeds))
    };

    Reach {
        scope,
        audit: changed.iter().any(|path| is_a_manifest_or_the_lock(path)),
    }
}

pub fn since_base(root: &Path) -> Result<Changes> {
    let upstream = upstream(root)?;
    let base = text_of_git(root, "git merge-base", &["merge-base", "HEAD", &upstream])?;

    let committed_staged_and_unstaged = git(
        root,
        "git diff",
        &[
            "diff",
            "--name-only",
            "-z",
            "--no-renames",
            "--relative",
            &base,
        ],
    )?;
    let untracked = git(
        root,
        "git ls-files",
        &["ls-files", "--others", "--exclude-standard", "-z"],
    )?;

    let files: BTreeSet<PathBuf> = listed(&committed_staged_and_unstaged.stdout)
        .into_iter()
        .chain(listed(&untracked.stdout))
        .collect();

    let files: Vec<PathBuf> = files.into_iter().collect();
    let lock_before = if files.iter().any(|path| is_the_lock(path)) {
        text_of_git(root, "git show", &["show", &format!("{base}:./{LOCK}")]).ok()
    } else {
        None
    };

    Ok(Changes {
        base: upstream,
        files,
        lock_before,
    })
}

pub fn listed(output: &[u8]) -> Vec<PathBuf> {
    output
        .split(|byte| *byte == 0)
        .filter(|name| !name.is_empty())
        .map(|name| PathBuf::from(String::from_utf8_lossy(name).into_owned()))
        .collect()
}

fn touch<'graph>(path: &Path, graph: &'graph Graph) -> Touch<'graph> {
    let mut parts = path.components().map(|part| part.as_os_str().to_str());

    let (Some(Some(first)), second) = (parts.next(), parts.next()) else {
        return Touch::Everything;
    };
    let is_a_file_of_the_root = second.is_none();

    if (is_a_file_of_the_root && EVERYTHING_BY_NAME.contains(&first))
        || EVERYTHING_UNDER.contains(&first)
    {
        return Touch::Everything;
    }

    if (is_a_file_of_the_root && NOTHING_BY_NAME.contains(&first)) || NOTHING_UNDER.contains(&first)
    {
        return Touch::Nothing;
    }

    if (is_a_file_of_the_root && READ_BY_NAME.contains(&first)) || READ_UNDER.contains(&first) {
        return Touch::Crates(vec![READ_BY_ITS_OWN_TESTS]);
    }

    if first == MEMBERS_FOLDER {
        let read_by_its_tests = Tongue::of(path).is_some();

        return match graph.owner_of(path) {
            Some(owner) if read_by_its_tests => {
                Touch::Crates(vec![owner.name.as_str(), READ_BY_ITS_OWN_TESTS])
            }

            Some(owner) => Touch::Crates(vec![owner.name.as_str()]),
            None => Touch::Crates(vec![READ_BY_ITS_OWN_TESTS]),
        };
    }

    Touch::Everything
}

fn is_the_lock(path: &Path) -> bool {
    path == Path::new(LOCK)
}

fn is_a_manifest_or_the_lock(path: &Path) -> bool {
    path.file_name()
        .is_some_and(|name| name == MANIFEST || name == LOCK)
}

fn text_of<'value>(value: &'value Value, field: &'static str) -> Result<&'value str> {
    value
        .get(field)
        .and_then(Value::as_str)
        .ok_or(Error::MetadataShape { field })
}

fn git(root: &Path, command: &'static str, args: &[&str]) -> Result<Output> {
    let answer = Command::new(GIT)
        .current_dir(root)
        .args(args)
        .output()
        .map_err(|source| Error::Spawn {
            program: GIT,
            source,
        })?;

    if answer.status.success() {
        Ok(answer)
    } else {
        Err(Error::Git {
            command,
            code: answer.status.code(),
        })
    }
}

fn text_of_git(root: &Path, command: &'static str, args: &[&str]) -> Result<String> {
    let answer = git(root, command, args)?;

    Ok(String::from_utf8_lossy(&answer.stdout).trim().to_owned())
}

fn upstream(root: &Path) -> Result<String> {
    let asked: [(&'static str, &[&str]); 2] = [
        (
            "git rev-parse @{upstream}",
            &[
                "rev-parse",
                "--abbrev-ref",
                "--symbolic-full-name",
                "@{upstream}",
            ],
        ),
        (
            "git symbolic-ref origin/HEAD",
            &["symbolic-ref", "--short", "refs/remotes/origin/HEAD"],
        ),
    ];

    for (command, args) in asked {
        if let Ok(name) = text_of_git(root, command, args)
            && !name.is_empty()
        {
            return Ok(name);
        }
    }

    Err(Error::NoBase)
}
