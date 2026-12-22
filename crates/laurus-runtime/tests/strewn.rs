use std::{fs, ops::Range, path::Path, sync::Arc, time::Duration};

use glam::{DVec3, Vec3};
use laurus_asset::Heights;
use laurus_physics::{Moving, Past, Physics, Trodden};
use laurus_runtime::{
    Capture, Filming, Game, Gpu, Plant, Scenario, Size, Stage, captured, plant_into,
};
use laurus_scene::{Id, Known, Tide};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const SAMPLES: u32 = 65;
const WIDE: usize = 128;
const LOOKED_AT: Size = Size {
    width: WIDE as u32,
    height: 96,
};
const PLENTY: usize = 1000;
const HARDLY_ANY: usize = 40;
const LESS_RED: u8 = 90;

const SLOPE: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 60.0

[wind]
speed = 6.0

[entities.slope]
terrain = { heights = "slope.png", across = 64.0, rises = 10.0 }

[entities.red]
parent = "slope"
ground = { tint = [0.5, 0.05, 0.05] }

[entities.grasses]
parent = "slope"
strewn = { model = "grass.glb", a_square_metre = 6.0, sways = 1.0, lowest = 5.0 }

[entities.gone]
parent = "slope"
strewn = { model = "gone.glb" }

[entities.above]
name = "above"
place = { at = [0.0, 45.0, 0.0], pitch = -90.0 }
view = { field = 50.0 }
"#;

const FIELD: &str = r#"
laurus = "scene"
version = 1

[entities.field]
terrain = { heights = "field.png", across = 128.0, rises = 1.0 }
solid = { shape = "mesh" }

[entities.red]
parent = "field"
ground = { tint = [0.5, 0.05, 0.05] }

[entities.stones]
parent = "field"
strewn = { model = "stone.glb", a_square_metre = 1.0, number = 3 }
solid = { shape = "hull" }

[entities.someone]
place.at = [7.0, 0.6, -1.0]
walker = {}

[entities.above]
name = "above"
place = { at = [3.0, 40.5, -5.0], pitch = -90.0 }
view = { field = 5.0 }
"#;
const SQUARE: Size = Size {
    width: 192,
    height: 192,
};
const FIELD_OF_IT: f64 = 5.0;
const LEAST_ALIKE: f32 = 0.85;

fn rises_to_the_right(x: u32, _: u32) -> f32 {
    x as f32 / (SAMPLES - 1) as f32
}

