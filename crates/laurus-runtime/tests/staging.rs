use std::{
    fs::{self, File},
    io::BufReader,
    path::{Path, PathBuf},
    thread,
    time::{Duration, Instant},
};

use bevy_ecs::{
    query::With,
    system::{Query, Res},
};
use glam::{DVec3, Vec3};
use laurus_asset::{Library, Pack, Plain, imported};
use laurus_physics::{Forms, Past, Physics};
use laurus_render::Spot;
use laurus_runtime::{
    Bound, Capture, Error, Exported, Filming, Folders, Game, Gpu, Layout, Phase, Plugin, Result,
    Shipping, Size, Stage, Validation, account_into, captured, exported, exported_with,
    packed_beside, without_a_window,
};
use laurus_scene::{Clock, Hidden, Id, Known, Model, Place, Standing};

use crate::gpu_is_skipped;

const DEVELOPED: Spot = Spot {
    pass: "developed",
    nth: 0,
    through: "drawn",
};
pub const GLOWING_SQUARE: &str = r#"{
    "asset": { "version": "2.0" },
    "buffers": [{ "uri": "square.bin", "byteLength": 60 }],
    "bufferViews": [
        { "buffer": 0, "byteLength": 48 },
        { "buffer": 0, "byteOffset": 48, "byteLength": 12 }
    ],
    "accessors": [
        {
            "bufferView": 0, "componentType": 5126, "count": 4, "type": "VEC3",
            "min": [0, 0, 0], "max": [1, 1, 0]
        },
        { "bufferView": 1, "componentType": 5123, "count": 6, "type": "SCALAR" }
    ],
    "materials": [{
        "pbrMetallicRoughness": { "baseColorFactor": [0, 0, 0, 1] },
        "emissiveFactor": [1, 1, 1]
    }],
    "cameras": [{ "type": "perspective", "perspective": { "yfov": 0.8, "znear": 0.1 } }],
    "meshes": [{
        "primitives": [{ "attributes": { "POSITION": 0 }, "indices": 1, "material": 0 }]
    }],
    "nodes": [{ "mesh": 0 }, { "name": "its own", "camera": 0, "translation": [0.5, 0.5, 2] }],
    "scenes": [{ "nodes": [0, 1] }],
    "scene": 0
}"#;

const SCENE: &str = r#"
laurus = "scene"
version = 1

[sky]
lux = 0.0

[entities.square]
place = { at = [10.0, 0.0, 0.0], bearing = 90.0, scale = 2.0 }
model = { file = "models/square.gltf", nits = 100.0 }

[entities.from-the-west]
name = "from the west"
place = { at = [5.0, 1.0, 1.0], bearing = 90.0 }
view = { field = 45.0 }
"#;

fn square_across(side: f32) -> Vec<u8> {
    let places: [[f32; 3]; 4] = [
        [0.0, 0.0, 0.0],
        [side, 0.0, 0.0],
        [side, side, 0.0],
        [0.0, side, 0.0],
    ];
    let indices: [u16; 6] = [0, 1, 2, 0, 2, 3];

    places
        .as_flattened()
        .iter()
        .flat_map(|part| part.to_le_bytes())
        .chain(indices.iter().flat_map(|index| index.to_le_bytes()))
        .collect()
}

pub struct Scratch(laurus_fuzz::Scratch);

pub fn exported_past_what_is_broken(
    project: &Path,
    into: &Path,
    folders: &Folders,
    program: &Path,
) -> laurus_runtime::Result<Exported> {
    let past_it = Shipping {
        layout: Layout::Kept,
        anyway: true,
        one_file: false,
    };

    exported_with(
        project,
        into,
        folders,
        (program, None),
        past_it,
        &mut |_| {},
    )
}

impl Scratch {
    pub fn with_a_scene() -> Self {
        let scratch = Self(laurus_fuzz::Scratch::under(
            Path::new(env!("CARGO_TARGET_TMPDIR")),
            "runtime",
        ));

        fs::create_dir_all(scratch.path("models")).expect("a scratch folder");
        fs::write(scratch.path("models/square.bin"), square_across(1.0)).expect("a buffer");
        fs::write(scratch.path("models/square.gltf"), GLOWING_SQUARE).expect("a model");
        fs::write(scratch.path("scene.toml"), SCENE).expect("a scene");

        scratch
    }

    pub fn path(&self, name: &str) -> PathBuf {
        self.0.path(name)
    }

    pub fn folders(&self) -> Folders {
        Folders {
            sources: self.path("sources"),
            library: self.path("library"),
            settings: self.path("settings"),
            saves: self.path("saves"),
            upscalers: self.path("data"),
            packs: self.path("packs"),
        }
    }
}

pub fn gpu_checking_every_shader_it_uses() -> Gpu {
    gpu()
}

pub fn gpu() -> Gpu {
    thread_local! {
        static TEST_GPU: std::cell::RefCell<Option<Gpu>> = const { std::cell::RefCell::new(None) };
    }

    TEST_GPU.with(|cell| {
        let mut slot = cell.borrow_mut();

        slot.get_or_insert_with(|| {
            without_a_window(Validation::Off)
                .expect("a device that can trace rays")
                .compiling_once_used()
        })
        .clone()
    })
}

fn chunk(bytes: &[u8], named: &[u8]) -> Option<[u8; 4]> {
    let at = bytes.windows(4).position(|window| window == named)?;

    bytes.get(at + 4..at + 8)?.try_into().ok()
}

