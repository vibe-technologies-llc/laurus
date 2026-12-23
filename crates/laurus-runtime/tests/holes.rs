use std::{fs, path::Path, sync::Arc, time::Duration};

use glam::{DVec3, Vec3};
use laurus_asset::{Block, Heights};
use laurus_physics::{Past, Physics};
use laurus_runtime::{Capture, Filming, Game, Gpu, Navigates, Size, Stage, captured};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
    terrains::{entity_of, ground_of, is_covered, lies_at, until},
};

const SAMPLES: u32 = 129;
const RISES: f64 = 20.0;
const HIGH: f64 = 10.0;
const LOW: f64 = 2.0;
const A_HAIR: f64 = 0.03;
const BRIGHTER_IN_THE_SUN: f64 = 2.0;

const A_FLOOR: Block = Block {
    size: [10.0, 1.0, 28.0],
    is_round: false,
    colour: [150, 120, 100],
    top: None,
    glows: 0.0,
};

const A_HILL_WITH_A_CAVE: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 90.0

[entities.hill]
terrain = { heights = "heights.png", across = 128.0, rises = 20.0, holes = "holes.png" }
solid = { shape = "mesh" }

[entities.green]
parent = "hill"
ground = { tint = [0.0, 0.5, 0.0] }

[entities.floor]
place.at = [0.0, 1.49, -8.0]
model.file = "floor.glb"
solid = { shape = "box", size = [10.0, 1.0, 28.0] }

[entities.stone]
place.at = [2.2, 13.0, -13.0]
solid = { shape = "box", size = [1.0, 1.0, 1.0] }
body = {}

[entities.visitor]
place.at = [0.0, 2.1, 14.0]
walker = {}
navigates = { to = [0.0, 2.0, -18.5] }

[entities.guard]
place.at = [-9.0, 10.1, -13.0]
walker = {}
navigates = { to = [9.0, 10.0, -13.0] }

[entities.down]
name = "down"
place = { at = [0.0, 30.0, -13.0], pitch = -90.0 }
view.field = 9.0

[entities.above]
name = "above"
place = { at = [0.0, 60.0, -13.0], pitch = -90.0 }
view.field = 60.0

[entities.within]
name = "within"
place = { at = [-2.5, 6.0, -13.0], pitch = -90.0 }
view.field = 100.0
"#;

fn a_hill(_: u32, z: u32) -> f32 {
    let from_the_foot = f64::from(68 - z.clamp(64, 68)) / 4.0;

    ((LOW + (HIGH - LOW) * from_the_foot) / RISES) as f32
}

fn a_mouth_and_a_shaft(x: u32, z: u32) -> f32 {
    let is_the_mouth = (61..=67).contains(&x) && (62..=69).contains(&z);
    let is_the_shaft = (61..=67).contains(&x) && (48..=54).contains(&z);

    f32::from(u8::from(is_the_mouth || is_the_shaft))
}

fn a_scene_with_a_cave(holes: &[u8]) -> Scratch {
    let scratch = Scratch::with_a_scene();
    let heights = Heights::made(SAMPLES, SAMPLES, a_hill);

    fs::write(scratch.path("heights.png"), heights.as_png()).expect("a picture");
    fs::write(scratch.path("holes.png"), holes).expect("a picture");
    fs::write(scratch.path("floor.glb"), A_FLOOR.as_glb()).expect("a model");
    fs::write(scratch.path("scene.toml"), A_HILL_WITH_A_CAVE).expect("a scene");
    scratch
}

fn holes() -> Heights {
    Heights::made(SAMPLES, SAMPLES, a_mouth_and_a_shaft)
}

fn felt_under(stage: &Stage, x: f64, z: f64) -> Option<f64> {
    let past = Past {
        one: Some(entity_of(stage, "stone")),
        ..Past::default()
    };

    stage
        .game
        .world
        .resource::<Physics>()
        .ray(DVec3::new(x, 40.0, z), Vec3::NEG_Y, 100.0, past)
        .map(|met| met.at.y)
}

fn is_near(felt: Option<f64>, height: f64) -> bool {
    felt.is_some_and(|felt| (felt - height).abs() < A_HAIR)
}

fn is_felt_at(stage: &Stage, z: f64, height: f64) -> bool {
    is_near(felt_under(stage, 1.0, z), height)
}

fn brightness_along_the_middle(stage: &mut Stage, gpu: &Gpu, view: &str, into: &Path) -> Vec<f64> {
    let size = Size {
        width: 96,
        height: 65,
    };
    let capture = Capture {
        view: Some(view),
        size,
        frames: 8,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into,
    };

    captured(gpu, stage, &capture).expect("a capture");

    let (_, picture) = shown(into);
    let row = (size.width * 3) as usize;

    picture[row * 32..row * 33]
        .as_chunks::<3>()
        .0
        .iter()
        .map(|pixel| pixel.iter().map(|channel| f64::from(*channel)).sum::<f64>() / 3.0)
        .collect()
}

