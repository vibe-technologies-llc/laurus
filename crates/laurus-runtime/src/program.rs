use std::{
    collections::BTreeSet,
    env,
    ffi::OsString,
    fs::{self, File},
    io::{self, BufRead, BufReader, Read},
    path::{Path, PathBuf},
    process::{Command, ExitStatus, Stdio},
    thread,
};

use serde_json::Value;

use crate::processor::{BASELINE, Processors};

const STAMP_BEGINS: &[u8] = b"\x01laurus-engine ";
const STAMP_ENDS: u8 = 2;
const PROFILE_BEGINS: &[u8] = b"\x01laurus-built ";
const PROFILES_WITHOUT_RELEASES_OPTIMISATION: [&str; 2] = ["debug", "quick"];
const NEEDS_BEGINS: &[u8] = b"\x01laurus-needs ";
const LONGEST_VERSION: usize = 32;
const LONGEST_LIST_OF_FEATURES: usize = 1024;
const WHAT_A_VERSION_MAY_HOLD: &[u8] = b".+-_";
const WHAT_FEATURES_MAY_HOLD: &[u8] = b".+-_,";
const FLAGS_OF_THE_PERSON: [&str; 2] = ["RUSTFLAGS", "CARGO_ENCODED_RUSTFLAGS"];
const FLAGS_OF_A_BUILD: &str = "RUSTFLAGS";
const BYTES_READ_AT_ONCE: usize = 1 << 20;
const OURS: &str = env!("CARGO_PKG_VERSION");

pub(crate) const STAMP: &str = concat!(
    "\x01laurus-engine ",
    env!("CARGO_PKG_VERSION"),
    "\x02\x01laurus-built ",
    env!("PROFILE_IT_IS_BUILT_WITH"),
    "\x02\x01laurus-needs ",
    env!("FEATURES_IT_IS_BUILT_WITH"),
    "\x02"
);

const CARGO: &str = "cargo";
const CARGO_OF_THE_ENVIRONMENT: &str = "CARGO";
const MANIFEST_OF_A_PACKAGE: &str = "Cargo.toml";

const ELF: &[u8] = b"\x7fELF";
const BYTES_OF_THE_HEADER_LOOKED_AT: usize = 20;
const OF_64_BITS: u8 = 2;
const LITTLE_ENDIAN: u8 = 1;
const AN_EXECUTABLE: u16 = 2;
const A_SHARED_OBJECT: u16 = 3;
const X86_64: u16 = 62;
const AARCH64: u16 = 183;
const RISC_V: u16 = 243;

