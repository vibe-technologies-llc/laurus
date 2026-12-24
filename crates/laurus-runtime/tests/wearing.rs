use std::{fs, path::Path, time::Duration};

use laurus_asset::{Library, Picture, Wanted};
use laurus_runtime::{
    Capture, Filming, Fitting, Game, Gpu, Lighting, MaterialDrafts, Portraits, Roots, SharedValues,
    Size, Stage, captured, cooked_ahead, exported,
};
use laurus_scene::{MaterialFile, Value};
use serde_json::json;

use crate::{
    gpu_is_skipped,
    staging::{GLOWING_SQUARE, Scratch, gpu, shown},
};

const SCENE: &str = r#"
laurus = "scene"
version = 1

[sky]
lux = 0.0

[entities.square]
place = { at = [10.0, 0.0, 0.0], bearing = 90.0, scale = 2.0 }
model = { file = "models/square.gltf", nits = 100.0, wears = "WORN" }
script.file = "dresses.rhai"

[entities.eyes]
place = { at = [5.0, 1.0, 1.0], bearing = 90.0 }
view = { field = 45.0, stops = 10.0 }
"#;
const DRESSES: &str = r#"
fn begins() { after(0.2, "turns"); }
fn told(what, with_it) { if what == "turns" { me.model.wears = "material 1: blue.toml"; } }
"#;
const HEAD: &str = "laurus = \"material\"\nversion = 1\n";
const GREEN: &str = "colour = [0.0, 0.0, 0.0]\nglow = [0.0, 1.0, 0.0]\nnits = 100.0\n";
const BLUE: &str = "after = \"green.toml\"\nglow = [0.0, 0.0, 1.0]\n";
const RED: [bool; 3] = [true, false, false];
const AS_GREEN: [bool; 3] = [false, true, false];
const AS_BLUE: [bool; 3] = [false, false, true];
const LONG_ENOUGH: usize = 400;

fn scene_wearing(worn: &str) -> String {
    SCENE.replace("WORN", worn)
}

fn set_up(worn: &str) -> Scratch {
    let scratch = Scratch::with_a_scene();
    let mut square: serde_json::Value = serde_json::from_str(GLOWING_SQUARE).expect("a document");

    square["materials"][0]["emissiveFactor"] = json!([1, 0, 0]);

    for (file, text) in [
        ("models/square.gltf", square.to_string()),
        ("scene.toml", scene_wearing(worn)),
        ("dresses.rhai", DRESSES.to_owned()),
        ("green.toml", format!("{HEAD}{GREEN}")),
        ("blue.toml", format!("{HEAD}{BLUE}")),
    ] {
        fs::write(scratch.path(file), text).expect("a file");
    }

    scratch
}

fn opened(scratch: &Scratch, gpu: &Gpu) -> Stage {
    Stage::open(
        gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene")
}

fn middle_of(stage: &mut Stage, gpu: &Gpu, into: &Path) -> [u8; 3] {
    middle_as_seen_by("eyes", 1, stage, gpu, into)
}

fn middle_as_seen_by(
    view: &str,
    frames: u32,
    stage: &mut Stage,
    gpu: &Gpu,
    into: &Path,
) -> [u8; 3] {
    let capture = Capture {
        view: Some(view),
        size: Size {
            width: 33,
            height: 33,
        },
        frames,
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

    [middle[0], middle[1], middle[2]]
}

fn colour_of(stage: &mut Stage, gpu: &Gpu, scratch: &Scratch) -> [bool; 3] {
    let middle = middle_of(stage, gpu, &scratch.path("shown.png"));
    let strongest = middle.into_iter().max().unwrap_or(0);

    middle.map(|part| part == strongest && strongest > 100)
}

fn picture_into(path: &Path, of: [u8; 4]) {
    const ACROSS: u32 = 8;

    let file = fs::File::create(path).expect("a file");
    let mut encoder = png::Encoder::new(file, ACROSS, ACROSS);

    encoder.set_color(png::ColorType::Rgba);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&of.repeat((ACROSS * ACROSS) as usize)))
        .expect("a picture");
}

