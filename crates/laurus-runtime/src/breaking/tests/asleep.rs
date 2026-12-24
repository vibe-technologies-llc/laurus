use std::collections::BTreeMap;

use bevy_ecs::{entity::Entity, query::With};
use glam::{DVec3, Vec3};
use laurus_physics::{Body, Embodied, Moving, Physics, Shard, Solid, Walking};
use laurus_scene::{Clock, Place, Scene, Whole, Wind};
use toml::Table;

use super::{
    A_SIXTIETH, FAST, Lies, RATES, WALL, back_from, back_knowing, begun, begun_lifted_by,
    begun_numbered_after, entity, id, knows_the_pieces_of, lie, scene_of, section,
};
use crate::{
    breaking::MOST_LOOSE_PIECES,
    game::{Game, Taped},
    motion::stands_now,
    saves::ASLEEP,
};

pub const STEPS_TILL_A_HEAP_SLEEPS: u64 = 900;
const STEPS_IT_STAYS_ASLEEP: u64 = 60;
const STEPS_INTO_A_FALL: u64 = 20;
const STEPS_TILL_ALL_HAVE_MET: u64 = 200;
const LIFTED_BY_MILLIMETRES: [u32; 1] = [0];
const HEAPED_IN_A_ROW: usize = 3;
const STEPS_TILL_THE_OTHER_MODEL_IS_READ: u64 = 30;
const METRES_THE_CRATES_FALL_ONTO_THE_WALLS_FROM: f64 = 8.0;

const GROUND: &str = r#"
laurus = "scene"
version = 1

[wind]
toward = 90.0
speed = 0.0

[entities.ground]
place.at = [0.0, -0.5, 0.0]
solid = { size = [80.0, 1.0, 80.0], friction = 0.7 }
"#;

const GROUND_SEEN_FROM_THE_SIDE: &str = r#"
laurus = "scene"
version = 1

[flat]

[wind]
toward = 90.0
speed = 0.0

[entities.ground]
place.at = [0.0, -0.5, 0.0]
solid = { size = [2000.0, 1.0, 1.0], friction = 0.7 }
"#;

const A_TABLE: &str = r#"
[entities.table]
place.at = [0.0, 2.0, 0.0]
solid = { size = [12.0, 0.2, 12.0], friction = 0.7 }
"#;

const WHO_WALKS_INTO_IT: &str = r#"
[entities.walker]
place.at = [-7.0, 0.02, 0.0]
walker = {}
"#;

const WATER_FAR_BELOW: &str = r#"
[entities.water]
place.at = [0.0, -20.0, 0.0]
solid.size = [80.0, 2.0, 80.0]
fluid = {}
"#;

const A_SLOPE: &str = r#"
laurus = "scene"
version = 1

[entities.slope]
place = { at = [0.0, -1.0, 0.0], pitch = PITCHED }
solid = { size = [400.0, 1.0, 400.0], friction = 0.7 }
"#;

const TOO_STEEP_TO_LIE_ON: &str = "40.0";
const GENTLE_ENOUGH_TO_LIE_ON: &str = "20.0";
const FLOODED_TO: f64 = 44.0;
const HIGH_AS_THE_TABLE: f64 = 2.0;
const METRES_THAT_COUNT_AS_MOVED: f64 = 0.05;
const A_BREEZE: f32 = 1.0;
const A_STORM: f32 = 40.0;

#[derive(Clone, Copy)]
struct Heap {
    file: &'static str,
    of: usize,
    metres_apart: [f64; 2],
    kilograms_a_cubic_metre: [f64; 2],
    breaks: &'static str,
}

