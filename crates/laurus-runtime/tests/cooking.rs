use std::{
    collections::BTreeMap,
    fs::{self, File},
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use glam::Vec3;
use laurus_asset::{
    Block, Bumps, Cutting, FinishTimes, Heights, Library, Made, Pack, Plain, Since, imported,
};
use laurus_core::{Further, Through};
use laurus_runtime::{
    Capture, CookedAhead, Filming, Game, Gpu, OneCooked, Plant, Size, Stage, Why, block_into,
    captured, cooked_ahead, exported, library_swept, plant_into, stale_in_the_library,
};
use parking_lot::Mutex;

use crate::{
    gpu_is_skipped,
    staging::{GLOWING_SQUARE, Scratch, exported_past_what_is_broken, gpu, shown},
};

const A_DAY: Duration = Duration::from_secs(24 * 60 * 60);
const A_MONTH: Duration = Duration::from_secs(30 * 24 * 60 * 60);

const PROJECT: &str = r#"
laurus = "project"
version = 1
name = "Meadow"
opens = "meadow.toml"
"#;

const MEADOW: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 60.0

[entities.field]
terrain = { heights = "field.png", across = 64.0, rises = 1.0 }

[entities.moss]
parent = "field"
ground = { colour = "moss.png", relief = "hollows.png", repeats = 4.0 }

[entities.grasses]
parent = "field"
strewn = { model = "grass.glb", a_square_metre = 1.0 }

[entities.square]
place.at = [0.0, 3.0, 0.0]
model.file = "square.gltf"

[entities.ball]
place.at = [3.0, 3.0, 0.0]
model.file = "ball.glb"

[entities.silent]
sound.file = "nowhere.ogg"

[entities.above]
name = "above"
place = { at = [0.0, 20.0, 0.0], pitch = -90.0 }
view = { field = 50.0 }
"#;

fn picture_into(path: &Path, colour: [u8; 3]) {
    const SIDE: u32 = 16;

    let file = File::create(path).expect("a file");
    let mut encoder = png::Encoder::new(file, SIDE, SIDE);

    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&colour.repeat((SIDE * SIDE) as usize)))
        .expect("a picture");
}

fn begun(scratch: &Scratch) -> PathBuf {
    let project = scratch.path("project");
    let sources = scratch.path("sources");
    let pictured = GLOWING_SQUARE
        .replace(
            r#""baseColorFactor": [0, 0, 0, 1]"#,
            r#""baseColorTexture": { "index": 0 }"#,
        )
        .replace(
            r#""materials":"#,
            r#""images": [{ "uri": "bark.png" }], "textures": [{ "source": 0 }], "materials":"#,
        );

    fs::create_dir_all(&project).expect("a project's folder");
    fs::create_dir_all(&sources).expect("a folder of sources");

    for (name, text) in [
        ("project.toml", PROJECT),
        ("meadow.toml", MEADOW),
        ("square.gltf", &pictured),
    ] {
        fs::write(project.join(name), text).expect("a file of the project");
    }

    fs::copy(
        scratch.path("models/square.bin"),
        project.join("square.bin"),
    )
    .expect("a buffer");
    fs::write(
        project.join("field.png"),
        Heights::made(65, 65, |_, _| 0.5).as_png(),
    )
    .expect("heights");

    picture_into(&project.join("bark.png"), [90, 60, 30]);
    picture_into(&project.join("hollows.png"), [128, 128, 255]);
    picture_into(&sources.join("moss.png"), [10, 200, 10]);
    plant_into(&sources.join("grass.glb"), Plant::Grass, 0).expect("grass");
    fs::write(sources.join("ball.glb"), Plain::Ball.as_glb()).expect("a ball");

    project
}

