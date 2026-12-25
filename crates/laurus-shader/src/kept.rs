use std::{
    collections::BTreeSet,
    env, fs, io,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicU64, Ordering},
    time::SystemTime,
};

use blake3::Hasher;

use crate::{
    desk::version_of,
    error::{Op, Result},
    slangc::{self, Compiled, FOR_VULKAN, REFUSING_WARNINGS},
};

const MADE_OF: &str = "made-of";
const SHARED_FOLDER: [&str; 2] = ["laurus", "shaders"];
const INDEX_FOLDER: &str = "index";
const BLOBS_FOLDER: &str = "blobs";

static PART_COUNTER: AtomicU64 = AtomicU64::new(0);

pub struct Bench<'a> {
    compiler: &'a Path,
    imported_from: Vec<&'a Path>,
    out: &'a Path,
    asked: Hasher,
    portable: Hasher,
    shared: Option<PathBuf>,
}

fn said_apart(digest: &mut Hasher, part: &[u8]) {
    digest.update(&(part.len() as u64).to_le_bytes());
    digest.update(part);
}

fn files_under(folder: &Path, found: &mut BTreeSet<PathBuf>) -> io::Result<()> {
    for entry in fs::read_dir(folder)? {
        let entry = entry?;

        if entry.file_type()?.is_dir() {
            files_under(&entry.path(), found)?;
        } else {
            found.insert(entry.path());
        }
    }

    Ok(())
}

fn shared_cache_root() -> Option<PathBuf> {
    let base = env::var_os("XDG_CACHE_HOME")
        .filter(|value| !value.is_empty())
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("HOME")
                .filter(|value| !value.is_empty())
                .map(|home| PathBuf::from(home).join(".cache"))
        })?;

    Some(base.join(SHARED_FOLDER[0]).join(SHARED_FOLDER[1]))
}

fn write_atomic(path: &Path, bytes: &[u8]) -> io::Result<()> {
    if let Some(parent) = path.parent() {
        fs::create_dir_all(parent)?;
    }

    let part = path.with_extension(format!(
        "{}.{}.part",
        process::id(),
        PART_COUNTER.fetch_add(1, Ordering::Relaxed)
    ));

    if let Err(error) = fs::write(&part, bytes) {
        fs::remove_file(&part).ok();
        return Err(error);
    }

    if let Err(error) = fs::rename(&part, path) {
        fs::remove_file(&part).ok();
        return Err(error);
    }

    Ok(())
}

fn escaped_depfile(path: &Path) -> String {
    path.to_string_lossy().replace(' ', "\\ ")
}

fn depfile_text(spirv: &Path, read: &[PathBuf]) -> String {
    let mut line = format!("{}:", escaped_depfile(spirv));

    for path in read {
        line.push(' ');
        line.push_str(&escaped_depfile(path));
    }

    line.push('\n');
    line
}

impl<'a> Bench<'a> {
    pub fn new(compiler: &'a Path, imported_from: Vec<&'a Path>, out: &'a Path) -> Result<Self> {
        let mut portable = Hasher::new();

        said_apart(&mut portable, version_of(compiler)?.as_bytes());

        for argument in FOR_VULKAN.iter().chain(&REFUSING_WARNINGS) {
            said_apart(&mut portable, argument.as_bytes());
        }

        let mut asked = portable.clone();

        for folder in &imported_from {
            let mut files = BTreeSet::new();

            files_under(folder, &mut files).map_err(Op::Listing.failed_on(*folder))?;
            said_apart(&mut asked, folder.as_os_str().as_encoded_bytes());

            for file in &files {
                said_apart(&mut asked, file.as_os_str().as_encoded_bytes());
            }
        }

        Ok(Self {
            compiler,
            imported_from,
            out,
            asked,
            portable,
            shared: shared_cache_root(),
        })
    }

    fn digest_from(
        &self,
        program: &Path,
        read: &[(&Path, &[u8])],
        spirv: &[u8],
        reflection: &[u8],
    ) -> String {
        let mut digest = self.asked.clone();

        said_apart(&mut digest, program.as_os_str().as_encoded_bytes());

        for (path, bytes) in read {
            said_apart(&mut digest, path.as_os_str().as_encoded_bytes());
            said_apart(&mut digest, bytes);
        }

        said_apart(&mut digest, spirv);
        said_apart(&mut digest, reflection);

        digest.finalize().to_hex().to_string()
    }

    fn digest_of(&self, program: &Path, compiled: &Compiled) -> io::Result<String> {
        let mut digest = self.asked.clone();

        said_apart(&mut digest, program.as_os_str().as_encoded_bytes());

        for read in &compiled.read {
            said_apart(&mut digest, read.as_os_str().as_encoded_bytes());
            said_apart(&mut digest, &fs::read(read)?);
        }

        for made in [&compiled.spirv, &compiled.reflection] {
            said_apart(&mut digest, &fs::read(made)?);
        }

        Ok(digest.finalize().to_hex().to_string())
    }

    fn still_stands(&self, program: &Path, stem: &str, made_of: &Path) -> Option<Compiled> {
        let kept = fs::read_to_string(made_of).ok()?;
        let compiled = Compiled::found_in(self.out, stem).ok()?;

        (self.digest_of(program, &compiled).ok()? == kept).then_some(compiled)
    }

    fn program_key(&self, stem: &str, program_bytes: &[u8]) -> String {
        let mut digest = self.portable.clone();

        said_apart(&mut digest, stem.as_bytes());
        said_apart(&mut digest, program_bytes);

        digest.finalize().to_hex().to_string()
    }

