use std::{
    collections::BTreeSet,
    fs,
    path::{Path, PathBuf},
    time::Duration,
};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_asset::Pack;
use laurus_runtime::{
    Capture, Changed, Filming, Folders, Game, Gpu, Size, Stage, captured, exported, scene_asked_for,
};
use laurus_scene::{Block, Id, Known, Place, Scene};
use laurus_script::{Faults, Scripts};

use crate::{
    gpu_is_skipped,
    staging::{Scratch, gpu, shown},
};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const SECONDS: usize = 60;

const LOOKED_AT: Size = Size {
    width: 96,
    height: 64,
};
const DIFFERS_BY: u8 = 24;

const A_WALL: &str = r#"
laurus = "scene"
version = 1

[sky]
sun_height = 60.0

[entities.eye]
name = "eye"
place = { at = [0.0, 1.5, 9.0] }
view = {}

[entities.wall]
place.at = [0.0, 0.0, 0.0]
block.size = [2.0, 1.0, 0.4]

[entities.slab]
place.at = [0.0, -0.5, 0.0]
block = { size = [20.0, 0.5, 20.0], material = "stone.toml" }
"#;

const ROOMS: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
block.size = [30.0, 0.5, 40.0]

[entities.stairs]
place.at = [0.0, 0.0, -6.0]
block = { sort = "stairs", size = [2.0, 2.0, 4.0] }

[entities.ramp]
place.at = [6.0, 0.0, -6.0]
block = { sort = "ramp", size = [2.0, 2.0, 4.0] }

[entities.landing]
place.at = [3.0, 0.0, -10.0]
block.size = [10.0, 2.0, 4.0]

[entities.wall]
place.at = [-9.0, 0.0, 0.0]
block.size = [11.0, 3.0, 0.2]

[entities.doorway]
parent = "wall"
place.at = [2.0, 0.0, 0.0]
block = { sort = "doorway", size = [1.0, 2.1, 1.0] }
"#;

const GOES_AHEAD: &str = "fn each_step(seconds) { walk(me, vec(0, 0, -1.5)); }";

