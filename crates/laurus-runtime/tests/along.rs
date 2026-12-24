use std::{collections::BTreeSet, fs, path::Path, time::Duration};

use glam::{DVec3, Vec3};
use laurus_asset::{Block, Heights};
use laurus_physics::{Past, Physics};
use laurus_runtime::{Capture, Changed, Filming, Game, Gpu, Size, Stage, block_into, captured};
use laurus_scene::{Id, Place, Scene, Written};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
    terrains::{lies_at, until},
};

const LOOKED_AT: Size = Size {
    width: 96,
    height: 64,
};
const SAMPLES: u32 = 65;
const HOLDS_WITHIN: f64 = 0.06;

const GOES_AHEAD: &str = "
fn each_step(seconds) { walk(me, vec(0, 0, -1.5)); }
";

const FENCED: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 60.0

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [80.0, 1.0, 80.0]

[entities.eye]
name = "eye"
place = { at = [0.0, 8.0, 12.0], pitch = -30.0 }
view = {}

[entities.wall]
place.at = [0.0, 0.0, -4.0]
profile = { points = "-0.2 0, 0.2 0, 0.2 1.5, -0.2 1.5", upright = true }
solid = { shape = "mesh" }

[entities.wall-1]
parent = "wall"
place.at = [-12.0, 0.0, 0.0]
point.rank = 1

[entities.wall-2]
parent = "wall"
place.at = [-6.0, 0.0, 0.3]
point.rank = 2

[entities.wall-3]
parent = "wall"
place.at = [-1.0, 0.0, 0.0]
point.rank = 3

[entities.fence]
place.at = [0.0, 0.0, -4.0]
row = { model = "post.glb", every = 0.5 }
solid = { shape = "hull" }

[entities.fence-1]
parent = "fence"
place.at = [1.0, 0.0, 0.0]
point.rank = 1

[entities.fence-2]
parent = "fence"
place.at = [12.0, 0.0, 0.0]
point.rank = 2

[entities.at-the-wall]
place.at = [-6.0, 0.02, 0.0]
walker = {}
script.file = "goes.rhai"

[entities.at-the-gap]
place.at = [0.0, 0.02, 0.0]
walker = {}
script.file = "goes.rhai"

[entities.at-the-fence]
place.at = [7.1, 0.02, 0.0]
walker = {}
script.file = "goes.rhai"

[entities.finds-a-way]
place.at = [-4.0, 0.02, 0.0]
walker = {}
navigates = { to = [-4.0, 0.0, -9.0] }
"#;

const HILLY: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 60.0

[entities.hills]
terrain = { heights = "hills.png", across = 64.0, rises = 10.0 }
solid = { shape = "mesh" }

[entities.stone]
place.at = [6.0, 5.0, 0.0]
solid.size = [4.0, 10.0, 4.0]
static = {}

[entities.eye]
name = "eye"
place = { at = [0.0, 30.0, 0.0], pitch = -90.0 }
view = {}

[entities.wall]
profile = { points = "-0.2 -0.5, 0.2 -0.5, 0.2 1, -0.2 1", upright = true, grounded = true }
row = { model = "post.glb", grounded = true, aside = 3.0 }
solid = { shape = "mesh" }

[entities.wall-1]
parent = "wall"
place.at = [-20.0, 12.0, 0.0]
point.rank = 1

[entities.wall-2]
parent = "wall"
place.at = [20.0, 12.0, 0.0]
point.rank = 2
"#;

const NOTHING_SOUND: &str = r#"
laurus = "scene"
version = 1

[entities.eye]
name = "eye"
place.at = [0.0, 2.0, 5.0]
view = {}

[entities.lone]
row = { model = "post.glb" }
profile = {}
solid = {}

[entities.lone-1]
parent = "lone"
point = {}

[entities.none]
row = { model = "post.glb", closes = true }
profile = { closes = true }

[entities.twice]
row = { model = "post.glb", every = 0.01, at_points = "post.glb" }
profile = { radius = 40.0 }
solid = { shape = "mesh" }

