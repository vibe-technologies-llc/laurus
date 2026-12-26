use std::{
    fs,
    ops::Deref,
    path::Path,
    process::Command,
    thread,
    time::{Duration, SystemTime},
};

use laurus_fuzz::Scratch;
use laurus_shader::{
    Binding, Built, Count, Entry, Error, Field, Kind, Program, Request, Scalar, Shape, Stage,
    Struct, Unmirrored, build,
};

use crate::{fixture, scratch};

const VOCABULARY: &str = "crate::vocabulary";
const LONGER_THAN_A_CLOCK_OF_FILES_TICKS: Duration = Duration::from_millis(20);

struct BuiltIn {
    built: Built,
    _out: Scratch,
}

impl Deref for BuiltIn {
    type Target = Built;

    fn deref(&self) -> &Built {
        &self.built
    }
}

fn built(folder: &str) -> Result<BuiltIn, Error> {
    let out = scratch();
    let built = build(&Request::new(&fixture(folder), out.folder(), VOCABULARY))?;

    Ok(BuiltIn { built, _out: out })
}

fn program<'a>(built: &'a Built, name: &str) -> &'a Program {
    built
        .programs
        .iter()
        .find(|program| program.name == name)
        .expect("the program")
}

fn laid<'a>(built: &'a Built, name: &str) -> &'a Struct {
    built.structs.get(name).expect("the struct")
}

fn named(name: &str, shape: Shape, offset: u32) -> Field {
    Field::Named {
        name: name.to_owned(),
        shape,
        offset,
    }
}

fn bound(name: &str, set: u32, binding: u32, kind: Kind, count: Count) -> Binding {
    Binding {
        name: name.to_owned(),
        set,
        binding,
        kind,
        count,
        used: true,
    }
}

fn entry(name: &str, stage: Stage) -> Entry {
    Entry {
        name: name.to_owned(),
        stage,
    }
}

#[test]
fn every_program_of_the_folder_is_built_and_no_imported_module_is() {
    let built = built("shaders").expect("shaders that build");
    let names: Vec<&str> = built
        .programs
        .iter()
        .map(|program| program.name.as_str())
        .collect();

    assert_eq!(names, ["gather", "surface", "trace"]);
}

#[test]
fn entry_points_are_read_with_their_stages_ray_tracing_included() {
    let built = built("shaders").expect("shaders that build");

    assert_eq!(
        program(&built, "surface").entries,
        [
            entry("vertexMain", Stage::Vertex),
            entry("fragmentMain", Stage::Fragment)
        ]
    );
    assert_eq!(
        program(&built, "trace").entries,
        [
            entry("rayGen", Stage::RayGeneration),
            entry("missed", Stage::Miss),
            entry("struck", Stage::ClosestHit),
        ]
    );
    assert_eq!(
        program(&built, "gather").entries,
        [entry("computeMain", Stage::Compute { group: [8, 4, 1] })]
    );
}

#[test]
fn every_parameter_becomes_a_binding_of_its_kind_in_its_set() {
    let built = built("shaders").expect("shaders that build");

    assert_eq!(
        program(&built, "surface").bindings,
        [
            bound("view", 0, 0, Kind::UniformBuffer, Count::One),
            bound("textures", 0, 1, Kind::SampledImage, Count::Unbounded),
            bound("smooth", 0, 2, Kind::Sampler, Count::One),
            bound(
                "lights",
                1,
                0,
                Kind::StorageBuffer { written: false },
                Count::One
            ),
        ]
    );
    assert_eq!(
        program(&built, "trace").bindings,
        [
            bound("scene", 0, 0, Kind::AccelerationStructure, Count::One),
            bound("target", 0, 1, Kind::StorageImage, Count::One),
            bound("sky", 0, 2, Kind::CombinedImageSampler, Count::One),
            bound(
                "chosen",
                0,
                3,
                Kind::StorageBuffer { written: true },
                Count::One
            ),
            bound("four", 0, 4, Kind::SampledImage, Count::Many(4)),
        ]
    );
}

#[test]
fn a_parameter_no_entry_reads_is_bound_and_marked_unused() {
    let built = built("shaders").expect("shaders that build");
    let used = program(&built, "gather")
        .bindings
        .iter()
        .map(|bound| (bound.name.as_str(), bound.used))
        .collect::<Vec<_>>();

    assert_eq!(
        used,
        [("gathered", true), ("type", true), ("unread", false)]
    );
}

