#[path = "src/aspect.rs"]
mod aspect;
#[path = "src/stillness.rs"]
mod stillness;

use std::{
    env,
    error::Error as _,
    fs, io,
    path::{Path, PathBuf},
    process::ExitCode,
};

use aspect::Aspect;
use stillness::Stillness;

const OUT_DIR: &str = "OUT_DIR";
const MANIFEST_DIR: &str = "CARGO_MANIFEST_DIR";
const SOURCES: &str = "shaders";
const BUILT_INTO: &str = "shaders";
const GENERATED_UNDER: &str = "slang";
const COLOUR_MODULE: &str = "generated/colour.slang";
const COLOUR_MODULE_NAME: &str = "colour";
const ASPECT_MODULE: &str = "generated/aspect.slang";
const STILLNESS_MODULE: &str = "generated/stillness.slang";
const VOCABULARY: &str = "laurus_vk::shader";

#[derive(Debug, thiserror::Error)]
enum Error {
    #[error("cargo did not say where {variable} is")]
    NotToldByCargo { variable: &'static str },
    #[error("{} could not be written", path.display())]
    Writing {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("the shaders did not build")]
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

fn written(path: &Path, text: &str) -> Result<(), Error> {
    let writing = |source| Error::Writing {
        path: path.to_owned(),
        source,
    };

    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(writing)?;
    }

    fs::write(path, text).map_err(writing)
}

fn aspects() -> String {
    let numbered = Aspect::ALL.map(|aspect| {
        let name = aspect.name().replace('-', "_").to_uppercase();

        format!(
            "public static const uint {name} = {};\n",
            aspect.in_a_shader()
        )
    });

    format!("module aspect;\n\n{}", numbered.concat())
}

fn stillness() -> String {
    let masks = Stillness::ALL.map(|stillness| {
        format!(
            "public static const uint {} = {};\n",
            stillness.name().to_uppercase(),
            stillness.mask()
        )
    });

    format!("module stillness;\n\n{}", masks.concat())
}

fn built() -> Result<(), Error> {
    let out = told_by_cargo(OUT_DIR)?;
    let sources = told_by_cargo(MANIFEST_DIR)?.join(SOURCES);
    let generated = out.join(GENERATED_UNDER);

    written(
        &generated.join(COLOUR_MODULE),
        &laurus_color::slang::constants(COLOUR_MODULE_NAME),
    )?;

    written(&generated.join(ASPECT_MODULE), &aspects())?;
    written(&generated.join(STILLNESS_MODULE), &stillness())?;

    let built = laurus_shader::build(&laurus_shader::Request {
        also_imported_from: &[&generated],
        ..laurus_shader::Request::new(&sources, &out.join(BUILT_INTO), VOCABULARY)
    })
    .map_err(|source| Error::Shaders { source })?;

    for read in built.read.iter().filter(|read| !read.starts_with(&out)) {
        println!("cargo::rerun-if-changed={}", read.display());
    }

    Ok(())
}

fn main() -> ExitCode {
    let Err(error) = built() else {
        return ExitCode::SUCCESS;
    };
    let mut cause = error.source();

    eprintln!("laurus-render: {error}");

    while let Some(below) = cause {
        eprintln!("  because {below}");
        cause = below.source();
    }

    ExitCode::FAILURE
}