const HEAVY_CRATES: Heap = Heap {
    file: "models/crate.glb",
    of: 43,
    metres_apart: [1.4, 1.1],
    kilograms_a_cubic_metre: [2400.0; 2],
    breaks: "pieces = 12, seed = 8",
};
const HEAVY_CRATE_ALONE: Heap = Heap {
    of: 1,
    ..HEAVY_CRATES
};
const CRATES_IN_SPLINTERS: Heap = Heap {
    file: "models/crate.glb",
    of: 12,
    metres_apart: [1.3, 1.1],
    kilograms_a_cubic_metre: [180.0; 2],
    breaks: "pieces = 28, seed = 2",
};
const CRATES_THAT_BREAK_AGAIN: Heap = Heap {
    file: "models/crate.glb",
    of: 9,
    metres_apart: [1.2, 1.6],
    kilograms_a_cubic_metre: [600.0; 2],
    breaks: "pieces = 12, seed = 3, further = 1, further_into = 4, further_over = 40.0",
};
const CRATES_A_HUNDRED_TIMES_AS_HEAVY_AS_OTHERS: Heap = Heap {
    file: "models/crate.glb",
    of: 27,
    metres_apart: [1.4, 1.1],
    kilograms_a_cubic_metre: [100.0, 10_000.0],
    breaks: "pieces = 12, seed = 8",
};
const WALLS: Heap = Heap {
    file: "models/wall.glb",
    of: 9,
    metres_apart: [2.6, 2.6],
    kilograms_a_cubic_metre: [2400.0; 2],
    breaks: "pieces = 24, seed = 3",
};

impl Heap {
    fn on(self, ground: &str) -> Scene {
        let above = if ground.contains(A_TABLE) {
            HIGH_AS_THE_TABLE
        } else {
            0.0
        };
        let Self {
            file,
            of,
            metres_apart: [across, up],
            kilograms_a_cubic_metre: [light, heavy],
            breaks,
        } = self;
        let rows_deep = if ground.contains("[flat]") {
            1
        } else {
            HEAPED_IN_A_ROW
        };
        let middle = (HEAPED_IN_A_ROW - 1) as f64 / 2.0;
        let mut text = ground.to_owned();

        for nth in 0..of {
            let [right, back, layer] = [
                nth % HEAPED_IN_A_ROW,
                nth / HEAPED_IN_A_ROW % rows_deep,
                nth / (HEAPED_IN_A_ROW * rows_deep),
            ];
            let kilograms_a_cubic_metre = if is_among_the_heavy(nth) {
                heavy
            } else {
                light
            };

            let at = [
                (right as f64 - middle) * across,
                (layer as f64 + 0.7) * up + above,
                (back as f64 - middle) * across,
            ];

            text += &format!(
                r#"
[entities.whole-{nth}]
place = {{ at = {at:?}, bearing = {} }}
model.file = "{file}"
solid.density = {kilograms_a_cubic_metre:.1}
body = {{ blown = 1.0 }}
breaks = {{ is_broken = true, goes_after = 0.0, {breaks} }}
"#,
                nth * 37 % 360,
            );
        }

        scene_of(&text)
    }
}

fn is_among_the_heavy(nth: usize) -> bool {
    nth * 5 % 7 < 3
}

fn steps(game: &Game) -> u64 {
    game.world.resource::<Clock>().steps
}

fn awake(game: &mut Game) -> usize {
    let mut pieces = game.world.query_filtered::<&Moving, With<Shard>>();

    pieces
        .iter(&game.world)
        .filter(|moving| **moving != Moving::default())
        .count()
}

fn loose(game: &mut Game) -> Vec<Entity> {
    let mut pieces = game.world.query_filtered::<Entity, With<Shard>>();

    pieces.iter(&game.world).collect()
}

fn sleeps_by(game: &mut Game, steps_at_most: u64) -> Option<u64> {
    let began = steps(game);

    while steps(game) - began < steps_at_most {
        game.advance(A_SIXTIETH);

        if awake(game) == 0 && !loose(game).is_empty() {
            return Some(steps(game) - began);
        }
    }

    None
}

fn asleep(heap: Heap, ground: &str) -> Game {
    let mut game = begun(&heap.on(ground));

    assert!(sleeps_by(&mut game, STEPS_TILL_A_HEAP_SLEEPS).is_some());

    game
}

fn sleeping(game: &mut Game) -> usize {
    let mut pieces = game.world.query_filtered::<&Embodied, With<Shard>>();
    let physics = game.world.resource::<Physics>();

    pieces
        .iter(&game.world)
        .filter(|piece| physics.is_asleep(piece))
        .count()
}

fn asleep_among(saved: &Table) -> usize {
    saved[ASLEEP].as_array().expect("who slept").len()
}