fn cooked(project: &Path, scratch: &Scratch) -> (CookedAhead, Vec<String>) {
    let told = Mutex::new(Vec::new());

    let ahead = cooked_ahead(project, &scratch.folders(), |one| {
        told.lock().push(match one {
            OneCooked::Made { file, .. } => format!("made {file}"),
            OneCooked::Failed { file, .. } => format!("failed {file}"),
        });
    })
    .expect("a project to cook");

    let mut told = told.into_inner();

    told.sort();

    (ahead, told)
}

pub fn on_the_shelves(library: &Path) -> BTreeMap<PathBuf, Option<SystemTime>> {
    ["models", "textures", "pictures", "panoramas"]
        .into_iter()
        .filter_map(|shelf| fs::read_dir(library.join(shelf)).ok())
        .flatten()
        .map(|entry| {
            let entry = entry.expect("a file");

            (
                entry.path(),
                entry.metadata().and_then(|held| held.modified()).ok(),
            )
        })
        .collect()
}

fn unused_for(days: u32, files: impl IntoIterator<Item = PathBuf>) {
    for path in files {
        File::options()
            .write(true)
            .open(path)
            .and_then(|file| file.set_modified(SystemTime::now() - A_DAY * days))
            .expect("an older time");
    }
}

fn from_above(stage: &mut Stage, gpu: &Gpu, into: &Path) -> Vec<u8> {
    let capture = Capture {
        view: Some("above"),
        size: Size {
            width: 64,
            height: 64,
        },
        frames: 2,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into,
    };

    captured(gpu, stage, &capture).expect("a capture");

    shown(into).1
}

fn is_green(picture: &[u8]) -> bool {
    let corner = &picture[..3];

    corner[1] > corner[0].saturating_mul(2) && corner[1] > corner[2].saturating_mul(2)
}

#[test]
fn a_project_cooked_ahead_is_opened_with_nothing_left_to_cook() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch);
    let folders = scratch.folders();

    let (ahead, told) = cooked(&project, &scratch);
    let before = on_the_shelves(&folders.library);

    assert_eq!(
        told,
        [
            "made ball.glb",
            "made grass.glb",
            "made hollows.png",
            "made moss.png",
            "made square.gltf"
        ]
    );
    assert_eq!([ahead.made, ahead.there_before, ahead.failed], [5, 0, 0]);
    assert_eq!(ahead.missing.iter().collect::<Vec<_>>(), ["nowhere.ogg"]);

    let gpu = gpu();
    let mut stage = Stage::open(
        &gpu,
        &project.join("meadow.toml"),
        &folders,
        Game::default(),
    )
    .expect("the meadow");

    let seen = from_above(&mut stage, &gpu, &scratch.path("meadow.png"));

    assert!(is_green(&seen), "the moss is seen: {:?}", &seen[..3]);
    assert!(stage.missing().is_empty(), "{:?}", stage.missing());
    assert_eq!(on_the_shelves(&folders.library), before);
}

#[test]
fn a_finish_is_cooked_ahead_and_brought_over_the_relief_it_is_worn_with() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch);
    let folders = scratch.folders();

    picture_into(&project.join("dull.png"), [255, 60, 0]);
    fs::write(
        project.join("worn.toml"),
        r#"laurus = "material"
version = 1
roughness = 0.5
stands_out = 2.0
relief_picture = "hollows.png"
finish_picture = "dull.png"
"#,
    )
    .expect("a material");
    fs::write(
        project.join("meadow.toml"),
        MEADOW
            .replace(
                r#"relief = "hollows.png""#,
                r#"relief = "hollows.png", rough = "dull.png", stands_out = 3.0"#,
            )
            .replace(
                r#"model.file = "ball.glb""#,
                r#"model = { file = "ball.glb", wears = "worn.toml" }"#,
            )
            + r#"
[entities.stain]
place.at = [2.0, 0.5, 2.0]
decal = { relief = "hollows.png", finish = "dull.png" }
"#,
    )
    .expect("a scene");

    let (ahead, _) = cooked(&project, &scratch);
    let before = on_the_shelves(&folders.library);
    let library = Library::in_folder(&folders.library);

    let gpu = gpu();
    let mut stage = Stage::open(
        &gpu,
        &project.join("meadow.toml"),
        &folders,
        Game::default(),
    )
    .expect("the meadow");

    from_above(&mut stage, &gpu, &scratch.path("meadow.png"));

    assert_eq!(ahead.failed, 0);
    assert!(stage.missing().is_empty(), "{:?}", stage.missing());
    assert_eq!(on_the_shelves(&folders.library), before);

    for (stands_out, roughness) in [(2.0, 0.5), (3.0, 1.0), (1.0, 1.0)] {
        let bumps = Bumps::that_stand_out(stands_out, FinishTimes::Roughness(roughness))
            .expect("what stands out");
        let finish = library
            .levels_of_a_finish(
                &project.join("dull.png"),
                (&project.join("hollows.png"), bumps),
                Since::Level(0),
            )
            .expect("a finish");

        assert_eq!(finish.made, Made::Before, "{stands_out} {roughness}");
    }
}

