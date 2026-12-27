use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs::{self, File},
    io, mem,
    path::{self, Path, PathBuf},
};

use laurus_asset::{
    BROUGHT, COOKED, Earlier, Layout, Library, Pack, Packing, Written,
    files::{self, Laying},
    write_through, write_whole,
};
use laurus_interface::{ENGLISH, Language, embedded_fonts};
use laurus_scene::{Credit, Manifest};

use crate::{
    along::ahead,
    archive::{file_of, one_file_written, stem_of_one_file},
    cook::{Is, all_cooked, to_cook},
    entry::{entry_left_by_an_earlier_export_removed, icons_written},
    error::{Error, Result},
    gathered::{Gathered, named_within},
    mods::is_a_mod,
    packs::{PACKS, manifest_of, manifests_beside_what_they_say, packs_in},
    processor::Processors,
    program::{self, NotShipped, Stamps},
    project::Opened,
    settings::understood,
    shop::{Wanted, metainfo_written},
    sizes::{Content, Since, Sizes, Sources},
    stage::Folders,
    sums::{sum_written_beside, sums_written},
    uses::Uses,
    voices::Voicing,
};

pub const GAME: &str = "game.laurus";
pub const ADDED: &str = "added";
pub const LICENCES: &str = "licences.txt";

const LONGEST_NAME: usize = 60;
const NAMELESS: &str = "game";
const HEAD_OF_THE_LICENCES: &str =
    "What this game holds that others made, where each file came from and under what licence.\n";