pub fn shown(path: &Path) -> (png::OutputInfo, Vec<u8>) {
    let file = BufReader::new(File::open(path).expect("a capture"));
    let mut reader = png::Decoder::new(file).read_info().expect("a picture");

    let mut pixels = vec![0; reader.output_buffer_size().expect("a size")];

    let info = reader.next_frame(&mut pixels).expect("a frame");

    (info, pixels)
}

#[test]
fn a_still_capture_ends_once_it_is_clean_or_after_the_most_frames_and_tells_which() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a stage");

    let mut took = |frames, grain| {
        let capture = Capture {
            view: None,
            size: Size {
                width: 64,
                height: 64,
            },
            frames,
            filming: Filming::UntilClean { grain },
            hdr: false,
            upscalers: None,
            accounts: false,
            counts_rays: false,
            peeks_at: None,
            into: &into,
        };
        let spent = captured(&gpu, &mut stage, &capture).expect("a capture");

        (spent.frames, spent.grain.expect("grain told"))
    };

    let (until_clean, left) = took(1000, 100.0);
    let (at_most, left_at_most) = took(80, -1.0);

    assert_eq!((until_clean, at_most), (73, 80));
    assert!(left <= 100.0 && left_at_most >= 0.0);
}

#[test]
fn a_scene_is_staged_as_it_is_written_and_captured_with_its_colour_described() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a staged scene");

    let views = stage
        .views()
        .into_iter()
        .map(|named| named.name)
        .collect::<Vec<_>>();

    assert_eq!(views, ["from the west", "its own"]);
    assert!(matches!(
        stage.view(Some("elsewhere")),
        Err(Error::NoSuchView { name }) if name == "elsewhere"
    ));

    let into = scratch.path("shown.png");
    let mut capture = Capture {
        view: None,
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
        into: &into,
    };

    let spent = captured(&gpu, &mut stage, &capture).expect("a capture");

    assert!(spent.account.is_none());

    let (info, pixels) = shown(&into);

    let row = |line: usize| &pixels[line * info.line_size..][..info.line_size];
    let described = chunk(&fs::read(&into).expect("the file"), b"cICP");

    assert_eq!((info.width, info.height), (33, 33));
    assert_eq!(info.bit_depth, png::BitDepth::Eight);

    let glowing = &row(16)[16 * 3..][..3];

    assert!(glowing.iter().all(|part| *part > 200));
    assert!(row(0).iter().all(|part| *part < 120), "{:?}", row(0));
    assert_eq!(described, Some([1, 13, 0, 1]));

    capture.hdr = true;
    capture.accounts = true;

    let spent = captured(&gpu, &mut stage, &capture).expect("a capture");
    let account = spent.account.expect("an account");
    let report = scratch.path("graph.txt");

    account_into(&report, &account).expect("a file");

    assert!(account.written_at(&DEVELOPED).is_some());
    assert_eq!(
        fs::read_to_string(&report).expect("the file"),
        account.to_string()
    );

    let (info, _) = shown(&into);
    let described = chunk(&fs::read(&into).expect("the file"), b"cICP");

    assert_eq!(info.bit_depth, png::BitDepth::Sixteen);
    assert_eq!(described, Some([9, 16, 0, 1]));
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

fn two_posts(squares_a_side: u16) -> Vec<u8> {
    let corners_a_side = squares_a_side + 1;
    let step = |at: u16| f32::from(at) / f32::from(squares_a_side);

    let places = [0.0, 0.8].into_iter().flat_map(|left| {
        (0..corners_a_side * corners_a_side).map(move |corner| {
            let [across, up] = [corner % corners_a_side, corner / corners_a_side].map(step);

            [left + across * 0.2, up, 0.0]
        })
    });
    let indices = [0, corners_a_side * corners_a_side]
        .into_iter()
        .flat_map(|first| {
            (0..squares_a_side * squares_a_side).flat_map(move |square| {
                let corner =
                    first + square / squares_a_side * corners_a_side + square % squares_a_side;

                [0, 1, corners_a_side, corners_a_side, 1, corners_a_side + 1]
                    .map(|beside| corner + beside)
            })
        });

    places
        .flatten()
        .flat_map(f32::to_le_bytes)
        .chain(indices.flat_map(u16::to_le_bytes))
        .collect()
}