#[test]
fn push_constants_are_sized_by_their_struct_and_absent_where_there_are_none() {
    let built = built("shaders").expect("shaders that build");

    assert_eq!(program(&built, "surface").push_constant_bytes, 20);
    assert_eq!(program(&built, "trace").push_constant_bytes, 0);
}

#[test]
fn a_struct_is_laid_out_as_the_compiler_laid_it_with_its_padding_spelled_out() {
    let built = built("shaders").expect("shaders that build");
    let light = Struct {
        name: "Light".to_owned(),
        fields: vec![
            named(
                "position",
                Shape::Vector {
                    of: Scalar::F32,
                    count: 3,
                },
                0,
            ),
            named("radius", Shape::Scalar(Scalar::F32), 12),
            named(
                "colour",
                Shape::Vector {
                    of: Scalar::F32,
                    count: 3,
                },
                16,
            ),
            named("flags", Shape::Scalar(Scalar::U32), 28),
        ],
        bytes: 32,
        alignment: 4,
    };
    let view = laid(&built, "View");

    assert_eq!(laid(&built, "Light"), &light);
    assert_eq!(view.alignment, 8);
    assert_eq!(view.bytes % 8, 0);
    assert!(view.fields.contains(&named(
        "worldFromObject",
        Shape::Matrix {
            of: Scalar::F32,
            rows: 3,
            columns: 4
        },
        64
    )));
    assert!(
        view.fields
            .contains(&named("flipped", Shape::Scalar(Scalar::Bool), 132))
    );
    assert!(
        view.fields
            .contains(&named("bias", Shape::Scalar(Scalar::I16), 136))
    );
    assert!(view.fields.contains(&Field::Padding {
        offset: 138,
        bytes: 6
    }));
    assert!(
        view.fields
            .contains(&named("time", Shape::Scalar(Scalar::F64), 144))
    );
    assert!(
        view.fields
            .contains(&named("sun", Shape::Struct("Light".to_owned()), 152))
    );
    assert!(view.fields.contains(&named(
        "weights",
        Shape::Array {
            of: Box::new(Shape::Scalar(Scalar::F32)),
            count: 5
        },
        184
    )));
    assert_eq!(
        view.fields.last(),
        Some(&Field::Padding {
            offset: 204,
            bytes: 4
        })
    );
}

#[test]
fn a_struct_two_programs_share_is_declared_once() {
    let built = built("shaders").expect("shaders that build");
    let mirror = fs::read_to_string(&built.mirror).expect("the mirror");

    assert_eq!(mirror.matches("pub struct Light {").count(), 1);
    assert!(!built.structs.contains_key("Varying"));
}

#[test]
fn every_source_read_is_reported_the_imported_module_too() {
    let built = built("shaders").expect("shaders that build");
    let read = |name: &str| built.read.iter().any(|path| path.ends_with(name));

    assert!(read("surface.slang"));
    assert!(read("trace.slang"));
    assert!(read("shared/lighting.slang"));
    assert!(built.read.contains(&fixture("shaders")));
}

#[test]
fn the_mirror_compiles_and_its_layout_assertions_hold() {
    let built = built("shaders").expect("shaders that build");
    let out = built.mirror.parent().expect("the folder built into");
    let harness = out.join("harness.rs");

    fs::write(
        &harness,
        format!(
            "#![forbid(unsafe_code)]\npub mod vocabulary {{ include!({:?}); }}\npub mod shaders {{ include!({:?}); }}\npub const NAMED: [vocabulary::Binding; 2] = [shaders::gather::bound::GATHERED, shaders::gather::bound::TYPE];\n",
            fixture("fixtures").join("vocabulary.rs"),
            built.mirror
        ),
    )
    .expect("a harness");

    let compiled = Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--crate-name",
            "mirror",
        ])
        .args(["-D", "warnings", "--out-dir"])
        .arg(out)
        .arg(&harness)
        .output()
        .expect("rustc");

    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );
}