#[test]
fn a_material_is_seen_on_a_ball_and_on_a_model_as_it_is_drafted() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = set_up("green.toml");
    let roots = Roots::of(&scratch.path("scene.toml"), None, &scratch.path("nowhere"));
    let mut portraits = Portraits::new(&gpu(), &scratch.path("library"), Wanted::default());
    let mut drafts = MaterialDrafts::new();

    let shown = |fitting: &Fitting| {
        let Picture { width, pixels, .. } = &fitting.picture;

        let middle = pixels[(width * width / 2 + width / 2) as usize];
        let strongest = middle[..3].iter().max().copied().unwrap_or(0);

        [0, 1, 2].map(|part| middle[part] == strongest && strongest > 100)
    };

    let on_a_ball = portraits
        .of_a_material(
            "blue.toml",
            (&drafts, &roots, &SharedValues::default()),
            None,
        )
        .expect("a ball");
    let square = scratch.path("models/square.gltf");
    let on_a_square = portraits
        .of_a_material(
            "blue.toml",
            (&drafts, &roots, &SharedValues::default()),
            Some(&square),
        )
        .expect("a square");

    let mut green = MaterialFile::read(&format!("{HEAD}{GREEN}")).expect("a material");

    green
        .set("glow", &Value::Three([1.0, 0.0, 0.0]))
        .expect("a colour");
    drafts.insert("green.toml".to_owned(), green);

    let drafted = portraits
        .of_a_material(
            "green.toml",
            (&drafts, &roots, &SharedValues::default()),
            None,
        )
        .expect("a ball");
    let missing = portraits.of_a_material(
        "gone.toml",
        (&drafts, &roots, &SharedValues::default()),
        None,
    );

    assert_eq!(shown(&on_a_ball), AS_BLUE);
    assert_eq!(shown(&on_a_square), AS_BLUE);
    assert_eq!(shown(&drafted), RED);
    assert_eq!(on_a_ball.picture.pixels[0][3], 0, "the corner is open");
    assert_eq!(
        on_a_ball.made_of,
        [scratch.path("blue.toml"), scratch.path("green.toml")]
    );
    assert!(missing.is_err());
}

#[test]
fn a_model_wears_the_material_a_scene_names_and_the_one_a_script_changes_it_to() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = set_up("green.toml");
    let gpu = gpu();

    let mut stage = opened(&scratch, &gpu);

    let as_the_scene_says = colour_of(&mut stage, &gpu, &scratch);

    for _ in 0..30 {
        stage.advance(Duration::from_millis(20));
    }

    stage.wait_for_what_is_coming();

    let as_the_script_says = colour_of(&mut stage, &gpu, &scratch);

    assert_eq!(as_the_scene_says, AS_GREEN);
    assert_eq!(as_the_script_says, AS_BLUE);
    assert!(stage.missing().is_empty());
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_model_wears_its_own_where_a_material_is_not_there_or_makes_no_sense() {
    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();

    for (worn, missing) in [
        ("gold.toml", Some("gold.toml")),
        ("torn.toml", Some("torn.toml")),
        ("ring.toml", Some("ring.toml")),
        ("no such slot: green.toml", None),
        ("green.toml\\nmaterial 1:", None),
    ] {
        let scratch = set_up(worn);

        fs::write(scratch.path("torn.toml"), format!("{HEAD}metal = 7\n")).expect("a file");
        fs::write(
            scratch.path("ring.toml"),
            format!("{HEAD}after = \"ring.toml\"\n"),
        )
        .expect("a file");

        let mut stage = opened(&scratch, &gpu);

        assert_eq!(colour_of(&mut stage, &gpu, &scratch), RED, "{worn}");
        assert_eq!(
            stage.missing().into_iter().collect::<Vec<_>>(),
            Vec::from_iter(missing.map(str::to_owned)),
            "{worn}"
        );
    }
}