fn loaded(game: &mut Game, scene: &Scene) -> Game {
    let saved = section(game, scene).to_string();

    back_from(&saved.parse().expect("toml"), scene, steps(game))
}

fn is_every_one_asleep_as_it_lay(game: &mut Game, lay: &[Lies]) {
    for _ in 0..STEPS_IT_STAYS_ASLEEP {
        game.advance(A_SIXTIETH);

        assert_eq!(sleeping(game), lay.len());
    }

    assert!(lay == lie(game));
}

fn is_every_one_asleep_in_time_and_stays_so(heap: Heap, ground: &str, at_least: usize) {
    let scene = heap.on(ground);

    for lifted_by in LIFTED_BY_MILLIMETRES {
        let mut game = begun_lifted_by(lifted_by, &scene);

        let slept_after = sleeps_by(&mut game, STEPS_TILL_A_HEAP_SLEEPS);
        let still_awake = awake(&mut game);
        let lay = lie(&mut game);

        assert!(
            slept_after.is_some(),
            "lifted by {lifted_by} mm: {still_awake}"
        );
        assert!(lay.len() >= at_least, "{}", lay.len());

        for _ in 0..STEPS_IT_STAYS_ASLEEP {
            game.advance(A_SIXTIETH);

            assert_eq!(awake(&mut game), 0);
        }

        assert!(lay == lie(&mut game));
    }
}

#[test]
fn a_heap_falls_the_same_to_the_bit_however_many_things_were_made_before_it() {
    const NUMBERED_AFTER: [usize; 2] = [0, 5];

    let scene = CRATES_THAT_BREAK_AGAIN.on(GROUND);

    let [first, others @ ..] = NUMBERED_AFTER.map(|before| {
        let mut game = begun_numbered_after(before, &scene);

        goes_on(&mut game, STEPS_TILL_ALL_HAVE_MET);
        lie(&mut game)
    });

    assert!(others.iter().all(|lies| *lies == first));
}

#[test]
fn as_many_heavy_pieces_as_may_lie_fall_asleep_in_a_heap_from_wherever_they_fall() {
    is_every_one_asleep_in_time_and_stays_so(HEAVY_CRATES, GROUND, MOST_LOOSE_PIECES);
}

#[test]
fn splinters_that_weigh_little_fall_asleep_in_a_heap_from_wherever_they_fall() {
    is_every_one_asleep_in_time_and_stays_so(CRATES_IN_SPLINTERS, GROUND, 300);
}

#[test]
fn pieces_of_pieces_fall_asleep_in_a_heap_from_wherever_they_fall() {
    is_every_one_asleep_in_time_and_stays_so(CRATES_THAT_BREAK_AGAIN, GROUND, 120);
}

#[test]
fn what_is_left_of_walls_falls_asleep_in_a_heap_from_wherever_it_falls() {
    is_every_one_asleep_in_time_and_stays_so(WALLS, GROUND, 200);
}

#[test]
fn pieces_a_hundred_times_as_heavy_as_others_fall_asleep_among_them_from_wherever_they_fall() {
    for ground in [GROUND, GROUND_SEEN_FROM_THE_SIDE] {
        is_every_one_asleep_in_time_and_stays_so(
            CRATES_A_HUNDRED_TIMES_AS_HEAVY_AS_OTHERS,
            ground,
            300,
        );
    }
}

fn stand(game: &mut Game) -> BTreeMap<Entity, DVec3> {
    loose(game)
        .into_iter()
        .map(|piece| (piece, stands_now(&game.world, piece).at))
        .collect()
}

fn moved(from: &BTreeMap<Entity, DVec3>, game: &mut Game) -> usize {
    let now = stand(game);

    from.iter()
        .filter(|(piece, stood)| {
            now.get(*piece)
                .is_none_or(|stands| stands.distance(**stood) > METRES_THAT_COUNT_AS_MOVED)
        })
        .count()
}

fn goes_on(game: &mut Game, steps: u64) {
    for _ in 0..steps {
        game.advance(A_SIXTIETH);
    }
}

fn is_thrown_at_it(game: &mut Game) {
    game.world.spawn((
        Place {
            at: [-8.0, 0.8, 0.0],
            ..Place::default()
        },
        Solid {
            size: [0.6; 3],
            ..Solid::default()
        },
        Body {
            kilograms: Some(900.0),
            ..Body::default()
        },
        Moving {
            velocity: Vec3::X * 20.0,
            ..Moving::default()
        },
    ));
}

