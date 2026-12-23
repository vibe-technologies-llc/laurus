use std::{
    collections::BTreeSet,
    fs, io,
    path::{Path, PathBuf},
    time::SystemTime,
};

use blake3::Hasher;

use crate::{
    desk::version_of,
    error::{Op, Result},
    slangc::{self, Compiled, FOR_VULKAN, REFUSING_WARNINGS},
};

const MADE_OF: &str = "made-of";

pub struct Bench<'a> {
    compiler: &'a Path,
    imported_from: Vec<&'a Path>,
    out: &'a Path,
    asked: Hasher,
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

impl<'a> Bench<'a> {
    pub fn new(compiler: &'a Path, imported_from: Vec<&'a Path>, out: &'a Path) -> Result<Self> {
        let mut asked = Hasher::new();

        said_apart(&mut asked, version_of(compiler)?.as_bytes());

        for argument in FOR_VULKAN.iter().chain(&REFUSING_WARNINGS) {
            said_apart(&mut asked, argument.as_bytes());
        }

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
        })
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

    pub fn compiled(&self, program: &Path, stem: &str) -> Result<Compiled> {
        let made_of = self.out.join(stem).with_extension(MADE_OF);

        if let Some(compiled) = self.still_stands(program, stem, &made_of) {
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