[entities.twice-1]
parent = "twice"
point = {}

[entities.twice-2]
parent = "twice"
point = {}

[entities.twice-3]
parent = "twice"
place.at = [1.0, 0.0, 0.0]
point = {}

[entities.long]
row = { model = "post.glb", every = 0.01 }
profile = { points = "0 0, 1 1, 1 0, 0 1" }

[entities.long-1]
parent = "long"
point = {}

[entities.long-2]
parent = "long"
place.at = [100000.0, 0.0, 0.0]
point = {}

[entities.unread]
profile = { points = "0 0, 1" }

[entities.unread-1]
parent = "unread"
point = {}

[entities.unread-2]
parent = "unread"
place.at = [4.0, 0.0, 0.0]
point = {}
"#;

fn scratch_of(scene: &str) -> Scratch {
    let scratch = Scratch::with_a_scene();
    let post = Block {
        size: [0.12, 1.2, 0.12],
        is_round: false,
        colour: [150, 110, 70],
        top: None,
        glows: 0.0,
    };

    fs::write(scratch.path("scene.toml"), scene).expect("a scene");
    fs::write(scratch.path("goes.rhai"), GOES_AHEAD).expect("a script");
    block_into(&scratch.path("post.glb"), &post).expect("a post");

    scratch
}

