use std::{
    collections::BTreeSet,
    fmt, fs,
    path::{Path, PathBuf},
};

use toml::{Table, Value};

use crate::{Error, Result, source};

pub const MANIFEST: &str = "Cargo.toml";
pub const MEMBERS_FOLDER: &str = "crates";

const LIBRARY: &str = "src/lib.rs";
const DEPENDENCY_TABLES: [&str; 3] = ["dependencies", "dev-dependencies", "build-dependencies"];
const TABLES_OF_WHAT_SHIPS: [&str; 2] = ["dependencies", "build-dependencies"];
const INHERITED_FIELDS: [&str; 3] = ["version", "edition", "license"];
const MINIMUM_TOOLCHAIN: &str = "rust-version";
const SHIPPED: &str = "release";
const TRIMMED_PATHS: &str = "trim-paths";
const EVERY_PATH: &str = "all";
const PARTS_OF_A_VERSION: usize = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Manifest {
    pub path: PathBuf,
    pub table: Table,
    pub has_library: bool,
}

impl Manifest {
    pub fn parsed(path: impl Into<PathBuf>, text: &str, has_library: bool) -> Result<Self> {
        let path = path.into();

        match text.parse::<Table>() {
            Ok(table) => Ok(Self {
                path,
                table,
                has_library,
            }),
            Err(source) => Err(Error::Manifest {
                path,
                source: Box::new(source),
            }),
        }
    }

    pub fn name(&self) -> Option<&str> {
        within(&self.table, &["package", "name"])?.as_str()
    }

    pub fn dependencies(&self) -> Vec<(&str, &Value)> {
        self.declared_in(&DEPENDENCY_TABLES)
    }

    pub fn ships_with(&self) -> Vec<(&str, &Value)> {
        self.declared_in(&TABLES_OF_WHAT_SHIPS)
    }

