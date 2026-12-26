use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
    fmt, fs,
    io::{self, ErrorKind},
    path::{Component, Path, PathBuf},
    process::Command,
    time::{Duration, SystemTime},
};

use serde_json::Value;

use crate::{Error, Result, source};

pub const DEFAULT_DAYS_UNTOUCHED: u64 = 3;

const GIT: &str = "git";
const TARGET: &str = "target";
const BUILD: &str = "build";
const INCREMENTAL: &str = "incremental";
const TMP: &str = "tmp";
const FINGERPRINT: &str = "fingerprint";
const OUT: &str = "out";
const WORKTREE_FIELD: &str = "worktree ";
const FINGERPRINT_SUFFIX: &str = ".json";
const DEP_INFO_EXTENSION: &str = "d";
const ARTIFACT_EXTENSIONS: [&str; 6] = ["rlib", "so", "dylib", "a", "dll", "exe"];
const FIELDS_OF_A_FINGERPRINT_THAT_TELL_UNITS_APART: [&str; 5] =
    ["features", "profile", "rustflags", "compile_kind", "target"];
const SECONDS_IN_A_DAY: u64 = 24 * 60 * 60;
const BYTES_IN_A_KIB: u64 = 1024;
const UNITS_OF_SIZE: [&str; 5] = ["B", "KiB", "MiB", "GiB", "TiB"];

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Bytes(pub u64);

impl fmt::Display for Bytes {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut size = self.0 as f64;
        let mut unit = 0;

        while size >= BYTES_IN_A_KIB as f64 && unit + 1 < UNITS_OF_SIZE.len() {
            size /= BYTES_IN_A_KIB as f64;
            unit += 1;
        }