fn highest(stand: &BTreeMap<Entity, DVec3>) -> f64 {
    stand.values().map(|at| at.y).fold(0.0, f64::max)
}

fn falls_when_what_bore_it_is_taken_and_sleeps_again_below(game: &mut Game) {
    let stood = stand(game);
    let table = entity(game, "table");

    let upon_it: Vec<Entity> = stood
        .iter()
        .filter(|(_, at)| at.y > HIGH_AS_THE_TABLE)
        .map(|(piece, _)| *piece)
        .collect();

    game.world.entity_mut(table).remove::<Solid>();
    goes_on(game, 60);

    let falls = stand(game);

    assert!(upon_it.len() > 100, "{}", upon_it.len());
    assert!(
        upon_it
            .iter()
            .all(|piece| falls[piece].y < stood[piece].y - 0.3)
    );

    let slept_after = sleeps_by(game, STEPS_TILL_A_HEAP_SLEEPS);
    let [stood_up_to, lies_up_to] = [&stood, &stand(game)].map(highest);

    assert!(slept_after.is_some());
    assert!(
        lies_up_to < stood_up_to - HIGH_AS_THE_TABLE,
        "{lies_up_to} where it stood up to {stood_up_to}"
    );
}

#[test]
fn a_heap_asleep_falls_when_what_bore_it_is_taken_and_sleeps_again_below() {
    let mut game = asleep(WALLS, &format!("{GROUND}{A_TABLE}"));

    falls_when_what_bore_it_is_taken_and_sleeps_again_below(&mut game);
}

fn is_woken_by_what_is_thrown_at_it_and_sleeps_again(game: &mut Game) {
    let stood = stand(game);

    is_thrown_at_it(game);
    goes_on(game, 60);

    let struck = moved(&stood, game);

    assert!(struck > 5, "{struck}");
    assert!(sleeps_by(game, STEPS_TILL_A_HEAP_SLEEPS).is_some());
}

#[test]
fn a_heap_asleep_is_woken_by_what_is_thrown_at_it_and_sleeps_again() {
    let mut game = asleep(WALLS, GROUND);

    is_woken_by_what_is_thrown_at_it_and_sleeps_again(&mut game);
}

#[test]
fn a_heap_asleep_is_woken_by_who_walks_into_it() {
    let mut game = asleep(CRATES_IN_SPLINTERS, &format!("{GROUND}{WHO_WALKS_INTO_IT}"));

    let stood = stand(&mut game);
    let walker = entity(&game, "walker");

    for _ in 0..240 {
        game.world
            .get_mut::<Walking>(walker)
            .expect("it walks")
            .wanted = Vec3::X * 2.0;
        game.advance(A_SIXTIETH);
    }

    let shoved = moved(&stood, &mut game);

    assert!(shoved > 0, "{shoved}");
}

#[test]
fn a_heap_asleep_is_lifted_by_water_that_comes_and_bobs_on_it() {
    let mut game = asleep(CRATES_IN_SPLINTERS, &format!("{GROUND}{WATER_FAR_BELOW}"));

    let stood = stand(&mut game);
    let water = entity(&game, "water");

    game.world
        .get_mut::<Solid>(water)
        .expect("it is solid")
        .size[1] = FLOODED_TO;
    goes_on(&mut game, 240);

    let floats = stand(&mut game);
    let lifted = stood
        .iter()
        .filter(|(_, stood)| stood.y < 0.5)
        .filter(|(piece, stood)| floats[*piece].y > stood.y + 0.5)
        .count();

    assert!(lifted > 50, "{lifted}");
}

#[test]
fn a_heap_asleep_in_a_breeze_is_blown_apart_by_a_storm() {
    let mut game = asleep(CRATES_IN_SPLINTERS, GROUND);

    let blows = |game: &mut Game, speed: f32| {
        let mut winds = game.world.query_filtered::<&mut Wind, With<Whole>>();

        winds.single_mut(&mut game.world).expect("a wind").speed = speed;
    };
    let stood = stand(&mut game);

    blows(&mut game, A_BREEZE);
    goes_on(&mut game, 240);

    let by_a_breeze = moved(&stood, &mut game);

    blows(&mut game, A_STORM);
    goes_on(&mut game, 240);

    let by_a_storm = moved(&stood, &mut game);

    assert_eq!(by_a_breeze, 0);
    assert!(by_a_storm > 20, "{by_a_storm}");
}

