mod gathering;

use std::{
    collections::BTreeSet,
    fs::{self, File, Metadata},
    io::{self, ErrorKind, Read as _, Write as _},
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
};

use laurus_asset::{files, links_of, write_through};
use laurus_runtime::Opened;
use parking_lot::Mutex;

use self::gathering::Gathering;
use super::name_of;
use crate::{
    dragging::Refused,
    files::{Found, Kind, relative},
};

const BYTES_AT_A_TIME: usize = 1 << 20;
const MOST_TURNS: u32 = 1000;

#[derive(Debug, thiserror::Error)]
pub enum NotTaken {
    #[error("it cannot be looked at")]
    Unseen {
        #[source]
        source: io::Error,
    },
    #[error("it is a folder, and only files are taken")]
    IsAFolder,
    #[error("it is a link to somewhere else, and only files themselves are taken")]
    IsALink,
    #[error("it is no file that can be read")]
    IsNoFile,
    #[error("it is no scene, model, sound, script, picture, video, font or sky")]
    OfNoKind,
    #[error("this field takes another kind of file")]
    OfAnotherKind,
    #[error("what was copied is no picture that can be read")]
    IsNoPictureCopied,
    #[error("it stands in no scene by itself, and is set in a field of a part")]
    IsSetInAField,
    #[error("it is a sky, which the whole scene has: let it go over the view to set it")]
    IsOfTheWholeScene,
    #[error("it is a scene outside the project, and the files it names would be left behind")]
    IsASceneOfAnotherPlace,
    #[error("its name is not text, so no scene can name it")]
    IsNotNamedInText,
    #[error("the scene is in no project, and it lies where no scene would look for it")]
    NoProjectToCopyItInto,
    #[error("an exported game takes no more files")]
    TheGameIsPacked,
    #[error("what it links to cannot be told")]
    Links {
        #[source]
        source: laurus_asset::Error,
    },
    #[error("{}, which it links to, is not there", link.display())]
    LinkIsNotThere {
        link: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{}, which it links to, is no file in its folder", link.display())]
    LinkLeadsAway { link: PathBuf },
    #[error("it could not be copied into the project")]
    Copying {
        #[source]
        source: laurus_asset::Error,
    },
    #[error("{MOST_TURNS} names like its own stand for something else in {}", folder.display())]
    NoNameIsLeft { folder: PathBuf },
    #[error("the thread that copies files could not be started")]
    NoThread {
        #[source]
        source: io::Error,
    },
}

#[derive(Clone, Debug)]
pub struct Roots {
    pub beside: PathBuf,
    pub project: Option<PathBuf>,
    pub sources: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Brought {
    pub found: Found,
    pub is_copied: bool,
    pub lacking: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Copying {
    pub file: String,
    pub copied: u64,
    pub of: u64,
}

#[derive(Clone)]
pub struct Hands {
    pub give_up: Arc<AtomicBool>,
    pub copying: Arc<Mutex<Option<Copying>>>,
}

pub struct Missing(Vec<PathBuf>);

#[derive(Clone)]
enum Held {
    At(PathBuf),
    Written(Vec<u8>),
}

struct Part {
    from: Held,
    to: PathBuf,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stands {
    Free,
    TheSame,
    Another,
}

impl NotTaken {
    pub const fn where_dropped(refused: &Refused) -> Option<Self> {
        match refused {
            Refused::OfNoKind => Some(Self::OfNoKind),
            Refused::TakesAnotherKind(_) => Some(Self::OfAnotherKind),
            Refused::IsSetInAField(_) => Some(Self::IsSetInAField),
            Refused::IsOfTheWholeScene => Some(Self::IsOfTheWholeScene),
            Refused::NoProject => Some(Self::NoProjectToCopyItInto),
            _ => None,
        }
    }
}

impl Copying {
    pub fn share(&self) -> f32 {
        self.copied as f32 / self.of.max(1) as f32
    }
}

impl Hands {
    fn are_wanted(&self) -> io::Result<()> {
        if self.give_up.load(Ordering::Relaxed) {
            return Err(ErrorKind::ConnectionAborted.into());
        }

        Ok(())
    }

    fn counts(&self, written: u64) {
        if let Some(copying) = &mut *self.copying.lock() {
            copying.copied += written;
        }
    }

    fn puts(&self, held: &Held, into: &mut File) -> io::Result<()> {
        match held {
            Held::At(from) => self.copy(from, into),

            Held::Written(bytes) => {
                self.are_wanted()?;
                into.write_all(bytes)?;
                self.counts(bytes.len() as u64);

                Ok(())
            }
        }
    }

    fn copy(&self, from: &Path, into: &mut File) -> io::Result<()> {
        let mut from = File::open(from)?;
        let mut bytes = vec![0; BYTES_AT_A_TIME];

        loop {
            self.are_wanted()?;

            let read = match from.read(&mut bytes) {
                Ok(0) => return Ok(()),
                Err(error) if error.kind() == ErrorKind::Interrupted => continue,
                read => read?,
            };

            into.write_all(&bytes[..read])?;
            self.counts(read as u64);
        }
    }

    fn are_alike(&self, one: &Path, other: &Path) -> io::Result<bool> {
        let mut one = File::open(one)?;
        let mut other = File::open(other)?;
        let mut left = one.metadata()?.len();

        if other.metadata()?.len() != left {
            return Ok(false);
        }

        let mut bytes = [vec![0; BYTES_AT_A_TIME], vec![0; BYTES_AT_A_TIME]];

        while left > 0 {
            self.are_wanted()?;

            let next = left.min(BYTES_AT_A_TIME as u64) as usize;
            let [ours, theirs] = &mut bytes;

            one.read_exact(&mut ours[..next])?;
            other.read_exact(&mut theirs[..next])?;

            if ours[..next] != theirs[..next] {
                return Ok(false);
            }

            left -= next as u64;
        }

        Ok(true)
    }

    fn holds(&self, held: &Held, file: &Path) -> io::Result<bool> {
        match held {
            Held::At(from) if file.is_file() => self.are_alike(from, file),

            Held::At(from) => Ok(fs::metadata(from)?.len() == files::bytes_of(file)?
                && fs::read(from)? == files::read(file)?),

            Held::Written(bytes) => {
                Ok(bytes.len() as u64 == files::bytes_of(file)? && *bytes == files::read(file)?)
            }
        }
    }

    fn are_the_same(&self, one: &Held, other: &Held) -> io::Result<bool> {
        match (one, other) {
            (Held::Written(one), Held::Written(other)) => Ok(one == other),
            (held, Held::At(file)) | (Held::At(file), held) => self.holds(held, file),
        }
    }

    fn what_stands_at(&self, part: &Part) -> Stands {
        match fs::symlink_metadata(&part.to) {
            Err(error) if error.kind() == ErrorKind::NotFound => Stands::Free,

            Ok(there) if there.is_file() && self.holds(&part.from, &part.to).unwrap_or(false) => {
                Stands::TheSame
            }

            _ => Stands::Another,
        }
    }
}

impl Roots {
    fn name_of(&self, file: &Path) -> Option<String> {
        [
            Some(&self.beside),
            self.project.as_ref(),
            Some(&self.sources),
        ]
        .into_iter()
        .flatten()
        .filter_map(|root| relative(&root.canonicalize().ok()?, file))
        .find(|name| self.finds(name, file))
    }

    fn found(&self, name: &str) -> Option<PathBuf> {
        [
            Some(&self.beside),
            self.project.as_ref(),
            Some(&self.sources),
        ]
        .into_iter()
        .flatten()
        .map(|root| root.join(name))
        .find(|path| files::is_file(path))
    }

    fn finds(&self, name: &str, file: &Path) -> bool {
        self.found(name)
            .and_then(|path| path.canonicalize().ok())
            .is_some_and(|path| path == file)
    }

    fn hides(&self, name: &str, project: &Path) -> bool {
        let beside = self.beside.join(name);
        let is_itself = || {
            let [one, other] = [&self.beside, project].map(|root| root.canonicalize().ok());

            one.is_some() && one == other
        };

        files::is_file(&beside) && !is_itself()
    }
}

pub fn kept(project: &Opened, pack: &Path, hands: &Hands) -> laurus_runtime::Result<String> {
    *hands.copying.lock() = Some(Copying {
        file: name_of(pack),
        copied: 0,
        of: files::bytes_of(pack).unwrap_or(0),
    });

    project.brings_in_a_pack_told(pack, &mut |bytes| {
        if let Some(copying) = &mut *hands.copying.lock() {
            copying.copied += bytes;
        }

        hands.are_wanted()
    })
}

const fn folder_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Scene => "scenes",
        Kind::Model => "models",
        Kind::Sound => "sounds",
        Kind::Script => "scripts",
        Kind::Picture => "pictures",
        Kind::Video => "videos",
        Kind::Font => "fonts",
        Kind::Sky => "skies",
        Kind::Table => "tables",
        Kind::Profile => "profiles",
        Kind::Material => "materials",
        Kind::Effect => "effects",
        Kind::Shader => "shaders",
        Kind::Values => "values",
        Kind::Story => "stories",
        Kind::Data => "data",
        Kind::Words => "words",
        Kind::Clip => "clips",
    }
}

fn is_a_file(about: &Metadata) -> Result<(), NotTaken> {
    let kind = about.file_type();

    if kind.is_symlink() {
        Err(NotTaken::IsALink)
    } else if kind.is_dir() {
        Err(NotTaken::IsAFolder)
    } else if kind.is_file() {
        Ok(())
    } else {
        Err(NotTaken::IsNoFile)
    }
}

fn linked_by(model: &Path) -> Result<BTreeSet<PathBuf>, NotTaken> {
    let folder = model.parent().unwrap_or(Path::new("/"));
    let links = links_of(model).map_err(|source| NotTaken::Links { source })?;
    let mut linked = BTreeSet::new();

    for link in links {
        let stands = link
            .canonicalize()
            .map_err(|source| NotTaken::LinkIsNotThere {
                link: link.clone(),
                source,
            })?;
        let within = link.strip_prefix(folder).ok();

        match within.filter(|_| stands.starts_with(folder) && stands.is_file()) {
            Some(within) => linked.insert(within.components().collect()),
            None => return Err(NotTaken::LinkLeadsAway { link }),
        };
    }

    linked.remove(Path::new(model.file_name().unwrap_or_default()));

    Ok(linked)
}

fn parts_of(
    file: &Path,
    linked: &BTreeSet<PathBuf>,
    folder: &Path,
    turn: u32,
) -> Result<Vec<Part>, NotTaken> {
    let text = |part: Option<&std::ffi::OsStr>| {
        part.and_then(|part| part.to_str())
            .map(str::to_owned)
            .ok_or(NotTaken::IsNotNamedInText)
    };
    let name = text(file.file_name())?;
    let stem = text(file.file_stem())?;

    let stem = match turn {
        1 => stem,
        _ => format!("{stem}-{turn}"),
    };

    if linked.is_empty() {
        let extension = text(file.extension())?;

        return Ok(vec![Part {
            from: Held::At(file.to_owned()),
            to: folder.join(format!("{stem}.{extension}")),
        }]);
    }

    let from = file.parent().unwrap_or(Path::new("/"));
    let into = folder.join(stem);
    let itself = Part {
        from: Held::At(file.to_owned()),
        to: into.join(name),
    };

    Ok(linked
        .iter()
        .map(|link| Part {
            from: Held::At(from.join(link)),
            to: into.join(link),
        })
        .chain([itself])
        .collect())
}

impl Missing {
    pub fn down_to(folder: &Path) -> Self {
        Self(
            folder
                .ancestors()
                .take_while(|above| {
                    fs::symlink_metadata(above)
                        .is_err_and(|error| error.kind() == ErrorKind::NotFound)
                })
                .map(Path::to_owned)
                .collect(),
        )
    }