#[test]
fn every_clump_of_a_mesh_is_seen_where_the_mesh_was_placed() {
    const SQUARES_A_SIDE: u16 = 12;
    const ACROSS: usize = 65;

    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    let corners = 2 * (SQUARES_A_SIDE + 1).pow(2);
    let indices = 2 * 6 * SQUARES_A_SIDE.pow(2);

    let [places, all] = [corners * 12, corners * 12 + indices * 2];
    let posts = GLOWING_SQUARE
        .replace("\"byteLength\": 60", &format!("\"byteLength\": {all}"))
        .replace("\"byteLength\": 48", &format!("\"byteLength\": {places}"))
        .replace("\"byteOffset\": 48", &format!("\"byteOffset\": {places}"))
        .replace(
            "\"byteLength\": 12",
            &format!("\"byteLength\": {}", indices * 2),
        )
        .replace("\"count\": 4", &format!("\"count\": {corners}"))
        .replace("\"count\": 6", &format!("\"count\": {indices}"));

    fs::write(scratch.path("models/square.gltf"), &posts).expect("a model");
    fs::write(scratch.path("models/square.bin"), two_posts(SQUARES_A_SIDE)).expect("a buffer");

    let library = Library::in_folder(scratch.path("library"));
    let cooked = imported(&scratch.path("models/square.gltf"), &library).expect("a model");

    assert!(cooked.it.meshes[0].clumps.len() > 1);

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a staged scene");
    let into = scratch.path("shown.png");
    let capture = Capture {
        view: None,
        size: Size {
            width: ACROSS as u32,
            height: ACROSS as u32,
        },
        frames: 1,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into: &into,
    };

    captured(&gpu, &mut stage, &capture).expect("a capture");

    let (info, pixels) = shown(&into);

    let middle = &pixels[ACROSS / 2 * info.line_size..][..ACROSS * 3];
    let shines: Vec<bool> = middle.chunks(3).map(|pixel| pixel[0] > 200).collect();
    let posts_seen = shines.windows(2).filter(|beside| !beside[0] && beside[1]);

    assert_eq!(posts_seen.count(), 2, "{shines:?}");
    assert!(!shines[ACROSS / 2]);
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_model_is_looked_for_only_inside_the_folders_models_are_read_from() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    let open = |file: &str| {
        fs::write(
            scratch.path("scene.toml"),
            SCENE.replace("models/square.gltf", file),
        )
        .expect("a scene");

        Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .map(drop)
    };

    assert!(matches!(
        open("../models/square.gltf"),
        Err(Error::OutsideItsFolders { .. })
    ));
    assert!(matches!(
        open("models/circle.gltf"),
        Err(Error::NoSuchFile { path }) if path == Path::new("models/circle.gltf")
    ));

    fs::rename(scratch.path("models"), scratch.path("sources")).expect("a folder moved");

    open("square.gltf").expect("a model among the sources");
}

struct Sinking;

fn sinks(clock: Res<'_, Clock>, mut places: Query<'_, '_, &mut Place, With<Model>>) {
    for mut place in &mut places {
        place.at[1] -= 50.0 * f64::from(clock.seconds());
    }
}

impl Plugin for Sinking {
    fn plugged(&self, into: &mut Game) -> Result<()> {
        into.every_frame(Phase::Move, sinks);

        Ok(())
    }
}

#[test]
fn what_a_game_moves_is_moved_in_the_picture() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::with(&[&Sinking]).expect("a game"),
    )
    .expect("a staged scene");
    let into = scratch.path("shown.png");

    let mut glows = || {
        let capture = Capture {
            view: None,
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
            into: &into,
        };

        captured(&gpu, &mut stage, &capture).expect("a capture");
        stage.advance(Duration::from_millis(200));

        let (info, pixels) = shown(&into);

        pixels[16 * info.line_size + 16 * 3] > 200
    };

    assert!(glows());
    assert!(!glows());
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

fn turns(clock: Res<'_, Clock>, mut all: Query<'_, '_, &mut Hidden>) {
    for mut hidden in &mut all {
        hidden.is_hidden = clock.frames % 2 == 0;
    }
}

struct TurnedEachFrame;

impl Plugin for TurnedEachFrame {
    fn plugged(&self, into: &mut Game) -> Result<()> {
        into.every_frame(Phase::Think, turns);

        Ok(())
    }
}

