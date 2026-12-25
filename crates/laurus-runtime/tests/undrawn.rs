use std::{fs, path::Path, time::Duration};

use glam::{DVec3, Vec3};
use laurus_asset::{Block, Heights};
use laurus_physics::{Past, Physics, Sounds};
use laurus_runtime::{Error, Game, Plant, Result, Scenario, block_into, plant_into};
use laurus_scene::{Id, Known, Standing};

use crate::staging::Scratch;

const A_STEP: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const SAMPLES: u32 = 65;
const HOLDS_WITHIN: f64 = 0.06;
const STEPS_OF_A_WHILE: usize = 360;

const GROUNDS: &str = r#"
laurus = "scene"
version = 1

[entities.field]
terrain = { heights = "field.png", across = 64.0, rises = 10.0 }
solid = { shape = "mesh" }

[entities.stones]
parent = "field"
strewn = { model = "stone.glb", a_square_metre = 2.0, number = 3 }
solid = { shape = "hull" }

[entities.on-the-field]
place.at = [20.0, 10.0, 20.0]
walker = {}

[entities.slab]
place.at = [-12.0, 20.0, 0.0]
model.file = "slab.glb"
solid.shape = "mesh"

[entities.on-the-slab]
place.at = [-12.0, 21.5, 0.0]
walker = {}

[entities.on-what-was-brought]
place.at = [0.0, 31.0, 0.0]
walker = {}

[entities.brings]
script.file = "brings.rhai"

[entities.wall]
place.at = [0.0, 40.0, 0.0]
profile = { points = "-0.4 0, 0.4 0, 0.4 1.5, -0.4 1.5", upright = true }
solid = { shape = "mesh" }

[entities.wall-1]
parent = "wall"
place.at = [-10.0, 0.0, 0.0]
point.rank = 1

[entities.wall-2]
parent = "wall"
place.at = [10.0, 0.0, 0.0]
point.rank = 2

[entities.on-the-wall]
place.at = [2.0, 42.0, 0.0]
walker = {}
"#;

const BRINGS: &str = "fn begins() { bring(\"brought.toml\", vec(0, 30, 0)); }";

const BROUGHT: &str = r#"
laurus = "scene"
version = 1

[entities.slab]
model.file = "slab.glb"
solid.shape = "mesh"
"#;

const TILE_THAT_BREAKS: &str = r#"
laurus = "scene"
version = 1

[flat]

[entities.crate]
sprite = { picture = "crate.png" }
solid = {}
breaks = { struck_over = 1.0 }
"#;

fn scratch() -> Scratch {
    let scratch = Scratch::with_a_scene();
    let slab = Block {
        size: [4.0, 0.5, 4.0],
        is_round: false,
        colour: [150, 110, 70],
        top: None,
        glows: 0.0,
    };
    let field = Heights::made(SAMPLES, SAMPLES, |x, _| x as f32 / (SAMPLES - 1) as f32);

    for (file, text) in [
        ("scene.toml", GROUNDS),
        ("brings.rhai", BRINGS),
        ("brought.toml", BROUGHT),
        ("breaks.toml", TILE_THAT_BREAKS),
    ] {
        fs::write(scratch.path(file), text).expect("a file");
    }

    fs::write(scratch.path("field.png"), field.as_png()).expect("a picture");
    block_into(&scratch.path("slab.glb"), &slab).expect("a slab");
    plant_into(&scratch.path("stone.glb"), Plant::Stone, 1).expect("a plant");

    scratch
}

fn opened(scratch: &Scratch, scene: &str) -> Result<Scenario> {
    Scenario::open_undrawn(
        &scratch.path(scene),
        &scratch.folders(),
        None,
        Game::default(),
    )
}

fn stands(scenario: &Scenario, id: &str) -> DVec3 {
    let world = &scenario.game.world;
    let entity = world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is there");

    world.get::<Standing>(entity).expect("it stands").at
}

fn passes(scenario: &mut Scenario, steps: usize) {
    for _ in 0..steps {
        scenario.advance(A_STEP, &[]);
    }
}

fn is_strewn_with_stones(scenario: &Scenario) -> bool {
    let physics = scenario.game.world.resource::<Physics>();

    (0..400).any(|nth| {
        let [x, z] = [f64::from(nth % 20) - 10.0, f64::from(nth / 20) - 10.0];
        let slopes = (x / 64.0 + 0.5) * 10.0;

        physics
            .ray(DVec3::new(x, 19.0, z), Vec3::NEG_Y, 100.0, Past::default())
            .is_some_and(|met| met.at.y > slopes + HOLDS_WITHIN)
    })
}