fn rises(scratch: &Scratch, height: impl Fn(u32, u32) -> f32 + Sync) {
    let heights = Heights::made(SAMPLES, SAMPLES, height);

    fs::write(scratch.path("hills.png"), heights.as_png()).expect("a picture");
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

fn kept(folder: &Path, found: &mut BTreeSet<String>) {
    for entry in fs::read_dir(folder).into_iter().flatten().flatten() {
        let path = entry.path();

        if path.is_dir() {
            kept(&path, found);
        } else {
            found.insert(path.display().to_string());
        }
    }
}

fn kept_of(scratch: &Scratch) -> BTreeSet<String> {
    let mut found = BTreeSet::new();

    kept(&scratch.path("library"), &mut found);
    found
}

fn capture(stage: &mut Stage, gpu: &Gpu, into: &Path) -> Vec<u8> {
    let capture = Capture {
        view: Some("eye"),
        size: LOOKED_AT,
        frames: 4,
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

fn top_at(stage: &Stage, x: f64, z: f64) -> Option<f64> {
    stage
        .game
        .world
        .resource::<Physics>()
        .ray(DVec3::new(x, 60.0, z), Vec3::NEG_Y, 100.0, Past::default())
        .map(|met| met.at.y)
}

#[test]
fn a_walker_is_stopped_by_what_is_laid_along_a_curve_and_finds_the_gap_in_it() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = scratch_of(FENCED);
    let gpu = gpu();

    let mut stage = opened(&scratch, &gpu);

    stage.play_for(Duration::from_secs(12));

    let [wall, gap, fence, found] = ["at-the-wall", "at-the-gap", "at-the-fence", "finds-a-way"]
        .map(|walker| lies_at(&stage, walker));

    assert!(wall.z > -3.8 && wall.z < -2.5, "{wall}");
    assert!(fence.z > -4.0 && fence.z < -2.5, "{fence}");
    assert!(gap.z < -8.0, "{gap}");
    assert!(found.distance(DVec3::new(-4.0, 0.0, -9.0)) < 0.6, "{found}");
    assert!(stage.missing().is_empty());
}

#[test]
fn what_is_laid_lies_on_the_ground_and_on_what_stands_there_and_goes_with_it() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = scratch_of(HILLY);
    let gpu = gpu();

    rises(&scratch, |x, _| x as f32 / (SAMPLES - 1) as f32);

    let mut stage = opened(&scratch, &gpu);

    stage.play_for(Duration::from_millis(500));

    for x in [-15.0, -8.0, 0.0, 15.0] {
        let slopes = (x / 64.0 + 0.5) * 10.0;
        let top = top_at(&stage, x, 0.0).expect("a wall");

        assert!((top - slopes - 1.0).abs() < HOLDS_WITHIN, "{x}: {top}");
    }

    let over_the_stone = top_at(&stage, 6.0, 0.0).expect("a wall");

    assert!((over_the_stone - 11.0).abs() < HOLDS_WITHIN);

    rises(&scratch, |_, _| 0.3);

    let is_flat = |stage: &Stage| {
        top_at(stage, -8.0, 0.0).is_some_and(|top| (top - 4.0).abs() < HOLDS_WITHIN)
    };

    assert!(
        until(&mut stage, is_flat),
        "{:?}",
        top_at(&stage, -8.0, 0.0)
    );
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_second_opening_makes_nothing_and_a_point_that_moved_makes_its_own_parts_alone() {
    if gpu_is_skipped() {
        return;
    }

    let long: String = (1..=40)
        .map(|rank| {
            format!(
                "\n[entities.wall-{rank}]\nparent = \"wall\"\nplace.at = [{}, 0.0, {}]\npoint.rank = {rank}\n",
                rank as f64 * 10.0 - 200.0,
                if rank % 2 == 0 { 2.0 } else { -2.0 }
            )
        })
        .collect();
    let scene = format!(
        "laurus = \"scene\"\nversion = 1\n\n[entities.eye]\nname = \"eye\"\n\
         place = {{ at = [0.0, 60.0, 40.0], pitch = -45.0 }}\nview = {{}}\n\n\
         [entities.wall]\nprofile = {{ points = \"-1 0, 1 0, 1 3, -1 3\" }}\n{long}"
    );
    let scratch = scratch_of(&scene);
    let gpu = gpu();
    let into = scratch.path("shown.png");

    let mut stage = opened(&scratch, &gpu);

    let seen = capture(&mut stage, &gpu, &into);
    let made = kept_of(&scratch);

    drop(stage);

    let mut again = opened(&scratch, &gpu);

    let seen_again = capture(&mut again, &gpu, &into);

    assert!(made.len() > 15, "{}", made.len());
    assert_eq!(kept_of(&scratch), made);
    assert_eq!(seen_again.len(), seen.len());

    drop(again);

    let middle = "place.at = [0, 0.0, 2]";

    assert!(scene.contains(middle));

    fs::write(
        scratch.path("scene.toml"),
        scene.replace(middle, "place.at = [0.0, 0.0, 5.0]"),
    )
    .expect("a scene");

    let mut moved = opened(&scratch, &gpu);

    capture(&mut moved, &gpu, &into);

    let new = kept_of(&scratch).difference(&made).count();

    assert!(
        (1..made.len() / 2).contains(&new),
        "{new} of {}",
        made.len()
    );
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_point_moved_while_a_scene_is_edited_is_followed_at_once_and_seen() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = scratch_of(FENCED);
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let point = Id::new("wall-2").expect("an id");

    let mut stage = Stage::open_to_edit(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a stage");

    let before = capture(&mut stage, &gpu, &into);

    let mut scene: Scene = stage.written().expect("it is edited").clone();

    let written: &mut Written = scene.entities.get_mut(&point).expect("a point");

    written.put(&Place {
        at: [-6.0, 0.0, 6.0],
        ..Place::default()
    });

    let changed = Changed {
        entities: BTreeSet::from([point]),
        ..Changed::default()
    };

    stage.change(&scene, &changed).expect("it is changed");
    stage.advance(Duration::from_millis(16));

    let after = capture(&mut stage, &gpu, &into);
    let differs = before
        .iter()
        .zip(&after)
        .filter(|(one, other)| one.abs_diff(**other) > 24)
        .count();

    assert!(differs > 200, "{differs}");
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn whatever_a_file_says_is_laid_ends_in_something_sound() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = scratch_of(NOTHING_SOUND);
    let gpu = gpu();

    let mut stage = opened(&scratch, &gpu);

    stage.play_for(Duration::from_millis(200));
    capture(&mut stage, &gpu, &scratch.path("shown.png"));

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