#[test]
fn what_is_hidden_is_out_of_the_picture_and_is_whole_in_the_first_it_comes_back_in() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let scene = SCENE.replace("nits = 100.0 }", "nits = 100.0 }\nhidden = {}");

    fs::write(scratch.path("scene.toml"), scene).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::with(&[&TurnedEachFrame]).expect("a game"),
    )
    .expect("a staged scene");
    let into = scratch.path("shown.png");

    let mut glows = || {
        let capture = Capture {
            view: None,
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
            into: &into,
        };

        captured(&gpu, &mut stage, &capture).expect("a capture");
        stage.advance(Duration::from_millis(16));

        let (info, pixels) = shown(&into);

        pixels[16 * info.line_size + 16 * 3] > 200
    };

    let seen: Vec<bool> = (0..6).map(|_| glows()).collect();

    assert!(seen.windows(2).all(|two| two[0] != two[1]), "{seen:?}");
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_model_nobody_had_when_the_scene_was_opened_arrives_while_it_plays() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    fs::write(
        scratch.path("brings.rhai"),
        "fn begins() { bring(\"scene.toml\", vec(0, 0, 0)); }",
    )
    .expect("a script");
    fs::write(
        scratch.path("empty.toml"),
        "laurus = \"scene\"\nversion = 1\nsky.lux = 0\n\
         [entities.eyes]\nplace = { at = [5, 1, 1], bearing = 90 }\nview.field = 45\n\
         [entities.one]\nscript.file = \"brings.rhai\"\n",
    )
    .expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("empty.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    let is_here = |stage: &mut Stage| stage.views().iter().any(|named| named.name == "its own");

    for _ in 0..1000 {
        if is_here(&mut stage) {
            break;
        }

        stage.advance(Duration::from_millis(1));
        thread::sleep(Duration::from_millis(5));
    }

    assert!(is_here(&mut stage));

    let into = scratch.path("shown.png");
    let glows = |stage: &mut Stage| {
        let capture = Capture {
            view: None,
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
            into: &into,
        };

        captured(&gpu, stage, &capture).expect("a capture");

        let (info, pixels) = shown(&into);

        pixels[16 * info.line_size + 16 * 3] > 200
    };
    let is_made = |stage: &mut Stage, file: &str, nits: f32| {
        let world = &mut stage.game.world;

        for mut model in world.query::<&mut Model>().iter_mut(world) {
            file.clone_into(&mut model.file);
            model.nits = nits;
        }
    };

    assert!(glows(&mut stage));

    is_made(&mut stage, "models/square.gltf", 0.0);

    assert!(!glows(&mut stage));

    is_made(&mut stage, "models/square.gltf", 7.0);

    assert!(glows(&mut stage));

    is_made(&mut stage, "models/nowhere.gltf", 7.0);
    stage.advance(Duration::from_secs(31));

    assert!(!glows(&mut stage));

    is_made(&mut stage, "models/square.gltf", 7.0);

    assert!(glows(&mut stage));
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_floor_a_script_brings_is_stood_on() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();

    fs::write(
        scratch.path("slab.toml"),
        "laurus = \"scene\"\nversion = 1\n[entities.slab]\n\
         place = { at = [-2, 0, 2], pitch = -90, scale = 4 }\n\
         model.file = \"models/square.gltf\"\nsolid.shape = \"mesh\"\n",
    )
    .expect("a scene");
    fs::write(
        scratch.path("brings.rhai"),
        "fn begins() { bring(\"slab.toml\", vec(0, 0, 0)); }",
    )
    .expect("a script");
    fs::write(
        scratch.path("pit.toml"),
        "laurus = \"scene\"\nversion = 1\n\
         [entities.one]\nscript.file = \"brings.rhai\"\n\
         [entities.someone]\nplace.at = [0, 1, 0]\nwalker = {}\n",
    )
    .expect("a scene");

    let mut stage = Stage::open(
        &gpu(),
        &scratch.path("pit.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.play_for(Duration::from_secs(2));

    let world = &stage.game.world;
    let someone = world
        .resource::<Known>()
        .entity(&Id::new("someone").expect("an id"))
        .expect("someone is known");

    let stands = world.get::<Place>(someone).expect("someone stands").at;

    assert!(stands[1].abs() < 0.05, "{stands:?}");
}

const BADGE: &str = r#"
[entities.badge]
panel = { stands = "top-left", wide = 100.0, high = 100.0 }
picture = { file = "pictures/badge.png", edge = 1.0 }
"#;
const A_FLOOR: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place = { at = [-2.0, 0.0, 2.0], pitch = -90.0, scale = 4.0 }
model.file = "models/square.gltf"
solid.shape = "mesh"

[entities.someone]
place.at = [0.0, 1.0, 0.0]
walker = {}
"#;

#[test]
fn a_model_that_is_solid_as_its_mesh_is_stood_on() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let scene = scratch.path("floor.toml");

    fs::write(&scene, A_FLOOR).expect("a scene");

    let mut stage =
        Stage::open(&gpu(), &scene, &scratch.folders(), Game::default()).expect("a staged scene");

    for _ in 0..120 {
        stage.advance(Duration::from_millis(17));
    }

    let world = &stage.game.world;
    let someone = world
        .resource::<Known>()
        .entity(&Id::new("someone").expect("an id"))
        .expect("someone is known");

    let stands = world.get::<Place>(someone).expect("someone stands").at;

    assert!(stands[1].abs() < 0.05, "{stands:?}");
}

#[test]
fn bindings_a_person_wrote_are_taken_and_ones_that_make_no_sense_are_left() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    let written_with = |text: &str| {
        fs::create_dir_all(scratch.path("settings")).expect("a folder");
        fs::write(scratch.path("settings/bindings.toml"), text).expect("bindings");

        let stage = Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a staged scene");

        stage.game.world.resource::<Bound>().0.written()
    };
    let unsaid = Game::default().world.resource::<Bound>().0.written();

    let bound =
        written_with("laurus = \"bindings\"\nversion = 1\n[flying]\nhurry = [\"MouseForward\"]");
    let left = written_with("laurus = \"bindings\"\nversion = 1\n[flying]\nhurry = [\"Hyper\"]");

    assert!(bound.contains("hurry = [\"MouseForward\"]"), "{bound}");
    assert_ne!(bound, unsaid);
    assert_eq!(left, unsaid);
}