#[test]
fn an_exported_ground_has_the_pictures_laid_on_it() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch);
    let program = scratch.path("program");
    let into = scratch.path("export");

    fs::write(&program, "a program").expect("a program");
    exported_past_what_is_broken(&project, &into, &scratch.folders(), &program).expect("an export");

    let elsewhere = Scratch::with_a_scene();
    let carried = elsewhere.path("game.laurus");

    fs::copy(into.join("game.laurus"), &carried).expect("the pack, taken elsewhere");

    let gpu = gpu();
    let mut stage = Stage::open(
        &gpu,
        &carried.join("meadow.toml"),
        &elsewhere.folders(),
        Game::default(),
    )
    .expect("the packed meadow");

    let seen = from_above(&mut stage, &gpu, &elsewhere.path("meadow.png"));

    assert!(is_green(&seen), "the moss is seen: {:?}", &seen[..3]);
    assert!(!elsewhere.path("library").exists());
}

#[test]
fn a_project_cooked_again_makes_nothing_and_one_changed_makes_what_changed() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch);

    let (first, _) = cooked(&project, &scratch);
    let shelves = on_the_shelves(&scratch.folders().library);
    let (second, told) = cooked(&project, &scratch);

    assert_eq!(told, [""; 0]);
    assert_eq!([second.made, second.there_before], [0, 5]);
    assert_eq!(second.bytes, first.bytes);
    assert_eq!(on_the_shelves(&scratch.folders().library), shelves);

    picture_into(&project.join("bark.png"), [30, 60, 90]);

    let (third, told) = cooked(&project, &scratch);

    assert_eq!(told, ["made square.gltf"]);
    assert_eq!([third.made, third.there_before], [1, 4]);
}

#[test]
fn what_cannot_be_cooked_is_said_and_stops_nothing() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch);

    fs::write(project.join("broken.gltf"), "no model").expect("a broken model");
    fs::write(scratch.path("sources/moss.png"), "no picture").expect("a broken picture");
    fs::write(project.join("wrong.toml"), "laurus = \"scene\"").expect("a scene without sense");

    let (ahead, told) = cooked(&project, &scratch);

    assert_eq!(
        told,
        [
            "failed broken.gltf",
            "failed moss.png",
            "made ball.glb",
            "made grass.glb",
            "made hollows.png",
            "made square.gltf"
        ]
    );
    assert_eq!([ahead.made, ahead.failed], [4, 2]);
}