#[derive(Debug, thiserror::Error)]
pub enum NotShipped {
    #[error("the program {} could not be read", path.display())]
    Unreadable {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is no program this system can run", path.display())]
    NotAProgram {
        path: PathBuf,
        #[source]
        why: Unrunnable,
    },
    #[error("{} is built against laurus {found}, and this is laurus {}", path.display(), env!("CARGO_PKG_VERSION"))]
    AnotherEngine { path: PathBuf, found: Box<str> },
    #[error("there is no package to build at {}", path.display())]
    NoPackage { path: PathBuf },
    #[error("cargo could not be started to build {}", package.display())]
    BuildingNotStarted {
        package: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("what cargo said of building {} could not be read", package.display())]
    ReadingTheBuild {
        package: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("cargo could not build {}: {status}", package.display())]
    BuildFailed {
        package: PathBuf,
        status: ExitStatus,
    },
    #[error("building {} made no program", package.display())]
    BuildMadeNoProgram { package: PathBuf },
    #[error("building {} made {} programs, and a game is one", package.display(), programs.len())]
    BuildMadeSeveralPrograms {
        package: PathBuf,
        programs: Vec<PathBuf>,
    },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum Unrunnable {
    #[error("there is no file there")]
    NoFile,
    #[error("it may not be run, having no execute permission")]
    NotExecutable,
    #[error("it has no header of a program")]
    NoHeader,
    #[error("it is not a program of 64 bits with the low byte first")]
    OfAnotherShape,
    #[error("it is an object or a dump, not a program")]
    NotToBeRun,
    #[error("it is made for another processor, number {machine}")]
    ForAnotherProcessor { machine: u16 },
}

const fn processor_here() -> Option<u16> {
    if cfg!(target_arch = "x86_64") {
        Some(X86_64)
    } else if cfg!(target_arch = "aarch64") {
        Some(AARCH64)
    } else if cfg!(target_arch = "riscv64") {
        Some(RISC_V)
    } else {
        None
    }
}

pub(crate) fn unrunnable_by_its_header(header: &[u8]) -> Option<Unrunnable> {
    if header.len() < BYTES_OF_THE_HEADER_LOOKED_AT || !header.starts_with(ELF) {
        return Some(Unrunnable::NoHeader);
    }

    if header[4] != OF_64_BITS || header[5] != LITTLE_ENDIAN {
        return Some(Unrunnable::OfAnotherShape);
    }

    let kind = u16::from_le_bytes([header[16], header[17]]);
    let machine = u16::from_le_bytes([header[18], header[19]]);

    if kind != AN_EXECUTABLE && kind != A_SHARED_OBJECT {
        return Some(Unrunnable::NotToBeRun);
    }

    processor_here()
        .filter(|here| *here != machine)
        .map(|_| Unrunnable::ForAnotherProcessor { machine })
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Stamps {
    pub(crate) engines: Vec<String>,
    pub(crate) profiles: Vec<String>,
    pub(crate) features: Vec<String>,
}

impl Stamps {
    pub(crate) fn built_without_releases_optimisation(&self) -> Option<&str> {
        let is_lesser =
            |profile: &&String| PROFILES_WITHOUT_RELEASES_OPTIMISATION.contains(&profile.as_str());

        if !self.profiles.iter().all(|profile| is_lesser(&profile)) {
            return None;
        }

        self.profiles.first().map(String::as_str)
    }

    pub(crate) fn processors(&self) -> Option<Processors> {
        let said = !self.features.is_empty();
        let features = self
            .features
            .iter()
            .flat_map(|list| list.split(','))
            .filter(|name| !name.is_empty());

        said.then(|| Processors::needing(features.collect::<BTreeSet<_>>()))
    }
}

fn stamped_at<'a>(
    bytes: &'a [u8],
    begins: &[u8],
    (longest, may_hold): (usize, &[u8]),
    first: fn(&u8) -> bool,
) -> Option<&'a str> {
    let rest = bytes.strip_prefix(begins)?;
    let length = rest
        .iter()
        .take(longest + 1)
        .position(|byte| *byte == STAMP_ENDS)?;

    let said = &rest[..length];

    let is_one = said.first().is_some_and(first)
        && said
            .iter()
            .all(|byte| byte.is_ascii_alphanumeric() || may_hold.contains(byte));

    std::str::from_utf8(said).ok().filter(|_| is_one)
}

fn kept_once(found: &mut Vec<String>, said: Option<&str>) {
    if let Some(said) = said
        && !found.iter().any(|known| known == said)
    {
        found.push(said.to_owned());
    }
}

pub(crate) fn stamps_in(mut program: impl Read) -> io::Result<Stamps> {
    let longest = NEEDS_BEGINS.len() + LONGEST_LIST_OF_FEATURES + 1;
    let mut held: Vec<u8> = Vec::new();
    let mut found = Stamps::default();

    loop {
        let before = held.len();

        program
            .by_ref()
            .take(BYTES_READ_AT_ONCE as u64)
            .read_to_end(&mut held)?;

        let is_the_end = held.len() == before;
        let looked_to = if is_the_end {
            held.len()
        } else {
            held.len().saturating_sub(longest)
        };

        for at in 0..looked_to {
            if held[at] != STAMP_BEGINS[0] {
                continue;
            }

            let from = &held[at..];
            let version = (LONGEST_VERSION, WHAT_A_VERSION_MAY_HOLD);
            let list = (LONGEST_LIST_OF_FEATURES, WHAT_FEATURES_MAY_HOLD);

            let engine = stamped_at(from, STAMP_BEGINS, version, u8::is_ascii_digit);
            let profile = stamped_at(from, PROFILE_BEGINS, version, u8::is_ascii_lowercase);
            let features = stamped_at(from, NEEDS_BEGINS, list, u8::is_ascii_lowercase);

            kept_once(&mut found.engines, engine);
            kept_once(&mut found.profiles, profile);
            kept_once(&mut found.features, features);
        }

        if is_the_end {
            return Ok(found);
        }

        held.drain(..looked_to);
    }
}

pub(crate) fn stamped(program: &Path) -> Result<Stamps, NotShipped> {
    let reading = |source| NotShipped::Unreadable {
        path: program.to_owned(),
        source,
    };

    File::open(program).and_then(stamps_in).map_err(reading)
}

#[cfg(unix)]
fn may_be_run(metadata: &fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt as _;

    metadata.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn may_be_run(_: &fs::Metadata) -> bool {
    true
}

fn opened_as_a_program(program: &Path) -> Result<(Vec<u8>, File), NotShipped> {
    let reading = |source| NotShipped::Unreadable {
        path: program.to_owned(),
        source,
    };
    let refused = |why| NotShipped::NotAProgram {
        path: program.to_owned(),
        why,
    };

    let metadata = match fs::metadata(program) {
        Ok(metadata) if metadata.is_file() => metadata,
        Ok(_) => return Err(refused(Unrunnable::NoFile)),

        Err(error) if error.kind() == io::ErrorKind::NotFound => {
            return Err(refused(Unrunnable::NoFile));
        }

        Err(error) => return Err(reading(error)),
    };
    let mut file = File::open(program).map_err(reading)?;
    let mut header = Vec::new();

    file.by_ref()
        .take(BYTES_OF_THE_HEADER_LOOKED_AT as u64)
        .read_to_end(&mut header)
        .map_err(reading)?;

    if let Some(why) = unrunnable_by_its_header(&header) {
        return Err(refused(why));
    }

    if !may_be_run(&metadata) {
        return Err(refused(Unrunnable::NotExecutable));
    }

    Ok((header, file))
}

pub fn is_runnable(program: &Path) -> bool {
    opened_as_a_program(program).is_ok()
}

pub fn may_be_shipped(program: &Path) -> Result<(), NotShipped> {
    checked(program).map(drop)
}

pub(crate) fn checked(program: &Path) -> Result<Stamps, NotShipped> {
    let (header, file) = opened_as_a_program(program)?;

    let stamps =
        stamps_in(header.as_slice().chain(file)).map_err(|source| NotShipped::Unreadable {
            path: program.to_owned(),
            source,
        })?;

    match stamps.engines.first() {
        Some(found) if !stamps.engines.iter().any(|engine| engine == OURS) => {
            Err(NotShipped::AnotherEngine {
                path: program.to_owned(),
                found: found.as_str().into(),
            })
        }

        _ => Ok(stamps),
    }
}

fn cargo() -> OsString {
    env::var_os(CARGO_OF_THE_ENVIRONMENT).unwrap_or_else(|| CARGO.into())
}

fn program_said_by(message: &str, manifest: &Path) -> Option<PathBuf> {
    let message: Value = serde_json::from_str(message).ok()?;
    let is_ours = message["reason"] == "compiler-artifact"
        && message["manifest_path"]
            .as_str()
            .is_some_and(|said| fs::canonicalize(said).is_ok_and(|said| said == manifest))
        && message["target"]["kind"]
            .as_array()
            .is_some_and(|kinds| kinds.iter().any(|kind| kind == "bin"));

    message["executable"]
        .as_str()
        .filter(|_| is_ours)
        .map(PathBuf::from)
}

pub fn manifest_of_a_package(package: &Path) -> Result<PathBuf, NotShipped> {
    let manifest = package.join(MANIFEST_OF_A_PACKAGE);

    fs::canonicalize(&manifest).map_err(|_| NotShipped::NoPackage {
        path: manifest.clone(),
    })
}

fn flags_of_a_package(is_set: impl Fn(&str) -> bool) -> Option<String> {
    let may_be_said = cfg!(target_arch = "x86_64") && !FLAGS_OF_THE_PERSON.into_iter().any(is_set);

    may_be_said.then(|| format!("-C target-cpu={}", BASELINE.name()))
}

pub(crate) fn built(package: &Path, told: &mut dyn FnMut(&str)) -> Result<PathBuf, NotShipped> {
    let manifest = manifest_of_a_package(package)?;
    let reading = |source| NotShipped::ReadingTheBuild {
        package: package.to_owned(),
        source,
    };

    let mut command = Command::new(cargo());

    if let Some(flags) = flags_of_a_package(|name| env::var_os(name).is_some()) {
        command.env(FLAGS_OF_A_BUILD, flags);
    }

    let mut child = command
        .args(["build", "--release", "--color", "never"])
        .args(["--message-format", "json-render-diagnostics"])
        .arg("--manifest-path")
        .arg(&manifest)
        .current_dir(package)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|source| NotShipped::BuildingNotStarted {
            package: package.to_owned(),
            source,
        })?;

    let messages = child.stdout.take();
    let progress = child.stderr.take();

    let programs = thread::scope(|scope| {
        let programs = scope.spawn(|| {
            let mut programs = Vec::new();

            if let Some(messages) = messages {
                for line in BufReader::new(messages).split(b'\n') {
                    let line = line?;

                    programs.extend(program_said_by(&String::from_utf8_lossy(&line), &manifest));
                }
            }

            Ok::<_, io::Error>(programs)
        });

        if let Some(progress) = progress {
            for line in BufReader::new(progress).split(b'\n') {
                let Ok(line) = line else {
                    break;
                };

                told(&String::from_utf8_lossy(&line));
            }
        }

        programs
            .join()
            .unwrap_or_else(|panic| std::panic::resume_unwind(panic))
    });
    let status = child.wait().map_err(reading)?;

    if !status.success() {
        return Err(NotShipped::BuildFailed {
            package: package.to_owned(),
            status,
        });
    }

    let mut programs = programs.map_err(reading)?;

    match programs.len() {
        0 => Err(NotShipped::BuildMadeNoProgram {
            package: package.to_owned(),
        }),

        1 => Ok(programs.remove(0)),

        _ => Err(NotShipped::BuildMadeSeveralPrograms {
            package: package.to_owned(),
            programs,
        }),
    }
}

#[cfg(test)]
mod tests;
