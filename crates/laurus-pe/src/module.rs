use std::{
    collections::HashMap,
    io,
    path::{Path, PathBuf},
    sync::Arc,
};

use parking_lot::{Mutex, ReentrantMutex};

use crate::{
    image::{self, DirectoryKind, ImageError, Symbol},
    map::Mapping,
    pin::{Digest, Pin},
    shim::{self, Group},
    teb::{self, TLS_PROCESS_ATTACH, ThreadError},
};

const DLL_PROCESS_ATTACH: u32 = 1;

type DllMain = unsafe extern "win64" fn(usize, u32, usize) -> i32;

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("reading {} failed", .path.display())]
    Read {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("{} is not an image that can be loaded", .path.display())]
    Image {
        path: PathBuf,
        #[source]
        source: ImageError,
    },

    #[error("mapping {bytes} bytes for {} failed", .path.display())]
    Map {
        path: PathBuf,
        bytes: usize,
        #[source]
        source: io::Error,
    },

    #[error("protecting the sections of {} failed", .path.display())]
    Protect {
        path: PathBuf,
        #[source]
        source: io::Error,
    },

    #[error("{} imports {symbol} from {library}, which nothing here provides", .path.display())]
    UnresolvedImport {
        path: PathBuf,
        library: String,
        symbol: Symbol,
    },

    #[error("the storage {} keeps for each thread could not be laid out", .path.display())]
    Storage {
        path: PathBuf,
        #[source]
        source: ThreadError,
    },

    #[error("the calling thread could not be made ready for Windows code")]
    Thread {
        #[source]
        source: ThreadError,
    },

    #[error("{} refused to start", .path.display())]
    Refused { path: PathBuf },

    #[error("{} is not among the images this load was pinned to", .path.display())]
    Unpinned { path: PathBuf },

    #[error("{} has the digest {found}, and the image it is pinned to has {expected}", .path.display())]
    Altered {
        path: PathBuf,
        found: Digest,
        expected: Digest,
    },
}

pub type Result<T> = std::result::Result<T, Error>;

pub struct Module {
    pub path: PathBuf,
    pub name: String,
    pub base: usize,
    pub size: usize,
    pub exports: HashMap<String, usize>,
    pub version: Option<Vec<u8>>,
    pub digest: Digest,
    pub pins: Arc<[Pin]>,
    _mapping: Mapping,
}

static MODULES: Mutex<Vec<Arc<Module>>> = Mutex::new(Vec::new());
static LOADING: ReentrantMutex<()> = ReentrantMutex::new(());

pub fn loaded() -> Vec<Arc<Module>> {
    MODULES.lock().clone()
}

pub fn by_base(base: usize) -> Option<Arc<Module>> {
    MODULES
        .lock()
        .iter()
        .find(|module| module.base == base)
        .cloned()
}

pub fn containing(address: usize) -> Option<Arc<Module>> {
    MODULES
        .lock()
        .iter()
        .find(|module| (module.base..module.base + module.size).contains(&address))
        .cloned()
}

pub fn by_name(name: &str) -> Option<Arc<Module>> {
    let name = file_name(name);

    MODULES
        .lock()
        .iter()
        .find(|module| module.name == name)
        .cloned()
}

fn file_name(name: &str) -> String {
    let name = name.rsplit(['/', '\\']).next().unwrap_or(name);
    let name = name.to_ascii_lowercase();

    match name.contains('.') {
        true => name,
        false => format!("{name}.dll"),
    }
}

pub fn search(name: &str) -> Option<PathBuf> {
    let path = shim::from_windows(name);

    if path.is_absolute() {
        return path.is_file().then_some(path);
    }

    let wanted = file_name(name);

    loaded()
        .iter()
        .filter_map(|module| module.path.parent().map(Path::to_path_buf))
        .chain(
            std::env::current_exe()
                .ok()
                .and_then(|exe| exe.parent().map(Path::to_path_buf)),
        )
        .find_map(|dir| {
            std::fs::read_dir(&dir).ok()?.flatten().find_map(|entry| {
                let found = entry.file_name().to_string_lossy().to_ascii_lowercase();

                (found == wanted).then(|| entry.path())
            })
        })
}

pub fn loading() -> parking_lot::ReentrantMutexGuard<'static, ()> {
    LOADING.lock()
}

