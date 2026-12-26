use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::{self, BufRead, Write as _},
    mem,
    path::{self, Path, PathBuf},
};

use laurus_asset::{Library, Pack, Packing, files, write_through};
use laurus_scene::{Alters, Item, Manifest, Project, altered_by, is_a_pack_name};

use crate::{
    error::{Error, Result},
    export::{cooked_for_a_pack, words_of},
    gathered::Gathered,
    project::Opened,
    stage::Folders,
};

pub const PACKS: &str = "packs";
pub const MANIFEST: &str = "pack.toml";

const MOST_BYTES_OF_A_MANIFEST: u64 = 1 << 22;
const BYTES_COPIED_AT_ONCE: usize = 1 << 20;

#[derive(Clone, Debug, PartialEq)]
pub struct MadeAPack {
    pub path: PathBuf,
    pub manifest: Manifest,
    pub bytes: u64,
    pub missing: BTreeSet<String>,
}

pub fn is_a_pack(path: &Path) -> bool {
    path.extension()
        .is_some_and(|extension| extension == files::PACKED)
}

pub fn name_of_a_pack(path: &Path) -> Option<&str> {
    let name = path.file_stem()?.to_str()?;

    (is_a_pack(path) && is_a_pack_name(name)).then_some(name)
}

pub fn packs_in(folder: &Path) -> Vec<PathBuf> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };

    let mut found: Vec<PathBuf> = entries
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| name_of_a_pack(path).is_some() && path.is_file())
        .collect();

    found.sort();
    found
}

pub fn manifest_of(pack: &Path) -> Result<Manifest> {
    let path = pack.join(MANIFEST);
    let reading = |source| Error::ReadingAManifest {
        path: path.clone(),
        source,
    };

    let bytes = files::bytes_of(&path).map_err(reading)?;

    if bytes > MOST_BYTES_OF_A_MANIFEST {
        return Err(reading(io::ErrorKind::FileTooLarge.into()));
    }

    let text = files::read_to_string(&path).map_err(reading)?;

    Manifest::read(&text).map_err(|source| Error::Manifest {
        path: path.clone(),
        source,
    })
}

fn manifest_beside(folder: &Path, name: Option<&str>) -> Result<Manifest> {
    let mut manifest = if files::is_file(&folder.join(MANIFEST)) {
        manifest_of(folder)?
    } else {
        Manifest::default()
    };

    if let Some(name) = name {
        name.clone_into(&mut manifest.name);
    }

    if manifest.values.is_none() && Opened::is_at(folder) {
        manifest.values = Opened::at(folder)?.project.values;
    }

    if manifest.name.trim().is_empty() {
        manifest.name = folder
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default();
    }

    Ok(manifest)
}

pub(crate) fn manifests_beside_what_they_say(
    opened: &Opened,
    gathered: &Gathered,
) -> BTreeMap<String, Result<Manifest>> {
    let mut found = BTreeMap::new();

    for (name, path) in &gathered.plain {
        let Some(under) = name
            .strip_suffix(MANIFEST)
            .and_then(|under| under.strip_suffix('/'))
        else {
            continue;
        };

        if files::pack_around(path).is_some() {
            continue;
        }

        let manifest = manifest_of(&opened.folder.join(under));
        let is_another_kind = matches!(
            &manifest,
            Err(Error::Manifest {
                source: laurus_scene::Error::NotOfItsKind { .. },
                ..
            })
        );

        if !is_another_kind {
            found.insert(under.to_owned(), manifest);
        }
    }

    found
}

fn said_nearest(beside: &BTreeMap<String, Manifest>, file: &str) -> Option<Item> {
    let (under, within) = file
        .rmatch_indices('/')
        .map(|(at, _)| (&file[..at], &file[at + 1..]))
        .find(|(under, _)| beside.contains_key(*under))?;
    let manifest = &beside[under];

    let mut item = manifest
        .files
        .get(within)
        .cloned()
        .unwrap_or_else(|| Item::of(file));

    item.credit = manifest.credit_of(within);
    item.credit.text = item.credit.text.map(|text| format!("{under}/{text}"));

    Some(item)
}

