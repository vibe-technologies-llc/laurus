use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
    fs,
    path::Path,
};

use laurus_fuzz::Scratch;
use laurus_scene::{Material, Part as _};

use super::{Finding, Uses};
use crate::{
    gathered::Gathered,
    named::{FIELDS, NamedAs},
    project::Opened,
};

const fn ends_in(takes: NamedAs) -> &'static str {
    match takes {
        NamedAs::Model => "glb",
        NamedAs::Sound => "ogg",
        NamedAs::Script => "rhai",
        NamedAs::Picture => "png",
        NamedAs::Video => "webm",
        NamedAs::Font => "ttf",
        NamedAs::Sky => "exr",
        NamedAs::Table => "cube",
        NamedAs::Profile => "ies",
        NamedAs::Material | NamedAs::Effect => "toml",
        NamedAs::Shader => "slang",
    }
}

#[test]
fn an_export_and_a_check_miss_the_same_files_in_every_field_that_names_one() {
    let mut of_parts: BTreeMap<&str, String> = BTreeMap::new();
    let mut names = BTreeSet::new();

    for of in FIELDS {
        let file = format!("{}-{}.{}", of.part, of.field, ends_in(of.takes));

        writeln!(
            of_parts.entry(of.part).or_default(),
            "{} = \"{file}\"",
            of.field
        )
        .expect("a line");
        names.insert(file);
    }

    let of_a_material = of_parts.remove(Material::NAME).expect("fields");
    let mut scene = "laurus = \"scene\"\nversion = 1\n".to_owned();

    for (part, fields) in &of_parts {
        writeln!(scene, "\n[entities.of-{part}.{part}]\n{fields}").expect("a part");
    }

    scene.push_str(
        "\n[entities.lane]\nlane = { sets = \"picture.file\", keys = '0 \"set.png\"' }\n\
         \n[entities.scripted]\nscript.file = \"turns.rhai\"\n\
         \n[entities.dressed]\nmodel.wears = \"seat: worn.toml\"\n",
    );
    names.extend(["set.png", "played.ogg"].map(str::to_owned));

    let scratch = Scratch::made();
    let project = scratch.path("project");
    let sources = scratch.path("sources");

    fs::create_dir_all(project.join("scenes")).expect("a folder");

    scratch.write(
        "project/project.toml",
        b"laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"scenes/mill.toml\"\n",
    );
    scratch.write("project/scenes/mill.toml", scene.as_bytes());
    scratch.write(
        "project/worn.toml",
        format!("laurus = \"material\"\nversion = 1\n{of_a_material}").as_bytes(),
    );
    scratch.write(
        "project/turns.rhai",
        b"fn starts() {\n    play(\"played.ogg\", me.place.at, 60.0);\n}\n",
    );

    let opened = Opened::at(&project).expect("a project");
    let exported = Gathered::of(&opened, &sources, None).expect("what an export takes");
    let checked = missed(&project, &sources);

    assert_eq!(checked, names);
    assert_eq!(exported.missing, names);
}

fn missed(project: &Path, sources: &Path) -> BTreeSet<String> {
    Uses::of(project, sources)
        .expect("what uses what")
        .found
        .into_iter()
        .filter_map(|found| match found.is {
            Finding::NoSuchFile { file } => Some(file),
            _ => None,
        })
        .collect()
}