const HEAD_OF_THE_ENGINES_FONTS: &str = "\nThe engine's own fonts, in the game's program:\n";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Shipping {
    pub layout: Layout,
    pub anyway: bool,
    pub one_file: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OneFile {
    pub path: PathBuf,
    pub sum: PathBuf,
    pub bytes: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Exported {
    pub folder: PathBuf,
    pub files: usize,
    pub bytes: u64,
    pub missing: BTreeSet<String>,
    pub voices_lacking: BTreeMap<Language, BTreeSet<String>>,
    pub sizes: Sizes,
    pub left_to_play: usize,
    pub puts_itself_in_the_menu: Option<PathBuf>,
    pub one_file: Option<OneFile>,
    pub shop_lacks: Vec<Wanted>,
    pub runs_on: Option<Processors>,
}

fn voicing_of(gathered: &mut Gathered, opened: &Opened) -> Voicing {
    let names: BTreeSet<String> = gathered.plain.keys().cloned().collect();
    let made_in = opened
        .project
        .language
        .as_deref()
        .and_then(understood)
        .unwrap_or(ENGLISH);

    let voicing = Voicing::of(&names, &gathered.spoken, (&opened.project.voices, made_in));

    for left_out in voicing.left_out.difference(&gathered.named) {
        gathered.plain.remove(left_out);
    }

    voicing
}

pub(crate) fn words_of(name: &str) -> String {
    let short: String = name.chars().take(LONGEST_NAME).collect();

    let words: Vec<String> = short
        .split(|letter: char| !letter.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();

    words.join("-")
}

pub(crate) fn program_of(name: &str) -> String {
    let words = words_of(name);

    if words.is_empty() {
        NAMELESS.to_owned()
    } else {
        words
    }
}

pub fn packed_beside(program: &Path) -> Option<PathBuf> {
    let folder = program.parent()?;
    let pack = folder.join(GAME);

    if !pack.is_file() {
        return None;
    }

    let added: Vec<Laying> = packs_in(&folder.join(ADDED))
        .into_iter()
        .filter(|added| !is_a_mod(added))
        .map(|pack| Laying {
            under: PathBuf::new(),
            pack,
        })
        .collect();

    for error in files::lay(&pack, &added) {
        tracing::warn!(
            error = &error as &dyn std::error::Error,
            "a pack added to the game could not be read, and the game is played without it"
        );
    }

    Some(pack)
}

pub(crate) struct Cooked {
    pub(crate) packed: BTreeMap<String, PathBuf>,
    pub(crate) made: BTreeMap<String, Vec<u8>>,
    pub(crate) sources: BTreeMap<String, BTreeSet<String>>,
}

fn as_they_are(paths: Vec<PathBuf>) -> Vec<(PathBuf, PathBuf)> {
    paths.into_iter().map(|path| (path.clone(), path)).collect()
}

fn is_larger(one: &Path, other: &Path) -> bool {
    files::bytes_of(one).unwrap_or(0) > files::bytes_of(other).unwrap_or(0)
}

pub(crate) fn cooked_for_a_pack(gathered: Gathered, library: &Library) -> Result<Cooked> {
    let all = to_cook(&gathered);
    let laid = gathered.laid.laid;
    let mut packed = gathered.plain;
    let mut made: BTreeMap<String, Vec<u8>> = BTreeMap::new();
    let mut sources: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();

    packed.retain(|_, path| !path.ends_with(BROUGHT));

    for (one, done) in all.iter().zip(all_cooked(&all, library, |_, _| {})) {
        let shelved = match done {
            Ok(shelved) => shelved,

            Err(error)
                if matches!(
                    one.is,
                    Is::Picture(_) | Is::Sky | Is::Surface(_) | Is::Sound(_)
                ) =>
            {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    file = one.named,
                    "a file is left out of what is cooked, and packed as it is"
                );

                continue;
            }

            Err(error) => return Err(error),
        };

        let beside = match one.is {
            Is::Model => {
                packed.insert(one.named.clone(), shelved.path);

                as_they_are([shelved.textures, shelved.pieces].concat())
            }

            Is::Sound(_) => {
                packed.insert(one.named.clone(), shelved.path);

                Vec::new()
            }

            Is::Picture(_) => vec![(shelved.packed_as, shelved.path)],

            Is::Sky => {
                if let Some((name, bytes)) = shelved.note {
                    sources
                        .entry(name.clone())
                        .or_default()
                        .insert(one.named.clone());
                    made.insert(name, bytes);
                }

                vec![(shelved.packed_as, shelved.path)]
            }

            Is::Surface(_) => shelved
                .pictures
                .into_iter()
                .chain([(shelved.path.clone(), shelved.path)])
                .collect(),
        };

        for (packed_as, path) in beside {
            if let Some(name) = named_within(library.folder(), &packed_as) {
                let name = format!("{COOKED}/{name}");

                if packed
                    .get(&name)
                    .is_some_and(|other| is_larger(other, &path))
                {
                    continue;
                }

                sources
                    .entry(name.clone())
                    .or_default()
                    .insert(one.named.clone());
                packed.insert(name, path);
            }
        }
    }

    for (called, part) in ahead::cooked(&laid, library) {
        let part = match part {
            Ok(part) => part,

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    entity = called,
                    "what is laid along a curve could not be cooked, and is made as it is played"
                );

                continue;
            }
        };

        if let Some(name) = named_within(library.folder(), &part.path) {
            let name = format!("{COOKED}/{name}");

            sources.entry(name.clone()).or_default().insert(part.called);
            packed.insert(name, part.path);
        }
    }

    Ok(Cooked {
        packed,
        made,
        sources,
    })
}

fn credited(said: &mut String, credit: &Credit) {
    match &credit.licence {
        Some(licence) => write!(said, " under {licence}"),
        None => write!(said, " under no licence it names"),
    }
    .ok();

    if let Some(by) = &credit.by {
        write!(said, ", by {by}").ok();
    }

    if let Some(from) = &credit.from {
        write!(said, ", from {from}").ok();
    }

    said.push('\n');
}

fn pack_credited(
    said: &mut String,
    texts: &mut BTreeSet<String>,
    under: &str,
    manifest: &Manifest,
) {
    let release = manifest
        .release
        .as_ref()
        .map(|release| format!(" {release}"))
        .unwrap_or_default();

    write!(said, "\n{}{release}, in {under}:", manifest.name).ok();
    credited(said, &manifest.credit);

    for file in manifest.files.keys() {
        write!(said, "  {under}/{file}:").ok();
        credited(said, &manifest.credit_of(file));
    }

    texts.extend(
        manifest
            .licence_texts()
            .map(|text| format!("{under}/{text}")),
    );
}