fn listed_as_packed<'a>(
    mut manifest: Manifest,
    beside: &BTreeMap<String, Manifest>,
    packed: impl Iterator<Item = &'a str>,
) -> Result<Manifest> {
    let mut said = mem::take(&mut manifest.files);

    for file in packed {
        let item = said
            .remove(file)
            .or_else(|| said_nearest(beside, file))
            .unwrap_or_else(|| Item::of(file));

        manifest.files.insert(file.to_owned(), item);
    }

    let named = manifest
        .picture
        .iter()
        .chain(&manifest.values)
        .map(String::as_str)
        .chain(manifest.licence_texts());

    for file in named {
        if !manifest.files.contains_key(file) {
            return Err(Error::NotInThePack {
                file: file.to_owned(),
            });
        }
    }

    Ok(manifest)
}

fn reads_every_change(gathered: &Gathered) -> Result<()> {
    let changes = gathered
        .plain
        .iter()
        .filter(|(name, _)| altered_by(name).is_some());

    for (_, path) in changes {
        let text =
            files::read_to_string(path).map_err(|source| Error::ReadingTheChangesOfAMod {
                path: path.clone(),
                source,
            })?;

        Alters::read(&text).map_err(|source| Error::ChangesOfAMod {
            path: path.clone(),
            source,
        })?;
    }

    Ok(())
}

pub fn pack_made(
    folder: &Path,
    name: Option<&str>,
    into: Option<&Path>,
    folders: &Folders,
) -> Result<MadeAPack> {
    let absolute = |path: &Path| {
        path::absolute(path).map_err(|source| Error::ReadingAFolder {
            path: path.to_owned(),
            source,
        })
    };
    let folder = &absolute(folder)?;

    let manifest = manifest_beside(folder, name)?;
    let named = words_of(&manifest.name);

    if named.is_empty() {
        return Err(Error::NoNameForAPack {
            folder: folder.clone(),
        });
    }

    let into = match into {
        Some(into) => absolute(into)?,
        None => folders.packs.join(format!("{named}.{}", files::PACKED)),
    };

    let opened = Opened {
        folder: folder.clone(),
        project: Project::default(),
    };
    let mut gathered = Gathered::of(&opened, &folders.sources, Some(&into))?;

    let missing = mem::take(&mut gathered.missing);

    let beside = manifests_beside_what_they_say(&opened, &gathered)
        .into_iter()
        .map(|(under, manifest)| Ok((under, manifest?)))
        .collect::<Result<BTreeMap<_, _>>>()?;

    gathered.plain.remove(MANIFEST);

    if manifest.modifies.is_some() {
        reads_every_change(&gathered)?;
    }

    for under in beside.keys() {
        gathered.plain.remove(&format!("{under}/{MANIFEST}"));
    }

    let cooked = cooked_for_a_pack(gathered, &Library::in_folder(&folders.library))?;
    let manifest = listed_as_packed(
        manifest,
        &beside,
        cooked
            .packed
            .keys()
            .map(String::as_str)
            .filter(|file| !is_cooked(file)),
    )?;
    let written = manifest.written();
    let mut made: Vec<(&str, &[u8])> = cooked
        .made
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();

    made.push((MANIFEST, written.as_bytes()));

    let packed: Vec<Packing> = cooked
        .packed
        .into_iter()
        .map(|(name, from)| Packing { name, from })
        .collect();

    let bytes =
        Pack::written_with(&into, &packed, &made).map_err(|source| Error::Asset { source })?;

    Ok(MadeAPack {
        path: into,
        manifest,
        bytes,
        missing,
    })
}

pub fn is_cooked(file: &str) -> bool {
    file.split('/').next() == Some(laurus_asset::COOKED)
}

fn not_read(path: &Path) -> impl Fn(io::Error) -> Error + use<> {
    let path = path.to_owned();

    move |source| Error::Asset {
        source: laurus_asset::Error::Reading {
            path: path.clone(),
            source,
        },
    }
}

