use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
};

use crate::{
    error::{Error, Op, Result},
    mirror,
    names::names_a_module,
    program::{Program, Structs},
    reflection::Reflection,
    slangc, spirv,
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
}

impl<'a> Request<'a> {
    pub fn new(sources: &'a Path, out: &'a Path, vocabulary: &'a str) -> Self {
        Self {
            sources,
            also_imported_from: &[],
            out,
            vocabulary,
            compiler: Path::new(slangc::ON_PATH),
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

fn built_program(
    request: &Request<'_>,
    source: &Path,
    structs: &mut Structs,
) -> Result<(Program, Vec<PathBuf>)> {
    let stem = source
        .file_stem()
        .and_then(|stem| stem.to_str())
        .filter(|stem| names_a_module(stem))
        .ok_or_else(|| Error::ProgramName {
            path: source.to_owned(),
        })?;
    let imported_from: Vec<&Path> = [request.sources]
        .into_iter()
        .chain(request.also_imported_from.iter().copied())
        .collect();

    let compiled = slangc::compile(request.compiler, source, stem, &imported_from, request.out)?;

    let not_spirv = || Error::NotSpirv {
        path: compiled.spirv.clone(),
    };
    let bytes = fs::read(&compiled.spirv).map_err(Op::Reading.failed_on(&compiled.spirv))?;

    let words = spirv::words(&bytes).ok_or_else(not_spirv)?;
    let entry_points = spirv::entry_points(&words).ok_or_else(not_spirv)?;
    let slots = spirv::slots(&words).ok_or_else(not_spirv)?;

    let described =
        fs::read(&compiled.reflection).map_err(Op::Reading.failed_on(&compiled.reflection))?;
    let reflection: Reflection =
        serde_json::from_slice(&described).map_err(|source| Error::Reflection {
            path: compiled.reflection.clone(),
            source: Box::new(source),
        })?;

    Ok((
        Program::read(stem, words, entry_points, &slots, &reflection, structs)?,
        compiled.read,
    ))
}

pub fn build(request: &Request<'_>) -> Result<Built> {
    fs::create_dir_all(request.out).map_err(Op::Writing.failed_on(request.out))?;

    let mut structs = Structs::new();
    let mut programs = Vec::new();
    let mut read = BTreeSet::from([request.sources.to_owned()]);

    for source in programs_in(request.sources)? {
        let (program, sources) = built_program(request, &source, &mut structs)?;

        programs.push(program);
        read.extend(sources);
    }

    let mirror = request.out.join(MIRROR);

    fs::write(
        &mirror,
        mirror::written(&programs, &structs, request.vocabulary),
    )
    .map_err(Op::Writing.failed_on(&mirror))?;

    Ok(Built {
        programs,
        structs,
        mirror,
        read,
    })
}
