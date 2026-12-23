use bevy_ecs::hierarchy::ChildOf;
use glam::DVec3;
use laurus_physics::{Blow, Fluid, Shard, Solid};
use laurus_scene::{Lamp, Particles, Place, Scene, Water};
use toml::Table;

use super::{
    A_SIXTIETH, FAST, RATES, back_from, begun, entity, is_struck, plays_until, scene_of, section,
};
use crate::{game::Game, motion::stands_now, sound::Sound};

const STRUCK_AT: u64 = 10;
const LUMENS: f32 = 800.0;
const HOLE: DVec3 = DVec3::new(0.9, 1.8, 0.0);

fn a_lit_wall(what_hangs: &str) -> Scene {
    scene_of(&format!(
        r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.wall]
place.at = [0.0, 1.2, 0.0]
model.file = "models/wall.glb"
solid.size = [4.0, 2.4, 0.24]
breaks = {{ struck_over = 150.0, pieces = 56, seed = 3, reaches = 0.4, holds_below = 0.4, goes_after = 2.0{what_hangs} }}

[entities.near]
parent = "wall"
place.at = [0.9, 0.6, 0.2]

[entities.flame]
parent = "near"
place.at = [0.0, 0.1, 0.0]
lamp = {{}}
particles = {{}}
sound = {{ file = "sounds/flame.ogg", loops = true }}

[entities.far]
parent = "wall"
place.at = [-1.8, 0.9, 0.2]
lamp = {{}}

[entities.rope]
parent = "wall"
place.at = [1.0, 0.6, 0.4]
rope = {{}}

[entities.lantern]
parent = "rope"
place.at = [0.0, -0.6, 0.0]
solid = {{ shape = "ball", size = [0.2, 0.2, 0.2] }}
body = {{}}
lamp = {{}}
"#
    ))
}

fn struck_there(scene: &Scene) -> Game {
    let mut game = begun(scene);

    plays_until(&mut game, A_SIXTIETH, STRUCK_AT);

    let wall = entity(&game, "wall");

    is_struck(
        &mut game.world,
        wall,
        Blow {
            at: HOLE,
            impulse: DVec3::Z * 700.0,
        },
    );
    game
}

fn lumens(game: &Game, name: &str) -> f32 {
    game.world
        .get::<Lamp>(entity(game, name))
        .expect("a lamp")
        .lumens
}

fn is_heard_and_burns(game: &Game) -> [bool; 2] {
    let flame = game.world.entity(entity(game, "flame"));

    [
        flame.get::<Sound>().expect("a sound").plays,
        flame.get::<Particles>().expect("a flame").plays,
    ]
}

fn at(game: &Game, name: &str) -> DVec3 {
    stands_now(&game.world, entity(game, name)).at
}

#[test]
fn what_burns_on_a_piece_falls_with_it_and_burns_on_unless_told_otherwise() {
    let mut game = struck_there(&a_lit_wall(""));

    let hung = at(&game, "flame");

    plays_until(&mut game, A_SIXTIETH, STRUCK_AT + 60);

    assert!(
        at(&game, "flame").y < hung.y - 0.5,
        "{}",
        at(&game, "flame")
    );
    assert_eq!(lumens(&game, "flame"), LUMENS);
    assert_eq!(is_heard_and_burns(&game), [true; 2]);
}

