use std::{
    collections::{BTreeMap, BTreeSet},
    fs::File,
    io::Read as _,
    path::{Component, Path, PathBuf},
};

use laurus_runtime::{MOST_BYTES_OF_A_MATERIAL, Opened, is_shipped_with_laurus};
use laurus_scene::{MOST_MADE_AFTER, MaterialFile};

use super::{
    Hands, Held, MOST_TURNS, NotTaken, Part, Roots, Stands, folder_of, linked_by, parts_of,
};
use crate::files::{Kind, relative};

const MOST_FOLDERS_UP_WITHOUT_A_PROJECT: usize = 4;
const CODE: &str = "slang";

pub(super) struct Gathering<'a> {
    roots: &'a Roots,
    project: &'a Path,
    hands: &'a Hands,
    around: Option<PathBuf>,
    highest: PathBuf,
    parts: Vec<Part>,
    taken: BTreeMap<PathBuf, Option<String>>,
    lacking: BTreeSet<String>,
}

fn stays_beneath(name: &str) -> bool {
    Path::new(name)
        .components()
        .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

fn is_code(name: &str) -> bool {
    Path::new(name)
        .extension()
        .is_some_and(|extension| extension.eq_ignore_ascii_case(CODE))
}

fn said_in(file: &Path) -> Option<MaterialFile> {
    let mut text = String::new();

    File::open(file)
        .ok()?
        .take(MOST_BYTES_OF_A_MATERIAL + 1)
        .read_to_string(&mut text)
        .ok()?;

    (text.len() as u64 <= MOST_BYTES_OF_A_MATERIAL)
        .then(|| MaterialFile::read(&text).ok())
        .flatten()
}

impl<'a> Gathering<'a> {
    pub(super) fn for_the_one(
        file: &Path,
        roots: &'a Roots,
        project: &'a Path,
        hands: &'a Hands,
    ) -> Self {
        let around = (Kind::of(file) == Some(Kind::Material))
            .then(|| Opened::around(file))
            .flatten()
            .and_then(|opened| opened.folder.canonicalize().ok());
        let highest = around
            .as_deref()
            .or_else(|| {
                file.ancestors()
                    .skip(1)
                    .take(MOST_FOLDERS_UP_WITHOUT_A_PROJECT + 1)
                    .last()
            })
            .unwrap_or(Path::new("/"))
            .to_owned();

        Self {
            roots,
            project,
            hands,
            around,
            highest,
            parts: Vec::new(),
            taken: BTreeMap::new(),
            lacking: BTreeSet::new(),
        }
    }

    pub(super) fn gathered(self) -> (Vec<Part>, Vec<String>) {
        (self.parts, self.lacking.into_iter().collect())
    }

    pub(super) fn takes(
        &mut self,
        file: &Path,
        kind: Kind,
        folder: &Path,
    ) -> Result<String, NotTaken> {
        self.taken.insert(file.to_owned(), None);

        let held = match kind {
            Kind::Material => self.says_anew(file, 0)?,
            _ => Held::At(file.to_owned()),
        };

        self.places(file, kind, held, folder)
    }

    fn places(
        &mut self,
        file: &Path,
        kind: Kind,
        held: Held,
        folder: &Path,
    ) -> Result<String, NotTaken> {
        let linked = match kind {
            Kind::Model => linked_by(file)?,
            _ => BTreeSet::new(),
        };

        for turn in 1..=MOST_TURNS {
            self.wanted()?;

            let mut parts = parts_of(file, &linked, folder, turn)?;

            let itself = parts.last_mut().ok_or(NotTaken::IsNotNamedInText)?;

            itself.from = held.clone();

            let name = relative(self.project, &itself.to).ok_or(NotTaken::IsNotNamedInText)?;
            let stand: Vec<Stands> = parts.iter().map(|part| self.stands_at(part)).collect();

            if stand.contains(&Stands::Another) || self.roots.hides(&name, self.project) {
                continue;
            }

            let free = parts
                .into_iter()
                .zip(stand)
                .filter(|(_, stands)| *stands == Stands::Free);

            self.parts.extend(free.map(|(part, _)| part));
            self.taken.insert(file.to_owned(), Some(name.clone()));

            return Ok(name);
        }

        Err(NotTaken::NoNameIsLeft {
            folder: folder.to_owned(),
        })
    }

    fn stands_at(&self, part: &Part) -> Stands {
        match self.parts.iter().find(|planned| planned.to == part.to) {
            None => self.hands.what_stands_at(part),

            Some(planned)
                if self
                    .hands
                    .are_the_same(&planned.from, &part.from)
                    .unwrap_or(false) =>
            {
                Stands::TheSame
            }

            Some(_) => Stands::Another,
        }
    }

    fn wanted(&self) -> Result<(), NotTaken> {
        self.hands
            .are_wanted()
            .map_err(|source| NotTaken::Unseen { source })
    }

    fn says_anew(&mut self, file: &Path, depth: usize) -> Result<Held, NotTaken> {
        let as_it_is = Held::At(file.to_owned());
        let Some(says) = said_in(file) else {
            return Ok(as_it_is);
        };

        let folder = file.parent().unwrap_or(Path::new("/"));
        let after = says.says().after.as_str();
        let mut called = BTreeMap::new();

        for written in says.files().collect::<BTreeSet<_>>() {
            if written == after && depth == MOST_MADE_AFTER {
                self.lacking.insert(written);
            } else if let Some(here) = self.called_here(&written, folder, depth)? {
                called.insert(written, here);
            }
        }

        Ok(says
            .renamed(|file| called.get(file).cloned())
            .map_or(as_it_is, |anew| Held::Written(anew.written().into_bytes())))
    }

    fn sought(&self, name: &str, folder: &Path) -> Option<PathBuf> {
        if !stays_beneath(name) {
            return None;
        }

        let above = folder
            .ancestors()
            .take_while(|above| above.starts_with(&self.highest));

        self.around
            .as_deref()
            .into_iter()
            .chain(above)
            .find_map(|from| {
                let found = from.join(name).canonicalize().ok()?;

                (found.starts_with(from) && found.is_file()).then_some(found)
            })
    }

    fn lacks_unless_found_here(&mut self, name: &str) {
        if !stays_beneath(name) || self.roots.found(name).is_none() {
            self.lacking.insert(name.to_owned());
        }
    }

    fn called_here(
        &mut self,
        written: &str,
        folder: &Path,
        depth: usize,
    ) -> Result<Option<String>, NotTaken> {
        self.wanted()?;

        if is_shipped_with_laurus(written) {
            return Ok(None);
        }

        let found = self.sought(written, folder).filter(|_| !is_code(written));
        let Some(file) = found else {
            self.lacks_unless_found_here(written);

            return Ok(None);
        };

        let anew = |name: String| (name != written).then_some(name);

        if let Some(taken) = self.taken.get(&file) {
            return Ok(taken.clone().and_then(anew));
        }

        if let Some(name) = self.roots.name_of(&file) {
            return Ok(anew(name));
        }

        let kind = Kind::of(&file).filter(|kind| !matches!(kind, Kind::Scene | Kind::Clip));
        let Some(kind) = kind else {
            self.lacks_unless_found_here(written);

            return Ok(None);
        };

        self.taken.insert(file.clone(), None);

        let held = match kind {
            Kind::Material => self.says_anew(&file, depth + 1)?,
            _ => Held::At(file.clone()),
        };
        let is_here_already = self
            .roots
            .found(written)
            .is_some_and(|here| self.hands.holds(&held, &here).unwrap_or(false));

        if is_here_already {
            self.taken.insert(file, Some(written.to_owned()));

            return Ok(None);
        }

        let into = self.project.join(folder_of(kind));

        Ok(anew(self.places(&file, kind, held, &into)?))
    }
}