#[test]
fn a_cave_is_seen_lit_entered_and_fallen_into_through_the_holes_of_a_terrain() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = a_scene_with_a_cave(&holes().as_png());
    let into = scratch.path("shown.png");
    let gpu = gpu();

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.wait_for_what_is_coming();
    stage.play_for(Duration::from_secs(1));

    assert!(is_felt_at(&stage, -13.0, LOW) && is_felt_at(&stage, 2.0, LOW));
    assert!(is_felt_at(&stage, -8.0, HIGH) && is_felt_at(&stage, -20.0, HIGH));

    let mut lowest_of_the_guard = f64::MAX;
    let have_arrived = |stage: &Stage| {
        ["visitor", "guard"].map(|walker| {
            stage
                .game
                .world
                .get::<Navigates>(entity_of(stage, walker))
                .expect("it navigates")
                .arrived
        }) == [true; 2]
    };

    for _ in 0..60 * 40 {
        if have_arrived(&stage) {
            break;
        }

        stage.advance(Duration::from_nanos(16_666_667));
        lowest_of_the_guard = lowest_of_the_guard.min(lies_at(&stage, "guard").y);
    }

    let [visitor, guard, stone] = ["visitor", "guard", "stone"].map(|id| lies_at(&stage, id));

    assert!(
        visitor.distance(DVec3::new(0.0, LOW, -18.5)) < 0.6,
        "{visitor}"
    );
    assert!(
        guard.distance(DVec3::new(9.0, HIGH, -13.0)) < 0.6,
        "{guard}"
    );
    assert!(lowest_of_the_guard > HIGH - 0.1, "{lowest_of_the_guard}");
    assert!((stone.y - LOW - 0.5).abs() < A_HAIR, "{stone}");

    let down = brightness_along_the_middle(&mut stage, &gpu, "down", &into);
    let floor_is_seen = !is_covered(&mut stage, &gpu, "down", &into);
    let within = brightness_along_the_middle(&mut stage, &gpu, "within", &into);

    let [in_the_sun, under_the_ground] = [60, 92].map(|column| within[column]);

    assert!(floor_is_seen && down.iter().all(|pixel| *pixel > 0.0));
    assert!(
        in_the_sun > under_the_ground * BRIGHTER_IN_THE_SUN,
        "{within:?}"
    );
    assert!(stage.missing().is_empty());
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn holes_closed_and_opened_while_a_scene_is_edited_are_seen_so_and_felt_so_once_it_is_played() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = a_scene_with_a_cave(&holes().as_png());
    let into = scratch.path("shown.png");
    let gpu = gpu();

    let mut stage = Stage::open_to_edit(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.wait_for_what_is_coming();

    let is_open = |stage: &Stage| {
        ground_of(stage, "hill").is_some_and(|ground| ground.height_at(0.0, -13.0).is_none())
    };
    let closed = Arc::new(Heights::made(SAMPLES, SAMPLES, |_, _| 0.0));

    assert!(is_open(&stage));
    assert!(!is_covered(&mut stage, &gpu, "above", &into));

    stage.shapes("holes.png", &closed);

    assert!(until(&mut stage, |stage| !is_open(stage)));
    assert!(is_covered(&mut stage, &gpu, "above", &into));

    stage.play(Game::default()).expect("a game");

    assert!(until(&mut stage, |stage| is_felt_at(stage, -13.0, HIGH)));

    stage.shapes("holes.png", &Arc::new(holes()));

    assert!(until(&mut stage, |stage| is_felt_at(stage, -13.0, LOW)));
    assert!(is_open(&stage) && !is_covered(&mut stage, &gpu, "above", &into));
    assert!(stage.missing().is_empty());
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn holes_that_do_not_fit_leave_the_ground_whole_and_are_told_until_they_are_mended() {
    if gpu_is_skipped() {
        return;
    }

    let of_another_size = Heights::made(65, 65, |_, _| 1.0).as_png();

    for broken in [&b"no picture"[..], &of_another_size] {
        let scratch = a_scene_with_a_cave(broken);
        let gpu = gpu();

        let mut stage = Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a scene");

        stage.wait_for_what_is_coming();
        stage.play_for(Duration::from_millis(500));

        assert!(stage.missing().iter().eq(["holes.png"]));
        assert!(is_felt_at(&stage, -13.0, HIGH) && is_felt_at(&stage, -8.0, HIGH));

        fs::write(scratch.path("holes.png"), holes().as_png()).expect("a picture");

        assert!(until(&mut stage, |stage| is_felt_at(stage, -13.0, LOW)));
        assert!(stage.missing().is_empty());
    }
}

const TWO_LANDS: &str = r#"
laurus = "scene"
version = 1

[entities.west]
terrain = { heights = "level.png", across = 128.0, rises = 20.0, holes = "west.png" }
solid = { shape = "mesh" }

[entities.east]
from = "east.toml"
place.at = [128.0, 0.0, 0.0]
region.reach = 500.0

[entities.stone]
place.at = [-40.0, 30.0, 0.0]
"#;

const THE_EAST: &str = r#"
laurus = "scene"
version = 1

[entities.land]
terrain = { heights = "level.png", across = 128.0, rises = 20.0, holes = "east.png" }
solid = { shape = "mesh" }
"#;

#[test]
fn a_hole_over_the_border_of_two_terrains_is_cut_alike_by_both() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let over_the_border = |away: u32, z: u32| {
        let is_open = i64::from(away).pow(2) + (i64::from(z) - 64).pow(2) <= 36;

        f32::from(u8::from(is_open))
    };
    let alone_in_the_west =
        |away: u32, z: u32| f32::from(u8::from(away <= 4 && (100..=106).contains(&z)));

    let level = Heights::made(SAMPLES, SAMPLES, |_, _| 0.5);
    let west = Heights::made(SAMPLES, SAMPLES, |x, z| {
        let away = SAMPLES - 1 - x;

        over_the_border(away, z).max(alone_in_the_west(away, z))
    });
    let east = Heights::made(SAMPLES, SAMPLES, over_the_border);

    for (name, picture) in [("level.png", level), ("west.png", west), ("east.png", east)] {
        fs::write(scratch.path(name), picture.as_png()).expect("a picture");
    }

    fs::write(scratch.path("east.toml"), THE_EAST).expect("a region");
    fs::write(scratch.path("scene.toml"), TWO_LANDS).expect("a scene");

    let gpu = gpu();
    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.looks_from(DVec3::new(64.0, 30.0, 0.0));

    let both_are_there = |stage: &Stage| {
        [(-1.0, 0.0), (1.0, 0.0), (1.0, 30.0)].map(|(aside, z)| {
            ["west", "east/land"].map(|id| {
                let middle = if id == "west" { 0.0 } else { 128.0 };

                ground_of(stage, id).is_some_and(|ground| {
                    ground
                        .height_at((64.0 + aside - middle) as f32, z)
                        .is_none()
                })
            })
        })
    };

    let is_joined = |stage: &Stage| {
        both_are_there(stage)[..2] == [[true; 2]; 2]
            && felt_under(stage, 65.0, 30.0).is_some()
            && felt_under(stage, 65.0, 0.0).is_none()
            && felt_under(stage, 63.0, 0.0).is_none()
    };

    assert!(until(&mut stage, is_joined), "{:?}", both_are_there(&stage));

    stage.play_for(Duration::from_secs(1));

    for step in -40..=40 {
        let z = f64::from(step) * 0.25 + 0.06;
        let [west, east] = [63.999, 64.001].map(|x| felt_under(&stage, x, z));

        assert_eq!(west.is_none(), east.is_none(), "{z}: {west:?} {east:?}");
        assert_eq!(west.is_none(), z.abs() < 6.5, "{z}: {west:?}");
    }

    for z in [37.5, 39.0, 41.0] {
        let beside_the_border = [62.0, 63.999, 64.001].map(|x| felt_under(&stage, x, z).is_none());

        assert_eq!(beside_the_border, [true, false, false], "{z}");
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

const A_ROAD_OVER_A_HOLE: &str = r#"
laurus = "scene"
version = 1

[entities.hill]
terrain = { heights = "level.png", across = 128.0, rises = 20.0, holes = "holes.png" }
solid = { shape = "mesh" }

[entities.floor]
place.at = [0.0, 1.5, 0.0]
solid = { shape = "box", size = [128.0, 1.0, 128.0] }

[entities.stone]
place.at = [-20.0, 16.0, -13.0]
solid = { shape = "box", size = [1.0, 1.0, 1.0] }
body = {}

[entities.track]
road = { wide = 10.0, shoulders = 6.0 }
ground = { tint = [0.4, 0.3, 0.2] }

[entities.track-1]
parent = "track"
place.at = [-40.0, 12.0, -13.0]
point.rank = 1

[entities.track-2]
parent = "track"
place.at = [40.0, 12.0, -13.0]
point.rank = 2
"#;

#[test]
fn a_road_laid_across_a_hole_lifts_its_rim_and_leaves_it_open() {
    const ROAD: f64 = 12.0;

    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let level = Heights::made(SAMPLES, SAMPLES, |_, _| (HIGH / RISES) as f32);

    fs::write(scratch.path("level.png"), level.as_png()).expect("a picture");
    fs::write(scratch.path("holes.png"), holes().as_png()).expect("a picture");
    fs::write(scratch.path("scene.toml"), A_ROAD_OVER_A_HOLE).expect("a scene");

    let gpu = gpu();
    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.wait_for_what_is_coming();

    assert!(until(&mut stage, |stage| is_near(
        felt_under(stage, 10.0, -13.0),
        ROAD
    )));

    for (x, wanted) in [
        (-10.0, ROAD),
        (-4.0, ROAD),
        (0.0, LOW),
        (2.0, LOW),
        (4.5, ROAD),
    ] {
        let felt = felt_under(&stage, x, -13.0);

        assert!(is_near(felt, wanted), "{x}: {felt:?} for {wanted}");
    }

    assert!(is_near(felt_under(&stage, -20.0, 30.0), HIGH));

    stage.play_for(Duration::from_secs(3));

    let stone = lies_at(&stage, "stone");

    assert!((stone.y - ROAD - 0.5).abs() < A_HAIR, "{stone}");
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