#[test]
fn a_material_is_worn_as_it_is_written_again_and_as_it_is_drafted() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = set_up("blue.toml");
    let gpu = gpu();

    let mut stage = opened(&scratch, &gpu);

    let as_it_was = colour_of(&mut stage, &gpu, &scratch);

    let mut drafted = MaterialFile::after("green.toml");

    drafted
        .set("glow", &Value::Three([1.0, 0.0, 0.0]))
        .expect("a colour");
    stage.drafts_a_material("blue.toml", Some(drafted));
    stage.advance(Duration::ZERO);

    let as_drafted = colour_of(&mut stage, &gpu, &scratch);

    stage.drafts_a_material("blue.toml", None);
    stage.advance(Duration::ZERO);

    let as_it_was_again = colour_of(&mut stage, &gpu, &scratch);

    fs::write(
        scratch.path("green.toml"),
        format!("{HEAD}{GREEN}colour_picture = \"black.png\"\n"),
    )
    .expect("a file");
    fs::write(
        scratch.path("blue.toml"),
        format!("{HEAD}after = \"green.toml\"\n"),
    )
    .expect("a file");

    let lacks_its_picture = (0..LONG_ENOUGH).any(|_| {
        std::thread::sleep(Duration::from_millis(20));
        stage.advance(Duration::ZERO);
        stage.missing().contains("black.png")
    });
    let after_the_other = colour_of(&mut stage, &gpu, &scratch);

    picture_into(&scratch.path("black.png"), [0, 0, 0, 255]);

    let finds_its_picture = (0..LONG_ENOUGH).any(|_| {
        std::thread::sleep(Duration::from_millis(20));
        stage.advance(Duration::ZERO);
        stage.missing().is_empty()
    });

    assert_eq!(as_it_was, AS_BLUE);
    assert_eq!(as_drafted, RED);
    assert_eq!(as_it_was_again, AS_BLUE);
    assert_eq!(after_the_other, AS_GREEN);
    assert!(lacks_its_picture);
    assert!(finds_its_picture);
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn what_glows_in_a_worn_material_lights_what_stands_by_as_the_models_own_would() {
    const ROOM: &str = r#"
laurus = "scene"
version = 1

[sky]
lux = 0.0

[entities.lamp]
place = { at = [0.0, 0.0, -2.0], scale = 2.0 }
model = { file = "LAMP", wears = "WORN" }

[entities.wall]
place = { at = [2.0, 0.0, 2.0], bearing = 180.0, scale = 2.0 }
model = { file = "wall.gltf" }

[entities.eyes]
place = { at = [1.0, 1.0, 0.0], bearing = 180.0 }
view = { field = 20.0, stops = 0.0 }
"#;

    if gpu_is_skipped() {
        return;
    }

    let gpu = gpu();
    let square = |glow: f32| {
        let mut square: serde_json::Value =
            serde_json::from_str(GLOWING_SQUARE).expect("a document");

        square["buffers"][0]["uri"] = json!("models/square.bin");
        square["materials"][0]["emissiveFactor"] = json!([glow, glow, glow]);
        square["materials"][0]["pbrMetallicRoughness"]["baseColorFactor"] =
            json!([0.8, 0.8, 0.8, 1.0]);
        square["materials"][0]["doubleSided"] = json!(true);
        square.to_string()
    };

    let [own, worn] = [("bright.gltf", ""), ("wall.gltf", "bright.toml")].map(|(lamp, worn)| {
        let scratch = Scratch::with_a_scene();

        for (file, text) in [
            ("wall.gltf", square(0.0)),
            ("bright.gltf", square(1.0)),
            (
                "bright.toml",
                format!("{HEAD}colour = [0.8, 0.8, 0.8]\nnits = 1.0\n"),
            ),
            (
                "scene.toml",
                ROOM.replace("LAMP", lamp).replace("WORN", worn),
            ),
        ] {
            fs::write(scratch.path(file), text).expect("a file");
        }

        let mut stage = opened(&scratch, &gpu);

        middle_of(&mut stage, &gpu, &scratch.path("shown.png"))
    });

    assert!(own[1] > 40, "{own:?}");
    assert!(
        own.iter()
            .zip(worn)
            .all(|(own, worn)| own.abs_diff(worn) <= 6),
        "{own:?} against {worn:?}"
    );
}