fn engine_credited(said: &mut String) {
    said.push_str(HEAD_OF_THE_ENGINES_FONTS);

    for font in embedded_fonts() {
        write!(said, "\n{}:\n\n", font.family).ok();

        if let Some(copyright) = font.copyright {
            write!(said, "{copyright}\n\n").ok();
        }

        said.push_str(font.licence);
    }
}

fn licences_written(
    opened: &Opened,
    beside: BTreeMap<String, Result<Manifest>>,
    into: &Path,
) -> Result<()> {
    let path = into.join(LICENCES);
    let of_packs = opened.project.packs.iter().map(|name| {
        let manifest = manifest_of(&opened.pack_file(name));

        (name.clone(), format!("{PACKS}/{name}"), manifest)
    });
    let all: Vec<_> = of_packs
        .chain(
            beside
                .into_iter()
                .map(|(under, manifest)| (under.clone(), under, manifest)),
        )
        .collect();

    let mut said = HEAD_OF_THE_LICENCES.to_owned();
    let mut texts = BTreeSet::new();

    engine_credited(&mut said);

    for (name, under, manifest) in all {
        match manifest {
            Ok(manifest) => pack_credited(&mut said, &mut texts, &under, &manifest),

            Err(error) => {
                tracing::warn!(
                    error = &error as &dyn std::error::Error,
                    name,
                    "nothing readable says where these files came from"
                );

                writeln!(
                    said,
                    "\n{name}, in {under}: says nothing of where its files came from"
                )
                .ok();
            }
        }
    }

    for text in texts {
        let file = opened.folder.join(&text);
        let read =
            files::read_to_string(&file).map_err(|_| Error::NotInThePack { file: text.clone() })?;

        write!(said, "\n\n{text}:\n\n{read}").ok();
    }

    write_whole(&path, &[said.as_bytes()]).map_err(|source| Error::Asset { source })
}

fn made_absolute(path: &Path) -> Result<PathBuf> {
    path::absolute(path).map_err(|source| Error::ReadingAFolder {
        path: path.to_owned(),
        source,
    })
}

fn refused(source: NotShipped) -> Error {
    Error::Program(Box::new(source))
}

fn program_to_pack(
    opened: &Opened,
    plain: &Path,
    given: Option<&Path>,
    told: &mut dyn FnMut(&str),
) -> Result<(PathBuf, Stamps)> {
    let chosen = match (
        given,
        &opened.project.program,
        &opened.project.program_package,
    ) {
        (Some(given), _, _) => made_absolute(given)?,
        (None, Some(file), _) => opened.folder.join(file),

        (None, None, Some(package)) => {
            program::built(&opened.folder.join(package), told).map_err(refused)?
        }

        (None, None, None) => {
            let stamps = program::stamped(plain).map_err(refused)?;

            return Ok((plain.to_owned(), stamps));
        }
    };

    let stamps = program::checked(&chosen).map_err(refused)?;

    Ok((chosen, stamps))
}

fn nothing_is_broken(opened: &Opened, folders: &Folders) -> Result<()> {
    let mut found = Uses::of(&opened.folder, folders)?.found;

    found.retain(|found| found.is.is_broken());

    if found.is_empty() {
        Ok(())
    } else {
        Err(Error::ExportOfTheBroken { found })
    }
}

