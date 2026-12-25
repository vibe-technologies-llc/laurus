use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use rayon::prelude::*;

use crate::{
    error::{Error, Op, Result},
    kept::Bench,
    mirror,
    names::names_a_module,
    program::{Program, Structs},
    reflection::Reflection,
    slangc::{self, Compiled},
    spirv::{self, EntryPoint, Slot},
};

const SOURCE: &str = "slang";
const MIRROR: &str = "shaders.rs";

#[derive(Clone, Copy, Debug)]
pub struct Request<'a> {
    pub sources: &'a Path,
    pub also_imported_from: &'a [&'a Path],
    pub out: &'a Path,
    pub vocabulary: &'a str,
    pub compiler: &'a Path,
    pub write_mirror: bool,
}

impl<'a> Request<'a> {
    pub fn new(sources: &'a Path, out: &'a Path, vocabulary: &'a str) -> Self {
        Self {
            sources,
            also_imported_from: &[],
            out,
            vocabulary,
            compiler: Path::new(slangc::ON_PATH),
            write_mirror: true,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    pub programs: Vec<Program>,
    pub structs: Structs,
    pub mirror: PathBuf,
    pub read: BTreeSet<PathBuf>,
}

fn programs_in(sources: &Path) -> Result<BTreeSet<PathBuf>> {
    let listed = fs::read_dir(sources).map_err(Op::Listing.failed_on(sources))?;
    let mut programs = BTreeSet::new();

    for entry in listed {
        let path = entry.map_err(Op::Listing.failed_on(sources))?.path();

        if path.is_file()
            && path
                .extension()
                .is_some_and(|extension| extension == SOURCE)
        {
            programs.insert(path);
        }
    }

    Ok(programs)
}

struct Described {
    stem: String,
    compiled: Compiled,
    words: Vec<u32>,
    entry_points: Vec<EntryPoint>,
    slots: BTreeSet<Slot>,
    reflection: Reflection,
}

fn described(bench: &Bench<'_>, source: &Path) -> Result<Described> {
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| names_a_module(stem))
        .ok_or_else(|| Error::ProgramName {
            path: source.to_owned(),
        })?;

    let compiled = bench.compiled(source, stem)?;

    let not_spirv = || Error::NotSpirv {
        path: compiled.spirv.clone(),
    };
    let bytes = fs::read(&compiled.spirv).map_err(Op::Reading.failed_on(&compiled.spirv))?;

    let words = spirv::words(&bytes).ok_or_else(not_spirv)?;
    let entry_points = spirv::entry_points(&words).ok_or_else(not_spirv)?;
    let slots = spirv::slots(&words).ok_or_else(not_spirv)?;

    let reflected =
        fs::read(&compiled.reflection).map_err(Op::Reading.failed_on(&compiled.reflection))?;
    let reflection = serde_json::from_slice(&reflected).map_err(|source| Error::Reflection {
        path: compiled.reflection.clone(),
        source: Box::new(source),
    })?;

    Ok(Described {
        stem: stem.to_owned(),
        compiled,
        words,
        entry_points,
        slots,
        reflection,
    })
}

pub fn build(request: &Request<'_>) -> Result<Built> {
    fs::create_dir_all(request.out).map_err(Op::Writing.failed_on(request.out))?;

    let mut structs = Structs::new();
    let mut programs = Vec::new();
    let mut read = BTreeSet::from([request.sources.to_owned()]);

    let sources: Vec<PathBuf> = programs_in(request.sources)?.into_iter().collect();

    let imported_from = [request.sources]
        .into_iter()
        .chain(request.also_imported_from.iter().copied())
        .collect();
    let bench = Bench::new(request.compiler, imported_from, request.out)?;

    let described: Vec<Result<Described>> = rayon::ThreadPoolBuilder::new()
        .num_threads(
            std::thread::available_parallelism()
                .map_or(2, |threads| (threads.get() / 2).clamp(1, 6)),
        )
        .build()
        .map_or_else(
            |_| {
                sources
                    .iter()
                    .map(|source| described(&bench, source))
                    .collect()
            },
            |pool| {
                pool.install(|| {
                    sources
                        .par_iter()
                        .with_max_len(1)
                        .map(|source| described(&bench, source))
                        .collect()
                })
            },
        );

    for described in described {
        let Described {
            stem,
            compiled,
            words,
            entry_points,
            slots,
            reflection,
        } = described?;

        programs.push(Program::read(
            &stem,
            words,
            entry_points,
            &slots,
            &reflection,
            &mut structs,
        )?);
        read.extend(compiled.read);
    }

    let mirror = request.out.join(MIRROR);

    if request.write_mirror {
        let written = mirror::written(&programs, &structs, request.vocabulary);

        if fs::read(&mirror).ok().as_deref() != Some(written.as_bytes()) {
            fs::write(&mirror, written).map_err(Op::Writing.failed_on(&mirror))?;
        }
    }

    Ok(Built {
        programs,
        structs,
        mirror,
        read,
    })
}