    pub fn taken_away(&self) {
        for folder in &self.0 {
            fs::remove_dir(folder).ok();
        }
    }
}

fn taken_away(written: &[&Part], made: &[Missing]) {
    for part in written.iter().rev() {
        fs::remove_file(&part.to).ok();
    }

    made.iter().rev().for_each(Missing::taken_away);
}

fn copied(parts: &[Part], hands: &Hands) -> Result<(), NotTaken> {
    let missing: Vec<&Part> = parts
        .iter()
        .filter(|part| hands.what_stands_at(part) == Stands::Free)
        .collect();
    let bytes = missing
        .iter()
        .filter_map(|part| match &part.from {
            Held::At(from) => Some(fs::metadata(from).ok()?.len()),
            Held::Written(bytes) => Some(bytes.len() as u64),
        })
        .sum();

    *hands.copying.lock() = missing.last().map(|part| Copying {
        file: name_of(&part.to),
        copied: 0,
        of: bytes,
    });

    let mut made = Vec::new();

    for (turn, part) in missing.iter().enumerate() {
        made.extend(part.to.parent().map(Missing::down_to));

        let written = write_through(&part.to, |into| hands.puts(&part.from, into));

        if let Err(source) = written {
            taken_away(&missing[..=turn], &made);

            return Err(NotTaken::Copying { source });
        }
    }

    Ok(())
}

pub fn brought(
    file: &Path,
    roots: &Roots,
    into: Option<&str>,
    hands: &Hands,
) -> Result<Brought, NotTaken> {
    let unseen = |source| NotTaken::Unseen { source };

    is_a_file(&fs::symlink_metadata(file).map_err(unseen)?)?;

    let kind = Kind::of(file)
        .filter(|kind| *kind != Kind::Clip)
        .ok_or(NotTaken::OfNoKind)?;
    let file = &file.canonicalize().map_err(unseen)?;

    if let Some(file) = roots.name_of(file) {
        return Ok(Brought {
            found: Found { kind, file },
            is_copied: false,
            lacking: Vec::new(),
        });
    }

    if files::pack_around(&roots.beside).is_some() {
        return Err(NotTaken::TheGameIsPacked);
    }

    let project = roots
        .project
        .as_ref()
        .ok_or(NotTaken::NoProjectToCopyItInto)?;

    if kind == Kind::Scene {
        return Err(NotTaken::IsASceneOfAnotherPlace);
    }

    let folder = project.join(into.unwrap_or(folder_of(kind)));
    let mut gathering = Gathering::for_the_one(file, roots, project, hands);

    let name = gathering.takes(file, kind, &folder)?;
    let (parts, lacking) = gathering.gathered();

    copied(&parts, hands)?;

    Ok(Brought {
        found: Found { kind, file: name },
        is_copied: !parts.is_empty(),
        lacking,
    })
}

#[cfg(test)]
mod tests;
