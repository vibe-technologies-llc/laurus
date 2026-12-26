use std::{
    collections::{BTreeMap, BTreeSet},
    fs::{self, File},
    io::{self, Cursor, Read, Seek, SeekFrom},
    path::{self as paths, Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use laurus_core::name_within;
use parking_lot::Mutex;

use crate::{
    error::{Error, Result},
    pack::{Pack, PackedFile},
    shipped::{Shipment, Shipped},
};

pub const PACKED: &str = "laurus";

const THE_ROOT: &str = "";
const DEEPEST_FOLDER: usize = 32;

static OPENED: Mutex<BTreeMap<PathBuf, Arc<Pack>>> = Mutex::new(BTreeMap::new());
static LAID: Mutex<BTreeMap<PathBuf, Vec<Layer>>> = Mutex::new(BTreeMap::new());
static BENEATH: Mutex<BTreeMap<PathBuf, Arc<Beneath>>> = Mutex::new(BTreeMap::new());

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Laying {
    pub under: PathBuf,
    pub pack: PathBuf,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Laid {
    pub under: PathBuf,
    pub pack: PathBuf,
    pub names: Vec<String>,
}

pub struct Overlaid {
    pub under: PathBuf,
    pub pack: PathBuf,
    pub without: BTreeSet<String>,
}

type Made = BTreeMap<String, Vec<u8>>;

#[derive(Clone, Debug, Default)]
pub struct Beneath {
    pub root: PathBuf,
    pub never_its_own: BTreeSet<String>,
    pub made: Arc<Made>,
    pub made_from: BTreeMap<String, PathBuf>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lies {
    InTheFolder,
    Made,
    Beneath,
}

struct OverAnother {
    folder: PathBuf,
    beneath: Arc<Beneath>,
    rest: PathBuf,
}

#[derive(Clone)]
enum Holds {
    Pack(Arc<Pack>),
    PackWithout(Arc<Pack>, Arc<BTreeSet<String>>),
    Made(Arc<Made>),
    Program(Arc<Shipment>),
}

struct Layer {
    under: PathBuf,
    path: PathBuf,
    holds: Holds,
}

struct Covered {
    root: PathBuf,
    within: Option<Within>,
}

pub enum Opened {
    Loose(File),
    Packed(PackedFile),
    Shipped(Cursor<Vec<u8>>),
}

struct Within {
    holds: Holds,
    name: String,
}

pub(crate) struct PackedSource {
    pub(crate) name: String,
    pub(crate) bytes: u64,
    pub(crate) digests: Option<Vec<[u8; 32]>>,
    holds: Holds,
}

impl PackedSource {
    pub(crate) fn read_beside(&self, name: &str, most: u64) -> io::Result<Vec<u8>> {
        let bytes = self
            .holds
            .bytes_of(name)
            .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;

        if bytes > most {
            return Err(io::ErrorKind::FileTooLarge.into());
        }

        whole(self.holds.file(name)?)
    }
}

impl Holds {
    fn names(&self) -> Vec<&str> {
        match self {
            Self::Pack(pack) => pack.names().collect(),
            Self::PackWithout(pack, without) => pack
                .names()
                .filter(|name| !without.contains(*name))
                .collect(),
            Self::Made(made) => made.keys().map(String::as_str).collect(),
            Self::Program(shipment) => shipment.names().collect(),
        }
    }

    fn bytes_of(&self, name: &str) -> Option<u64> {
        match self {
            Self::Pack(pack) => pack.bytes_of(name),

            Self::PackWithout(pack, without) => {
                pack.bytes_of(name).filter(|_| !without.contains(name))
            }

            Self::Made(made) => made.get(name).map(|bytes| bytes.len() as u64),
            Self::Program(shipment) => shipment.bytes_of(name),
        }
    }

    fn digests_of(&self, name: &str) -> Option<Vec<[u8; 32]>> {
        match self {
            Self::Pack(pack) => pack.digests_of(name),

            Self::PackWithout(pack, without) => {
                pack.digests_of(name).filter(|_| !without.contains(name))
            }

            Self::Made(_) | Self::Program(_) => None,
        }
    }

    fn file(&self, name: &str) -> io::Result<Opened> {
        match self {
            Self::Pack(pack) => pack.file(name).map(Opened::Packed),

            Self::PackWithout(_, without) if without.contains(name) => {
                Err(io::ErrorKind::NotFound.into())
            }

            Self::PackWithout(pack, _) => pack.file(name).map(Opened::Packed),
            Self::Made(made) => made
                .get(name)
                .cloned()
                .map(Cursor::new)
                .map(Opened::Shipped)
                .ok_or_else(|| io::ErrorKind::NotFound.into()),
            Self::Program(shipment) => shipment.read(name).map(Cursor::new).map(Opened::Shipped),
        }
    }
}

pub fn carry(over: &Path, files: impl IntoIterator<Item = Shipped>) {
    let Ok(over) = paths::absolute(over) else {
        return;
    };

    let layer = Layer {
        under: PathBuf::new(),
        path: over.clone(),
        holds: Holds::Program(Arc::new(Shipment::of(files))),
    };

    LAID.lock().insert(over, vec![layer]);
}

pub fn lay(over: &Path, layings: &[Laying]) -> Vec<Error> {
    let overlaid = layings.iter().map(|Laying { under, pack }| Overlaid {
        under: under.clone(),
        pack: pack.clone(),
        without: BTreeSet::new(),
    });

    lay_with(over, overlaid.collect(), BTreeMap::new())
}

pub fn lay_with(
    over: &Path,
    layings: Vec<Overlaid>,
    made: BTreeMap<String, Vec<u8>>,
) -> Vec<Error> {
    let Ok(over) = paths::absolute(over) else {
        return Vec::new();
    };
    let mut refused = Vec::new();
    let mut layers = Vec::with_capacity(layings.len() + 1);

    for Overlaid {
        under,
        pack,
        without,
    } in layings
    {
        let opened = match Pack::opened(&pack) {
            Ok(opened) => Arc::new(opened),

            Err(error) => {
                refused.push(error);

                continue;
            }
        };
        let holds = if without.is_empty() {
            Holds::Pack(opened)
        } else {
            Holds::PackWithout(opened, Arc::new(without))
        };

        layers.push(Layer {
            under,
            path: pack,
            holds,
        });
    }

    if !made.is_empty() {
        layers.push(Layer {
            under: PathBuf::new(),
            path: over.clone(),
            holds: Holds::Made(Arc::new(made)),
        });
    }

    let mut laid = LAID.lock();

    if layers.is_empty() {
        laid.remove(&over);
    } else {
        laid.insert(over, layers);
    }

    refused
}

pub fn lay_beneath(folder: &Path, beneath: Option<Beneath>) {
    let Ok(folder) = paths::absolute(folder) else {
        return;
    };
    let mut all = BENEATH.lock();

    match beneath {
        Some(beneath) => all.insert(folder, Arc::new(beneath)),
        None => all.remove(&folder),
    };
}

fn over_another(path: &Path) -> Option<OverAnother> {
    let all = BENEATH.lock();

    if all.is_empty() {
        return None;
    }

    let absolute = paths::absolute(path).ok()?;
    let (folder, beneath) = absolute
        .ancestors()
        .find_map(|above| all.get_key_value(above))?;

    Some(OverAnother {
        rest: absolute.strip_prefix(folder).ok()?.to_owned(),
        folder: folder.clone(),
        beneath: Arc::clone(beneath),
    })
}

pub fn folder_over_another(path: &Path) -> Option<PathBuf> {
    over_another(path).map(|over| over.folder)
}

pub fn what_lies_beneath(folder: &Path) -> Option<PathBuf> {
    over_another(folder).map(|over| over.beneath.root.clone())
}

pub fn path_beneath(path: &Path) -> Option<PathBuf> {
    let OverAnother { beneath, rest, .. } = over_another(path)?;

    name_within(&rest)?;

    Some(beneath.root.join(rest)).filter(|path| is_file(path))
}

impl OverAnother {
    fn place_beneath(&self) -> PathBuf {
        if self.rest.as_os_str().is_empty() {
            self.beneath.root.clone()
        } else {
            self.beneath.root.join(&self.rest)
        }
    }

    fn lies(&self, path: &Path) -> Option<Lies> {
        let name = name_within(&self.rest)?;

        if self.beneath.made.contains_key(&name) {
            return Some(Lies::Made);
        }

        if path.is_file() && !self.beneath.never_its_own.contains(&name) {
            return Some(Lies::InTheFolder);
        }

        is_file(&self.place_beneath()).then_some(Lies::Beneath)
    }
}

pub fn lies(path: &Path) -> Option<Lies> {
    over_another(path)?.lies(path)
}

pub fn laid_over(over: &Path) -> Vec<Laid> {
    let Ok(over) = paths::absolute(over) else {
        return Vec::new();
    };

    LAID.lock().get(&over).map_or_else(Vec::new, |layers| {
        layers
            .iter()
            .map(|layer| Laid {
                under: layer.under.clone(),
                pack: layer.path.clone(),
                names: layer.holds.names().into_iter().map(str::to_owned).collect(),
            })
            .collect()
    })
}

fn covered(path: &Path) -> Option<Covered> {
    let laid = LAID.lock();

    if laid.is_empty() {
        return None;
    }

    let absolute = paths::absolute(path).ok()?;
    let (over, layers) = absolute
        .ancestors()
        .find_map(|above| laid.get_key_value(above))?;

    let rest = absolute.strip_prefix(over).ok()?;
    let mut root = None;

    for layer in layers.iter().rev() {
        let Ok(inside) = rest.strip_prefix(&layer.under) else {
            continue;
        };

        root.get_or_insert_with(|| over.join(&layer.under));

        if let Some(name) = name_within(inside)
            && layer.holds.bytes_of(&name).is_some()
        {
            return Some(Covered {
                root: over.join(&layer.under),
                within: Some(Within {
                    holds: layer.holds.clone(),
                    name,
                }),
            });
        }
    }

    root.map(|root| Covered { root, within: None })
}

fn covered_beneath(over: &OverAnother, path: &Path) -> io::Result<Option<Within>> {
    match over.lies(path) {
        Some(Lies::Made) => Ok(name_within(&over.rest).map(|name| Within {
            holds: Holds::Made(Arc::clone(&over.beneath.made)),
            name,
        })),

        Some(Lies::Beneath) => within_a_pack(&over.place_beneath()),
        Some(Lies::InTheFolder) | None => Ok(None),
    }
}

fn pack_on_the_way(path: &Path) -> Option<&Path> {
    path.ancestors().find(|above| {
        above
            .extension()
            .is_some_and(|extension| extension == PACKED)
            && above.is_file()
    })
}

pub fn pack_around(path: &Path) -> Option<PathBuf> {
    if let Some(over) = over_another(path) {
        return (over.lies(path) == Some(Lies::Beneath))
            .then(|| pack_around(&over.place_beneath()))
            .flatten();
    }

    covered(path)
        .map(|covered| covered.root)
        .or_else(|| pack_on_the_way(path).map(Path::to_owned))
}

fn pack_at(path: &Path) -> Result<Arc<Pack>> {
    if let Some(pack) = OPENED.lock().get(path) {
        return Ok(Arc::clone(pack));
    }

    let pack = Arc::new(Pack::opened(path)?);

    OPENED.lock().insert(path.to_owned(), Arc::clone(&pack));

    Ok(pack)
}

fn within_a_pack(path: &Path) -> io::Result<Option<Within>> {
    if let Some(over) = over_another(path) {
        return covered_beneath(&over, path);
    }

    if let Some(within) = covered(path).and_then(|covered| covered.within) {
        return Ok(Some(within));
    }

    let Some(around) = pack_on_the_way(path) else {
        return Ok(None);
    };
    let Some(name) = path.strip_prefix(around).ok().and_then(name_within) else {
        return Ok(None);
    };

    Ok(Some(Within {
        holds: Holds::Pack(pack_at(around).map_err(io::Error::other)?),
        name,
    }))
}

pub fn is_file(path: &Path) -> bool {
    match within_a_pack(path) {
        Ok(Some(Within { holds, name })) => holds.bytes_of(&name).is_some(),
        Ok(None) => path.is_file(),

        Err(error) => {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                path = %path.display(),
                "a pack could not be opened"
            );

            false
        }
    }
}

fn names_beside(folder: &str, holds: &Holds) -> Vec<String> {
    holds
        .names()
        .into_iter()
        .filter_map(|name| {
            let (above, name) = name.rsplit_once('/').unwrap_or((THE_ROOT, name));

            (above == folder).then(|| name.to_owned())
        })
        .collect()
}

fn folder_within(inside: &Path) -> Option<String> {
    if inside.components().next().is_none() {
        return Some(THE_ROOT.to_owned());
    }

    name_within(inside)
}

fn names_deep_in(folder: &str, holds: &Holds) -> Vec<String> {
    holds
        .names()
        .into_iter()
        .filter_map(|name| {
            if folder == THE_ROOT {
                return Some(name.to_owned());
            }

            name.strip_prefix(folder)?
                .strip_prefix('/')
                .map(str::to_owned)
        })
        .collect()
}

fn names_of_the_layers(folder: &Path, names: impl Fn(&Path, &Layer) -> Vec<String>) -> Vec<String> {
    let laid = LAID.lock();

    if laid.is_empty() {
        return Vec::new();
    }

    let Ok(absolute) = paths::absolute(folder) else {
        return Vec::new();
    };
    let Some((over, layers)) = absolute
        .ancestors()
        .find_map(|above| laid.get_key_value(above))
    else {
        return Vec::new();
    };

    let Ok(rest) = absolute.strip_prefix(over) else {
        return Vec::new();
    };

    layers.iter().flat_map(|layer| names(rest, layer)).collect()
}

fn names_laid_over(folder: &Path) -> Vec<String> {
    names_of_the_layers(folder, |rest, layer| {
        rest.strip_prefix(&layer.under)
            .ok()
            .and_then(folder_within)
            .map(|within| names_beside(&within, &layer.holds))
            .unwrap_or_default()
    })
}

fn names_laid_under(folder: &Path) -> Vec<String> {
    names_of_the_layers(folder, |rest, layer| {
        if let Ok(inside) = rest.strip_prefix(&layer.under) {
            return folder_within(inside)
                .map(|within| names_deep_in(&within, &layer.holds))
                .unwrap_or_default();
        }

        let Some(before) = layer.under.strip_prefix(rest).ok().and_then(name_within) else {
            return Vec::new();
        };

        names_deep_in(THE_ROOT, &layer.holds)
            .into_iter()
            .map(|name| format!("{before}/{name}"))
            .collect()
    })
}

fn names_packed_in(
    folder: &Path,
    names: impl Fn(&str, &Holds) -> Vec<String>,
) -> Option<Vec<String>> {
    let around = pack_on_the_way(folder)?;
    let within = folder_within(folder.strip_prefix(around).ok()?)?;

    Some(names(&within, &Holds::Pack(pack_at(around).ok()?)))
}

fn is_a_loose_file(entry: &fs::DirEntry) -> bool {
    entry
        .file_type()
        .is_ok_and(|kind| kind.is_file() || kind.is_symlink() && entry.path().is_file())
}

fn names_loose_in(folder: &Path) -> Vec<String> {
    let Ok(entries) = fs::read_dir(folder) else {
        return Vec::new();
    };

    entries
        .flatten()
        .filter(is_a_loose_file)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .collect()
}

fn names_loose_under(folder: &Path, before: &str, deep: usize, names: &mut BTreeSet<String>) {
    let Ok(entries) = fs::read_dir(folder) else {
        return;
    };

    for entry in entries.flatten() {
        let Ok(name) = entry.file_name().into_string() else {
            continue;
        };

        if name.starts_with('.') {
            continue;
        }

        let is_a_folder = entry.file_type().is_ok_and(|kind| kind.is_dir());

        if is_a_folder && deep < DEEPEST_FOLDER {
            names_loose_under(&entry.path(), &format!("{before}{name}/"), deep + 1, names);
        } else if is_a_loose_file(&entry) {
            names.insert(format!("{before}{name}"));
        }
    }
}

pub fn names_under(folder: &Path) -> BTreeSet<String> {
    if let Some(over) = over_another(folder) {
        let mut names = names_under(&over.place_beneath());

        names_loose_under(folder, "", 0, &mut names);

        return names;
    }

    let mut names: BTreeSet<String> = names_laid_under(folder)
        .into_iter()
        .chain(names_packed_in(folder, names_deep_in).unwrap_or_default())
        .collect();

    names_loose_under(folder, "", 0, &mut names);

    names
}

pub fn names_of_its_own(folder: &Path) -> BTreeSet<String> {
    let mut names = BTreeSet::new();

    names_loose_under(folder, "", 0, &mut names);

    names
}

pub fn names_in(folder: &Path) -> BTreeSet<String> {
    if let Some(over) = over_another(folder) {
        return names_in(&over.place_beneath())
            .into_iter()
            .chain(names_loose_in(folder))
            .collect();
    }

    names_laid_over(folder)
        .into_iter()
        .chain(names_packed_in(folder, names_beside).unwrap_or_default())
        .chain(names_loose_in(folder))
        .collect()
}

pub(crate) fn packed_source(path: &Path) -> io::Result<Option<PackedSource>> {
    let Some(Within { holds, name }) = within_a_pack(path)? else {
        return Ok(None);
    };

    if matches!(holds, Holds::Made(_)) {
        return Ok(None);
    }

    let bytes = holds
        .bytes_of(&name)
        .ok_or_else(|| io::Error::from(io::ErrorKind::NotFound))?;
    let digests = holds.digests_of(&name);

    Ok(Some(PackedSource {
        name,
        bytes,
        digests,
        holds,
    }))
}

pub fn bytes_of(path: &Path) -> io::Result<u64> {
    match within_a_pack(path)? {
        Some(Within { holds, name }) => holds
            .bytes_of(&name)
            .ok_or_else(|| io::ErrorKind::NotFound.into()),

        None => Ok(fs::metadata(path)?.len()),
    }
}

pub fn when_written(path: &Path) -> Option<SystemTime> {
    if let Some(over) = over_another(path)
        && over.lies(path) == Some(Lies::Made)
    {
        let from = over.beneath.made_from.get(&name_within(&over.rest)?)?;

        return fs::metadata(from).ok()?.modified().ok();
    }

    if pack_around(path).is_some() {
        return None;
    }

    fs::metadata(path).ok()?.modified().ok()
}

pub fn opened(path: &Path) -> io::Result<Opened> {
    match within_a_pack(path)? {
        Some(Within { holds, name }) => holds.file(&name),
        None => File::open(path).map(Opened::Loose),
    }
}

pub fn read(path: &Path) -> io::Result<Vec<u8>> {
    whole(opened(path)?)
}

pub fn whole(mut file: Opened) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::with_capacity(usize::try_from(file.length()?).unwrap_or(0));

    file.read_to_end(&mut bytes)?;

    Ok(bytes)
}

pub fn read_to_string(path: &Path) -> io::Result<String> {
    String::from_utf8(read(path)?).map_err(|_| io::ErrorKind::InvalidData.into())
}

impl Opened {
    pub fn length(&self) -> io::Result<u64> {
        match self {
            Self::Loose(file) => Ok(file.metadata()?.len()),
            Self::Packed(file) => Ok(file.length()),
            Self::Shipped(file) => Ok(file.get_ref().len() as u64),
        }
    }
}

impl Read for Opened {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        match self {
            Self::Loose(file) => file.read(into),
            Self::Packed(file) => file.read(into),
            Self::Shipped(file) => file.read(into),
        }
    }
}

impl Seek for Opened {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        match self {
            Self::Loose(file) => file.seek(to),
            Self::Packed(file) => file.seek(to),
            Self::Shipped(file) => file.seek(to),
        }
    }
}
