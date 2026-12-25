use std::fmt::Write as _;

use bevy_ecs::entity::Entity;
use glam::Vec3;
use laurus_physics::{Embodied, Moving, Physics, Shard, carries};
use laurus_scene::{Place, Scene};

use super::{
    A_SIXTIETH, RATES, back_from, begun, entity, is_broken, plays_until, scene_of, section,
};
use crate::game::Game;

const KILOGRAMS_OF_A_CRATE: f64 = 10.0;
const A_SECOND_OF_STEPS: u64 = 60;
const TOP_OF_THE_PLANK: f64 = 0.84;
const HALF_A_CRATE: f64 = 0.2;
const WITHIN: f64 = 0.6;
const FASTEST_A_PIECE_GOES_AS_IT_GIVES_WAY: f32 = 1.0;

const PLANK: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.left]
place.at = [-1.75, 0.3, 0.0]
solid.size = [0.4, 0.6, 2.4]

[entities.right]
place.at = [1.75, 0.3, 0.0]
solid.size = [0.4, 0.6, 2.4]

[entities.plank]
place = { at = [0.0, 0.72, 0.0], pitch = 90.0 }
model.file = "models/wall.glb"
solid.size = [4.0, 2.4, 0.24]
breaks = { struck_over = 100000.0, pieces = 24, reaches = 0.6, carries_up_to = 25.0 }
"#;

fn with_crates(standing: &[[f64; 3]]) -> Scene {
    let mut text = PLANK.to_owned();

    for (nth, at) in standing.iter().enumerate() {
        let [x, y, z] = at;

        write!(
            text,
            "\n[entities.crate-{nth}]\nplace = {{ at = [{x}, {y}, {z}], scale = 0.4 }}\n\
             model.file = \"models/crate.glb\"\nsolid = {{}}\nbody.kilograms = {KILOGRAMS_OF_A_CRATE}\n"
        )
        .expect("it is written");
    }

    scene_of(&text)
}

fn resting(nth: f64) -> [f64; 3] {
    [
        0.0,
        TOP_OF_THE_PLANK + HALF_A_CRATE * (1.0 + 2.0 * nth) + 0.002,
        0.0,
    ]
}

fn aside(nth: f64) -> [f64; 3] {
    [6.0 + nth, HALF_A_CRATE + 0.002, 0.0]
}

fn told(game: &mut Game, name: &str) -> f64 {
    let thing = entity(game, name);

    carries(&mut game.world, thing).expect("it has a solid")
}

fn goes(game: &mut Game, steps: u64) {
    let now = game.world.resource::<laurus_scene::Clock>().steps;

    plays_until(game, A_SIXTIETH, now + steps);
}

fn is_set_down_at(game: &mut Game, name: &str, at: [f64; 3]) {
    let thing = entity(game, name);

    game.world.get_mut::<Place>(thing).expect("a place").at = at;
    game.world
        .get_mut::<Moving>(thing)
        .map(|mut moving| *moving = Moving::default())
        .unwrap_or_default();
}

fn fastest_piece(game: &mut Game) -> f32 {
    game.world
        .query_filtered::<&Moving, bevy_ecs::query::With<Shard>>()
        .iter(&game.world)
        .map(|moving| Vec3::length(moving.velocity))
        .fold(0.0, f32::max)
}

#[test]
fn a_plank_takes_two_crates_and_gives_way_under_the_third() {
    let scene = with_crates(&[resting(0.0), resting(1.0), aside(0.0)]);
    let mut game = begun(&scene);

    goes(&mut game, 4 * A_SECOND_OF_STEPS);

    let under_two = told(&mut game, "plank");

    assert!(
        (under_two - 2.0 * KILOGRAMS_OF_A_CRATE).abs() < WITHIN,
        "{under_two}"
    );
    assert!(!is_broken(&game, "plank"));

    is_set_down_at(&mut game, "crate-2", resting(2.0));

    let gives_at = (0..A_SECOND_OF_STEPS).find(|_| {
        goes(&mut game, 1);
        is_broken(&game, "plank")
    });

    assert!(gives_at.is_some_and(|steps| steps >= 15), "{gives_at:?}");

    goes(&mut game, 2);

    let fastest = fastest_piece(&mut game);

    assert!(fastest < FASTEST_A_PIECE_GOES_AS_IT_GIVES_WAY, "{fastest}");
}