fn copied(from: &Path, into: &Path, told: &mut dyn FnMut(u64) -> io::Result<()>) -> Result<()> {
    let source = fs::File::open(from).map_err(not_read(from))?;
    let mut source = io::BufReader::with_capacity(BYTES_COPIED_AT_ONCE, source);

    write_through(into, |file| {
        loop {
            let bytes = source.fill_buf()?;
            let length = bytes.len();

            if length == 0 {
                return Ok(());
            }

            file.write_all(bytes)?;
            source.consume(length);
            told(length as u64)?;
        }
    })
    .map_err(|source| Error::Asset { source })
}

fn linked(from: &Path, into: &Path) -> bool {
    let is_a_file_itself = fs::symlink_metadata(from).is_ok_and(|about| about.is_file());

    is_a_file_itself
        && into
            .parent()
            .is_some_and(|folder| fs::create_dir_all(folder).is_ok())
        && fs::hard_link(from, into).is_ok()
}

fn are_the_same(
    one: &Path,
    other: &Path,
    told: &mut dyn FnMut(u64) -> io::Result<()>,
) -> io::Result<bool> {
    let opened = |path: &Path| {
        let file = fs::File::open(path)?;
        let bytes = file.metadata()?.len();

        Ok::<_, io::Error>((
            bytes,
            io::BufReader::with_capacity(BYTES_COPIED_AT_ONCE, file),
        ))
    };
    let (bytes, mut one) = opened(one)?;
    let (others, mut other) = opened(other)?;

    if bytes != others {
        return Ok(false);
    }

    loop {
        let (these, those) = (one.fill_buf()?, other.fill_buf()?);

        let length = these.len().min(those.len());

        if length == 0 {
            return Ok(these.is_empty() && those.is_empty());
        }

        if these[..length] != those[..length] {
            return Ok(false);
        }

        one.consume(length);
        other.consume(length);
        told(length as u64)?;
    }
}

impl Opened {
    pub fn packs_folder(&self) -> PathBuf {
        self.folder.join(PACKS)
    }

    pub fn pack_file(&self, name: &str) -> PathBuf {
        self.packs_folder()
            .join(format!("{name}.{}", files::PACKED))
    }

    pub fn under_a_pack(name: &str) -> PathBuf {
        Path::new(PACKS).join(name)
    }

    pub fn links_a_pack(&self, pack: &Path) -> Result<Option<String>> {
        let name = name_of_a_pack(pack).ok_or_else(|| Error::NotAPackName {
            path: pack.to_owned(),
        })?;
        let kept = self.pack_file(name);
        let is_itself = || path::absolute(pack).ok() == path::absolute(&kept).ok();

        if kept.exists() {
            return Ok(is_itself().then(|| name.to_owned()));
        }

        Pack::opened(pack).map_err(|source| Error::Asset { source })?;

        Ok(linked(pack, &kept).then(|| name.to_owned()))
    }

    pub fn brings_in_a_pack(&self, pack: &Path) -> Result<String> {
        self.brings_in_a_pack_told(pack, &mut |_| Ok(()))
    }

    pub fn brings_in_a_pack_told(
        &self,
        pack: &Path,
        told: &mut dyn FnMut(u64) -> io::Result<()>,
    ) -> Result<String> {
        if let Some(name) = self.links_a_pack(pack)? {
            return Ok(name);
        }

        let name = name_of_a_pack(pack).ok_or_else(|| Error::NotAPackName {
            path: pack.to_owned(),
        })?;
        let kept = self.pack_file(name);

        if !kept.exists() {
            copied(pack, &kept, told)?;
        } else if !are_the_same(pack, &kept, told).map_err(not_read(pack))? {
            return Err(Error::AnotherPackOfThatName { path: kept });
        }

        Ok(name.to_owned())
    }

    pub fn uses_packs(&mut self, packs: Vec<String>) -> Result<()> {
        self.project.packs = packs;
        self.save()?;
        self.lays_its_packs();

        Ok(())
    }

    pub fn packs_kept(&self) -> Vec<PathBuf> {
        packs_in(&self.packs_folder())
    }
}
