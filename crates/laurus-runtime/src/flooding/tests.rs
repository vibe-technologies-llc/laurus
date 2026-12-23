use glam::DVec3;
use laurus_physics::{Basin, Basins, Blow, Gauge, Shard, water_over};
use laurus_scene::{Clock, Place, Scene};
use laurus_script::Scripts;
use toml::Table;

use crate::{
    breaking::{
        is_struck,
        tests::{
            self as cut, A_SIXTIETH, FAST, RATES, back_from, entity, no_script_failed, plays_until,
            scene_of, section,
        },
    },
    game::{Game, Taped},
};

const FILE: &str = "keeper.rhai";
const HALFWAY: u64 = 240;
const ENDS_AT: u64 = 600;
const STEPS_IT_IS_SOUNDED_ANEW_FOR: u64 = 1;

const KEEPS_THE_LOCK: &str = r#"
let steps = 0;

fn each_step(seconds) {
    steps += 1;

    if steps == 90 {
        let gate = find("gate");

        gate.place.at = vec(0.0, 3.5, 0.0);
    }

    if steps == 200 {
        let cellar = find("cellar");
        let drain = find("drain");

        cellar.basin.holds += 1.5;
        drain.opening.open = 0.5;
    }
}
"#;

pub const A_LOCK: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.lock]
place.at = [-4.2, 1.9, 0.0]
basin = { size = [8.0, 4.0, 5.0], holds = 100.0 }

[entities.cellar]
place.at = [4.2, 1.9, 0.0]
basin = { size = [8.0, 4.0, 5.0] }

[entities.gate]
place.at = [0.0, 1.0, 0.0]
solid.size = [0.1, 2.0, 1.2]

[entities.doorway]
place = { at = [0.0, 1.0, 0.0], bearing = 90.0 }
opening = { wide = 1.2, high = 2.0, closed_by = "gate" }

[entities.drain]
parent = "cellar"
place = { at = [0.0, -1.5, 2.5], bearing = 180.0 }
opening = { wide = 0.2, high = 0.2, open = 0.0 }

[entities.gauge]
parent = "cellar"
place.at = [3.0, -1.4, 0.0]
gauge = {}

[entities.raft]
place.at = [4.2, 0.2, 0.0]
solid = { size = [2.0, 0.3, 2.0], density = 400.0 }
body = {}
"#;

pub fn begun(scene: &Scene, script: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read(FILE, script)
        .expect("a script");
    game.begin(scene).expect("it begins");
    game
}

fn a_kept_lock() -> Scene {
    scene_of(&format!(
        "{A_LOCK}\n[entities.keeper]\nscript.file = \"{FILE}\"\n"
    ))
}

pub fn holds(game: &Game, basin: &str) -> f64 {
    game.world
        .get::<Basin>(entity(game, basin))
        .expect("a basin")
        .holds
}

pub fn level(game: &Game, basin: &str) -> f64 {
    game.world
        .resource::<Basins>()
        .of(entity(game, basin))
        .expect("a room")
        .level()
}

fn how_it_stands(game: &Game) -> ([u64; 2], Option<Place>) {
    (
        ["lock", "cellar"].map(|basin| holds(game, basin).to_bits()),
        game.world.get::<Place>(entity(game, "raft")).cloned(),
    )
}

#[test]
fn a_lock_let_into_a_cellar_stands_the_same_to_the_bit_at_every_frame_rate() {
    let stood = RATES.map(|frame| {
        let mut game = begun(&a_kept_lock(), KEEPS_THE_LOCK);

        plays_until(&mut game, frame, ENDS_AT);
        no_script_failed(&game);
        how_it_stands(&game)
    });

    assert!(stood.iter().all(|one| *one == stood[0]), "{stood:?}");
    assert!(f64::from_bits(stood[0].0[1]) > 20.0);
    assert!(stood[0].1.as_ref().is_some_and(|raft| raft.at[1] > 0.5));
}

#[test]
fn a_tape_played_back_fills_and_drains_every_room_to_the_bit_as_it_was() {
    let mut game = begun(&a_kept_lock(), KEEPS_THE_LOCK);
    let mut again = begun(&a_kept_lock(), KEEPS_THE_LOCK);

    game.record();
    plays_until(&mut game, FAST, ENDS_AT);

    let tape: Vec<Taped> = game.recorded();

    for taped in &tape {
        again.replay(taped);
    }

    assert_eq!(how_it_stands(&game), how_it_stands(&again));
}

#[test]
fn a_flood_goes_on_from_a_save_as_it_went_on_without_one_and_no_gauge_tells_twice() {
    let scene = scene_of(A_LOCK);
    let mut game = begun(&scene, "");

    let gate = entity(&game, "gate");

    game.world.get_mut::<Place>(gate).expect("a place").at[1] = 3.5;
    plays_until(&mut game, A_SIXTIETH, HALFWAY);

    let section = section(&mut game, &scene);
    let read: Table = section.to_string().parse().expect("toml");
    let mut back = back_from(&read, &scene, HALFWAY);

    assert_eq!(holds(&back, "cellar"), holds(&game, "cellar"));
    assert!(holds(&back, "cellar") > 5.0 && level(&game, "cellar") < level(&game, "lock"));

    let is_under = |game: &Game| {
        game.world
            .get::<Gauge>(entity(game, "gauge"))
            .expect("a gauge")
            .is_under
    };

    assert!(is_under(&game) && is_under(&back));

    plays_until(&mut game, A_SIXTIETH, ENDS_AT);
    plays_until(
        &mut back,
        A_SIXTIETH,
        ENDS_AT + STEPS_IT_IS_SOUNDED_ANEW_FOR,
    );

    for basin in ["lock", "cellar"] {
        assert_eq!(holds(&back, basin), holds(&game, basin), "{basin}");
    }
}