#[test]
fn what_a_scene_places_and_what_a_script_brings_stand_with_all_that_is_in_them() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();

    fs::write(
        scratch.path("post.toml"),
        "laurus = \"scene\"\nversion = 1\n\
         [entities.lamp]\nplace.at = [0, 3, 0]\nlamp.lumens = 100\nparent = \"pole\"\n\
         [entities.pole]\nplace.at = [0.5, 0, 0]\n",
    )
    .expect("a scene");
    fs::write(
        scratch.path("brings.rhai"),
        "fn begins() { let post = bring(\"post.toml\", vec(7, 0, 0)); post.place.bearing = 180.0; }",
    )
    .expect("a script");
    fs::write(
        scratch.path("street.toml"),
        "laurus = \"scene\"\nversion = 1\n\
         [entities.post]\nfrom = \"post.toml\"\nplace.at = [1, 0, 0]\n\
         [entities.\"post/lamp\"]\nlamp.kelvin = 5000\n\
         [entities.one]\nscript.file = \"brings.rhai\"\n",
    )
    .expect("a scene");

    let mut stage = Stage::open(
        &gpu(),
        &scratch.path("street.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.advance(Duration::from_millis(20));

    let world = &stage.game.world;
    let stands = |of: &str| {
        let entity = world
            .resource::<Known>()
            .entity(&Id::new(of).expect("an id"))
            .expect("an entity");

        world.get::<Standing>(entity).expect("it stands").at
    };

    assert!(stands("post/lamp").distance(DVec3::new(1.5, 3.0, 0.0)) < 1e-6);
    assert!(stands("brought-1/lamp").distance(DVec3::new(6.5, 3.0, 0.0)) < 1e-6);

    fs::write(
        scratch.path("post.toml"),
        "laurus = \"scene\"\nversion = 1\n[entities.b]\nfrom = \"street.toml\"",
    )
    .expect("a scene");

    let refused = Stage::open(
        &gpu(),
        &scratch.path("street.toml"),
        &scratch.folders(),
        Game::default(),
    );

    assert!(matches!(refused.err(), Some(Error::Scene { .. })));
}

#[test]
fn a_reed_that_bows_leaves_the_place_it_stood_in_and_comes_back_to_it() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    fs::write(scratch.path("models/reed.glb"), Plain::Reed.as_glb()).expect("a model");
    fs::write(
        scratch.path("reeds.toml"),
        "laurus = \"scene\"\nversion = 1\n\
         [sky]\nlux = 0.0\n\
         [entities.reed]\nplace = { at = [0, 0, 0], bearing = 90 }\nmodel.file = \"models/reed.glb\"\n\
         motion = { clip = \"bow\", loops = false }\n\
         [entities.behind]\nplace = { at = [-1.5, 0.5, -1], scale = 3.0 }\n\
         model = { file = \"models/square.gltf\", nits = 100.0 }\n\
         [entities.eye]\nplace.at = [0, 1.7, 1]\nview = { field = 10.0 }\n",
    )
    .expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("reeds.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a staged scene");
    let into = scratch.path("shown.png");

    let mut is_in_the_way = || {
        let capture = Capture {
            view: None,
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
            into: &into,
        };

        captured(&gpu, &mut stage, &capture).expect("a capture");

        for _ in 0..10 {
            stage.advance(Duration::from_millis(100));
        }

        let (info, pixels) = shown(&into);

        pixels[16 * info.line_size + 16 * 3] < 40
    };

    assert!(is_in_the_way());
    assert!(!is_in_the_way());
    assert!(is_in_the_way());
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_device_that_fills_up_while_a_game_plays_has_its_textures_made_coarser() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    fs::write(scratch.path("models/ground.glb"), Plain::Ground.as_glb()).expect("a model");
    fs::write(
        scratch.path("ground.toml"),
        "laurus = \"scene\"\nversion = 1\n[sky]\n\
         [entities.ground]\nmodel.file = \"models/ground.glb\"\n\
         [entities.eye]\nplace = { at = [0, 1, 0], pitch = -90.0 }\nview = {}\n",
    )
    .expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("ground.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a staged scene");
    let into = scratch.path("shown.png");

    let mut passed = || {
        stage.advance(Duration::from_millis(20));
        captured(
            &gpu,
            &mut stage,
            &Capture {
                view: None,
                size: Size {
                    width: 16,
                    height: 16,
                },
                frames: 2,
                filming: Filming::Settled,
                hdr: false,
                upscalers: None,
                accounts: false,
                counts_rays: false,
                peeks_at: None,
                into: &into,
            },
        )
        .expect("a capture");

        gpu.memory().used
    };

    let whole = passed();

    gpu.hold_to(1 << 20);

    let shed = passed();

    assert_eq!(passed(), shed);
    assert!(shed < whole, "{shed} {whole}");
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

fn badge_into(path: &Path) {
    let file = File::create(path).expect("a file");
    let mut encoder = png::Encoder::new(file, 3, 3);

    encoder.set_color(png::ColorType::Rgb);
    encoder.set_depth(png::BitDepth::Eight);
    encoder
        .write_header()
        .and_then(|mut writer| writer.write_image_data(&[0, 255, 0].repeat(9)))
        .expect("a picture");
}

fn is_of_the_badge(pixel: &[u8]) -> bool {
    pixel[0] < 4 && pixel[1] > 250 && pixel[2] < 4
}

fn of_the_square(stage: &mut Stage, gpu: &Gpu, into: &Path) -> Vec<u8> {
    let capture = Capture {
        view: Some("from the west"),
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

    shown(into).1
}

#[test]
fn an_exported_project_is_one_file_that_looks_as_its_folder_does_and_needs_nothing_else() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let project = scratch.path("project");
    let into = project.join("export");
    let program = scratch.path("program");

    fs::create_dir_all(project.join("scenes")).expect("a folder of scenes");
    fs::create_dir_all(project.join("models")).expect("a folder of models");
    fs::create_dir_all(project.join("pictures")).expect("a folder of pictures");
    fs::create_dir_all(scratch.path("sources")).expect("a folder of sources");

    for file in ["square.gltf", "square.bin"] {
        fs::copy(
            scratch.path("models").join(file),
            project.join("models").join(file),
        )
        .expect("a model");
    }

    fs::write(scratch.path("sources/ball.glb"), Plain::Ball.as_glb())
        .expect("a model of the person's");
    fs::write(scratch.path("sources/helps.rhai"), "fn helps() { 1 }").expect("a shared script");
    fs::write(
        project.join("scenes/turns.rhai"),
        "use \"helps.rhai\"; fn begins() { helps(); }",
    )
    .expect("a script");
    fs::write(&program, "a program").expect("a program");
    badge_into(&project.join("pictures/badge.png"));
    fs::write(project.join(".hidden"), "nobody's").expect("a hidden file");
    fs::write(
        project.join("project.toml"),
        "laurus = \"project\"\nversion = 1\n\nname = \"A Game: of mine\"\nopens = \"scenes/first.toml\"\n",
    )
    .expect("a project");
    fs::write(
        project.join("scenes/first.toml"),
        format!(
            "{SCENE}\n[entities.ball]\nplace.at = [0.0, -50.0, 0.0]\nmodel.file = \"ball.glb\"\n\n[entities.silent]\nsound.file = \"nowhere.ogg\"\n\n{BADGE}"
        ),
    )
    .expect("a scene");

    let made = exported_past_what_is_broken(&project, &into, &scratch.folders(), &program)
        .expect("an export");
    let again = exported_past_what_is_broken(&project, &into, &scratch.folders(), &program)
        .expect("another export");
    let once_more = exported_past_what_is_broken(&project, &into, &scratch.folders(), &program)
        .expect("another export");
    let pack = Pack::opened(&into.join("game.laurus")).expect("the pack");

    let (grids, named): (Vec<_>, Vec<_>) = pack
        .names()
        .partition(|name| name.starts_with("cooked/textures/"));

    assert_eq!(again, once_more);
    assert_eq!(made.missing, again.missing);
    assert_eq!((made.files, made.bytes), (again.files, again.bytes));
    assert_eq!(
        made.missing.iter().collect::<Vec<_>>(),
        ["nowhere.ogg"],
        "what is asked for and is not there is said"
    );
    assert_eq!(grids.len(), 1, "{grids:?}");
    assert_eq!(
        named,
        [
            "ball.glb",
            "helps.rhai",
            "models/square.gltf",
            "pictures/badge.png",
            "project.toml",
            "scenes/first.toml",
            "scenes/turns.rhai"
        ]
    );
    assert!(into.join("a-game-of-mine").is_file());
    assert_eq!(
        packed_beside(&into.join("a-game-of-mine")),
        Some(into.join("game.laurus"))
    );

    let elsewhere = Scratch::with_a_scene();
    let carried = elsewhere.path("game.laurus");
    let gpu = gpu();

    fs::copy(into.join("game.laurus"), &carried).expect("the pack, taken elsewhere");

    let mut loose = Stage::open(
        &gpu,
        &project.join("scenes/first.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("the project's scene");
    let mut packed = Stage::open(
        &gpu,
        &laurus_runtime::scene_asked_for(&carried).expect("the scene the pack opens"),
        &elsewhere.folders(),
        Game::default(),
    )
    .expect("the packed scene");

    let from_the_folder = of_the_square(&mut loose, &gpu, &scratch.path("loose.png"));
    let from_the_pack = of_the_square(&mut packed, &gpu, &scratch.path("packed.png"));

    assert!(from_the_folder == from_the_pack, "the pictures differ");
    assert!(from_the_pack.iter().any(|part| *part > 200));
    assert!(is_of_the_badge(&from_the_pack[..3]));
    assert!(!is_of_the_badge(&from_the_pack[3 * 10..]));
    assert!(!elsewhere.path("library").exists());
}

#[test]
fn a_model_written_again_is_seen_and_felt_as_it_is_now_and_a_broken_one_as_it_was() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    fs::write(
        scratch.path("scene.toml"),
        format!("{SCENE}\n[entities.square.solid]\nshape = \"mesh\"\n"),
    )
    .expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    let into = scratch.path("shown.png");
    let is_there = |stage: &mut Stage| {
        for _ in 0..2 {
            stage.advance(Duration::from_millis(20));
        }

        let ray = stage.game.world.resource::<Physics>().ray(
            DVec3::new(5.0, 1.0, 1.0),
            Vec3::X,
            100.0,
            Past::default(),
        );
        let pixels = of_the_square(stage, &gpu, &into);
        let middle = 16 * 33 * 3 + 16 * 3;

        (ray.is_some(), pixels[middle] > 200)
    };

    let until = |stage: &mut Stage, wanted| {
        let began = Instant::now();

        while is_there(stage) != wanted && began.elapsed() < Duration::from_secs(20) {
            thread::sleep(Duration::from_millis(20));
        }

        is_there(stage)
    };

    assert_eq!(until(&mut stage, (true, true)), (true, true));

    fs::write(scratch.path("models/square.bin"), square_across(0.25)).expect("a buffer");

    assert_eq!(until(&mut stage, (false, false)), (false, false));

    fs::write(scratch.path("models/square.gltf"), "this is no model").expect("a file");
    thread::sleep(Duration::from_secs(1));

    assert_eq!(until(&mut stage, (false, false)), (false, false));
    assert!(stage.missing().is_empty());

    fs::write(scratch.path("models/square.bin"), square_across(1.0)).expect("a buffer");
    fs::write(scratch.path("models/square.gltf"), GLOWING_SQUARE).expect("a model");

    assert_eq!(until(&mut stage, (true, true)), (true, true));
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_model_is_kept_for_sound_as_it_is_read_and_again_as_it_is_written_again() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    let kept = |stage: &Stage| {
        let forms = stage.game.world.resource::<Forms>();
        let triangles = forms
            .barrier_of("models/square.gltf")
            .map(|barrier| barrier.triangles());

        (triangles, forms.changes_of_the_barriers())
    };

    let (triangles, changes) = kept(&stage);

    fs::write(scratch.path("models/square.bin"), square_across(4.0)).expect("a buffer");

    let began = Instant::now();

    while kept(&stage).1 == changes && began.elapsed() < Duration::from_secs(20) {
        stage.advance(Duration::from_millis(20));
        thread::sleep(Duration::from_millis(20));
    }

    let (triangles_again, changes_again) = kept(&stage);

    assert_eq!(triangles, Some(2));
    assert_eq!(triangles_again, Some(2));
    assert!(changes_again > changes);
}

#[test]
fn a_moon_stands_where_a_scene_puts_it_and_stars_only_where_it_asks_for_them() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    let shown_under = |sky: &str| {
        fs::write(
            scratch.path("night.toml"),
            format!(
                r#"
                    laurus = "scene"
                    version = 1

                    [sky]
                    sun_height = -50.0
                    sun_bearing = 250.0
                    {sky}

                    [entities.eye]
                    name = "from the west"
                    place = {{ pitch = 40.0, bearing = 70.0 }}
                    view = {{ field = 4.0, stops = -2.0 }}
                "#
            ),
        )
        .expect("a scene");

        let mut stage = Stage::open(
            &gpu,
            &scratch.path("night.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a night");

        of_the_square(&mut stage, &gpu, &scratch.path("night.png"))
    };
    let middle_of = |pixels: &[u8]| pixels[16 * 33 * 3 + 16 * 3];
    let brightest_of = |pixels: &[u8]| pixels.iter().copied().max().expect("a picture");

    let unsaid = shown_under("");
    let starlit = shown_under("stars = 400.0");
    let moonlit = shown_under("moon_height = 40.0\nmoon_bearing = 70.0");
    let moonlit_beside = shown_under("moon_height = 40.0\nmoon_bearing = 64.0");

    assert_eq!(brightest_of(&unsaid), 0);
    assert!(brightest_of(&starlit) > 20);
    assert!(middle_of(&moonlit) > 200);
    assert!(middle_of(&moonlit_beside) < 100);
}

const ANYWHERE: &str = r#"
laurus = "scene"
version = 1

[sky]
lux = 20000.0

[entities.floor]
place = { at = [X, 0.0, Z] }
solid = { shape = "box", size = [40.0, 1.0, 40.0] }

[entities.wall]
place = { at = [X, 0.0, Z], scale = 4.0 }
model.file = "models/square.gltf"

[entities.falls]
place = { at = [X, 3.0, Z], scale = 0.5 }
model.file = "models/square.gltf"
solid = { shape = "box", size = [0.5, 0.5, 0.5] }
body = {}

[entities.lamp]
place.at = [X, 2.0, Z]
lamp = { lumens = 20000.0 }

[entities.eyes]
name = "from the west"
place = { at = [X, 1.0, Z] }
view = { field = 60.0 }
"#;

#[test]
fn a_thousand_kilometres_from_the_origin_all_looks_and_falls_as_it_does_beside_it() {
    const FAR: f64 = 1_048_576.0;

    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    let seen_at = |origin: f64| {
        let offsets = [
            ("floor", 0.0, 0.0),
            ("wall", -2.0, -4.0),
            ("falls", 0.5, -2.0),
            ("lamp", 1.0, 0.0),
            ("eyes", 0.0, 2.0),
        ];
        let mut text = ANYWHERE.to_owned();

        for (entity, across, along) in offsets {
            let (before, after) = text
                .split_once(&format!("[entities.{entity}]"))
                .expect("an entity");

            text = format!(
                "{before}[entities.{entity}]{}",
                after
                    .replacen('X', &format!("{:?}", origin + across), 1)
                    .replacen('Z', &format!("{:?}", along - origin), 1)
            );
        }

        fs::write(scratch.path("scene.toml"), text).expect("a scene");

        let mut stage = Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a staged scene");

        stage.play_for(Duration::from_millis(500));

        let picture = of_the_square(&mut stage, &gpu, &into);
        let falls = {
            let world = &stage.game.world;
            let falls = world
                .resource::<Known>()
                .entity(&Id::new("falls").expect("an id"))
                .expect("it falls");

            world.get::<Standing>(falls).expect("it stands").at
        };

        (picture, falls - DVec3::new(origin, 0.0, -origin))
    };

    let (near, fell) = seen_at(0.0);
    let (far, fell_far) = seen_at(FAR);

    let differ = near
        .iter()
        .zip(&far)
        .map(|(one, other)| one.abs_diff(*other))
        .max();

    assert!(fell.y < 2.5, "{fell}");
    assert!((fell - fell_far).length() < 1e-6, "{fell} {fell_far}");
    assert!(near.iter().any(|part| *part > 100));
    assert!(differ.is_some_and(|differ| differ <= 1), "{differ:?}");
}

#[test]
fn game_settings_survive_play_and_reset_to_the_project_without_overwriting_broken_bindings() {
    use laurus_runtime::{
        Key, Source,
        settings::{Change, FULL, Page, RATE},
    };

    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let scene = scratch.path("scene.toml");
    let for_every_game = scratch.path("settings/bindings.toml");
    let before = "laurus = \"bindings\"\nversion = 1\n[flying]\nhurry = [\"KeyO\"]";

    let open = || {
        Stage::open_to_edit(&gpu, &scene, &scratch.folders(), Game::default())
            .expect("a staged scene")
    };

    fs::write(scratch.path("project.toml"),"laurus = \"project\"\nversion = 1\nframes_a_second = 75\nwindow = { fills_the_screen = true }\n[bindings.flying]\nhurry = [\"KeyH\"]").expect("a project");

    let hurry = |stage: &Stage| {
        stage
            .bindings()
            .into_iter()
            .find(|binding| binding.context == "flying" && binding.action.as_ref() == "hurry")
            .expect("a flying action")
    };
    let mut stage = open();

    assert_eq!(stage.setting(RATE), 75.0);
    assert_eq!(stage.setting(FULL), 1.0);
    assert!(stage.upscaler_unavailable().is_some());

    stage.adjust(Change::Set(RATE, 120.0));
    stage.adjust(Change::Set(FULL, 0.0));

    assert_eq!(stage.setting(RATE), 120.0);
    assert_eq!(stage.setting(FULL), 0.0);

    stage.adjust(Change::Set(RATE, RATE.default));

    assert_eq!(RATE.shown(stage.setting(RATE)), "Display");

    stage.adjust(Change::Reset(Page::Graphics));
    stage.play(Game::default()).expect("play");
    stage.adjust(Change::Bind(hurry(&stage), Some(vec![Key::KeyG.into()])));
    stage.stop();

    assert_eq!(stage.setting(RATE), 75.0);
    assert_eq!(stage.setting(FULL), 1.0);
    assert_eq!(hurry(&stage).sources, [Source::from(Key::KeyG)]);

    fs::write(&for_every_game, before).expect("the file there was");

    let mut again = open();

    assert_eq!(hurry(&again), hurry(&stage));

    again.adjust(Change::Reset(Page::Controls));

    assert_eq!(hurry(&open()).sources, [Source::from(Key::KeyH)]);

    assert_eq!(
        fs::read_to_string(for_every_game).expect("still there"),
        before
    );

    let bindings = fs::read_dir(scratch.path("settings/games"))
        .expect("a folder for each game")
        .flatten()
        .next()
        .expect("this game's")
        .path()
        .join("bindings.toml");

    fs::write(&bindings, "[").expect("a broken file");

    let mut broken = open();

    broken.adjust(Change::Bind(hurry(&broken), Some(Vec::new())));

    assert_eq!(fs::read_to_string(bindings).expect("still there"), "[");
}

#[test]
fn the_project_and_both_binding_files_change_live_without_losing_script_actions() {
    use laurus_runtime::{
        Key, Source,
        settings::{Change, RATE},
    };

    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let scene = scratch.path("ride.toml");
    let project = scratch.path("project.toml");
    let global = scratch.path("settings/bindings.toml");
    let personal = scratch.path("settings/games/Ride/bindings.toml");
    let made = r#"laurus = "project"
version = 1
name = "Ride"
frames_a_second = 60
[bindings.scripted]
brake = ["KeyB"]
"#;
    let keys = "laurus = \"bindings\"\nversion = 1\n[scripted]\nbrake = [\"KeyG\"]";

    fs::create_dir_all(personal.parent().unwrap()).expect("settings");
    fs::write(
        &scene,
        "laurus = \"scene\"\nversion = 1\n[entities.cart]\nscript.file = \"drive.rhai\"",
    )
    .expect("a scene");
    fs::write(
        scratch.path("drive.rhai"),
        r#"fn begins() { asks("ride", "KeyJ"); }"#,
    )
    .expect("a script");
    fs::write(&project, made).expect("a project");

    let gpu = gpu();
    let mut stage =
        Stage::open_to_edit(&gpu, &scene, &scratch.folders(), Game::default()).expect("a stage");
    let binding = |stage: &Stage, action: &str| {
        stage
            .bindings()
            .into_iter()
            .find(|binding| binding.action == action)
            .expect("an action")
    };
    let until = |stage: &mut Stage, key: Key| {
        let began = Instant::now();

        while binding(stage, "brake").sources != [Source::from(key)] {
            assert!(
                began.elapsed() < Duration::from_secs(8),
                "waiting for {key:?}"
            );

            thread::sleep(Duration::from_millis(20));
            stage.advance(Duration::from_millis(20));
        }

        assert_eq!(binding(stage, "ride").sources, [Source::from(Key::KeyJ)]);
    };

    stage.play(Game::default()).expect("a game");
    stage.advance(Duration::ZERO);
    until(&mut stage, Key::KeyB);
    fs::write(&project, made.replace("KeyB", "KeyX").replace("60", "90")).expect("new defaults");
    until(&mut stage, Key::KeyX);

    assert_eq!(stage.setting(RATE), 90.0);

    fs::write(&global, keys).expect("personal defaults");
    until(&mut stage, Key::KeyG);
    fs::write(&personal, keys.replace("KeyG", "KeyP")).expect("per-game keys");
    until(&mut stage, Key::KeyP);

    fs::write(&personal, "[").expect("a broken override");

    assert!(stage.reload_bindings().is_err());
    assert_eq!(binding(&stage, "brake").sources, [Source::from(Key::KeyP)]);

    stage.adjust(Change::Bind(binding(&stage, "brake"), None));

    assert_eq!(fs::read_to_string(&personal).unwrap(), "[");

    fs::remove_file(&personal).expect("remove the broken override");
    stage.reload_bindings().expect("restore the global keys");
    stage.stop();

    assert_eq!(binding(&stage, "brake").sources, [Source::from(Key::KeyG)]);
    assert!(
        !stage
            .bindings()
            .iter()
            .any(|binding| binding.action == "ride")
    );
}