    fn declared_in(&self, kinds: &[&str]) -> Vec<(&str, &Value)> {
        let targets = self
            .table
            .get("target")
            .and_then(Value::as_table)
            .into_iter()
            .flat_map(Table::values)
            .filter_map(Value::as_table);

        std::iter::once(&self.table)
            .chain(targets)
            .flat_map(|table| kinds.iter().filter_map(|kind| table.get(*kind)))
            .filter_map(Value::as_table)
            .flat_map(|declared| declared.iter().map(|(name, value)| (name.as_str(), value)))
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Workspace {
    pub root: Manifest,
    pub members: Vec<Manifest>,
    pub folders: BTreeSet<String>,
}

impl Workspace {
    pub fn read(root: &Path) -> Result<Self> {
        let crates = root.join(MEMBERS_FOLDER);
        let read_error = |source| Error::Read {
            path: crates.clone(),
            source,
        };

        let mut folders = BTreeSet::new();

        for entry in fs::read_dir(&crates).map_err(read_error)? {
            let entry = entry.map_err(read_error)?;

            if entry.path().is_dir() {
                folders.insert(entry.file_name().to_string_lossy().into_owned());
            }
        }

        let members = folders
            .iter()
            .map(|folder| crates.join(folder))
            .filter(|folder| folder.join(MANIFEST).is_file())
            .map(|folder| {
                let path = folder.join(MANIFEST);
                let named = path.strip_prefix(root).unwrap_or(&path).to_path_buf();

                Manifest::parsed(named, &source::read(&path)?, folder.join(LIBRARY).is_file())
            })
            .collect::<Result<Vec<_>>>()?;

        Ok(Self {
            root: Manifest::parsed(MANIFEST, &source::read(&root.join(MANIFEST))?, false)?,
            members,
            folders,
        })
    }

    pub fn member_names(&self) -> BTreeSet<&str> {
        self.members.iter().filter_map(Manifest::name).collect()
    }

    fn shared(&self) -> Option<&Table> {
        within(&self.root.table, &["workspace", "dependencies"])?.as_table()
    }

    fn listed(&self) -> Vec<&str> {
        within(&self.root.table, &["workspace", "members"])
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .collect()
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fault {
    LooseVersion {
        manifest: PathBuf,
        dependency: String,
        version: String,
    },
    Unpinned {
        manifest: PathBuf,
        dependency: String,
    },
    PinnedByAMember {
        manifest: PathBuf,
        dependency: String,
    },
    SharedByNoMember {
        dependency: String,
    },
    MemberWithoutAFolder {
        member: String,
    },
    FolderNotAMember {
        folder: String,
    },
    NotInherited {
        manifest: PathBuf,
        field: &'static str,
    },
    LintsNotInherited {
        manifest: PathBuf,
    },
    LintDropped {
        manifest: PathBuf,
        lint: String,
    },
    MinimumToolchain {
        manifest: PathBuf,
    },
    Doctests {
        manifest: PathBuf,
    },
    IncrementalOff {
        profile: String,
    },
    PathsKept {
        profile: String,
    },
}

impl fmt::Display for Fault {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::LooseVersion {
                manifest,
                dependency,
                version,
            } => write!(
                formatter,
                "{}: {dependency} is asked for as \"{version}\", not a whole MAJOR.MINOR.PATCH",
                manifest.display()
            ),
            Self::Unpinned {
                manifest,
                dependency,
            } => write!(
                formatter,
                "{}: {dependency} names no version, path or git revision",
                manifest.display()
            ),
            Self::PinnedByAMember {
                manifest,
                dependency,
            } => write!(
                formatter,
                "{}: {dependency} is declared here; write `{dependency}.workspace = true` and pin it in \
                 [workspace.dependencies]",
                manifest.display()
            ),
            Self::SharedByNoMember { dependency } => write!(
                formatter,
                "[workspace.dependencies] pins {dependency}, which no member asks for"
            ),

            Self::MemberWithoutAFolder { member } => {
                write!(
                    formatter,
                    "workspace.members lists {member}, which is no folder of crates/"
                )
            }

            Self::FolderNotAMember { folder } => {
                write!(
                    formatter,
                    "crates/{folder} is not listed in workspace.members"
                )
            }

            Self::NotInherited { manifest, field } => write!(
                formatter,
                "{}: package.{field} is not `{field}.workspace = true`",
                manifest.display()
            ),
            Self::LintsNotInherited { manifest } => write!(
                formatter,
                "{}: the workspace lints are not inherited (`[lints] workspace = true`)",
                manifest.display()
            ),
            Self::LintDropped { manifest, lint } => write!(
                formatter,
                "{}: an unsafe exception still holds every clippy lint of the workspace, and {lint} is not as \
                 the workspace sets it",
                manifest.display()
            ),

            Self::MinimumToolchain { manifest } => {
                write!(
                    formatter,
                    "{}: rust-version is set; there is no minimum toolchain",
                    manifest.display()
                )
            }

            Self::Doctests { manifest } => {
                write!(
                    formatter,
                    "{}: a library without `[lib] doctest = false`",
                    manifest.display()
                )
            }

            Self::IncrementalOff { profile } => {
                write!(
                    formatter,
                    "[profile.{profile}] turns incremental builds off"
                )
            }

            Self::PathsKept { profile } => {
                write!(
                    formatter,
                    "[profile.{profile}] leaves paths of the machine that builds in the program"
                )
            }
        }
    }
}

pub fn faults(workspace: &Workspace, unsafe_exceptions: &[&str]) -> Vec<Fault> {
    let mut found = Vec::new();

    pins(workspace, &mut found);
    membership(workspace, &mut found);
    profiles(workspace, &mut found);

    for member in &workspace.members {
        inheritance(member, &mut found);
        lints(workspace, member, unsafe_exceptions, &mut found);

        if member.has_library
            && within(&member.table, &["lib", "doctest"]) != Some(&Value::Boolean(false))
        {
            found.push(Fault::Doctests {
                manifest: member.path.clone(),
            });
        }
    }

    let floors = [(
        &workspace.root,
        within(
            &workspace.root.table,
            &["workspace", "package", MINIMUM_TOOLCHAIN],
        ),
    )]
    .into_iter()
    .chain(workspace.members.iter().map(|member| {
        (
            member,
            within(&member.table, &["package", MINIMUM_TOOLCHAIN]),
        )
    }));

    for (manifest, floor) in floors {
        if floor.is_some() {
            found.push(Fault::MinimumToolchain {
                manifest: manifest.path.clone(),
            });
        }
    }

    found
}

fn pins(workspace: &Workspace, found: &mut Vec<Fault>) {
    let shared = workspace.shared();

    for (dependency, declared) in shared.into_iter().flatten() {
        let fault = match pin_of(declared) {
            Pin::Version(version) if !is_whole(version) => Fault::LooseVersion {
                manifest: workspace.root.path.clone(),
                dependency: dependency.clone(),
                version: version.to_owned(),
            },
            Pin::Nothing => Fault::Unpinned {
                manifest: workspace.root.path.clone(),
                dependency: dependency.clone(),
            },
            Pin::Version(_) | Pin::Elsewhere => continue,
        };

        found.push(fault);
    }

    let mut asked_for = BTreeSet::new();

    for member in &workspace.members {
        for (dependency, declared) in member.dependencies() {
            asked_for.insert(dependency);

            if within_value(declared, "workspace") != Some(&Value::Boolean(true)) {
                found.push(Fault::PinnedByAMember {
                    manifest: member.path.clone(),
                    dependency: dependency.to_owned(),
                });
            }
        }
    }

    for dependency in shared.into_iter().flat_map(Table::keys) {
        if !asked_for.contains(dependency.as_str()) {
            found.push(Fault::SharedByNoMember {
                dependency: dependency.clone(),
            });
        }
    }
}

fn membership(workspace: &Workspace, found: &mut Vec<Fault>) {
    let listed = workspace.listed();
    let folder_of = |member: &str| {
        member
            .strip_prefix(MEMBERS_FOLDER)
            .and_then(|rest| rest.strip_prefix('/'))
            .filter(|folder| workspace.folders.contains(*folder))
            .map(str::to_owned)
    };

    let mut seated = BTreeSet::new();

    for member in &listed {
        match folder_of(member) {
            Some(folder) => {
                seated.insert(folder);
            }

            None => found.push(Fault::MemberWithoutAFolder {
                member: (*member).to_owned(),
            }),
        }
    }

    for folder in workspace.folders.difference(&seated) {
        found.push(Fault::FolderNotAMember {
            folder: folder.clone(),
        });
    }
}

fn profiles(workspace: &Workspace, found: &mut Vec<Fault>) {
    let profiles = within(&workspace.root.table, &["profile"]).and_then(Value::as_table);

    for (profile, says) in profiles.into_iter().flatten() {
        if within_value(says, "incremental") == Some(&Value::Boolean(false)) {
            found.push(Fault::IncrementalOff {
                profile: profile.clone(),
            });
        }

        let trimmed = within_value(says, TRIMMED_PATHS);

        if trimmed.is_some_and(|trimmed| trimmed.as_str() != Some(EVERY_PATH)) {
            found.push(Fault::PathsKept {
                profile: profile.clone(),
            });
        }
    }

    if within(&workspace.root.table, &["profile", SHIPPED, TRIMMED_PATHS]).is_none() {
        found.push(Fault::PathsKept {
            profile: SHIPPED.to_owned(),
        });
    }
}

fn inheritance(member: &Manifest, found: &mut Vec<Fault>) {
    for field in INHERITED_FIELDS {
        if within(&member.table, &["package", field, "workspace"]) != Some(&Value::Boolean(true)) {
            found.push(Fault::NotInherited {
                manifest: member.path.clone(),
                field,
            });
        }
    }
}

fn lints(
    workspace: &Workspace,
    member: &Manifest,
    unsafe_exceptions: &[&str],
    found: &mut Vec<Fault>,
) {
    if within(&member.table, &["lints", "workspace"]) == Some(&Value::Boolean(true)) {
        return;
    }

    if !member
        .name()
        .is_some_and(|name| unsafe_exceptions.contains(&name))
    {
        found.push(Fault::LintsNotInherited {
            manifest: member.path.clone(),
        });
        return;
    }

    let held =
        within(&workspace.root.table, &["workspace", "lints", "clippy"]).and_then(Value::as_table);

    for (lint, level) in held.into_iter().flatten() {
        if within(&member.table, &["lints", "clippy", lint]) != Some(level) {
            found.push(Fault::LintDropped {
                manifest: member.path.clone(),
                lint: lint.to_owned(),
            });
        }
    }
}

enum Pin<'a> {
    Version(&'a str),
    Elsewhere,
    Nothing,
}

fn pin_of(declared: &Value) -> Pin<'_> {
    if let Some(version) = declared.as_str() {
        return Pin::Version(version);
    }

    if let Some(version) = within_value(declared, "version").and_then(Value::as_str) {
        return Pin::Version(version);
    }

    let revision = within_value(declared, "git").and(within_value(declared, "rev"));

    if revision.or(within_value(declared, "path")).is_some() {
        Pin::Elsewhere
    } else {
        Pin::Nothing
    }
}

fn is_whole(version: &str) -> bool {
    let exact = version.strip_prefix('=').unwrap_or(version);
    let numbers = exact.split(['-', '+']).next().unwrap_or_default();
    let parts: Vec<&str> = numbers.split('.').collect();

    parts.len() == PARTS_OF_A_VERSION
        && parts
            .iter()
            .all(|part| !part.is_empty() && part.chars().all(|digit| digit.is_ascii_digit()))
}

fn within_value<'a>(value: &'a Value, key: &str) -> Option<&'a Value> {
    value.as_table()?.get(key)
}

fn within<'a>(table: &'a Table, keys: &[&str]) -> Option<&'a Value> {
    let (first, rest) = keys.split_first()?;

    rest.iter()
        .try_fold(table.get(*first)?, |value, key| within_value(value, key))
}