#[test]
fn a_script_reads_the_water_and_hears_as_it_comes_over_a_gauge_and_goes() {
    const ASKS: &str = r#"
let heard = "";
let most = 0.0;
let before = 0.0;
let after = 0.0;

fn begins() {
    let gate = find("gate");

    before = water_over(find("gauge"));
    gate.place.at = vec(0.0, 3.5, 0.0);
}

fn each_step(seconds) {
    let runs = water_through(find("doorway"));

    if runs > most {
        most = runs;
    }
}

fn told(what, by) {
    heard += what + " ";

    if what == "rises" {
        let cellar = find("cellar");
        let doorway = find("doorway");

        after = water_over(find("gauge"));
        cellar.basin.holds = 0.0;
        doorway.opening.open = 0.0;
    }

    if what == "falls" {
        let gate = find("gate");
        let was_told = by == find("gauge") && before == () && after > 0.0 && most > 3.0;
        let is_dry = water_level(find("cellar")) == () && water_level(find("lock")) < 2.4;

        gate.place.at = vec(0.0, 9.0, if was_told && is_dry { 1.0 } else { 0.0 });
    }
}
"#;

    let scene = scene_of(&format!(
        "{A_LOCK}\n[entities.cellar.script]\nfile = \"{FILE}\"\n"
    ));
    let mut game = begun(&scene, ASKS);

    plays_until(&mut game, A_SIXTIETH, 200);
    no_script_failed(&game);

    let gate = game
        .world
        .get::<Place>(entity(&game, "gate"))
        .expect("a place");

    assert_eq!(gate.at, [0.0, 9.0, 1.0]);
}

#[test]
fn a_tank_that_breaks_floods_the_cellar_it_stands_in_by_the_holes_there_are() {
    const A_TANK: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.cellar]
place.at = [0.0, 1.9, 0.0]
basin.size = [4.0, 4.0, 4.0]

[entities.tank]
place = { at = [0.0, 1.0, 0.0], scale = 2.0 }
model.file = "models/crate.glb"
solid = {}
breaks = { struck_over = 60.0, pieces = 12, seed = 8, goes_after = 20.0 }

[entities.water]
parent = "tank"
basin = { size = [0.8, 0.8, 0.8], holds = 2.0 }
"#;

    let scene = scene_of(A_TANK);
    let mut game = cut::begun(&scene);

    plays_until(&mut game, A_SIXTIETH, 10);

    assert_eq!([holds(&game, "water"), holds(&game, "cellar")], [2.0, 0.0]);

    let tank = entity(&game, "tank");

    is_struck(
        &mut game.world,
        tank,
        Blow {
            at: DVec3::new(0.0, 1.0, 1.0),
            impulse: DVec3::NEG_Z * 200.0,
        },
    );
    plays_until(&mut game, A_SIXTIETH, 200);

    let all = holds(&game, "water") + holds(&game, "cellar");
    let mut shards = game.world.query::<&Shard>();

    assert!(shards.iter(&game.world).count() > 3);
    assert!((all - 2.0).abs() < 1e-9, "{all}");
    assert!(holds(&game, "cellar") > 1.5, "{}", holds(&game, "cellar"));
    assert!(water_over(&game.world, DVec3::new(1.8, 0.02, 1.8)).is_some());
    assert_eq!(game.world.resource::<Clock>().steps, 200);
}

#[test]
fn a_wall_that_breaks_floods_the_room_behind_it_through_the_hole_that_is_there() {
    const A_WALL: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.wall]
place.at = [0.0, 1.2, 0.0]
model.file = "models/wall.glb"
solid.size = [4.0, 2.4, 0.24]
breaks = { struck_over = 150.0, pieces = 56, seed = 3, reaches = 0.4, holds_below = 0.4, goes_after = 0.0 }

[entities.full]
place.at = [0.0, 1.4, -2.0]
basin = { size = [4.0, 3.0, 4.0], holds = 24.0 }

[entities.empty]
place.at = [0.0, 1.4, 4.0]
basin = { size = [8.0, 3.0, 8.0] }

[entities.hole]
place = { at = [0.0, 1.2, 0.0], bearing = 180.0 }
opening = { wide = 4.0, high = 2.4, closed_by = "wall" }
"#;

    let mut game = cut::begun(&scene_of(A_WALL));
    let runs = |game: &Game| {
        game.world
            .resource::<Basins>()
            .runs_through(entity(game, "hole"))
            .copied()
    };

    plays_until(&mut game, A_SIXTIETH, 10);

    let held = holds(&game, "full");

    assert_eq!((runs(&game), holds(&game, "empty")), (None, 0.0));

    let wall = entity(&game, "wall");

    is_struck(
        &mut game.world,
        wall,
        Blow {
            at: DVec3::new(0.9, 0.9, 0.12),
            impulse: DVec3::NEG_Z * 400.0,
        },
    );
    plays_until(&mut game, A_SIXTIETH, 40);

    let ran = runs(&game).expect("it runs through the hole");

    assert!(ran.wide * (ran.highest - ran.lowest) < 4.0, "{ran:?}");
    assert!(ran.toward.z > 0.99, "{ran:?}");

    plays_until(&mut game, A_SIXTIETH, 1200);

    let all = holds(&game, "full") + holds(&game, "empty");

    assert!(holds(&game, "empty") > 1.0);
    assert!((all - held).abs() < 1e-3, "{all} of {held}");
    assert!(level(&game, "full") > level(&game, "empty"));
}
