#[path = "src/aspect.rs"]
mod aspect;
#[path = "src/brushed/fit.rs"]
mod brushed;
#[path = "src/sheen/fit.rs"]
mod fit;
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
use brushed::{LOST, NEARER, SHARE_ALONG};
use fit::{Fitted, GIVEN, LEANT, LEAST_COSINE, LEAST_ROUGHNESS, NARROWED};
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
const SHEEN_MODULE: &str = "generated/sheen.slang";
const BRUSHED_MODULE: &str = "generated/brushed.slang";
const VOCABULARY: &str = "laurus_vk::shader";
const WITHOUT_CODES: &str = "plain";
const WITH_CODES: &str = "coded";
const LAUNCHED: &str = "launched";
const WITH_HOLES: &str = "holing";
const HOLED: &str = "holed";
const ANSWERS: &str = "answered";
const SOURCE: &str = "slang";
const COMPUTES: &str = "[shader(\"compute\")]\n[numthreads(";
const LAUNCHES: &str = "[shader(\"raygeneration\")]\n";
const GIVEN_WHETHER_READ_OR_NOT: &str = "wanted";
const PACKED: &str = "lz4";
const THAT_MEET_SURFACES: [&str; 11] = [
    "basked", "beyond", "bounced", "fogged", "followed", "glazed", "glinted", "probed", "seeped",
    "surface", "traced",
];
const THAT_ASK_WHERE_HOLES_ARE: [&str; 11] = [
    "bathed",
    "cut",
    "flown",
    "holed",
    "lit",
    "pierced",
    "plumbed",
    "reused",
    "roofed",
    "silhouette",
    "sunk",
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
    let held = held.as_ref();

    if fs::read(path).ok().as_deref() == Some(held) {
        return Ok(());
    }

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

fn rows_of(name: &str, fitted: &Fitted) -> String {
    let rows = fitted.map(|row| {
        let each = row.map(|one| format!("{one:.6}"));

        format!("    float4({})", each.join(", "))
    });

    format!(
        "public static const float4x4 {name} = float4x4(\n{});\n",
        rows.join(",\n")
    )
}

fn brushed() -> String {
    [
        format!(
            "module brushed;\n\npublic static const float SHARE_OF_THE_GRAIN = {SHARE_ALONG:?};\n"
        ),
        rows_of("LOST", &LOST),
        rows_of("NEARER", &NEARER),
    ]
    .concat()
}

fn sheen() -> String {
    let least = |name: &str, least: f64| format!("public static const float {name} = {least:?};\n");

    [
        "module sheen;\n\n".to_owned(),
        least("LEAST_ROUGHNESS_OF_A_SHEEN", LEAST_ROUGHNESS),
        least("LEAST_COSINE_OF_A_SHEEN", LEAST_COSINE),
        rows_of("NARROWED", &NARROWED),
        rows_of("LEANT", &LEANT),
        rows_of("GIVEN", &GIVEN),
    ]
    .concat()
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

fn read(path: &Path) -> Result<String, Error> {
    fs::read_to_string(path).map_err(|source| Error::Reading {
        path: path.to_owned(),
        source,
    })
}

fn staged(sources: &Path, launched: &Path, holed: &Path) -> Result<(), Error> {
    let own = sources.join(LAUNCHED);

    for program in THAT_MEET_SURFACES.into_iter().chain([ANSWERS]) {
        let name = Path::new(program).with_extension(SOURCE);
        let into = launched.join(&name);

        if own.join(&name).exists() {
            written(&into, read(&own.join(&name))?)?;

            continue;
        }

        let path = sources.join(&name);
        let text = as_a_launch(&read(&path)?).ok_or(Error::BeginsAnotherWay { path })?;

        written(&into, text)?;
    }

    for program in THAT_ASK_WHERE_HOLES_ARE {
        let name = Path::new(program).with_extension(SOURCE);

        written(&holed.join(&name), read(&sources.join(&name))?)?;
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

fn takes_the_place_of(plain: &Program, other: &Program) -> bool {
    let names = |program: &Program| -> Vec<String> {
        program
            .entries
            .iter()
            .map(|entry| entry.name.clone())
            .collect()
    };

    finds_all_it_reaches(plain, other)
        && names(plain) == names(other)
        && plain.push_constant_bytes == other.push_constant_bytes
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
    written(&generated.join(SHEEN_MODULE), sheen())?;
    written(&generated.join(BRUSHED_MODULE), brushed())?;

    let [without_codes, with_codes, with_holes] =
        [WITHOUT_CODES, WITH_CODES, WITH_HOLES].map(|variant| sources.join(variant));
    let [coded, launched] = [WITH_CODES, LAUNCHED].map(|folder| out.join(folder));
    let [holing, holed] = [WITH_HOLES, HOLED].map(|folder| out.join(folder));

    staged(&sources, &launched, &holed)?;

    let variant = |from: &Path, into: &Path, own: &Path| {
        laurus_shader::build(&Request {
            also_imported_from: &[&sources, own, &generated],
            write_mirror: false,
            ..Request::new(from, into, VOCABULARY)
        })
    };
    let built = thread::scope(|scope| {
        let with_codes = scope.spawn(|| variant(&launched, &coded, &with_codes));
        let with_holes = scope.spawn(|| variant(&holed, &holing, &with_holes));
        let without = laurus_shader::build(&Request {
            also_imported_from: &[&without_codes, &generated],
            ..Request::new(&sources, &out.join(BUILT_INTO), VOCABULARY)
        });

        let [with_codes, with_holes] = [with_codes, with_holes]
            .map(|built| built.join().unwrap_or_else(|why| panic::resume_unwind(why)));

        [without, with_codes, with_holes]
    });
    let [plain, with_codes, with_holes] =
        built.map(|built| built.map_err(|source| Error::Shaders { source }));

    let [plain, with_codes, with_holes] = [plain?, with_codes?, with_holes?];
    let answers = with_codes
        .programs
        .iter()
        .find(|program| program.name == ANSWERS)
        .ok_or(Error::NothingAnswers)?;
    let plain_of = |name: &str| plain.programs.iter().find(|plain| plain.name == name);

    let launches = with_codes.programs.iter().map(|program| {
        let is_as_before = program.name == ANSWERS
            || plain_of(&program.name).is_some_and(|plain| {
                takes_the_place_of(plain, program) && finds_all_it_reaches(plain, answers)
            });

        (&coded, program, is_as_before)
    });
    let holes = with_holes.programs.iter().map(|program| {
        let is_as_before =
            plain_of(&program.name).is_some_and(|plain| takes_the_place_of(plain, program));

        (&holing, program, is_as_before)
    });

    let mut to_pack = Vec::new();

    for (into, program, is_as_before) in launches.chain(holes) {
        if !is_as_before {
            return Err(Error::BindsSomethingElse {
                program: program.name.clone(),
            });
        }

        to_pack.push((into.join(&program.name).with_extension(PACKED), program));
    }

    let workers = thread::available_parallelism()
        .map_or(2, |threads| (threads.get() / 2).clamp(1, 6))
        .min(to_pack.len().max(1));
    let chunk = to_pack.len().div_ceil(workers).max(1);

    thread::scope(|scope| {
        let handles: Vec<_> = to_pack
            .chunks(chunk)
            .map(|group| {
                scope.spawn(move || -> Result<(), Error> {
                    for (path, program) in group {
                        written(path, packed(program))?;
                    }

                    Ok(())
                })
            })
            .collect();

        for handle in handles {
            handle
                .join()
                .unwrap_or_else(|why| panic::resume_unwind(why))?;
        }

        Ok::<(), Error>(())
    })?;

    for own in [LAUNCHED, WITH_CODES, WITH_HOLES] {
        println!("cargo::rerun-if-changed={}", sources.join(own).display());
    }

    for read in plain
        .read
        .iter()
        .chain(&with_codes.read)
        .chain(&with_holes.read)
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