#[test]
fn a_crate_dropped_lightly_on_a_plank_that_bears_it_does_not_break_it() {
    let scene = with_crates(&[resting(0.0), aside(0.0)]);
    let mut game = begun(&scene);
    let [x, y, z] = resting(1.0);

    goes(&mut game, 2 * A_SECOND_OF_STEPS);
    is_set_down_at(&mut game, "crate-1", [x, y + 0.05, z]);
    goes(&mut game, 3 * A_SECOND_OF_STEPS);

    assert!(!is_broken(&game, "plank"));
}

#[test]
fn a_walker_goes_through_thin_ice_alone() {
    let text = format!(
        "{PLANK}\n[entities.walker]\nplace.at = [0.0, {TOP_OF_THE_PLANK}, 0.0]\nwalker = {{}}\n"
    );
    let mut game = begun(&scene_of(&text));

    goes(&mut game, 2 * A_SECOND_OF_STEPS);

    assert!(is_broken(&game, "plank"));

    let walker = entity(&game, "walker");
    let height = game.world.get::<Place>(walker).expect("a place").at[1];

    assert!(height < 0.3, "{height}");
}

#[test]
fn a_save_made_while_loaded_keeps_what_lies_asleep_on_a_thing_told_and_unbroken() {
    let scene = with_crates(&[resting(0.0), resting(1.0)]);
    let mut game = begun(&scene);

    goes(&mut game, 12 * A_SECOND_OF_STEPS);

    let before = told(&mut game, "plank");

    assert!(is_asleep(&game, "crate-1"));

    let saved = section(&mut game, &scene);
    let mut back = back_from(&saved, &scene, 12 * A_SECOND_OF_STEPS);

    let at_once = told(&mut back, "plank");

    assert!((at_once - before).abs() < 1e-9, "{at_once} {before}");

    for _ in 0..2 * A_SECOND_OF_STEPS {
        goes(&mut back, 1);

        let now = told(&mut back, "plank");

        assert!((now - before).abs() < WITHIN, "{now} {before}");
    }

    assert!(!is_broken(&back, "plank"));
}

fn is_asleep(game: &Game, name: &str) -> bool {
    let thing: Entity = entity(game, name);

    game.world
        .get::<Embodied>(thing)
        .is_some_and(|embodied| game.world.resource::<Physics>().is_asleep(embodied))
}

#[test]
fn a_thing_never_asked_about_before_a_save_is_told_right_over_sleepers_soon_after() {
    let scene = with_crates(&[aside(0.0)]);
    let mut game = begun(&scene);

    goes(&mut game, 12 * A_SECOND_OF_STEPS);

    assert!(is_asleep(&game, "crate-0"));

    let saved = section(&mut game, &scene);
    let mut back = back_from(&saved, &scene, 12 * A_SECOND_OF_STEPS);

    goes(&mut back, 1);
    told(&mut back, "floor");
    goes(&mut back, A_SECOND_OF_STEPS);

    let found = told(&mut back, "floor");

    assert!((found - KILOGRAMS_OF_A_CRATE).abs() < WITHIN, "{found}");
}

#[test]
fn a_plank_gives_way_alike_at_every_frame_rate() {
    let scene = with_crates(&[resting(0.0), resting(1.0), resting(2.0)]);
    let broke = RATES.map(|frame| {
        let mut game = begun(&scene);

        plays_until(&mut game, frame, 3 * A_SECOND_OF_STEPS);

        is_broken(&game, "plank")
    });

    assert_eq!(broke, [true; 3]);
}
