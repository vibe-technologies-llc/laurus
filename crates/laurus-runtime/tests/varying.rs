use std::{fs, path::Path, time::Duration};

use laurus_asset::{Cutting, Library, Made, Plain, imported};
use laurus_runtime::{Capture, Filming, Game, Gpu, Size, Stage, captured, exported};
use serde_json::{Value, json};

use crate::{
    gpu_is_skipped,
    staging::{GLOWING_SQUARE, Scratch, gpu, shown},
};

const VARIED: &str = "KHR_materials_variants";
const SCENE: &str = r#"
laurus = "scene"
version = 1

[sky]
lux = 0.0

[entities.square]
place = { at = [10.0, 0.0, 0.0], bearing = 90.0, scale = 2.0 }
model = { file = "models/square.gltf", variant = "green", nits = 100.0 }
script.file = "dresses.rhai"

[entities.eyes]
place = { at = [5.0, 1.0, 1.0], bearing = 90.0 }
view = { field = 45.0, stops = 10.0 }
"#;
const DRESSES: &str = r#"
fn begins() { after(0.2, "turns"); }
fn told(what, with_it) { if what == "turns" { me.model.variant = "blue"; } }
"#;

fn with_variants(document: &mut Value, factor: &str, colours: &[(&str, [f32; 3])]) {
    let first = document["materials"].as_array().map_or(0, Vec::len);

    let names: Vec<Value> = colours
        .iter()
        .map(|(name, _)| json!({ "name": name }))
        .collect();
    let mappings: Vec<Value> = (0..colours.len())
        .map(|variant| json!({ "material": first + variant, "variants": [variant] }))
        .collect();

    for (_, colour) in colours {
        let mut material = document["materials"][0].clone();
        let [red, green, blue] = colour;

        if factor == "emissiveFactor" {
            material[factor] = json!(colour);
        } else {
            material["pbrMetallicRoughness"][factor] = json!([red, green, blue, 1.0]);
        }

        document["materials"]
            .as_array_mut()
            .expect("materials")
            .push(material);
    }

    document["extensions"][VARIED] = json!({ "variants": names });

    for mesh in document["meshes"].as_array_mut().expect("meshes") {
        for primitive in mesh["primitives"].as_array_mut().expect("primitives") {
            primitive["extensions"][VARIED] = json!({ "mappings": mappings });
        }
    }
}

fn square_of_colours() -> String {
    let mut document: Value = serde_json::from_str(GLOWING_SQUARE).expect("a document");

    document["materials"][0]["emissiveFactor"] = json!([1, 0, 0]);
    with_variants(
        &mut document,
        "emissiveFactor",
        &[("green", [0.0, 1.0, 0.0]), ("blue", [0.0, 0.0, 1.0])],
    );

    document.to_string()
}

fn crate_of_colours() -> Vec<u8> {
    const BEFORE_THE_JSON: usize = 20;

    let whole = Plain::Crate.as_glb();
    let number = |at: usize| {
        whole[at..]
            .first_chunk()
            .map_or(0, |bytes| u32::from_le_bytes(*bytes) as usize)
    };

    let (json, binary) = whole[BEFORE_THE_JSON..].split_at(number(12));
    let mut document: Value = serde_json::from_slice(json).expect("a document");

    with_variants(
        &mut document,
        "baseColorFactor",
        &[("red", [1.0, 0.0, 0.0])],
    );

    let mut json = document.to_string().into_bytes();

    json.resize(json.len().next_multiple_of(4), b' ');

    [
        &whole[..8],
        &((BEFORE_THE_JSON + json.len() + binary.len()) as u32).to_le_bytes(),
        &(json.len() as u32).to_le_bytes(),
        &whole[16..BEFORE_THE_JSON],
        &json,
        binary,
    ]
    .concat()
}

fn colour_of_the_square(stage: &mut Stage, gpu: &Gpu, into: &Path) -> [bool; 3] {
    let capture = Capture {
        view: Some("eyes"),
        size: Size {
            width: 33,
            height: 33,
        },
        frames: 1,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into,
    };

    captured(gpu, stage, &capture).expect("a capture");

    let (info, pixels) = shown(into);

    let middle = &pixels[16 * info.line_size + 16 * 3..];

    let strongest = middle[..3].iter().max().copied().unwrap_or(0);

    [0, 1, 2].map(|part| middle[part] == strongest && strongest > 100)
}

#[test]
fn a_model_wears_the_variant_a_scene_names_and_the_one_a_script_changes_it_to() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    for (file, text) in [
        ("models/square.gltf", square_of_colours().as_str()),
        ("scene.toml", SCENE),
        ("dresses.rhai", DRESSES),
    ] {
        fs::write(scratch.path(file), text).expect("a file");
    }

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    let as_the_scene_says = colour_of_the_square(&mut stage, &gpu, &into);

    for _ in 0..30 {
        stage.advance(Duration::from_millis(20));
    }

    stage.wait_for_what_is_coming();

    let as_the_script_says = colour_of_the_square(&mut stage, &gpu, &into);

    assert_eq!(as_the_scene_says, [false, true, false]);
    assert_eq!(as_the_script_says, [false, false, true]);
    assert_eq!(*stage.variants_in("models/square.gltf"), ["green", "blue"]);
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_model_with_no_variant_of_that_name_is_shown_as_it_was_made() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    fs::write(scratch.path("models/square.gltf"), square_of_colours()).expect("a model");

    for variant in ["", "of gold"] {
        fs::write(
            scratch.path("scene.toml"),
            SCENE
                .replace("green", variant)
                .replace("script.file = \"dresses.rhai\"\n", ""),
        )
        .expect("a scene");

        let mut stage = Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a scene");

        assert_eq!(
            colour_of_the_square(&mut stage, &gpu, &scratch.path("shown.png")),
            [true, false, false],
            "{variant:?}"
        );
        assert!(stage.missing().is_empty());
    }
}

#[test]
fn an_export_carries_the_pieces_of_each_variant_that_breaks() {
    const YARD: &str = r#"
laurus = "scene"
version = 1

[entities.plain]
model.file = "crate.glb"
breaks = { pieces = 9, seed = 4 }

[entities.red]
model = { file = "crate.glb", variant = "red" }
breaks = { pieces = 9, seed = 4 }
"#;

    let scratch = Scratch::with_a_scene();
    let project = scratch.path("yard");
    let into = scratch.path("export");
    let program = scratch.path("program");

    fs::create_dir_all(&project).expect("a folder");

    for (path, bytes) in [
        (
            project.join("project.toml"),
            &b"laurus = \"project\"\nversion = 1\nname = \"yard\"\nopens = \"yard.toml\"\n"[..],
        ),
        (project.join("yard.toml"), YARD.as_bytes()),
        (project.join("crate.glb"), &crate_of_colours()),
        (program.clone(), b"a program"),
    ] {
        fs::write(path, bytes).expect("a file");
    }

    exported(&project, &into, &scratch.folders(), &program).expect("an export");

    let pack = into.join("game.laurus");
    let library = Library::in_folder(pack.join("cooked"));

    let made = imported(&pack.join("crate.glb"), &library)
        .expect("a model")
        .it;

    let mut red = made.clone();

    red.wears("red").expect("it has a red one");

    let pieces = [&made, &red].map(|model| {
        library
            .chips_of(model, Cutting::into(9, 4))
            .expect("its pieces")
    });

    assert_eq!(pieces.each_ref().map(|cut| cut.made), [Made::Before; 2]);
    assert_ne!(pieces[0].name, pieces[1].name);
}