#[test]
fn a_sweep_keeps_what_a_project_opens_with_and_frees_the_rest() {
    let scratch = Scratch::with_a_scene();
    let project = begun(&scratch);
    let folders = scratch.folders();

    cooked(&project, &scratch);

    let before = on_the_shelves(&folders.library);

    picture_into(&project.join("bark.png"), [30, 60, 90]);
    picture_into(&scratch.path("sources/moss.png"), [200, 10, 10]);
    unused_for(40, before.keys().cloned());

    let (again, _) = cooked(&project, &scratch);
    let with_both = on_the_shelves(&folders.library);

    assert_eq!([again.made, again.there_before], [2, 3]);

    let stale = stale_in_the_library(&folders, A_MONTH).expect("a look");

    assert_eq!(on_the_shelves(&folders.library), with_both);
    assert_eq!(
        stale
            .stale
            .iter()
            .map(|stale| stale.why)
            .collect::<Vec<_>>(),
        [Why::LongUnused, Why::NamedByNothing, Why::LongUnused],
        "the square as it was, its bark and the moss"
    );

    let swept = library_swept(&folders, A_MONTH).expect("a sweep");
    let (after, told) = cooked(&project, &scratch);

    assert_eq!(swept, stale);
    assert_eq!(told, [""; 0]);
    assert_eq!([after.made, after.there_before], [0, 5]);
    assert_eq!(on_the_shelves(&folders.library).len(), with_both.len() - 3);
}

#[test]
fn what_breaks_in_a_flat_scene_is_cut_ahead_as_it_is_seen_there_though_a_prefab_holds_it() {
    const YARD: &str = r#"
laurus = "scene"
version = 1

[flat]

[entities.stack]
place.bearing = 90.0
from = "stack.toml"
"#;
    const STACK: &str = r#"
laurus = "scene"
version = 1

[entities.crate]
place.roll = 30.0
model.file = "crate.glb"
breaks = { pieces = 12, seed = 4 }
"#;

    let scratch = Scratch::with_a_scene();
    let project = scratch.path("yard");

    fs::create_dir_all(&project).expect("a folder");
    fs::write(
        project.join("project.toml"),
        PROJECT.replace("meadow", "yard"),
    )
    .expect("a project");
    fs::write(project.join("yard.toml"), YARD).expect("a scene");
    fs::write(project.join("stack.toml"), STACK).expect("a prefab");
    fs::write(project.join("crate.glb"), Plain::Crate.as_glb()).expect("a model");

    let (ahead, _) = cooked(&project, &scratch);

    let library = Library::in_folder(&scratch.folders().library);
    let model = imported(&project.join("crate.glb"), &library)
        .expect("a model")
        .it;
    let through_its_side = Vec3::new(
        30.0_f32.to_radians().cos(),
        30.0_f32.to_radians().sin(),
        0.0,
    );

    let cut_through = |way: Vec3| {
        library
            .chips_of(
                &model,
                Cutting::into(12, 4).seen_through(Through::along(way)),
            )
            .expect("it is cut")
            .made
    };

    assert_eq!(ahead.failed, 0);
    assert_eq!(cut_through(through_its_side), Made::Before);
    assert_eq!(cut_through(Vec3::Z), Made::JustNow);
}

#[test]
fn what_breaks_is_cut_ahead_and_its_pieces_are_carried_in_an_export() {
    const YARD: &str = r#"
laurus = "scene"
version = 1

[entities.crate]
model.file = "crate.glb"
breaks = { pieces = 12, seed = 4 }

[entities.twin]
model.file = "crate.glb"
breaks = { pieces = 12, seed = 4, struck_over = 5.0 }

[entities.brittle]
model.file = "crate.glb"
breaks = { pieces = 12, seed = 4, further = 1, further_into = 4 }

[entities.flag]
model.file = "flag.glb"
breaks = {}
"#;

    let scratch = Scratch::with_a_scene();
    let project = scratch.path("yard");
    let folders = scratch.folders();
    let into = scratch.path("export");
    let program = scratch.path("program");

    fs::create_dir_all(&project).expect("a folder");
    fs::write(
        project.join("project.toml"),
        PROJECT.replace("meadow", "yard"),
    )
    .expect("a project");
    fs::write(project.join("yard.toml"), YARD).expect("a scene");
    fs::write(&program, "a program").expect("a program");

    for plain in [Plain::Crate, Plain::Flag] {
        fs::write(
            project.join(format!("{}.glb", plain.name())),
            plain.as_glb(),
        )
        .expect("a model");
    }

    let (ahead, told) = cooked(&project, &scratch);
    let models = fs::read_dir(folders.library.join("models"))
        .expect("a shelf")
        .count();

    exported(&project, &into, &folders, &program).expect("an export");

    let cut_from = |library: &Library, model: &Path| {
        let model = imported(model, library).expect("a model").it;

        [None, Further::of(1, 4)].map(|further| {
            library
                .chips_of(&model, Cutting::into(12, 4).breaking_further(further))
                .expect("it is cut")
        })
    };
    let here = cut_from(
        &Library::in_folder(&folders.library),
        &project.join("crate.glb"),
    );
    let pack = into.join("game.laurus");

    let there = cut_from(
        &Library::in_folder(pack.join("cooked")),
        &pack.join("crate.glb"),
    );

    assert_eq!(told, ["made crate.glb", "made flag.glb"]);
    assert_eq!([ahead.made, ahead.failed, models], [2, 0, 4]);

    for ((here, there), chips) in here.into_iter().zip(there).zip([12, 12 * 5]) {
        assert_eq!([here.made, there.made], [Made::Before; 2]);
        assert_eq!(here.it, there.it);
        assert_eq!(here.it.chips.len(), chips);
    }
}