fn grown_at_either_end(stage: &mut Stage, gpu: &Gpu, into: &Path) -> [usize; 2] {
    let capture = Capture {
        view: Some("above"),
        size: LOOKED_AT,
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

    let (_, pixels) = shown(into);
    let grown_in = |columns: Range<usize>| {
        pixels
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
            .filter(|(at, [red, green, _])| {
                columns.contains(&(at % WIDE)) && red.saturating_sub(*green) < LESS_RED
            })
            .count()
    };

    [0..WIDE / 4, WIDE * 3 / 4..WIDE].map(grown_in)
}

#[test]
fn what_is_strewn_over_a_terrain_grows_where_it_is_let_and_what_is_not_there_is_said() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let heights = Heights::made(SAMPLES, SAMPLES, rises_to_the_right);

    fs::write(scratch.path("slope.png"), heights.as_png()).expect("a picture");
    fs::write(scratch.path("scene.toml"), SLOPE).expect("a scene");
    plant_into(&scratch.path("grass.glb"), Plant::Grass, 1).expect("a plant");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.play_for(Duration::from_millis(100));

    let [low, high] = grown_at_either_end(&mut stage, &gpu, &into);

    assert!(high > PLENTY, "{high}");
    assert!(low < HARDLY_ANY, "{low}");
    assert!(stage.missing().iter().eq(["gone.glb"]));
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn what_is_strewn_grows_elsewhere_as_the_ground_under_it_is_shaped() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let heights = Heights::made(SAMPLES, SAMPLES, rises_to_the_right);
    let turned_round = Heights::made(SAMPLES, SAMPLES, |x, z| {
        rises_to_the_right(SAMPLES - 1 - x, z)
    });

    fs::write(scratch.path("slope.png"), heights.as_png()).expect("a picture");
    fs::write(scratch.path("scene.toml"), SLOPE).expect("a scene");
    plant_into(&scratch.path("grass.glb"), Plant::Grass, 1).expect("a plant");

    let mut stage = Stage::open_to_edit(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    let [low, high] = grown_at_either_end(&mut stage, &gpu, &into);

    assert!(high > PLENTY && low < HARDLY_ANY, "{low} {high}");

    stage.shapes("slope.png", &Arc::new(turned_round));
    stage.advance(Duration::from_millis(16));

    let [high, low] = grown_at_either_end(&mut stage, &gpu, &into);

    assert!(high > PLENTY && low < HARDLY_ANY, "{low} {high}");
}

#[test]
fn stones_strewn_about_are_felt_as_they_are_seen_near_who_walks_and_far_from_anyone() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let heights = Heights::made(SAMPLES, SAMPLES, |_, _| 0.5);

    fs::write(scratch.path("field.png"), heights.as_png()).expect("a picture");
    fs::write(scratch.path("scene.toml"), FIELD).expect("a scene");
    plant_into(&scratch.path("stone.glb"), Plant::Stone, 1).expect("a plant");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.play_for(Duration::from_millis(200));

    let world = &stage.game.world;
    let stones = world
        .resource::<Known>()
        .entity(&Id::new("stones").expect("an id"))
        .expect("they are there");

    let is_met = |from: DVec3, toward: DVec3| {
        world
            .resource::<Physics>()
            .ray(from, toward.as_vec3(), 60.0, Past::default())
            .is_some_and(|met| met.entity == stones)
    };
    let seen_along = |pixel: usize| {
        let [across, down] = [pixel % SQUARE.width as usize, pixel / SQUARE.width as usize]
            .map(|at| (at as f64 + 0.5) / f64::from(SQUARE.width) * 2.0 - 1.0);
        let half = (FIELD_OF_IT.to_radians() * 0.5).tan();

        DVec3::new(across * half, -1.0, down * half)
    };

    let pixels = (SQUARE.width * SQUARE.height) as usize;
    let felt: Vec<bool> = (0..pixels)
        .map(|pixel| is_met(DVec3::new(3.0, 40.5, -5.0), seen_along(pixel)))
        .collect();
    let felt_afar = (0..pixels)
        .filter(|pixel| is_met(DVec3::new(-40.0, 40.5, 40.0), seen_along(*pixel)))
        .count();

    let capture = Capture {
        view: Some("above"),
        size: SQUARE,
        frames: 8,
        filming: Filming::Settled,
        hdr: false,
        upscalers: None,
        accounts: false,
        counts_rays: false,
        peeks_at: None,
        into: &into,
    };

    captured(&gpu, &mut stage, &capture).expect("a capture");

    let (_, shown) = shown(&into);
    let seen: Vec<bool> = shown
        .as_chunks::<3>()
        .0
        .iter()
        .map(|[red, green, _]| red.saturating_sub(*green) < LESS_RED)
        .collect();
    let share_of_either = |is_counted: fn(bool, bool) -> bool| {
        felt.iter()
            .zip(&seen)
            .filter(|(felt, seen)| is_counted(**felt, **seen))
            .count() as f32
    };
    let alike =
        share_of_either(|felt, seen| felt && seen) / share_of_either(|felt, seen| felt || seen);

    assert!(felt.iter().filter(|felt| **felt).count() > pixels / 50);
    assert!(alike > LEAST_ALIKE, "{alike}");
    assert!(felt_afar > pixels / 50, "{felt_afar}");
    assert!(stage.missing().is_empty());
}

const MEADOW: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [60.0, 1.0, 60.0]

[entities.grasses]
parent = "floor"
strewn = { model = "grass.glb", yields = 1.0 }

[entities.ball]
place.at = [0.0, 0.5, 0.0]
solid = { shape = "ball", size = [1.0, 1.0, 1.0], friction = 0.0 }
body = {}
"#;