pub fn load_requested(path: &Path) -> Result<Arc<Module>> {
    let name = file_name(&path.to_string_lossy());

    let pins = loaded()
        .into_iter()
        .map(|module| module.pins.clone())
        .find(|pins| pins.iter().any(|pin| file_name(pin.name) == name))
        .ok_or_else(|| Error::Unpinned {
            path: path.to_path_buf(),
        })?;

    load(path, &pins)
}

fn vouch(path: &Path, found: Digest, pins: &[Pin]) -> Result<()> {
    let name = file_name(&path.to_string_lossy());

    let pin = pins
        .iter()
        .find(|pin| file_name(pin.name) == name)
        .ok_or_else(|| Error::Unpinned {
            path: path.to_path_buf(),
        })?;

    match pin.digest == found {
        true => Ok(()),
        false => Err(Error::Altered {
            path: path.to_path_buf(),
            found,
            expected: pin.digest,
        }),
    }
}

pub fn load(path: &Path, pins: &Arc<[Pin]>) -> Result<Arc<Module>> {
    let _loading = LOADING.lock();

    let path = std::fs::canonicalize(path).map_err(|source| Error::Read {
        path: path.to_path_buf(),
        source,
    })?;

    if let Some(module) = loaded().into_iter().find(|module| module.path == path) {
        vouch(&path, module.digest, pins)?;

        return Ok(module);
    }

    let bytes = std::fs::read(&path).map_err(|source| Error::Read {
        path: path.clone(),
        source,
    })?;
    let digest = Digest::of(&bytes);

    vouch(&path, digest, pins)?;

    let image_error = |source| Error::Image {
        path: path.clone(),
        source,
    };

    let headers = image::headers(&bytes).map_err(image_error)?;
    let size = headers.size_of_image as usize;

    let mut mapping = Mapping::reserve(headers.image_base, size).map_err(|source| Error::Map {
        path: path.clone(),
        bytes: size,
        source,
    })?;

    let base = mapping.base();

    image::lay_out(&bytes, &headers, mapping.bytes()).map_err(image_error)?;

    let delta = (base as u64).wrapping_sub(headers.image_base);

    if delta != 0
        && let Some(directory) = headers.directory(DirectoryKind::Relocation)
    {
        image::relocate(mapping.bytes(), directory, delta).map_err(image_error)?;
    }

    let exports = match headers.directory(DirectoryKind::Export) {
        Some(directory) => image::exports(mapping.bytes(), directory)
            .map_err(image_error)?
            .into_iter()
            .map(|export| (export.name, base + export.rva as usize))
            .collect(),
        None => HashMap::new(),
    };

    let version = headers
        .directory(DirectoryKind::Resource)
        .and_then(|directory| image::version_resource(mapping.bytes(), directory))
        .map(<[u8]>::to_vec);

    let module = Arc::new(Module {
        name: file_name(&path.to_string_lossy()),
        path: path.clone(),
        base,
        size,
        exports,
        version,
        digest,
        pins: pins.clone(),
        _mapping: mapping,
    });

    MODULES.lock().push(module.clone());

    let attached = attach(&module, &headers);

    if attached.is_err() {
        MODULES.lock().retain(|held| !Arc::ptr_eq(held, &module));
        teb::retire(module.base);
        crate::shim::forget_exit_handlers(module.base..module.base + module.size);
    }

    attached.map(|()| module)
}

fn image_of(module: &Module) -> &'static mut [u8] {
    mapped(module.base, module.size)
}

fn mapped(base: usize, size: usize) -> &'static mut [u8] {
    unsafe { std::slice::from_raw_parts_mut(base as *mut u8, size) }
}