const RAILED: &str = r#"
laurus = "scene"
version = 1

[entities.rail]
moulding = { model = "beam.glb" }

[entities.rail-1]
parent = "rail"
point.rank = 1

[entities.rail-2]
parent = "rail"
place.at = [50.0, 0.0, 0.0]
point.rank = 2

[entities.kerb]
profile = {}

[entities.kerb-1]
parent = "kerb"
point.rank = 1

[entities.kerb-2]
parent = "kerb"
place.at = [0.0, 0.0, 12.0]
point.rank = 2

[entities.steps]
block = {}

[entities.lain]
profile = { grounded = true }

[entities.lain-1]
parent = "lain"
point.rank = 1

[entities.lain-2]
parent = "lain"
place.at = [8.0, 0.0, 0.0]
point.rank = 2
"#;

fn railed(scratch: &Scratch) -> PathBuf {
    let project = scratch.path("railed");
    let beam = Block {
        size: [2.0, 0.2, 0.1],
        is_round: false,
        colour: [150, 110, 70],
        top: None,
        glows: 0.0,
    };

    fs::create_dir_all(&project).expect("a project's folder");
    fs::write(project.join("project.toml"), PROJECT).expect("a project");
    fs::write(project.join("meadow.toml"), RAILED).expect("a scene");
    block_into(&project.join("beam.glb"), &beam).expect("a beam");

    project
}

#[test]
fn what_is_laid_along_a_curve_is_cooked_ahead_and_found_there_the_next_time() {
    let scratch = Scratch::with_a_scene();
    let project = railed(&scratch);

    let (first, told) = cooked(&project, &scratch);
    let (second, _) = cooked(&project, &scratch);

    let parts = first.made - 1;

    assert!(parts >= 4, "{told:?}");
    assert!(told.contains(&"made rail".to_owned()), "{told:?}");
    assert!(told.contains(&"made kerb".to_owned()), "{told:?}");
    assert!(told.contains(&"made steps".to_owned()), "{told:?}");
    assert_eq!([first.failed, first.left_to_play], [0, 1]);
    assert_eq!([second.made, second.there_before], [0, first.made]);
}

#[test]
fn an_export_holds_the_model_that_is_bent_and_the_parts_cooked_of_it() {
    let scratch = Scratch::with_a_scene();
    let project = railed(&scratch);
    let into = scratch.path("export");

    fs::write(scratch.path("program"), "a program").expect("a program");

    let made = exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");
    let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");

    let cooked = pack
        .names()
        .filter(|name| name.starts_with("cooked/models/"))
        .count();

    assert!(pack.names().any(|name| name == "beam.glb"));
    assert!(cooked > 4, "{cooked}");
    assert_eq!(made.left_to_play, 1);
}