#[test]
fn a_heap_falls_asleep_the_same_to_the_bit_at_every_frame_rate_on_a_tape_and_after_a_save() {
    let scene = CRATES_THAT_BREAK_AGAIN.on(GROUND);
    let plays = |game: &mut Game, frame| {
        while steps(game) < STEPS_TILL_A_HEAP_SLEEPS {
            game.advance(frame);
        }

        lie(game)
    };

    let [slowest, sixtieth, fast] = RATES.map(|frame| plays(&mut begun(&scene), frame));

    assert!(slowest == sixtieth && sixtieth == fast);

    let mut game = begun(&scene);
    let mut again = begun(&scene);

    game.record();

    let lay = plays(&mut game, FAST);
    let tape: Vec<Taped> = game.recorded();

    for taped in &tape {
        again.replay(taped);
    }

    assert!(lay == sixtieth);
    assert!(lay == lie(&mut again));

    let mut back = loaded(&mut game, &scene);

    is_every_one_asleep_as_it_lay(&mut back, &lay);
}

#[test]
fn a_heap_asleep_when_it_was_saved_sleeps_on_where_it_lay_to_the_bit() {
    for (heap, ground) in [
        (HEAVY_CRATES, GROUND),
        (CRATES_IN_SPLINTERS, GROUND),
        (WALLS, GROUND),
        (HEAVY_CRATE_ALONE, GROUND),
        (
            CRATES_A_HUNDRED_TIMES_AS_HEAVY_AS_OTHERS,
            GROUND_SEEN_FROM_THE_SIDE,
        ),
    ] {
        let scene = heap.on(ground);
        let mut game = asleep(heap, ground);

        let lay = lie(&mut game);
        let mut back = loaded(&mut game, &scene);

        let mut back_again = loaded(&mut back, &scene);

        for back in [&mut back, &mut back_again] {
            is_every_one_asleep_as_it_lay(back, &lay);
        }
    }
}

fn walls_and_crates_in_one_heap() -> Scene {
    let mut scene = WALLS.on(GROUND);

    let crates = CRATES_IN_SPLINTERS.on(GROUND).entities;

    for (nth, mut whole) in crates
        .into_iter()
        .filter(|(written, _)| written.as_str() != "ground")
        .map(|(_, whole)| whole)
        .enumerate()
    {
        let mut place = whole.part::<Place>().expect("it stands somewhere");

        place.at[1] += METRES_THE_CRATES_FALL_ONTO_THE_WALLS_FROM;
        whole.put(&place);
        scene.entities.insert(id(&format!("crate-{nth}")), whole);
    }

    scene
}

#[test]
fn a_heap_of_two_models_sleeps_on_where_it_lay_whichever_of_them_is_read_last() {
    let scene = walls_and_crates_in_one_heap();
    let mut game = begun(&scene);

    assert!(sleeps_by(&mut game, STEPS_TILL_A_HEAP_SLEEPS).is_some());

    let lay = lie(&mut game);
    let saved = section(&mut game, &scene);

    for are_walls_last in [false, true] {
        let is_first = |file: &str| (file != WALL) == are_walls_last;
        let mut back = back_knowing(is_first, &saved, &scene, steps(&game));

        goes_on(&mut back, STEPS_TILL_THE_OTHER_MODEL_IS_READ);

        let slept_alone = sleeping(&mut back);

        knows_the_pieces_of(&mut back, &scene, |file| !is_first(file));

        assert!(slept_alone > 50 && slept_alone < lay.len(), "{slept_alone}");

        is_every_one_asleep_as_it_lay(&mut back, &lay);
    }
}

#[test]
fn a_heap_loaded_asleep_falls_when_what_bore_it_is_taken_and_sleeps_again_below() {
    let ground = format!("{GROUND}{A_TABLE}");
    let mut game = asleep(WALLS, &ground);

    let mut back = loaded(&mut game, &WALLS.on(&ground));

    goes_on(&mut back, 1);

    assert_eq!(sleeping(&mut back), loose(&mut back).len());

    falls_when_what_bore_it_is_taken_and_sleeps_again_below(&mut back);
}