fn built_as_it_is_shipped(
    program: &Path,
    stamps: &Stamps,
    anyway: bool,
    told: &mut dyn FnMut(&str),
) -> Result<()> {
    if let Some(profile) = stamps.built_without_releases_optimisation() {
        if !anyway {
            let profile = if profile == "debug" { "dev" } else { profile };

            return Err(Error::ProgramNotReleased {
                path: program.to_owned(),
                profile: profile.into(),
            });
        }
    } else if stamps.profiles.is_empty() {
        told(&format!(
            "{} does not say which profile it was built by, and is taken as it is",
            program.display()
        ));
    }

    if cfg!(target_arch = "x86_64") && stamps.features.is_empty() {
        told(&format!(
            "{} does not say which processors it runs on, and is taken as it is",
            program.display()
        ));
    }

    Ok(())
}

fn copied(program: &Path, runs: &Path) -> Result<()> {
    write_through(runs, |file| {
        let mut source = File::open(program)?;

        file.set_permissions(source.metadata()?.permissions())?;
        io::copy(&mut source, file)?;

        Ok(())
    })
    .map_err(|source| Error::CopyingTheProgram {
        path: runs.to_owned(),
        source,
    })
}

fn one_file_beside(opened: &Opened, folder: &Path, files: &[PathBuf]) -> Result<OneFile> {
    let none_beside = || Error::NoFolderBesideTheExport {
        folder: folder.to_owned(),
    };
    let beside = folder
        .file_name()
        .and(folder.parent())
        .ok_or_else(none_beside)?;

    let stem = stem_of_one_file(
        &program_of(&opened.project.name),
        opened.project.release.as_ref(),
    );
    let path = beside.join(file_of(&stem));

    one_file_written(folder, files, &stem, &path)?;

    let sum = sum_written_beside(&path)?;
    let bytes = files::bytes_of(&path).map_err(|source| Error::MeasuringTheExport {
        path: path.clone(),
        source,
    })?;

    Ok(OneFile { path, sum, bytes })
}

fn since_the_last(earlier: Earlier) -> Option<Since> {
    match earlier {
        Earlier::Missing => None,
        Earlier::Compared(moved) => Some(Since::Moved(moved)),

        Earlier::PassedOver(error) => {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the last export's pack is passed over, and this one is laid out anew"
            );

            Some(Since::Unreadable)
        }
    }
}