#[test]
fn a_layout_assertion_that_is_wrong_stops_the_mirror_from_compiling() {
    let built = built("shaders").expect("shaders that build");
    let out = built.mirror.parent().expect("the folder built into");
    let mirror = fs::read_to_string(&built.mirror).expect("the mirror");
    let harness = out.join("harness.rs");

    assert!(mirror.contains("offset_of!(Light, colour) == 16"));

    fs::write(
        out.join("wrong.rs"),
        mirror.replace(
            "offset_of!(Light, colour) == 16",
            "offset_of!(Light, colour) == 12",
        ),
    )
    .expect("a mirror made wrong");
    fs::write(
        &harness,
        format!(
            "pub mod vocabulary {{ include!({:?}); }}\npub mod shaders {{ include!({:?}); }}\n",
            fixture("fixtures").join("vocabulary.rs"),
            out.join("wrong.rs")
        ),
    )
    .expect("a harness");

    let compiled = Command::new("rustc")
        .args([
            "--edition",
            "2024",
            "--crate-type",
            "lib",
            "--crate-name",
            "mirror",
            "--out-dir",
        ])
        .arg(out)
        .arg(&harness)
        .output()
        .expect("rustc");

    assert!(!compiled.status.success());
}

#[test]
fn a_shader_that_does_not_compile_is_named() {
    let refused = built("broken").err();

    assert!(
        matches!(&refused, Some(Error::DoesNotCompile { program, .. }) if program.ends_with("wrong.slang")),
        "{refused:?}"
    );
}

#[test]
fn a_program_whose_name_cannot_be_a_module_is_refused() {
    let refused = built("misnamed").err();

    assert!(
        matches!(&refused, Some(Error::ProgramName { path }) if path.ends_with("Bad-Name.slang")),
        "{refused:?}"
    );
}

#[test]
fn a_struct_laid_out_two_ways_under_one_name_is_refused() {
    let refused = built("differing").err();

    assert!(
        matches!(&refused, Some(Error::StructDiffers { name }) if name == "Shared"),
        "{refused:?}"
    );
}

#[test]
fn a_compiler_that_is_not_installed_is_said_with_its_remedy() {
    let sources = fixture("shaders");
    let out = scratch();

    let request = Request {
        compiler: Path::new("slangc-that-is-not-installed"),
        ..Request::new(&sources, out.folder(), VOCABULARY)
    };
    let refused = build(&request).err();

    assert!(
        matches!(refused, Some(Error::CompilerMissing)),
        "{refused:?}"
    );
    assert!(Error::CompilerMissing.to_string().contains("shader-slang"));
}

#[test]
fn a_folder_that_is_not_there_is_an_error_that_names_it() {
    let refused = built("no-such-folder").err();

    assert!(
        matches!(&refused, Some(Error::Io { path, .. }) if path.ends_with("no-such-folder")),
        "{refused:?}"
    );
}

#[test]
fn what_cannot_be_mirrored_says_why() {
    assert_eq!(
        Error::FieldNotMirrored {
            strukt: "View".to_owned(),
            field: "half".to_owned(),
            why: Unmirrored::ScalarWithoutARustType,
        }
        .to_string(),
        "View.half has no mirror in Rust: its scalar type has no Rust counterpart"
    );
}

#[test]
fn a_module_is_found_in_a_folder_named_beside_the_sources() {
    let sources = fixture("importing");
    let elsewhere = fixture("elsewhere");
    let out = scratch();

    let alone = build(&Request::new(&sources, out.folder(), VOCABULARY)).err();
    let together = build(&Request {
        also_imported_from: &[&elsewhere],
        ..Request::new(&sources, out.folder(), VOCABULARY)
    })
    .expect("a program that finds its module");

    assert!(
        matches!(&alone, Some(Error::DoesNotCompile { program, .. }) if program.ends_with("tinted.slang")),
        "{alone:?}"
    );
    assert!(
        together
            .read
            .iter()
            .any(|read| read.ends_with("generated/tint.slang")),
        "{:?}",
        together.read
    );
}