#[test]
fn what_hangs_from_a_piece_that_comes_loose_goes_out_and_from_one_that_stands_burns_on() {
    let mut game = struck_there(&a_lit_wall(r#", what_hangs = "goes_out""#));

    assert_eq!(lumens(&game, "flame"), LUMENS);

    plays_until(&mut game, A_SIXTIETH, STRUCK_AT + 2);

    assert_eq!(lumens(&game, "flame"), 0.0);
    assert_eq!(is_heard_and_burns(&game), [false; 2]);
    assert_eq!(lumens(&game, "far"), LUMENS);
}

#[test]
fn what_is_told_to_stay_burns_on_where_it_was_after_its_piece_is_gone() {
    let mut game = struck_there(&a_lit_wall(r#", what_hangs = "stays""#));

    let hung = at(&game, "flame");

    plays_until(&mut game, A_SIXTIETH, STRUCK_AT + 300);

    assert!(at(&game, "flame").distance(hung) < 1e-5);
    assert_eq!(lumens(&game, "flame"), LUMENS);
    assert_eq!(is_heard_and_burns(&game), [true; 2]);
}

#[test]
fn a_lantern_on_a_rope_falls_with_the_piece_it_hung_from_and_lies_there_once_that_is_gone() {
    let mut game = struck_there(&a_lit_wall(""));

    plays_until(&mut game, A_SIXTIETH, STRUCK_AT + 400);

    let lies = at(&game, "lantern");

    assert!((0.05..0.3).contains(&lies.y), "{lies}");
    assert_eq!(lumens(&game, "lantern"), LUMENS);
}

const A_TANK: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.tank]
place = { at = [0.0, 2.0, 0.0], scale = 2.0 }
model.file = "models/crate.glb"
solid = {}
breaks = { struck_over = 60.0, pieces = 12, seed = 8, goes_after = 2.0 }

[entities.water]
parent = "tank"
place.at = [0.0, 0.4, 0.0]
water = { wide = 0.9, long = 0.9 }

[entities.depth]
parent = "water"
place.at = [0.0, -0.4, 0.0]
solid.size = [0.9, 0.8, 0.9]
fluid = {}

[entities.weed]
parent = "depth"
place.at = [0.0, -0.4, 0.0]
"#;

fn a_tank_struck() -> Game {
    let mut game = begun(&scene_of(A_TANK));

    plays_until(&mut game, A_SIXTIETH, STRUCK_AT);
    strikes_the_tank(&mut game);
    game
}

fn strikes_the_tank(game: &mut Game) {
    let tank = entity(game, "tank");

    is_struck(
        &mut game.world,
        tank,
        Blow {
            at: DVec3::new(0.0, 2.0, 1.0),
            impulse: DVec3::NEG_Z * 200.0,
        },
    );
}

fn level_and_foot(game: &Game) -> Option<[f64; 2]> {
    let depth = entity(game, "depth");
    let half = game.world.get::<Solid>(depth)?.size[1]
        * f64::from(stands_now(&game.world, depth).scale())
        / 2.0;
    let middle = at(game, "depth").y;

    Some([middle + half, middle - half])
}

fn is_dry(game: &Game) -> bool {
    let [water, depth] = ["water", "depth"].map(|name| game.world.entity(entity(game, name)));

    !water.contains::<Water>() && !depth.contains::<Fluid>() && !depth.contains::<Solid>()
}

#[test]
fn the_water_of_a_vessel_that_breaks_sinks_to_its_foot_and_is_gone() {
    let mut game = a_tank_struck();

    let weed = at(&game, "weed");

    assert_eq!(at(&game, "water").y, 2.8);

    plays_until(&mut game, A_SIXTIETH, STRUCK_AT + 31);

    let [level, foot] = level_and_foot(&game).expect("it is still wet");

    assert!((level - 2.3).abs() < 0.04, "{level}");
    assert!((foot - 1.2).abs() < 1e-4, "{foot}");
    assert!((at(&game, "water").y - level).abs() < 1e-4);
    assert!(at(&game, "weed").distance(weed) < 1e-4);

    plays_until(&mut game, A_SIXTIETH, STRUCK_AT + 110);

    let above = game
        .world
        .get::<ChildOf>(entity(&game, "water"))
        .expect("it hangs")
        .parent();

    assert!(is_dry(&game));
    assert!(game.world.get::<Shard>(above).is_none());
}

#[test]
fn a_vessel_that_holds_keeps_its_water() {
    let mut game = begun(&scene_of(A_TANK));

    plays_until(&mut game, A_SIXTIETH, 120);

    assert_eq!(level_and_foot(&game).map(|[level, _]| level), Some(2.8));
}

#[test]
fn water_drains_the_same_to_the_bit_at_every_frame_rate_and_goes_on_from_a_save() {
    const HALFWAY: u64 = STRUCK_AT + 40;

    let of = |game: &Game| {
        ["water", "depth"].map(|name| game.world.get::<Place>(entity(game, name)).cloned())
    };
    let drained = RATES.map(|frame| {
        let mut game = a_tank_struck();

        plays_until(&mut game, frame, STRUCK_AT + 60);
        of(&game)
    });

    assert!(drained.iter().all(|place| *place == drained[0]));

    let scene = scene_of(A_TANK);
    let mut game = a_tank_struck();

    plays_until(&mut game, FAST, HALFWAY);

    let section = section(&mut game, &scene);
    let read: Table = section.to_string().parse().expect("toml");
    let mut back = back_from(&read, &scene, HALFWAY);

    let [kept, was] = [&back, &game].map(|game| level_and_foot(game).expect("it is wet"));

    assert!((kept[0] - was[0]).abs() < 1e-5, "{kept:?} and {was:?}");

    plays_until(&mut back, A_SIXTIETH, STRUCK_AT + 120);

    assert!(is_dry(&back));
}
