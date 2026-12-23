use std::{
    fs,
    path::Path,
    sync::Arc,
    thread::sleep,
    time::{Duration, Instant},
};

use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_asset::{Ground, Heights};
use laurus_physics::{Past, Physics};
use laurus_runtime::{Aspect, Capture, Filming, Game, Gpu, Reveal, Size, Stage, captured};
use laurus_scene::{Id, Known, Standing};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
    tagged::{as_a_ktx2, flat_picture},
};

const ACROSS: f64 = 512.0;
const RISES: f64 = 100.0;
const SAMPLES: u32 = 257;
const LOOKED_AT: Size = Size {
    width: 96,
    height: 64,
};
const A_MOMENT: Duration = Duration::from_millis(20);
const COMES_WITHIN: Duration = Duration::from_secs(20);

const HILLS: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 60.0

[entities.hills]
terrain = { heights = "hills.png", across = 512.0, rises = 100.0 }
solid = { shape = "mesh" }

[entities.green]
parent = "hills"
ground = { tint = [0.0, 0.5, 0.0] }

[entities.stone]
place.at = [3.0, 130.0, -7.0]
solid = { shape = "ball", size = [1.0, 1.0, 1.0] }
body = {}

[entities.high]
name = "high"
place = { at = [0.0, 320.0, 0.0], pitch = -90.0 }
view = { field = 50.0 }

[entities.low]
name = "low"
place = { at = [0.0, 112.0, 0.0], pitch = -50.0, bearing = 45.0 }
view = { field = 50.0 }
"#;

fn rolls(x: u32, z: u32) -> f32 {
    let [x, z] = [x, z].map(|at| at as f32 / (SAMPLES - 1) as f32 * 25.0);

    0.5 + 0.25 * x.sin() + 0.2 * (z * 1.3).cos()
}

fn written(scratch: &Scratch, height: impl Fn(u32, u32) -> f32 + Sync) {
    let heights = Heights::made(SAMPLES, SAMPLES, height);

    fs::write(scratch.path("hills.png"), heights.as_png()).expect("a picture");
}

pub fn entity_of(stage: &Stage, id: &str) -> Entity {
    stage
        .game
        .world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is there")
}

pub fn lies_at(stage: &Stage, id: &str) -> DVec3 {
    let world = &stage.game.world;

    world
        .get::<Standing>(entity_of(stage, id))
        .expect("it stands")
        .at
}

fn height_felt(stage: &Stage, at: DVec3) -> Option<f64> {
    let past = Past {
        one: Some(entity_of(stage, "stone")),
        ..Past::default()
    };

    stage
        .game
        .world
        .resource::<Physics>()
        .ray(at.with_y(400.0), Vec3::NEG_Y, 1000.0, past)
        .map(|met| met.at.y)
}

fn height_written(at: DVec3, height: impl Fn(u32, u32) -> f32) -> f64 {
    let [x, z] =
        [at.x, at.z].map(|along| ((along / ACROSS + 0.5) * f64::from(SAMPLES - 1)).round() as u32);

    f64::from(height(x, z)) * RISES
}

fn capture_of<'a>(view: &'a str, into: &'a Path) -> Capture<'a> {
    Capture {
        view: Some(view),
        size: LOOKED_AT,
        frames: 2,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into,
    }
}

pub fn is_covered(stage: &mut Stage, gpu: &Gpu, view: &str, into: &Path) -> bool {
    captured(gpu, stage, &capture_of(view, into)).expect("a capture");

    shown(into)
        .1
        .as_chunks::<3>()
        .0
        .iter()
        .all(|[red, green, blue]| green > red && green > blue)
}

pub fn until(stage: &mut Stage, holds: impl Fn(&Stage) -> bool) -> bool {
    let began = Instant::now();

    while !holds(stage) && began.elapsed() < COMES_WITHIN {
        sleep(A_MOMENT);
        stage.advance(A_MOMENT);
    }

    holds(stage)
}