        if unit == 0 {
            write!(formatter, "{} {}", self.0, UNITS_OF_SIZE[unit])
        } else {
            write!(formatter, "{size:.1} {}", UNITS_OF_SIZE[unit])
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    SupersededUnit,
    UntouchedIncremental,
    UntouchedScratch,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Stale {
    pub path: PathBuf,
    pub bytes: Bytes,
    pub kind: Kind,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Survey {
    pub target: PathBuf,
    pub bytes: Bytes,
    pub stale: Vec<Stale>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Absent,
    Linked,
    Folder(Survey),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Removed {
    pub items: usize,
    pub bytes: Bytes,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Kinship {
    pub profile_folder: PathBuf,
    pub package: String,
    pub unit: String,
    pub first_source: String,
    pub built: bool,
    pub told_apart_by: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Unit {
    pub path: PathBuf,
    pub kinship: Kinship,
    pub touched: SystemTime,
    pub bytes: Bytes,
    pub linked: bool,
}

#[derive(Clone, Copy, Debug)]
struct Tally {
    bytes: u64,
    touched: SystemTime,
    linked: bool,
}

impl Survey {
    pub fn stale_bytes(&self) -> Bytes {
        Bytes(self.stale.iter().map(|stale| stale.bytes.0).sum())
    }

    pub fn count_of(&self, kind: Kind) -> usize {
        self.stale.iter().filter(|stale| stale.kind == kind).count()
    }

    pub fn describe(&self) -> String {
        format!(
            "{}, stale {} ({} superseded units, {} untouched incremental folders, {} untouched scratch folders)",
            self.bytes,
            self.stale_bytes(),
            self.count_of(Kind::SupersededUnit),
            self.count_of(Kind::UntouchedIncremental),
            self.count_of(Kind::UntouchedScratch),
        )
    }
}

pub fn days(days: u64) -> Duration {
    Duration::from_secs(days * SECONDS_IN_A_DAY)
}

pub fn worktrees(root: &Path) -> Result<Vec<PathBuf>> {
    let command = "git worktree list";
    let answer = Command::new(GIT)
        .current_dir(root)
        .args(["worktree", "list", "--porcelain", "-z"])
        .output()
        .map_err(|source| Error::Spawn {
            program: GIT,
            source,
        })?;

    if !answer.status.success() {
        return Err(Error::Git {
            command,
            code: answer.status.code(),
        });
    }

    Ok(worktree_paths(&answer.stdout))
}

pub fn worktree_paths(listing: &[u8]) -> Vec<PathBuf> {
    listing
        .split(|byte| *byte == 0)
        .filter_map(|field| {
            String::from_utf8_lossy(field)
                .strip_prefix(WORKTREE_FIELD)
                .map(PathBuf::from)
        })
        .collect()
}

pub fn survey(worktree: &Path, now: SystemTime, untouched_for: Duration) -> Result<Target> {
    let target = worktree.join(TARGET);

    let kind = match fs::symlink_metadata(&target) {
        Ok(metadata) => metadata.file_type(),
        Err(source) if source.kind() == ErrorKind::NotFound => return Ok(Target::Absent),

        Err(source) => {
            return Err(Error::Read {
                path: target,
                source,
            });
        }
    };

    if kind.is_symlink() {
        return Ok(Target::Linked);
    }

    if !kind.is_dir() {
        return Ok(Target::Absent);
    }

    let mut walk = Walk::default();

    let whole = walk.measured(&target, &mut Folder::Worktree)?;
    let mut stale = superseded(walk.units, now, untouched_for);

    stale.extend(walk.incremental.into_iter().filter_map(|(path, tally)| {
        (!tally.linked && is_untouched(tally.touched, now, untouched_for)).then_some(Stale {
            path,
            bytes: Bytes(tally.bytes),
            kind: Kind::UntouchedIncremental,
        })
    }));
    stale.extend(walk.scratch.into_iter().filter_map(|(path, tally)| {
        (!tally.linked && is_untouched(tally.touched, now, untouched_for)).then_some(Stale {
            path,
            bytes: Bytes(tally.bytes),
            kind: Kind::UntouchedScratch,
        })
    }));
    stale.sort_by(|first, second| first.path.cmp(&second.path));

    Ok(Target::Folder(Survey {
        target,
        bytes: Bytes(whole.bytes),
        stale,
    }))
}

pub fn superseded(units: Vec<Unit>, now: SystemTime, untouched_for: Duration) -> Vec<Stale> {
    let mut families: BTreeMap<Kinship, Vec<Unit>> = BTreeMap::new();

    for unit in units {
        families.entry(unit.kinship.clone()).or_default().push(unit);
    }

    let mut found = Vec::new();

    for mut family in families.into_values() {
        family.sort_by(|a, b| {
            Reverse(a.touched)
                .cmp(&Reverse(b.touched))
                .then_with(|| a.path.cmp(&b.path))
        });

        found.extend(
            family
                .into_iter()
                .skip(1)
                .filter(|unit| !unit.linked && is_untouched(unit.touched, now, untouched_for))
                .map(|unit| Stale {
                    path: unit.path,
                    bytes: unit.bytes,
                    kind: Kind::SupersededUnit,
                }),
        );
    }

    found
}

pub fn remove(survey: &Survey) -> Result<Removed> {
    let mut removed = Removed::default();

    for stale in &survey.stale {
        let inside = stale.path.strip_prefix(&survey.target).is_ok_and(|within| {
            within.components().count() > 0
                && within
                    .components()
                    .all(|part| matches!(part, Component::Normal(_)))
        });

        if survey.target.file_name().is_none_or(|name| name != TARGET) || !inside {
            return Err(Error::OutsideATarget {
                path: stale.path.clone(),
            });
        }

        let kind = match fs::symlink_metadata(&stale.path) {
            Ok(metadata) => metadata.file_type(),
            Err(source) if source.kind() == ErrorKind::NotFound => continue,

            Err(source) => {
                return Err(Error::Remove {
                    path: stale.path.clone(),
                    source,
                });
            }
        };

        let gone = if kind.is_dir() {
            fs::remove_dir_all(&stale.path)
        } else {
            fs::remove_file(&stale.path)
        };

        match gone {
            Ok(()) => {}
            Err(source) if source.kind() == ErrorKind::NotFound => continue,

            Err(source) => {
                return Err(Error::Remove {
                    path: stale.path.clone(),
                    source,
                });
            }
        }

        if let Some(parent) = stale.path.parent()
            && parent != survey.target
        {
            fs::remove_dir(parent).ok();
        }

        removed.items += 1;
        removed.bytes = Bytes(removed.bytes.0 + stale.bytes.0);
    }

    Ok(removed)
}

fn is_untouched(touched: SystemTime, now: SystemTime, untouched_for: Duration) -> bool {
    now.duration_since(touched)
        .is_ok_and(|idle| idle >= untouched_for)
}

fn is_a_real_folder(path: &Path) -> bool {
    fs::symlink_metadata(path).is_ok_and(|metadata| metadata.file_type().is_dir())
}

#[derive(Default)]
struct Walk {
    seen: BTreeSet<(u64, u64)>,
    units: Vec<Unit>,
    incremental: Vec<(PathBuf, Tally)>,
    scratch: Vec<(PathBuf, Tally)>,
}

#[derive(Default)]
struct Files {
    records: Vec<PathBuf>,
    out: Vec<PathBuf>,
}

enum Folder<'a> {
    Worktree,
    Target,
    Triple,
    Profile,
    Incremental,
    Crate,
    Tmp,
    Scratch,
    Builds,
    Package,
    Unit(Files),
    Fingerprint(&'a mut Vec<PathBuf>),
    Out(&'a mut Vec<PathBuf>),
    Other,
}

impl Folder<'_> {
    fn child(&mut self, path: &Path) -> Folder<'_> {
        let name = path.file_name().and_then(|name| name.to_str());

        match self {
            Self::Worktree => Folder::Target,
            Self::Target if name == Some(TMP) => Folder::Tmp,

            Self::Target
                if is_a_real_folder(&path.join(BUILD))
                    || is_a_real_folder(&path.join(INCREMENTAL)) =>
            {
                Folder::Profile
            }

            Self::Target => Folder::Triple,
            Self::Tmp => Folder::Scratch,
            Self::Triple => Folder::Profile,
            Self::Profile if name == Some(INCREMENTAL) => Folder::Incremental,
            Self::Profile if name == Some(BUILD) => Folder::Builds,
            Self::Incremental => Folder::Crate,
            Self::Builds => Folder::Package,
            Self::Package => Folder::Unit(Files::default()),

            Self::Unit(files) => match name {
                Some(FINGERPRINT) => Folder::Fingerprint(&mut files.records),
                Some(OUT) => Folder::Out(&mut files.out),
                _ => Folder::Other,
            },
            _ => Folder::Other,
        }
    }

    fn file(&mut self, path: &Path) {
        match self {
            Self::Fingerprint(records) if path.to_string_lossy().ends_with(FINGERPRINT_SUFFIX) => {
                records.push(path.to_path_buf())
            }

            Self::Out(out) => out.push(path.to_path_buf()),
            _ => {}
        }
    }
}

fn kinship_of(folder: &Path, files: Files) -> Result<Option<Kinship>> {
    let Some((unit, told_apart_by)) = fingerprint_of(files.records)? else {
        return Ok(None);
    };
    let Some(first_source) = first_source_of(&files.out)? else {
        return Ok(None);
    };
    let Some(package) = folder.parent() else {
        return Ok(None);
    };
    let Some(profile_folder) = package.parent().and_then(Path::parent) else {
        return Ok(None);
    };

    Ok(Some(Kinship {
        profile_folder: profile_folder.to_path_buf(),
        package: package
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned(),
        unit,
        first_source,
        built: holds_an_artifact(&files.out),
        told_apart_by,
    }))
}

fn fingerprint_of(mut records: Vec<PathBuf>) -> Result<Option<(String, String)>> {
    let (Some(record), None) = (records.pop(), records.pop()) else {
        return Ok(None);
    };

    let Some(unit) = record
        .file_name()
        .and_then(|name| name.to_str())
        .and_then(|name| name.strip_suffix(FINGERPRINT_SUFFIX))
    else {
        return Ok(None);
    };

    let Ok(Value::Object(fields)) = serde_json::from_str(&source::read(&record)?) else {
        return Ok(None);
    };

    let told_apart_by = FIELDS_OF_A_FINGERPRINT_THAT_TELL_UNITS_APART
        .iter()
        .map(|field| format!("{field}={}", fields.get(*field).unwrap_or(&Value::Null)))
        .collect::<Vec<_>>()
        .join(" ");

    Ok(Some((unit.to_owned(), told_apart_by)))
}

fn first_source_of(out: &[PathBuf]) -> Result<Option<String>> {
    let Some(file) = out
        .iter()
        .filter(|file| {
            file.extension()
                .is_some_and(|extension| extension == DEP_INFO_EXTENSION)
        })
        .min()
    else {
        return Ok(None);
    };
    let text = source::read(file)?;

    Ok(text
        .lines()
        .next()
        .and_then(|line| line.split_once(": "))
        .and_then(|(_, sources)| sources.split_whitespace().next())
        .map(str::to_owned))
}

fn holds_an_artifact(out: &[PathBuf]) -> bool {
    out.iter().any(|file| {
        file.extension()
            .is_none_or(|extension| ARTIFACT_EXTENSIONS.iter().any(|known| extension == *known))
    })
}

impl Walk {
    fn measured(&mut self, path: &Path, parent: &mut Folder<'_>) -> Result<Tally> {
        let read_error = |source: io::Error| Error::Read {
            path: path.to_path_buf(),
            source,
        };

        let metadata = match fs::symlink_metadata(path) {
            Ok(metadata) => metadata,

            Err(source) if source.kind() == ErrorKind::NotFound => {
                return Ok(Tally {
                    bytes: 0,
                    touched: SystemTime::UNIX_EPOCH,
                    linked: false,
                });
            }

            Err(source) => return Err(read_error(source)),
        };

        let touched = metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
        let kind = metadata.file_type();

        if kind.is_symlink() {
            return Ok(Tally {
                bytes: 0,
                touched: SystemTime::UNIX_EPOCH,
                linked: false,
            });
        }

        if kind.is_file() {
            parent.file(path);

            let (links, identity) = links_of(&metadata);
            let counted = identity.is_none_or(|identity| links < 2 || self.seen.insert(identity));

            return Ok(Tally {
                bytes: if counted { metadata.len() } else { 0 },
                touched,
                linked: links > 1,
            });
        }

        let mut tally = Tally {
            bytes: 0,
            touched,
            linked: false,
        };

        let entries = match fs::read_dir(path) {
            Ok(entries) => entries,
            Err(source) if source.kind() == ErrorKind::NotFound => return Ok(tally),
            Err(source) => return Err(read_error(source)),
        };

        let mut folder = parent.child(path);

        for entry in entries {
            let inner = self.measured(&entry.map_err(read_error)?.path(), &mut folder)?;

            tally.bytes += inner.bytes;
            tally.touched = tally.touched.max(inner.touched);
            tally.linked |= inner.linked;
        }

        match folder {
            Folder::Crate => self.incremental.push((path.to_owned(), tally)),
            Folder::Scratch => self.scratch.push((path.to_owned(), tally)),

            Folder::Unit(files) => {
                if let Some(kinship) = kinship_of(path, files)? {
                    self.units.push(Unit {
                        path: path.to_owned(),
                        kinship,
                        touched: tally.touched,
                        bytes: Bytes(tally.bytes),
                        linked: tally.linked,
                    });
                }
            }

            _ => {}
        }

        Ok(tally)
    }
}

#[cfg(unix)]
fn links_of(metadata: &fs::Metadata) -> (u64, Option<(u64, u64)>) {
    use std::os::unix::fs::MetadataExt;

    (metadata.nlink(), Some((metadata.dev(), metadata.ino())))
}

#[cfg(not(unix))]
fn links_of(_: &fs::Metadata) -> (u64, Option<(u64, u64)>) {
    (1, None)
}