#[test]
fn the_bytes_of_a_mirror_are_its_fields_at_their_offsets() {
    let built = built("shaders").expect("shaders that build");
    let out = built.mirror.parent().expect("the folder built into");
    let harness = out.join("laid.rs");

    fs::write(
        &harness,
        format!(
            r"#![forbid(unsafe_code)]
#![allow(dead_code)]
mod vocabulary {{ include!({:?}); }}
mod shaders {{ include!({:?}); }}

fn main() {{
    let mut view = shaders::View::ZEROED;

    view.clip_from_world[1][2] = 7.0;
    view.flipped = 0x0102_0304;
    view.bias = -2;
    view.time = 1.5;
    view.sun.radius = 2.0;
    view.weights = [1.0, 2.0, 3.0, 4.0, 5.0];

    let bytes = view.bytes();

    assert_eq!(bytes.len(), 208);
    assert_eq!(bytes[24..28], 7.0_f32.to_ne_bytes());
    assert_eq!(bytes[132..136], 0x0102_0304_u32.to_ne_bytes());
    assert_eq!(bytes[136..138], (-2_i16).to_ne_bytes());
    assert_eq!(bytes[138..144], [0; 6]);
    assert_eq!(bytes[144..152], 1.5_f64.to_ne_bytes());
    assert_eq!(bytes[164..168], 2.0_f32.to_ne_bytes());
    assert_eq!(bytes[184..188], 1.0_f32.to_ne_bytes());
    assert_eq!(bytes[200..204], 5.0_f32.to_ne_bytes());
    assert_eq!(bytes.iter().filter(|byte| **byte != 0).count(), 20);
    assert_eq!(shaders::View::ZEROED.bytes(), [0; 208]);
}}
",
            fixture("fixtures").join("vocabulary.rs"),
            built.mirror
        ),
    )
    .expect("a harness");

    let compiled = Command::new("rustc")
        .args(["--edition", "2024", "--crate-name", "laid"])
        .args(["-D", "warnings", "--out-dir"])
        .arg(out)
        .arg(&harness)
        .output()
        .expect("rustc");

    assert!(
        compiled.status.success(),
        "{}",
        String::from_utf8_lossy(&compiled.stderr)
    );

    let ran = Command::new(out.join("laid"))
        .output()
        .expect("the harness");

    assert!(
        ran.status.success(),
        "{}",
        String::from_utf8_lossy(&ran.stderr)
    );
}

#[test]
fn a_specialization_constant_is_no_binding_and_leaves_the_program_as_it_was() {
    let built = built("specialized").expect("shaders that build");

    assert_eq!(
        program(&built, "counting").bindings,
        [bound(
            "counted",
            0,
            0,
            Kind::StorageBuffer { written: true },
            Count::One
        )]
    );
}

fn when_each_was_written(out: &Path) -> Vec<SystemTime> {
    ["plain.spv", "tinted.spv"]
        .map(|name| {
            fs::metadata(out.join(name))
                .and_then(|found| found.modified())
                .expect("when it was written")
        })
        .to_vec()
}

#[test]
fn only_a_program_whose_sources_changed_is_compiled_again() {
    let folder = scratch();
    let [sources, elsewhere, out] = ["sources", "elsewhere", "out"].map(|name| folder.path(name));
    let shade = elsewhere.join("shade.slang");
    let writes = |shade_of_grey: &str| {
        fs::write(
            &shade,
            format!("module shade;\npublic static const float GREY = {shade_of_grey};\n"),
        )
        .expect("a module");
    };
    let program = |brings: &str, colour: &str| {
        format!(
            "{brings}\n[shader(\"fragment\")]\nfloat4 fragmentMain() : SV_Target {{ return {colour}; }}\n"
        )
    };

    for folder in [&sources, &elsewhere] {
        fs::create_dir_all(folder).expect("a folder");
    }

    writes("0.25");
    fs::write(sources.join("plain.slang"), program("", "0.5")).expect("a program");
    fs::write(
        sources.join("tinted.slang"),
        program("import shade;", "GREY"),
    )
    .expect("a program");

    let builds = || {
        build(&Request {
            also_imported_from: &[&elsewhere],
            ..Request::new(&sources, &out, VOCABULARY)
        })
        .expect("programs that build")
    };

    thread::sleep(LONGER_THAN_A_CLOCK_OF_FILES_TICKS);

    let first = builds();
    let written = when_each_was_written(&out);

    thread::sleep(LONGER_THAN_A_CLOCK_OF_FILES_TICKS);

    let again = builds();
    let written_again = when_each_was_written(&out);

    writes("0.75");
    thread::sleep(LONGER_THAN_A_CLOCK_OF_FILES_TICKS);

    let changed = builds();
    let written_once_changed = when_each_was_written(&out);

    assert_eq!(again, first);
    assert_eq!(written_again, written);
    assert_eq!(changed.programs[0], first.programs[0]);
    assert_ne!(changed.programs[1].spirv, first.programs[1].spirv);
    assert_eq!(written_once_changed[0], written[0]);
    assert_ne!(written_once_changed[1], written[1]);
}

#[test]
fn a_program_compiled_into_what_was_spoiled_since_is_compiled_again() {
    let out = scratch();
    let sources = fixture("shaders");

    let request = Request::new(&sources, out.folder(), VOCABULARY);

    let first = build(&request).expect("shaders that build");

    fs::write(out.path("gather.spv"), b"cut short").expect("a spoiled file");

    let again = build(&request).expect("shaders that build again");

    assert_eq!(again, first);
}