#[test]
fn a_material_and_its_pictures_are_cooked_ahead_and_carried_by_an_export() {
    let scratch = Scratch::with_a_scene();
    let project = scratch.path("yard");
    let into = scratch.path("export");
    let program = scratch.path("program");

    fs::create_dir_all(project.join("looks")).expect("a folder");
    fs::create_dir_all(scratch.path("sources/shared")).expect("a folder");
    picture_into(&project.join("looks/paint.png"), [200, 90, 40, 255]);
    picture_into(&project.join("looks/rough.png"), [255, 120, 0, 255]);
    picture_into(
        &scratch.path("sources/shared/dents.png"),
        [128, 128, 255, 255],
    );

    for (path, bytes) in [
        (
            project.join("project.toml"),
            "laurus = \"project\"\nversion = 1\nname = \"yard\"\nopens = \"yard.toml\"\n".to_owned(),
        ),
        (
            project.join("yard.toml"),
            "laurus = \"scene\"\nversion = 1\n\n[entities.box]\nmodel.wears = \"looks/red.toml\\nLid: shared/lid.toml\"\n"
                .to_owned(),
        ),
        (
            project.join("looks/red.toml"),
            format!(
                "{HEAD}after = \"shared/dented.toml\"\ncolour_picture = \"looks/paint.png\"\nfinish_picture = \"looks/rough.png\"\n"
            ),
        ),
        (
            scratch.path("sources/shared/dented.toml"),
            format!("{HEAD}relief_picture = \"shared/dents.png\"\n"),
        ),
        (scratch.path("sources/shared/lid.toml"), HEAD.to_owned()),
        (program.clone(), "a program".to_owned()),
    ] {
        fs::write(path, bytes).expect("a file");
    }

    let cooked = cooked_ahead(&project, &scratch.folders(), |_| {}).expect("it is cooked");

    exported(&project, &into, &scratch.folders(), &program).expect("an export");

    let pack = into.join("game.laurus");
    let carried = [
        "looks/red.toml",
        "shared/dented.toml",
        "shared/lid.toml",
        "looks/paint.png",
        "looks/rough.png",
        "shared/dents.png",
    ];
    let library = Library::in_folder(pack.join("cooked"));

    let by_red = library.picture(&pack.join("shared/dents.png"), laurus_asset::Role::Normal);

    assert_eq!((cooked.made, cooked.failed), (3, 0));
    assert!(cooked.missing.is_empty(), "{:?}", cooked.missing);
    assert!(
        by_red.is_ok_and(|picture| picture.made == laurus_asset::Made::Before),
        "it was cooked ahead"
    );

    for file in carried {
        assert!(
            laurus_asset::files::is_file(&pack.join(file)),
            "{file} is not carried"
        );
    }
}

#[test]
fn a_slab_before_a_lamp_glows_by_what_seeps_and_is_dark_without_it_under_either_lighting() {
    if gpu_is_skipped() {
        return;
    }

    const MARBLE: &str = "materials/marble.toml";

    let scenes = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes");
    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    let marble = fs::read_to_string(scenes.join(MARBLE)).expect("the marble of the sample");
    let marble = MaterialFile::read(&marble).expect("a material");
    let mut without = marble.clone();

    without.leaves_unsaid("seeps");

    let mut stage = Stage::open(
        &gpu,
        &scenes.join("skins.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("the sample");

    for lighting in [Lighting::Traced, Lighting::Rasterized] {
        stage.lit_by(Some(lighting));

        let [seeping, matt] = [&marble, &without].map(|material| {
            stage.drafts_a_material(MARBLE, Some(material.clone()));
            stage.wait_for_what_is_coming();

            middle_as_seen_by("The marble", 32, &mut stage, &gpu, &into)
        });

        assert!(
            u32::from(seeping[0]) > 2 * u32::from(matt[0]),
            "{lighting:?}: {seeping:?} against {matt:?}"
        );
    }

    assert!(stage.missing().is_empty(), "{:?}", stage.missing());
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