fn is_the_same_file(one: &Path, other: &Path) -> bool {
    let found = |path| fs::canonicalize(path).ok();

    found(one).is_some_and(|one| Some(one) == found(other))
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlannedFile {
    pub name: String,
    pub kind: Content,
    pub bytes: u64,
    pub is_cooked: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Planned {
    pub files: Vec<PlannedFile>,
    pub missing: BTreeSet<String>,
    pub voices_lacking: BTreeMap<Language, BTreeSet<String>>,
}

pub fn planned_export(project: &Path, folders: &Folders) -> Result<Planned> {
    let opened = Opened::at(&made_absolute(project)?)?;
    let first = opened.first_scene()?;

    if !files::is_file(&first) {
        return Err(Error::NoSuchFile { path: first });
    }

    let mut gathered = Gathered::of(&opened, &folders.sources, None)?;

    let voicing = voicing_of(&mut gathered, &opened);
    let cooked: BTreeSet<String> = to_cook(&gathered)
        .into_iter()
        .map(|one| one.named)
        .collect();
    let sources = Sources {
        of: BTreeMap::new(),
        terrain: mem::take(&mut gathered.terrain),
    };
    let missing = mem::take(&mut gathered.missing);

    let mut named: BTreeMap<String, PathBuf> = mem::take(&mut gathered.plain);

    named.retain(|_, path| !path.ends_with(BROUGHT));
    named.extend(gathered.models);
    named.extend(
        gathered
            .pictures
            .into_iter()
            .map(|(picture, name)| (name, picture.file)),
    );
    named.extend(gathered.skies.into_iter().map(|(path, name)| (name, path)));
    named.extend(
        gathered
            .codes
            .into_iter()
            .map(|(path, code)| (code.named, path)),
    );

    let files = named
        .into_iter()
        .map(|(name, path)| PlannedFile {
            kind: sources.kind_of(&name),
            bytes: files::bytes_of(&path).unwrap_or_default(),
            is_cooked: cooked.contains(&name),
            name,
        })
        .collect();

    Ok(Planned {
        files,
        missing,
        voices_lacking: voicing.lacking,
    })
}

pub fn exported(
    project: &Path,
    into: &Path,
    folders: &Folders,
    program: &Path,
) -> Result<Exported> {
    exported_with(
        project,
        into,
        folders,
        (program, None),
        Shipping {
            layout: Layout::Kept,
            anyway: false,
            one_file: false,
        },
        &mut |_| {},
    )
}

pub fn exported_with(
    project: &Path,
    into: &Path,
    folders: &Folders,
    (plain, given): (&Path, Option<&Path>),
    Shipping {
        layout,
        anyway,
        one_file,
    }: Shipping,
    told: &mut dyn FnMut(&str),
) -> Result<Exported> {
    let into = &made_absolute(into)?;

    let opened = Opened::at(&made_absolute(project)?)?;
    let first = opened.first_scene()?;

    if !files::is_file(&first) {
        return Err(Error::NoSuchFile { path: first });
    }

    if !anyway {
        nothing_is_broken(&opened, folders)?;
    }

    let (program, stamps) = program_to_pack(&opened, plain, given, told)?;

    built_as_it_is_shipped(&program, &stamps, anyway, told)?;

    let library = Library::in_folder(&folders.library);

    let mut gathered = Gathered::of(&opened, &folders.sources, Some(into))?;

    gathered
        .plain
        .retain(|_, path| !is_the_same_file(path, &program));

    let missing = mem::take(&mut gathered.missing);
    let terrain = mem::take(&mut gathered.terrain);
    let voicing = voicing_of(&mut gathered, &opened);
    let beside = manifests_beside_what_they_say(&opened, &gathered);

    let left_to_play = gathered.laid.left_to_play;
    let cooked = cooked_for_a_pack(gathered, &library)?;
    let sources = Sources {
        of: cooked.sources,
        terrain,
    };
    let packed: Vec<Packing> = cooked
        .packed
        .into_iter()
        .map(|(name, from)| Packing { name, from })
        .collect();
    let made: Vec<(&str, &[u8])> = cooked
        .made
        .iter()
        .map(|(name, bytes)| (name.as_str(), bytes.as_slice()))
        .collect();

    let pack = into.join(GAME);
    let Written { bytes, earlier } = Pack::written_after_with(&pack, &packed, &made, layout)
        .map_err(|source| Error::Asset { source })?;
    let runs = into.join(program_of(&opened.project.name));

    licences_written(&opened, beside, into)?;

    if !is_the_same_file(&program, &runs) {
        copied(&program, &runs)?;
    }

    entry_left_by_an_earlier_export_removed(&runs)?;

    let shop = metainfo_written(&opened.project, into)?;
    let mut beside = icons_written(&opened, into)?;

    beside.push(into.join(LICENCES));
    beside.extend(shop.written);

    let mut shipped = vec![pack.clone(), runs.clone()];

    shipped.extend(beside.iter().cloned());

    let sums = sums_written(into, &shipped)?;

    shipped.push(sums.clone());
    beside.push(sums);

    let others: Vec<(&Path, Content)> = beside
        .iter()
        .map(|path| (path.as_path(), Content::Rest))
        .collect();

    let since = since_the_last(earlier);
    let sizes = Sizes::measured(&pack, &sources, &runs, &others, since)?;
    let one_file = one_file
        .then(|| one_file_beside(&opened, into, &shipped))
        .transpose()?;
    let puts_itself_in_the_menu = is_the_same_file(&program, plain).then(|| runs.clone());

    Ok(Exported {
        folder: into.to_owned(),
        files: packed.len() + made.len(),
        bytes,
        missing,
        voices_lacking: voicing.lacking,
        sizes,
        left_to_play,
        puts_itself_in_the_menu,
        one_file,
        shop_lacks: shop.lacks,
        runs_on: stamps.processors(),
    })
}