fn begun(who: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("goes.rhai", GOES_AHEAD)
        .expect("a script");

    let scene = Scene::read(&format!("{ROOMS}{who}"), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn who_goes_ahead_from([x, y, z]: [f64; 3]) -> String {
    format!(
        r#"
[entities.someone]
place.at = [{x:?}, {y:?}, {z:?}]
walker = {{}}
script.file = "goes.rhai"
"#
    )
}

fn plays(game: &mut Game, seconds: f64) {
    for _ in 0..(seconds * SECONDS as f64) as usize {
        game.advance(A_SIXTIETH);
    }

    assert!(game.world.resource::<Faults>().0.is_empty());
}

fn entity(game: &Game, id: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is known")
}

fn at(game: &Game, id: &str) -> DVec3 {
    let place = game
        .world
        .get::<Place>(entity(game, id))
        .expect("it is placed");

    DVec3::from(place.at)
}

#[test]
fn a_walker_climbs_drawn_stairs_and_a_drawn_ramp_onto_the_landing() {
    for x in [0.0, 6.0] {
        let mut game = begun(&who_goes_ahead_from([x, 0.02, -2.0]));

        plays(&mut game, 5.5);

        let climbed = at(&game, "someone");

        assert!(
            (climbed.y - 2.0).abs() < 0.05,
            "from {x} it is at {climbed}"
        );
        assert!(climbed.z < -9.0, "from {x} it is at {climbed}");
    }
}

#[test]
fn a_walker_goes_through_a_doorway_and_is_stopped_by_the_wall_beside_it() {
    let [through, beside] = [-7.0, -9.0].map(|x| {
        let mut game = begun(&who_goes_ahead_from([x, 0.02, 2.0]));

        plays(&mut game, 3.0);
        at(&game, "someone").z
    });

    assert!(through < -1.5, "it got to {through}");
    assert!(beside > 0.2, "it got to {beside}");
}

#[test]
fn a_way_is_found_through_a_doorway_and_up_the_stairs() {
    const BEHIND_THE_WALL: &str = r#"
[entities.someone]
place.at = [-12.0, 0.02, 3.0]
walker = {}
navigates.to = [-12.0, 0.0, -3.0]
"#;
    const UP_THE_STAIRS: &str = r#"
[entities.someone]
place.at = [1.0, 0.02, 3.0]
walker = {}
navigates.to = [3.0, 2.0, -10.0]
"#;

    for (who, to) in [
        (BEHIND_THE_WALL, DVec3::new(-12.0, 0.0, -3.0)),
        (UP_THE_STAIRS, DVec3::new(3.0, 2.0, -10.0)),
    ] {
        let mut game = begun(who);
        let mut nearest_to_the_doorway = f64::INFINITY;

        for _ in 0..25 * SECONDS {
            plays(&mut game, 1.0 / SECONDS as f64);
            nearest_to_the_doorway = nearest_to_the_doorway
                .min(at(&game, "someone").distance(DVec3::new(-7.0, 0.0, 0.0)));
        }

        let came = at(&game, "someone");

        assert!(came.distance(to) < 0.6, "it came to {came}");

        if to.y == 0.0 {
            assert!(nearest_to_the_doorway < 0.5);
        }
    }
}

#[test]
fn a_loose_block_falls_onto_a_drawn_floor_and_lies_there_on_its_foot() {
    let mut game = begun(
        r#"
[entities.crate]
place = { at = [10.0, 1.5, 10.0], scale = 2.0 }
block.size = [0.5, 0.5, 0.5]
body = {}
solid.density = 200.0
"#,
    );

    plays(&mut game, 3.0);

    let lies = at(&game, "crate");

    assert!(lies.y.abs() < 0.02, "it lies at {lies}");
}

#[test]
fn a_block_made_taller_while_played_is_solid_as_tall_at_once() {
    let mut game = begun(
        r#"
[entities.crate]
place.at = [9.0, 2.6, 10.0]
block.size = [0.5, 0.5, 0.5]
body = {}

[entities.plinth]
place.at = [9.0, 0.0, 10.0]
block.size = [1.0, 0.5, 1.0]
"#,
    );

    let plinth = entity(&game, "plinth");

    game.world.get_mut::<Block>(plinth).expect("a block").size[1] = 2.0;
    plays(&mut game, 2.0);

    let lies = at(&game, "crate");

    assert!((lies.y - 2.0).abs() < 0.02, "it lies at {lies}");
}

fn the_sample() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/rooms.toml")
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

fn differing(one: &[u8], other: &[u8]) -> usize {
    one.iter()
        .zip(other)
        .filter(|(one, other)| one.abs_diff(**other) > DIFFERS_BY)
        .count()
}

#[test]
fn the_visitor_of_the_sample_goes_in_up_the_stairs_and_down_the_ramp() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();

    let mut stage =
        Stage::open(&gpu, &the_sample(), &scratch.folders(), Game::default()).expect("the sample");
    let mut went_in = false;
    let mut went_up = false;
    let mut went_down = false;
    let mut is_back = false;

    stage.play_for(Duration::from_millis(50));

    for _ in 0..60 * SECONDS {
        stage.game.advance(A_SIXTIETH);

        let now = at(&stage.game, "visitor");

        went_in |= now.z < 3.0 && now.x < 0.0 && now.y < 0.2;
        went_up |= went_in && now.y > 1.75;
        went_down |= went_up && now.x > 10.0 && now.y < 0.2;
        is_back |= went_down && now.z > 7.0;
    }

    let faults = &stage.game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(
        went_in && went_up && went_down && is_back,
        "{went_in} {went_up} {went_down} {is_back}"
    );
}

#[test]
fn a_block_stretched_and_put_back_while_a_scene_is_edited_is_seen_at_once() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let into = scratch.path("shown.png");
    let wall = Id::new("wall").expect("an id");

    fs::write(scratch.path("scene.toml"), A_WALL).expect("a scene");
    fs::write(
        scratch.path("stone.toml"),
        "laurus = \"material\"\nversion = 1\n",
    )
    .expect("a material");

    let mut stage = Stage::open_to_edit(
        &gpu,
        &scratch.path("scene.toml"),
        &scratch.folders(),
        Game::default(),
    )
    .expect("a stage");

    let before = capture(&mut stage, &gpu, &into);

    let stretched_to = |stage: &mut Stage, size: [f64; 3]| {
        let mut scene = stage.written().expect("it is edited").clone();

        let written = scene.entities.get_mut(&wall).expect("a wall");

        written.put(&Block {
            size,
            ..Block::default()
        });

        let changed = Changed {
            entities: BTreeSet::from([wall.clone()]),
            ..Changed::default()
        };

        stage.change(&scene, &changed).expect("it is changed");
        stage.advance(Duration::from_millis(16));

        capture(stage, &gpu, &into)
    };

    let taller = stretched_to(&mut stage, [2.0, 3.0, 0.4]);
    let again = stretched_to(&mut stage, [2.0, 1.0, 0.4]);

    assert!(differing(&before, &taller) > 200);
    assert!(differing(&before, &again) < 20);
    assert_eq!(gpu.complaints().heard, 0, "{:?}", gpu.complaints().kept);
}

#[test]
fn blocks_are_packed_with_what_covers_them_and_shown_out_of_the_pack() {
    if gpu_is_skipped() {
        return;
    }

    let scratch = Scratch::with_a_scene();
    let gpu = gpu();
    let project = scratch.path("project");
    let into = scratch.path("export");
    let picture = scratch.path("shown.png");

    fs::create_dir_all(&project).expect("a project folder");
    fs::write(
        project.join("project.toml"),
        "laurus = \"project\"\nversion = 1\n\nname = \"Rooms\"\nopens = \"first.toml\"\n",
    )
    .expect("a project");
    fs::write(project.join("first.toml"), A_WALL).expect("a scene");
    fs::write(
        project.join("stone.toml"),
        "laurus = \"material\"\nversion = 1\n",
    )
    .expect("a material");
    fs::write(scratch.path("program"), "a program").expect("a program");

    let made = exported(
        &project,
        &into,
        &scratch.folders(),
        &scratch.path("program"),
    )
    .expect("an export");
    let pack = into.join("game.laurus");
    let holds_the_material = Pack::opened(&pack)
        .expect("the pack")
        .names()
        .any(|name| name == "stone.toml");

    assert!(made.missing.is_empty(), "{:?}", made.missing);
    assert!(holds_the_material);

    let elsewhere = Scratch::with_a_scene();
    let shown_of = |opens: &Path, folders: &Folders| {
        let scene = scene_asked_for(opens).expect("the scene it opens");
        let mut stage = Stage::open(&gpu, &scene, folders, Game::default()).expect("a stage");

        capture(&mut stage, &gpu, &picture)
    };

    let authored = shown_of(&project, &scratch.folders());
    let packed = shown_of(&pack, &elsewhere.folders());

    assert!(differing(&authored, &packed) < 20);
}
