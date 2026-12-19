use std::{
    env,
    error::Error as _,
    path::{Path, PathBuf},
    process::ExitCode,
};

const OUT_DIR: &str = "OUT_DIR";
const MANIFEST_DIR: &str = "CARGO_MANIFEST_DIR";
const SOURCES_OF_THE_TESTS: &str = "tests/shaders";
const VOCABULARY: &str = "laurus_vk::shader";

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("cargo did not say where {variable} is")]
    NotToldByCargo { variable: &'static str },
    #[error("the shaders the tests draw with did not build")]
    Shaders {
        #[source]
        source: laurus_shader::Error,
    },
}

fn told_by_cargo(variable: &'static str) -> Result<PathBuf, Error> {
    env::var_os(variable)
        .map(PathBuf::from)
        .ok_or(Error::NotToldByCargo { variable })
}

fn built(out: &Path, sources: &Path) -> Result<(), Error> {
    let built = laurus_shader::build(&laurus_shader::Request::new(sources, out, VOCABULARY))
        .map_err(|source| Error::Shaders { source })?;

    for read in &built.read {
        println!("cargo::rerun-if-changed={}", read.display());
    }

    Ok(())
}

fn main() -> ExitCode {
    let done = told_by_cargo(OUT_DIR).and_then(|out| {
        let manifest = told_by_cargo(MANIFEST_DIR)?;

        built(&out, &manifest.join(SOURCES_OF_THE_TESTS))
    });

    let Err(error) = done else {
        return ExitCode::SUCCESS;
    };
    let mut cause = error.source();

    eprintln!("laurus-vk: {error}");

    while let Some(below) = cause {
        eprintln!("  because {below}");
        cause = below.source();
    }

    ExitCode::FAILURE
}
