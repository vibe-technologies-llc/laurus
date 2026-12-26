use std::{
    fmt::Write as _,
    fs::File,
    io::{self, Read},
    path::{Path, PathBuf},
};

use laurus_asset::write_whole;
use sha2::{Digest, Sha256};

use crate::{
    error::{Error, Result},
    gathered::named_within,
};

pub const SUMS: &str = "SHA256SUMS";
pub(crate) const SUM_OF_ONE_FILE: &str = ".sha256";

const BYTES_SUMMED_AT_ONCE: usize = 1 << 16;

fn summed(path: &Path) -> io::Result<String> {
    let mut file = File::open(path)?;
    let mut held = vec![0; BYTES_SUMMED_AT_ONCE];
    let mut sum = Sha256::new();

    loop {
        match file.read(&mut held) {
            Ok(0) => break,
            Ok(read) => sum.update(&held[..read]),
            Err(error) if error.kind() == io::ErrorKind::Interrupted => {}
            Err(error) => return Err(error),
        }
    }

    let mut said = String::new();

    for byte in sum.finalize() {
        write!(said, "{byte:02x}").ok();
    }

    Ok(said)
}

fn line_of(path: &Path, name: &str) -> Result<String> {
    let sum = summed(path).map_err(|source| Error::Summing {
        path: path.to_owned(),
        source,
    })?;

    Ok(format!("{sum}  {name}\n"))
}

pub(crate) fn sums_written(folder: &Path, files: &[PathBuf]) -> Result<PathBuf> {
    let mut named: Vec<(String, &PathBuf)> = files
        .iter()
        .filter_map(|file| Some((named_within(folder, file)?, file)))
        .collect();

    named.sort();

    let lines = named
        .into_iter()
        .map(|(name, file)| line_of(file, &name))
        .collect::<Result<String>>()?;
    let path = folder.join(SUMS);

    write_whole(&path, &[lines.as_bytes()]).map_err(|source| Error::Asset { source })?;

    Ok(path)
}

pub(crate) fn sum_written_beside(file: &Path) -> Result<PathBuf> {
    let name = file.file_name().unwrap_or_default().to_string_lossy();
    let line = line_of(file, &name)?;
    let path = file.with_file_name(format!("{name}{SUM_OF_ONE_FILE}"));

    write_whole(&path, &[line.as_bytes()]).map_err(|source| Error::Asset { source })?;

    Ok(path)
}
