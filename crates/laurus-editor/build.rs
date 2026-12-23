use std::{
    env,
    error::Error as _,
    fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
};

use lz4_flex::block::compress;

const OUT_DIR: &str = "OUT_DIR";
const MANIFEST_DIR: &str = "CARGO_MANIFEST_DIR";
const SCENES: &str = "../../scenes";
const STORED: &str = "scenes.lz4";
const LISTED: &str = "scenes.rs";

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("cargo did not say where {variable} is")]
    NotToldByCargo { variable: &'static str },
    #[error("{} could not be read", path.display())]
    Reading {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} could not be written", path.display())]
    Writing {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} is no name the editor could know a file by", path.display())]
    NotAName { path: PathBuf },
}

type Result<T> = std::result::Result<T, Error>;

fn told_by_cargo(variable: &'static str) -> Result<PathBuf> {
    env::var_os(variable)
        .map(PathBuf::from)
        .ok_or(Error::NotToldByCargo { variable })
}

fn files_in(folder: &Path, all: &mut Vec<PathBuf>) -> Result<()> {
    let reading = |source| Error::Reading {
        path: folder.to_owned(),
        source,
    };

    for entry in fs::read_dir(folder).map_err(reading)? {
        let entry = entry.map_err(reading)?;
        let path = entry.path();
        let is = entry.file_type().map_err(reading)?;

        if entry.file_name().as_encoded_bytes().starts_with(b".") {
            continue;
        }

        if is.is_dir() {
            files_in(&path, all)?;
        } else if is.is_file() {
            all.push(path);
        }
    }

    Ok(())
}

fn named_within(folder: &Path, path: &Path) -> Option<String> {
    let parts: Option<Vec<&str>> = path
        .strip_prefix(folder)
        .ok()?
        .iter()
        .map(|part| part.to_str())
        .collect();

    Some(parts?.join("/"))
}

fn written(path: PathBuf, bytes: &[u8]) -> Result<()> {
    fs::write(&path, bytes).map_err(|source| Error::Writing { path, source })
}

fn stored_with_the_editor() -> Result<()> {
    let scenes = told_by_cargo(MANIFEST_DIR)?.join(SCENES);
    let out = told_by_cargo(OUT_DIR)?;

    println!("cargo::rerun-if-changed=build.rs");
    println!("cargo::rerun-if-changed={}", scenes.display());

    let mut files = Vec::new();

    files_in(&scenes, &mut files)?;
    files.sort();

    let mut stored = Vec::new();
    let mut listed = "&[\n".to_owned();

    for path in files {
        let name =
            named_within(&scenes, &path).ok_or_else(|| Error::NotAName { path: path.clone() })?;
        let whole = fs::read(&path).map_err(|source| Error::Reading { path, source })?;

        let smaller = compress(&whole);
        let kept = if smaller.len() < whole.len() {
            &smaller
        } else {
            &whole
        };

        listed.push_str(&format!(
            "    ({name:?}, {}, {}),\n",
            whole.len(),
            kept.len()
        ));
        stored.extend_from_slice(kept);
    }

    listed.push_str("]\n");
    written(out.join(STORED), &stored)?;
    written(out.join(LISTED), listed.as_bytes())
}

fn main() -> ExitCode {
    let Err(error) = stored_with_the_editor() else {
        return ExitCode::SUCCESS;
    };

    eprintln!("the sample scenes could not be stored with the editor: {error}");

    let mut cause = error.source();

    while let Some(because) = cause {
        eprintln!("  because {because}");
        cause = because.source();
    }

    ExitCode::FAILURE
}