#[test]
fn a_heap_loaded_asleep_is_woken_by_what_is_thrown_at_it_and_sleeps_again() {
    let mut game = asleep(WALLS, GROUND);

    let mut back = loaded(&mut game, &WALLS.on(GROUND));

    goes_on(&mut back, 1);

    assert_eq!(sleeping(&mut back), loose(&mut back).len());

    is_woken_by_what_is_thrown_at_it_and_sleeps_again(&mut back);
}

#[test]
fn a_heap_asleep_whose_table_the_scene_no_longer_has_falls_once_it_is_loaded() {
    let ground = format!("{GROUND}{A_TABLE}");
    let mut game = asleep(WALLS, &ground);

    let mut scene = WALLS.on(&ground).plainly(game.registry());

    let saved = section(&mut game, &scene);

    scene
        .entities
        .retain(|written, _| written.as_str() != "table");

    let mut back = back_from(&saved, &scene, steps(&game));

    let upon_it: Vec<(Entity, DVec3)> = stand(&mut back)
        .into_iter()
        .filter(|(_, at)| at.y > HIGH_AS_THE_TABLE)
        .collect();

    goes_on(&mut back, 60);

    let falls = stand(&mut back);

    assert!(upon_it.len() > 100, "{}", upon_it.len());
    assert!(
        upon_it
            .iter()
            .all(|(piece, stood)| falls[piece].y < stood.y - 0.3)
    );
}

#[test]
fn a_heap_saved_as_it_falls_is_loaded_awake_and_falls_on() {
    let scene = WALLS.on(GROUND);
    let mut game = begun(&scene);

    goes_on(&mut game, STEPS_INTO_A_FALL);

    let falling = awake(&mut game);
    let saved = section(&mut game, &scene);
    let mut back = back_from(&saved, &scene, steps(&game));

    goes_on(&mut back, 1);

    let fell = lie(&mut game)
        .into_iter()
        .zip(lie(&mut back))
        .filter(|((_, _, was, _), (_, _, is, _))| is.at[1] < was.at[1])
        .count();

    assert!(falling > 100, "{falling}");
    assert_eq!(asleep_among(&saved), 0);
    assert_eq!(sleeping(&mut back), 0);
    assert!(fell * 2 > falling, "{fell} of {falling}");
}

#[test]
fn a_save_from_before_it_was_said_who_slept_is_loaded_with_all_awake() {
    let scene = WALLS.on(GROUND);
    let mut game = asleep(WALLS, GROUND);

    let mut saved = section(&mut game, &scene);

    let slept = asleep_among(&saved);

    saved.remove(ASLEEP);

    let mut back = back_from(&saved, &scene, steps(&game));

    goes_on(&mut back, 1);

    let sleep_at_first = sleeping(&mut back);
    let slept_after = sleeps_by(&mut back, STEPS_TILL_A_HEAP_SLEEPS);

    assert_eq!(sleep_at_first, 0);
    assert_eq!(slept, loose(&mut game).len());
    assert_eq!(slept, loose(&mut back).len());
    assert!(slept_after.is_some());
}

#[test]
fn a_heap_sleeps_on_a_slope_that_holds_it_and_never_on_one_too_steep_for_it() {
    let sloped = |pitched| HEAVY_CRATE_ALONE.on(&A_SLOPE.replace("PITCHED", pitched));

    let mut held = begun(&sloped(GENTLE_ENOUGH_TO_LIE_ON));
    let mut slides = begun(&sloped(TOO_STEEP_TO_LIE_ON));

    assert!(sleeps_by(&mut held, STEPS_TILL_A_HEAP_SLEEPS).is_some());

    goes_on(&mut slides, 60);

    let mut stood = stand(&mut slides);

    for _ in 0..6 {
        goes_on(&mut slides, 60);

        let stands = stand(&mut slides);

        assert!(awake(&mut slides) == stood.len());
        assert!(stands.iter().all(|(piece, at)| at.y < stood[piece].y - 0.3));

        stood = stands;
    }
}