fn attach(module: &Module, headers: &image::Headers) -> Result<()> {
    let path = &module.path;
    let image_error = |source| Error::Image {
        path: path.clone(),
        source,
    };

    for kind in [DirectoryKind::Import, DirectoryKind::DelayImport] {
        let Some(directory) = headers.directory(kind) else {
            continue;
        };

        let libraries = match kind {
            DirectoryKind::DelayImport => delay_imports(image_of(module), directory),
            _ => image::imports(image_of(module), directory),
        }
        .map_err(image_error)?;

        for library in libraries {
            for import in library.imports {
                let address =
                    bind(&library.name, &import.symbol, &module.pins).ok_or_else(|| {
                        Error::UnresolvedImport {
                            path: path.clone(),
                            library: library.name.clone(),
                            symbol: import.symbol.clone(),
                        }
                    })?;

                image::write(
                    image_of(module),
                    import.slot as usize,
                    (address as u64).to_le_bytes(),
                )
                .map_err(image_error)?;
            }
        }
    }

    let callbacks = match headers.directory(DirectoryKind::Tls) {
        Some(directory) => thread_storage(module, directory)?,
        None => Vec::new(),
    };

    module
        ._mapping
        .protect(headers)
        .map_err(|source| Error::Protect {
            path: path.clone(),
            source,
        })?;

    teb::enter().map_err(|source| Error::Thread { source })?;
    teb::run_callbacks(module.base, &callbacks, TLS_PROCESS_ATTACH);

    if headers.entry != 0 {
        image::offset_of(
            module.base as u64 + headers.entry as u64,
            module.base as u64,
            module.size,
        )
        .map_err(image_error)?;

        let entry: DllMain = unsafe { std::mem::transmute(module.base + headers.entry as usize) };

        if unsafe { entry(module.base, DLL_PROCESS_ATTACH, 0) } == 0 {
            return Err(Error::Refused { path: path.clone() });
        }
    }

    Ok(())
}

fn thread_storage(module: &Module, directory: image::Directory) -> Result<Vec<usize>> {
    let path = &module.path;
    let image_error = |source| Error::Image {
        path: path.clone(),
        source,
    };
    let image = image_of(module);

    let tls = image::tls(image, directory).map_err(image_error)?;
    let base = module.base as u64;

    let start = tls.start.saturating_sub(base) as usize;
    let end = tls.end.saturating_sub(base) as usize;

    let data = image
        .get(start..end)
        .map(<[u8]>::to_vec)
        .unwrap_or_default();

    let callbacks = image::tls_callbacks(image, &tls, base)
        .map_err(image_error)?
        .into_iter()
        .map(|callback| callback as usize)
        .collect::<Vec<_>>();

    let slot = image::tls_index_slot(image, &tls, base).map_err(image_error)?;

    let index = teb::register(data, tls.zero_fill as usize, module.base, callbacks.clone())
        .map_err(|source| Error::Storage {
            path: path.clone(),
            source,
        })?;

    if let Some(at) = slot {
        image::write(image, at, index.to_le_bytes()).map_err(image_error)?;
    }

    Ok(callbacks)
}

fn delay_imports(
    image: &[u8],
    directory: image::Directory,
) -> std::result::Result<Vec<image::ImportedLibrary>, ImageError> {
    let mut libraries = Vec::new();
    let mut at = directory.rva as usize;

    loop {
        let name = image::u32_at(image, at + 4)?;
        let slots = image::u32_at(image, at + 12)?;
        let names = image::u32_at(image, at + 16)?;

        if name == 0 {
            break;
        }

        let mut imports = Vec::new();

        for index in 0.. {
            let thunk = image::u64_at(image, names as usize + index * 8)?;

            if thunk == 0 {
                break;
            }

            let symbol = match thunk >> 63 {
                0 => Symbol::Name(image::c_string_at(
                    image,
                    image::rva_plus(thunk as u32, 2)?,
                )?),
                _ => Symbol::Ordinal(thunk as u16),
            };

            imports.push(image::Import {
                slot: image::rva_plus(slots, index * 8)?,
                symbol,
            });
        }

        libraries.push(image::ImportedLibrary {
            name: image::c_string_at(image, name)?,
            imports,
        });

        at += 32;
    }

    Ok(libraries)
}

fn bind(library: &str, symbol: &Symbol, pins: &Arc<[Pin]>) -> Option<usize> {
    let Symbol::Name(name) = symbol else {
        return None;
    };

    match Group::of(library) {
        Some(group) => shim::resolve(group, name),

        None => {
            let module = by_name(library).or_else(|| {
                load(&search(library)?, pins)
                    .inspect_err(|error| tracing::warn!("Importing {library} failed: {error}"))
                    .ok()
            })?;

            module.exports.get(name.as_str()).copied()
        }
    }
}

pub fn proc_address(handle: usize, name: &str) -> Option<usize> {
    match Group::from_handle(handle) {
        Some(group) => shim::resolve(group, name),
        None => by_base(handle)?.exports.get(name).copied(),
    }
}