#[test]
fn a_terrain_has_no_hole_and_is_felt_where_it_is_seen_and_follows_its_picture() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    written(&scratch, rolls);
    fs::write(scratch.path("scene.toml"), HILLS).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.play_for(Duration::from_secs(8));

    let sampled = DVec3::new(40.0, 0.0, -100.0);
    let felt = height_felt(&stage, sampled).expect("a ground");
    let stone = lies_at(&stage, "stone");
    let under = height_felt(&stage, stone).expect("a ground under it");

    assert!(
        (felt - height_written(sampled, rolls)).abs() < 0.01,
        "{felt}"
    );
    assert!(
        stone.y - under > 0.3 && stone.y - under < 1.0,
        "{stone} {under}"
    );

    for view in ["high", "low"] {
        assert!(is_covered(&mut stage, &gpu, view, &into), "{view}");
    }

    let flat = |_, _| 0.25;

    written(&scratch, flat);

    let is_flat =
        |stage: &Stage| height_felt(stage, sampled).is_some_and(|felt| (felt - 25.0).abs() < 0.01);

    assert!(until(&mut stage, is_flat));
    assert!(is_covered(&mut stage, &gpu, "high", &into));
    assert!(stage.missing().is_empty());
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn how_rough_a_cover_is_is_read_from_the_green_of_its_picture_however_that_is_held() {
    const GREEN: u8 = 102;
    const PAINTED: [u8; 3] = [255, GREEN, 0];

    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let painted = flat_picture(PAINTED, None);

    written(&scratch, |_, _| 0.25);
    fs::write(scratch.path("rough.ktx2"), as_a_ktx2(&painted, 1)).expect("a picture in blocks");
    fs::write(scratch.path("rough.png"), painted).expect("a picture");

    for rough in ["rough.png", "rough.ktx2"] {
        fs::write(
            scratch.path("scene.toml"),
            HILLS.replace(
                "ground = { tint",
                &format!("ground = {{ rough = \"{rough}\", tint"),
            ),
        )
        .expect("a scene");

        let mut stage = Stage::open(
            &gpu,
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a scene");

        stage.wait_for_what_is_coming();
        stage.reveals(Some(Reveal::of(Aspect::Roughness)));
        captured(&gpu, &mut stage, &capture_of("high", &into)).expect("a capture");

        let (_, pixels) = shown(&into);
        let [least, most] = [pixels.iter().min(), pixels.iter().max()].map(|it| *it.expect("one"));

        assert!(
            least.abs_diff(GREEN) < 4 && most.abs_diff(GREEN) < 4,
            "{rough}: {least} to {most}"
        );
        assert!(stage.missing().is_empty());
    }

    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn a_ground_shaped_while_it_is_edited_is_seen_so_and_felt_so_once_it_is_played() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");

    written(&scratch, rolls);
    fs::write(scratch.path("scene.toml"), HILLS).expect("a scene");

    let as_written = fs::read(scratch.path("hills.png")).expect("a picture");
    let mut stage = Stage::open_to_edit(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.wait_for_what_is_coming();

    let hills = Id::new("hills").expect("an id");
    let heights_shown = |stage: &Stage| {
        let (_, ground) = stage.ground_of(&hills).expect("a ground");

        Arc::clone(ground.heights())
    };
    let before = stage.picture_of_a_ground("hills.png").expect("a picture");
    let flat = Arc::new(Heights::made(SAMPLES, SAMPLES, |_, _| 0.25));

    assert!(Arc::ptr_eq(&before, &heights_shown(&stage)));

    stage.shapes("hills.png", &flat);

    assert!(until(&mut stage, |stage| Arc::ptr_eq(
        &heights_shown(stage),
        &flat
    )));
    assert!(is_covered(&mut stage, &gpu, "high", &into));

    stage.play(Game::default()).expect("a game");

    let sampled = DVec3::new(40.0, 0.0, -100.0);
    let is_flat =
        |stage: &Stage| height_felt(stage, sampled).is_some_and(|felt| (felt - 25.0).abs() < 0.01);

    assert!(until(&mut stage, is_flat));

    stage.advance(Duration::from_secs(4));
    stage.play_for(Duration::from_secs(8));

    let stone = lies_at(&stage, "stone");

    assert!(stone.y > 25.3 && stone.y < 26.0, "{stone}");
    assert_eq!(
        fs::read(scratch.path("hills.png")).expect("a picture"),
        as_written
    );
    assert!(stage.missing().is_empty());
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

const LANDS: &str = r#"
laurus = "scene"
version = 1

[entities.west]
terrain = { heights = "west.png", across = 512.0, rises = 100.0 }
solid = { shape = "mesh" }

[entities.west-green]
parent = "west"
ground = { tint = [0.0, 0.5, 0.0] }

[entities.east]
from = "east.toml"
place.at = [512.0, 0.0, 0.0]
region.reach = 500.0

[entities.track]
road = { wide = 8.0, shoulders = 12.0 }
ground = { tint = [0.4, 0.3, 0.2] }

[entities.track-1]
parent = "track"
place.at = [120.0, 60.0, 0.0]
point.rank = 1

[entities.track-2]
parent = "track"
place.at = [256.0, 66.0, 30.0]
point.rank = 2

[entities.track-3]
parent = "track"
place.at = [420.0, 58.0, -20.0]
point.rank = 3

[entities.stone]
place.at = [200.0, 90.0, 18.0]
solid = { shape = "box", size = [1.0, 1.0, 1.0] }
body = {}

[entities.eyes]
place.at = [-200.0, 110.0, 0.0]
view = {}
"#;

const EAST: &str = r#"
laurus = "scene"
version = 1

[entities.land]
terrain = { heights = "east.png", across = 512.0, rises = 100.0 }
solid = { shape = "mesh" }

[entities.green]
parent = "land"
ground = { tint = [0.0, 0.5, 0.0] }
"#;

pub fn ground_of(stage: &Stage, id: &str) -> Option<Arc<Ground>> {
    stage
        .ground_of(&Id::new(id).expect("an id"))
        .map(|(_, ground)| ground)
}

#[test]
fn two_terrains_that_are_regions_of_their_own_meet_and_a_road_goes_over_both() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let last = SAMPLES - 1;

    let west = Heights::made(SAMPLES, SAMPLES, rolls);
    let east = Heights::made(SAMPLES, SAMPLES, |x, z| rolls(x + last, z) + 0.06);

    fs::write(scratch.path("west.png"), west.as_png()).expect("a picture");
    fs::write(scratch.path("east.png"), east.as_png()).expect("a picture");
    fs::write(scratch.path("east.toml"), EAST).expect("a region");
    fs::write(scratch.path("scene.toml"), LANDS).expect("a scene");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.play_for(Duration::from_secs(1));

    assert!(ground_of(&stage, "east/land").is_none());

    let alone = ground_of(&stage, "west").expect("a ground");

    assert_eq!(alone.heights().at(last, 3), west.at(last, 3));
    assert_eq!(alone.coverings().len(), 1);

    stage.looks_from(DVec3::new(250.0, 110.0, 0.0));

    let meet = |stage: &Stage| {
        let grounds = [ground_of(stage, "west"), ground_of(stage, "east/land")];
        let [Some(west), Some(east)] = grounds else {
            return false;
        };

        (0..SAMPLES).all(|z| west.heights().at(last, z) == east.heights().at(0, z))
    };

    assert!(until(&mut stage, meet));

    stage.play_for(Duration::from_secs(4));

    assert!(meet(&stage));

    let felt = |stage: &Stage, x: f64, z: f64| {
        height_felt(stage, DVec3::new(x, 0.0, z)).expect("a ground")
    };

    for z in [-140.0, 30.0, 90.0] {
        let [west, east] = [255.99, 256.01].map(|x| felt(&stage, x, z));

        assert!((west - east).abs() < 0.03, "{z}: {west} {east}");
    }

    for aside in [-3.5, 0.0, 3.5] {
        for x in [255.0, 256.5] {
            let on_the_road = felt(&stage, x, 30.0 + aside);

            assert!(
                (on_the_road - 66.0).abs() < 0.2,
                "{x} {aside}: {on_the_road}"
            );
        }
    }

    let stone = lies_at(&stage, "stone");
    let under = felt(&stage, stone.x, stone.z);

    assert!((0.45..0.9).contains(&(stone.y - under)), "{stone} {under}");

    let together = ground_of(&stage, "west").expect("a ground");
    let along_the_road = together.coverings()[0].painted.as_ref().expect("a sheet");

    assert_eq!(along_the_road.at(last, 0), 0.0);
    assert_eq!(along_the_road.at(last, last), 0.0);
    assert_eq!(along_the_road.at(last, last / 2 + last * 30 / 512), 1.0);

    stage.looks_from(DVec3::new(-250.0, 110.0, 0.0));

    assert!(until(&mut stage, |stage| ground_of(stage, "east/land").is_none()));

    stage.play_for(Duration::from_secs(1));

    assert!(Arc::ptr_eq(
        &together,
        &ground_of(&stage, "west").expect("a ground")
    ));
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