#[test]
fn what_is_solid_as_its_mesh_is_stood_on_with_no_device_at_all() {
    let scratch = scratch();

    let mut scenario = opened(&scratch, "scene.toml").expect("a scene");

    passes(&mut scenario, STEPS_OF_A_WHILE);

    assert!(is_strewn_with_stones(&scenario));

    let slab = stands(&scenario, "on-the-slab").y;
    let brought = stands(&scenario, "on-what-was-brought").y;
    let wall = stands(&scenario, "on-the-wall").y;
    let field = stands(&scenario, "on-the-field");
    let slopes = (field.x / 64.0 + 0.5) * 10.0;

    assert!((slab - 20.25).abs() < HOLDS_WITHIN, "{slab}");
    assert!((brought - slab - 10.0).abs() < HOLDS_WITHIN, "{brought}");
    assert!((wall - 41.5).abs() < HOLDS_WITHIN, "{wall}");
    assert!(
        field.y > slopes - HOLDS_WITHIN && field.y < slopes + 1.5,
        "{field}"
    );
    assert!(scenario.what_went_wrong().is_ok());
}

#[test]
fn a_scene_played_with_no_device_comes_to_the_same_whether_its_library_is_warm_or_not() {
    let scratch = scratch();
    let ends_at = || {
        let mut scenario = opened(&scratch, "scene.toml").expect("a scene");

        passes(&mut scenario, STEPS_OF_A_WHILE);

        ["on-the-field", "on-the-slab", "on-the-wall"].map(|id| stands(&scenario, id).to_array())
    };

    let cold = ends_at();
    let warm = ends_at();

    assert!(Path::new(&scratch.folders().library).is_dir());
    assert_eq!(
        cold.map(|at| at.map(f64::to_bits)),
        warm.map(|at| at.map(f64::to_bits))
    );
}

#[test]
fn a_model_that_is_not_there_fails_the_scene_and_does_not_leave_a_hole_in_it() {
    let scratch = scratch();

    fs::remove_file(scratch.path("slab.glb")).expect("it was there");

    assert!(opened(&scratch, "scene.toml").is_err());
}

#[test]
fn a_flat_scene_whose_tiles_break_says_that_it_wants_a_device() {
    let scratch = scratch();

    let refused = opened(&scratch, "breaks.toml").map(drop);

    assert!(
        matches!(&refused, Err(Error::CutOnADevice { id }) if id.as_str() == "crate"),
        "{refused:?}"
    );
}

const COVERED: &str = r#"
laurus = "scene"
version = 1

[entities.field]
terrain = { heights = "level.png", across = 64.0, rises = 10.0 }
solid = { shape = "mesh" }

[entities.rock]
parent = "field"
ground = {}

[entities.ice]
parent = "field"
ground = { over = 1, painted = "ahead.png", friction = 0.0, bounce = 1.0, sounds_like = "glass" }

[entities.ball-on-rock]
place.at = [-10.0, 4.0, 0.0]
solid = { shape = "ball" }
body = {}

[entities.ball-on-ice]
place.at = [10.0, 4.0, 0.0]
solid = { shape = "ball" }
body = {}
"#;

#[test]
fn what_covers_a_terrain_thickest_is_what_is_bounced_off_and_heard_with_no_device_at_all() {
    let scratch = Scratch::with_a_scene();
    let level = Heights::made(SAMPLES, SAMPLES, |_, _| 0.0);
    let ahead = Heights::made(SAMPLES, SAMPLES, |x, _| {
        f32::from(u8::from(x > SAMPLES / 2))
    });

    fs::write(scratch.path("covered.toml"), COVERED).expect("a file");
    fs::write(scratch.path("level.png"), level.as_png()).expect("a picture");
    fs::write(scratch.path("ahead.png"), ahead.as_png()).expect("a picture");

    let mut scenario = opened(&scratch, "covered.toml").expect("a scene");
    let mut highest = [0.0_f64; 2];
    let mut has_struck = [false; 2];

    for _ in 0..STEPS_OF_A_WHILE {
        passes(&mut scenario, 1);

        for (nth, id) in ["ball-on-rock", "ball-on-ice"].into_iter().enumerate() {
            let now = stands(&scenario, id).y;

            has_struck[nth] |= now < 0.6;

            if has_struck[nth] {
                highest[nth] = highest[nth].max(now);
            }
        }
    }

    let physics = scenario.game.world.resource::<Physics>();
    let heard = [-20.0, 20.0].map(|across| {
        physics
            .ray(
                DVec3::new(across, 5.0, 5.0),
                Vec3::NEG_Y,
                10.0,
                Past::default(),
            )
            .and_then(|met| met.made_of)
    });
    let [dull, lively] = highest;

    assert_eq!(has_struck, [true; 2]);
    assert!(dull < 0.7 && lively > 1.0, "{dull} {lively}");
    assert_eq!(heard, [Some(Sounds::Stone), Some(Sounds::Glass)]);
}