#[test]
fn grass_that_was_trodden_stands_again_after_the_same_time_at_any_number_of_frames_a_second() {
    const SECONDS: u32 = 10;
    const METRES_A_SECOND: f32 = 2.0;

    let scratch = Scratch::with_a_scene();

    fs::write(scratch.path("scene.toml"), MEADOW).expect("a scene");

    let watched = |frames_a_second: u32| {
        let mut played = Scenario::open(
            &scratch.path("scene.toml"),
            &scratch.folders(),
            Game::default(),
        )
        .expect("a scene");

        let world = &mut played.game.world;
        let ball = world
            .resource::<Known>()
            .entity(&Id::new("ball").expect("an id"))
            .expect("it is there");

        world.entity_mut(ball).insert(Moving {
            velocity: Vec3::X * METRES_A_SECOND,
            spin: Vec3::ZERO,
        });

        (0..SECONDS * 4)
            .map(|_| {
                for _ in 0..frames_a_second / 4 {
                    played.advance(Duration::from_secs(1) / frames_a_second, &[]);
                }

                let world = &played.game.world;
                let blade = DVec3::X * f64::from(METRES_A_SECOND);

                world
                    .resource::<Trodden>()
                    .seen_at(world.resource::<Tide>().shown)
                    .filter(|trod| {
                        let [from, to] = [trod.from, trod.to].map(|at| at.x);

                        (from - trod.radius..to + trod.radius).contains(&blade.x)
                    })
                    .map(|trod| trod.risen[1])
                    .fold(1.0, f64::min)
            })
            .collect::<Vec<f64>>()
    };

    let few = watched(28);
    let many = watched(240);

    assert_eq!(few[0], 1.0);
    assert!(few[4] < 1e-6);
    assert!((0.2..0.8).contains(&few[18]), "{few:?}");
    assert_eq!(few.last(), Some(&1.0));

    for (few, many) in few.iter().zip(&many) {
        assert!((few - many).abs() < 0.01, "{few} {many}");
    }
}

const YARD: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.crate]
place.at = [2.0, 1.0, 0.0]
solid.size = [3.0, 2.0, 3.0]

[entities.stones]
place.at = [0.0, 2.0, 0.0]
strewn = { model = "stone.glb", size = [10.0, 5.0, 10.0], a_square_metre = 6.0, number = 3 }
solid = { shape = "hull" }

[entities.above]
name = "above"
place = { at = [0.0, 20.0, 0.0], pitch = -90.0 }
view = {}
"#;

#[test]
fn what_is_strewn_in_a_box_stands_on_what_is_solid_there_and_again_as_that_changes() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    fs::write(scratch.path("scene.toml"), YARD).expect("a scene");
    plant_into(&scratch.path("stone.glb"), Plant::Stone, 1).expect("a plant");

    let mut stage = Stage::open(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a scene");

    stage.play_for(Duration::from_secs(1));

    let heights_met = |stage: &Stage, [from, to]: [f64; 2]| {
        let world = &stage.game.world;
        let stones = world
            .resource::<Known>()
            .entity(&Id::new("stones").expect("an id"))
            .expect("they are there");

        (0..400)
            .map(|number| f64::from(number) * 0.618_034)
            .map(|along| DVec3::new(from + (to - from) * along.fract(), 9.0, along % 2.4 - 1.2))
            .filter_map(|over| {
                world
                    .resource::<Physics>()
                    .ray(over, Vec3::NEG_Y, 20.0, Past::default())
                    .filter(|met| met.entity == stones)
                    .map(|met| met.at.y)
            })
            .collect::<Vec<f64>>()
    };
    let over_the_crate = [0.7, 3.3];

    let on_it = heights_met(&stage, over_the_crate);
    let beside_it = heights_met(&stage, [-4.0, 0.0]);
    let past_the_box = heights_met(&stage, [7.0, 12.0]);

    assert!(on_it.len() > 20, "{}", on_it.len());
    assert!(on_it.iter().all(|height| *height > 1.95));
    assert!(beside_it.len() > 20, "{}", beside_it.len());
    assert!(beside_it.iter().all(|height| *height < 1.5));
    assert!(past_the_box.is_empty());

    let world = &mut stage.game.world;
    let gone = world
        .resource::<Known>()
        .entity(&Id::new("crate").expect("an id"))
        .expect("it is there");

    world.despawn(gone);
    stage.play_for(Duration::from_secs(1));

    let where_it_was = heights_met(&stage, over_the_crate);

    assert!(where_it_was.len() > 20, "{}", where_it_was.len());
    assert!(where_it_was.iter().all(|height| *height < 1.5));
    assert!(stage.missing().is_empty());
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}
