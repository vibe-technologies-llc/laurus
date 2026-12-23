#[path = "src/aspect.rs"]
mod aspect;
#[path = "src/stillness.rs"]
mod stillness;

use std::{
    env,
    error::Error as _,
    fs, io, panic,
    path::{Path, PathBuf},
    process::ExitCode,
    thread,
};

use aspect::Aspect;
use laurus_shader::{Binding, Program, Request};
use lz4_flex::block::compress_prepend_size;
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
const WITHOUT_CODES: &str = "plain";
const WITH_CODES: &str = "coded";
const LAUNCHED: &str = "launched";
const ANSWERS: &str = "answered";
const SOURCE: &str = "slang";
const COMPUTES: &str = "[shader(\"compute\")]\n[numthreads(";
const LAUNCHES: &str = "[shader(\"raygeneration\")]\n";
const GIVEN_WHETHER_READ_OR_NOT: &str = "wanted";
const PACKED: &str = "lz4";
const THAT_MEET_SURFACES: [&str; 9] = [
    "basked", "beyond", "bounced", "fogged", "glazed", "glinted", "probed", "surface", "traced",
];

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
    #[error("{} could not be read", path.display())]
    Reading {
        path: PathBuf,
        #[source]
        source: io::Error,
    },
    #[error("{} begins in a way no launch is written of", path.display())]
    BeginsAnotherWay { path: PathBuf },
    #[error("{program} reaches for something else once materials have codes of their own")]
    BindsSomethingElse { program: String },
    #[error("nothing answers what a material's code is asked")]
    NothingAnswers,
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

fn written(path: &Path, held: impl AsRef<[u8]>) -> Result<(), Error> {
    let writing = |source| Error::Writing {
        path: path.to_owned(),
        source,
    };

    if let Some(folder) = path.parent() {
        fs::create_dir_all(folder).map_err(writing)?;
    }

    fs::write(path, held).map_err(writing)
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

fn thread_said_by(taken: &str, group: &str) -> Option<String> {
    let across = group.strip_suffix(", 1, 1");

    let said = taken
        .split(',')
        .map(|one| {
            let (name, means) = one.trim().split_once(" : ")?;

            let worked_out = match (means, across) {
                ("SV_DispatchThreadID", _) => "DispatchRaysIndex()".to_owned(),
                ("SV_GroupID", _) => format!("DispatchRaysIndex() / uint3({group})"),

                ("SV_GroupIndex", Some(across)) => {
                    format!("DispatchRaysIndex().x % {across}")
                }

                _ => return None,
            };

            Some(format!("    {name} = {worked_out};\n"))
        })
        .collect::<Option<Vec<_>>>()?;

    Some(said.concat())
}

fn as_a_launch(text: &str) -> Option<String> {
    let mut parts = text.split(COMPUTES);

    let mut written = parts.next()?.to_owned();

    for part in parts {
        let (group, rest) = part.split_once(")]\nvoid ")?;
        let (name, rest) = rest.split_once('(')?;
        let (taken, rest) = rest.split_once(")\n{\n")?;

        let said = thread_said_by(taken, group)?;

        written.push_str(&format!("{LAUNCHES}void {name}()\n{{\n{said}\n{rest}"));
    }

    Some(written)
}

fn staged(sources: &Path, launched: &Path) -> Result<(), Error> {
    let own = sources.join(LAUNCHED);

    for program in THAT_MEET_SURFACES.into_iter().chain([ANSWERS]) {
        let name = Path::new(program).with_extension(SOURCE);
        let into = launched.join(&name);
        let read = |path: &Path| {
            fs::read_to_string(path).map_err(|source| Error::Reading {
                path: path.to_owned(),
                source,
            })
        };

        if own.join(&name).exists() {
            written(&into, read(&own.join(&name))?)?;

            continue;
        }

        let path = sources.join(&name);
        let text = as_a_launch(&read(&path)?).ok_or(Error::BeginsAnotherWay { path })?;

        written(&into, text)?;
    }

    Ok(())
}

fn finds_all_it_reaches(within: &Program, reaching: &Program) -> bool {
    let bound = |binding: &Binding| (binding.set, binding.binding, binding.kind, binding.count);

    reaching.bindings.iter().filter(|one| one.used).all(|one| {
        within.bindings.iter().any(|given| {
            let is_given = given.used || given.name == GIVEN_WHETHER_READ_OR_NOT;

            bound(given) == bound(one) && is_given
        })
    })
}

fn takes_the_place_of(plain: &Program, coded: &Program, answers: &Program) -> bool {
    let names = |program: &Program| -> Vec<String> {
        program
            .entries
            .iter()
            .map(|entry| entry.name.clone())
            .collect()
    };

    finds_all_it_reaches(plain, coded)
        && finds_all_it_reaches(plain, answers)
        && names(plain) == names(coded)
        && plain.push_constant_bytes == coded.push_constant_bytes
}

fn packed(program: &Program) -> Vec<u8> {
    let bytes: Vec<u8> = program
        .spirv
        .iter()
        .flat_map(|word| word.to_le_bytes())
        .collect();

    compress_prepend_size(&bytes)
}

fn built() -> Result<(), Error> {
    let out = told_by_cargo(OUT_DIR)?;
    let sources = told_by_cargo(MANIFEST_DIR)?.join(SOURCES);
    let generated = out.join(GENERATED_UNDER);

    written(
        &generated.join(COLOUR_MODULE),
        laurus_color::slang::constants(COLOUR_MODULE_NAME),
    )?;

    written(&generated.join(ASPECT_MODULE), aspects())?;
    written(&generated.join(STILLNESS_MODULE), stillness())?;

    let [without_codes, with_codes] =
        [WITHOUT_CODES, WITH_CODES].map(|variant| sources.join(variant));
    let [coded, launched] = [WITH_CODES, LAUNCHED].map(|folder| out.join(folder));

    staged(&sources, &launched)?;

    let built = thread::scope(|scope| {
        let with_codes = scope.spawn(|| {
            laurus_shader::build(&Request {
                also_imported_from: &[&sources, &with_codes, &generated],
                ..Request::new(&launched, &coded, VOCABULARY)
            })
        });
        let without = laurus_shader::build(&Request {
            also_imported_from: &[&without_codes, &generated],
            ..Request::new(&sources, &out.join(BUILT_INTO), VOCABULARY)
        });

        [
            without,
            with_codes
                .join()
                .unwrap_or_else(|why| panic::resume_unwind(why)),
        ]
    });
    let [plain, with_codes] = built.map(|built| built.map_err(|source| Error::Shaders { source }));

    let [plain, with_codes] = [plain?, with_codes?];
    let answers = with_codes
        .programs
        .iter()
        .find(|program| program.name == ANSWERS)
        .ok_or(Error::NothingAnswers)?;

    for program in &with_codes.programs {
        let is_as_before = program.name == ANSWERS
            || plain.programs.iter().any(|plain| {
                plain.name == program.name && takes_the_place_of(plain, program, answers)
            });

        if !is_as_before {
            return Err(Error::BindsSomethingElse {
                program: program.name.clone(),
            });
        }

        written(
            &coded.join(&program.name).with_extension(PACKED),
            packed(program),
        )?;
    }

    for own in [LAUNCHED, WITH_CODES] {
        println!("cargo::rerun-if-changed={}", sources.join(own).display());
    }

    for read in plain
        .read
        .union(&with_codes.read)
        .filter(|read| !read.starts_with(&out))
    {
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