    fn relative_of(&self, path: &Path) -> Option<(usize, PathBuf)> {
        for (index, folder) in self.imported_from.iter().enumerate() {
            if let Ok(relative) = path.strip_prefix(folder) {
                return Some((index, relative.to_path_buf()));
            }
        }

        None
    }

    fn portable_digest(&self, stem: &str, entries: &[(usize, PathBuf, Vec<u8>)]) -> String {
        let mut digest = self.portable.clone();

        said_apart(&mut digest, stem.as_bytes());

        for (index, relative, bytes) in entries {
            digest.update(&(*index as u64).to_le_bytes());
            said_apart(&mut digest, relative.as_os_str().as_encoded_bytes());
            said_apart(&mut digest, bytes);
        }

        digest.finalize().to_hex().to_string()
    }

    fn taken_from_shared(&self, program: &Path, stem: &str, made_of: &Path) -> Option<Compiled> {
        let shared = self.shared.as_ref()?;
        let program_bytes = fs::read(program).ok()?;
        let key = self.program_key(stem, &program_bytes);
        let index_path = shared.join(INDEX_FOLDER).join(format!("{stem}-{key}.idx"));
        let listed = fs::read_to_string(&index_path).ok()?;

        let mut entries = Vec::new();
        let mut read = Vec::new();

        for line in listed.lines() {
            let (folder_index, relative) = line.split_once('\t')?;
            let folder_index: usize = folder_index.parse().ok()?;
            let folder = *self.imported_from.get(folder_index)?;
            let relative_path = PathBuf::from(relative);

            if self.imported_from[..folder_index]
                .iter()
                .any(|earlier| earlier.join(&relative_path).exists())
            {
                return None;
            }

            let full = folder.join(&relative_path);
            let bytes = fs::read(&full).ok()?;

            entries.push((folder_index, relative_path, bytes));
            read.push(full);
        }

        if read.is_empty() {
            return None;
        }

        let blob_key = self.portable_digest(stem, &entries);
        let blobs = shared.join(BLOBS_FOLDER);
        let spirv_bytes = fs::read(blobs.join(format!("{blob_key}.spv"))).ok()?;
        let reflection_bytes = fs::read(blobs.join(format!("{blob_key}.json"))).ok()?;

        let spirv = self.out.join(format!("{stem}.spv"));
        let reflection = self.out.join(format!("{stem}.json"));
        let depfile = self.out.join(format!("{stem}.d"));

        fs::write(&spirv, &spirv_bytes).ok()?;
        fs::write(&reflection, &reflection_bytes).ok()?;
        fs::write(&depfile, depfile_text(&spirv, &read)).ok()?;

        let read_bytes: Vec<(&Path, &[u8])> = read
            .iter()
            .zip(&entries)
            .map(|(path, (_, _, bytes))| (path.as_path(), bytes.as_slice()))
            .collect();
        let digest = self.digest_from(program, &read_bytes, &spirv_bytes, &reflection_bytes);

        fs::write(made_of, digest).ok()?;

        Some(Compiled {
            spirv,
            reflection,
            read,
        })
    }

    fn save_shared(&self, program: &Path, stem: &str, compiled: &Compiled) {
        let Some(shared) = self.shared.as_ref() else {
            return;
        };
        let Ok(program_bytes) = fs::read(program) else {
            return;
        };

        let mut entries = Vec::with_capacity(compiled.read.len());
        let mut lines = String::new();

        for path in &compiled.read {
            let Some((folder_index, relative)) = self.relative_of(path) else {
                return;
            };
            let Some(relative_str) = relative.to_str() else {
                return;
            };
            let Ok(bytes) = fs::read(path) else {
                return;
            };

            lines.push_str(&format!("{folder_index}\t{relative_str}\n"));
            entries.push((folder_index, relative, bytes));
        }

        if entries.is_empty() {
            return;
        }

        let Ok(spirv_bytes) = fs::read(&compiled.spirv) else {
            return;
        };
        let Ok(reflection_bytes) = fs::read(&compiled.reflection) else {
            return;
        };

        let blob_key = self.portable_digest(stem, &entries);
        let blobs = shared.join(BLOBS_FOLDER);

        if write_atomic(&blobs.join(format!("{blob_key}.spv")), &spirv_bytes).is_err()
            || write_atomic(&blobs.join(format!("{blob_key}.json")), &reflection_bytes).is_err()
        {
            return;
        }

        let key = self.program_key(stem, &program_bytes);
        let index_path = shared.join(INDEX_FOLDER).join(format!("{stem}-{key}.idx"));

        write_atomic(&index_path, lines.as_bytes()).ok();
    }

    pub fn compiled(&self, program: &Path, stem: &str) -> Result<Compiled> {
        let made_of = self.out.join(stem).with_extension(MADE_OF);

        if let Some(compiled) = self.still_stands(program, stem, &made_of) {
            return Ok(compiled);
        }

        if let Some(compiled) = self.taken_from_shared(program, stem, &made_of) {
            return Ok(compiled);
        }

        let begun = SystemTime::now();
        let compiled =
            slangc::compile(self.compiler, program, stem, &self.imported_from, self.out)?;

        if were_left_alone_since(begun, &compiled.read) {
            let digest = self
                .digest_of(program, &compiled)
                .map_err(Op::Reading.failed_on(program))?;

            fs::write(&made_of, digest).map_err(Op::Writing.failed_on(&made_of))?;
            self.save_shared(program, stem, &compiled);
        }

        Ok(compiled)
    }
}

fn were_left_alone_since(begun: SystemTime, read: &[PathBuf]) -> bool {
    read.iter().all(|path| {
        fs::metadata(path)
            .and_then(|found| found.modified())
            .is_ok_and(|changed| changed < begun)
    })
}
