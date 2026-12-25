use std::time::Duration;

use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{Embodied, Moving, Past, Physics, Walker, Walking, tied_to};
use laurus_scene::{Lamp, Place, Resting, Scene, Standing, is_out_of_play};
use laurus_script::{Faults, Said, Scripts, script_keeps_the};

use super::{is_in_sight, named};
use crate::game::{Game, STEP, Seat};

const FEELS: &str = "feels.rhai";
const FEELS_WHAT_TOUCHES: &str = "
let on = 0;

fn touches(other) { on += 1; }
fn lets_go(other) { on -= 1; }
";
const COUNTS: &str = "counts.rhai";
const COUNTS_ALL_IT_HEARS: &str = r#"
let steps = 0;
let frames = 0;
let told_at = ();

fn begins() { after(1.0, "due"); }
fn each_step(seconds) { steps += 1; }
fn each_frame(seconds) { frames += 1; }
fn told(what, with_it) { told_at = steps; }
"#;
const WAKES: &str = "wakes.rhai";
const WAKES_ANOTHER: &str = r#"
let steps = 0;

fn each_step(seconds) {
    let other = find("sleeper");

    steps += 1;

    if steps == 5 { other.resting = #{}; }
    if steps == 20 { other.place.at = vec(7, 0, 0); }
    if steps == 30 { other.resting.rests = false; }
}
"#;
const RESTS_ITSELF: &str = "itself.rhai";
const RESTS_AND_WOULD_WAKE: &str = "
fn each_step(seconds) { me.resting = #{ rests: me.resting == () }; }
";

const A_YARD: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [100.0, 1.0, 100.0]

[entities.table]
place.at = [0.0, 3.0, 0.0]
solid.size = [4.0, 0.2, 4.0]
script.file = "feels.rhai"

[entities.crate]
place.at = [0.0, 3.6, 0.0]
solid.size = [1.0, 1.0, 1.0]
body.kilograms = 5.0
script.file = "feels.rhai"
"#;

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    for (file, text) in [
        (FEELS, FEELS_WHAT_TOUCHES),
        (COUNTS, COUNTS_ALL_IT_HEARS),
        (WAKES, WAKES_ANOTHER),
        (RESTS_ITSELF, RESTS_AND_WOULD_WAKE),
    ] {
        game.world
            .resource_mut::<Scripts>()
            .read(file, text)
            .expect("a script");
    }

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn goes_on(game: &mut Game, steps: usize) {
    for _ in 0..steps {
        game.advance(STEP);
    }

    assert!(game.world.resource::<Faults>().0.is_empty());
}

fn rests(game: &mut Game, entity: Entity) {
    game.world.entity_mut(entity).insert(Resting::default());
}

fn wakes(game: &mut Game, entity: Entity) {
    game.world.entity_mut(entity).remove::<Resting>();
}

fn height(game: &Game, entity: Entity) -> f64 {
    game.world.get::<Standing>(entity).expect("it stands").at.y
}

fn keeps(game: &Game, entity: Entity, variable: &str) -> Said {
    script_keeps_the(&game.world, entity, variable).expect("it is kept")
}

fn is_met_from_above(game: &Game, entity: Entity) -> bool {
    game.world
        .resource::<Physics>()
        .ray(
            DVec3::new(1.8, 5.0, 1.8),
            Vec3::NEG_Y,
            10.0,
            Past::default(),
        )
        .is_some_and(|met| met.entity == entity)
}

#[test]
fn what_rests_bars_nothing_lets_go_of_what_touched_it_and_what_lay_on_it_falls() {
    let mut game = begun(A_YARD);

    let table = named(&game, "table");
    let crate_on_it = named(&game, "crate");

    goes_on(&mut game, 60);

    let lay_at = height(&game, crate_on_it);
    let barred = is_met_from_above(&game, table);
    let touched = [table, crate_on_it].map(|one| keeps(&game, one, "on"));

    rests(&mut game, table);
    goes_on(&mut game, 1);

    let let_go = [table, crate_on_it].map(|one| keeps(&game, one, "on"));
    let bars_at_rest = is_met_from_above(&game, table);

    goes_on(&mut game, 60);

    let fell_to = height(&game, crate_on_it);

    wakes(&mut game, table);
    goes_on(&mut game, 2);

    assert!((lay_at - 3.6).abs() < 0.02, "{lay_at}");
    assert!(barred);
    assert_eq!(touched, [Said::Count(1), Said::Count(1)]);
    assert_eq!(let_go, [Said::Count(1), Said::Count(0)]);
    assert!(!bars_at_rest);
    assert!((fell_to - 0.5).abs() < 0.02, "{fell_to}");
    assert!(is_met_from_above(&game, table));
    assert_eq!(keeps(&game, table, "on"), Said::Count(0));
}

#[test]
fn what_wakes_where_it_lay_is_told_of_no_touch_twice() {
    let mut game = begun(A_YARD);

    let crate_on_it = named(&game, "crate");
    let table = named(&game, "table");

    goes_on(&mut game, 60);
    rests(&mut game, crate_on_it);
    goes_on(&mut game, 30);

    let let_go = [table, crate_on_it].map(|one| keeps(&game, one, "on"));

    wakes(&mut game, crate_on_it);
    goes_on(&mut game, 30);

    assert_eq!(let_go, [Said::Count(0), Said::Count(1)]);
    assert_eq!(
        [table, crate_on_it].map(|one| keeps(&game, one, "on")),
        [Said::Count(1), Said::Count(1)]
    );
}

#[test]
fn a_falling_body_stops_where_it_rests_and_goes_on_as_fast_and_one_asleep_sleeps_on() {
    let mut game = begun(A_YARD);

    let thing = named(&game, "crate");
    let is_asleep = |game: &Game| {
        game.world
            .resource::<Physics>()
            .is_asleep(game.world.get::<Embodied>(thing).expect("a body"))
    };

    game.world.get_mut::<Place>(thing).expect("a place").at = [10.0, 30.0, 0.0];
    goes_on(&mut game, 30);

    let fell = *game.world.get::<Moving>(thing).expect("it moves");

    rests(&mut game, thing);
    goes_on(&mut game, 1);

    let rested_at = game.world.get::<Place>(thing).expect("a place").at;

    goes_on(&mut game, 60);

    let still_at = game.world.get::<Place>(thing).expect("a place").at;
    let is_held = game.world.get::<Embodied>(thing).is_some();

    wakes(&mut game, thing);
    goes_on(&mut game, 1);

    let goes = *game.world.get::<Moving>(thing).expect("it moves");

    goes_on(&mut game, 600);

    let slept = is_asleep(&game);
    let lay_at = game.world.get::<Place>(thing).expect("a place").at;

    rests(&mut game, thing);
    goes_on(&mut game, 5);
    wakes(&mut game, thing);
    goes_on(&mut game, 3);

    assert!(fell.velocity.y < -3.0);
    assert_eq!(still_at, rested_at);
    assert!(!is_held);
    assert!(
        (goes.velocity.y - fell.velocity.y).abs() < 0.5,
        "{fell:?} {goes:?}"
    );
    assert!(slept);
    assert!(is_asleep(&game));
    assert_eq!(game.world.get::<Place>(thing).expect("a place").at, lay_at);
}

#[test]
fn no_hook_of_what_rests_runs_and_its_waits_stand_still() {
    let mut game = begun(
        r#"
laurus = "scene"
version = 1

[entities.shed]
place = {}

[entities.clock]
parent = "shed"
place = {}
script.file = "counts.rhai"
"#,
    );

    let shed = named(&game, "shed");
    let clock = named(&game, "clock");

    goes_on(&mut game, 30);
    rests(&mut game, shed);
    goes_on(&mut game, 1);

    let before = ["steps", "frames"].map(|of| keeps(&game, clock, of));

    goes_on(&mut game, 200);

    let meanwhile = ["steps", "frames"].map(|of| keeps(&game, clock, of));
    let not_told = keeps(&game, clock, "told_at");

    wakes(&mut game, shed);
    goes_on(&mut game, 60);

    let Said::Count(told_at) = keeps(&game, clock, "told_at") else {
        panic!("it was told once it had waited");
    };

    assert_eq!(meanwhile, before);
    assert_eq!(not_told, Said::Nothing);
    assert!((58..=62).contains(&told_at), "{told_at}");
}

#[test]
fn one_script_rests_moves_and_wakes_another_thing_and_none_wakes_itself() {
    let mut game = begun(
        r#"
laurus = "scene"
version = 1

[entities.waker]
place = {}
script.file = "wakes.rhai"

[entities.sleeper]
place = {}
script.file = "counts.rhai"

[entities.tired]
place = {}
script.file = "itself.rhai"
"#,
    );

    let sleeper = named(&game, "sleeper");
    let tired = named(&game, "tired");

    goes_on(&mut game, 25);

    let rested = is_out_of_play(&game.world, sleeper);
    let steps = keeps(&game, sleeper, "steps");

    goes_on(&mut game, 20);

    assert!(rested);
    assert_eq!(steps, Said::Count(5));
    assert!(!is_out_of_play(&game.world, sleeper));
    assert!(is_in_sight(&game.world, sleeper));
    assert_eq!(
        game.world.get::<Standing>(sleeper).expect("it stands").at,
        DVec3::new(7.0, 0.0, 0.0)
    );
    assert_eq!(keeps(&game, sleeper, "steps"), Said::Count(20));
    assert!(is_out_of_play(&game.world, tired));
}

#[test]
fn what_eases_stands_still_at_rest_and_goes_on_from_there() {
    let mut game = begun(
        r#"
laurus = "scene"
version = 1

[entities.lamp]
place = {}
lamp.lumens = 0.0
script.file = "eases.rhai"
"#,
    );

    game.world
        .resource_mut::<Scripts>()
        .read(
            "eases.rhai",
            r#"fn begins() { me.ease("lamp.lumens", 600.0, 1.0, "linear"); }"#,
        )
        .expect("a script");

    let lamp = named(&game, "lamp");
    let lumens = |game: &Game| game.world.get::<Lamp>(lamp).expect("a lamp").lumens;

    goes_on(&mut game, 30);
    rests(&mut game, lamp);
    goes_on(&mut game, 1);

    let before = lumens(&game);

    goes_on(&mut game, 120);

    let meanwhile = lumens(&game);

    wakes(&mut game, lamp);
    goes_on(&mut game, 10);

    let after = lumens(&game);

    goes_on(&mut game, 60);

    assert!(before > 200.0 && before < 400.0, "{before}");
    assert_eq!(meanwhile, before);
    assert!((after - before - 100.0).abs() < 11.0, "{before} {after}");
    assert_eq!(lumens(&game), 600.0);
}

const A_DOOR: &str = r#"
laurus = "scene"
version = 1

[entities.frame]
place = {}
body.moves = "led"
solid.size = [0.1, 0.1, 0.1]

[entities.jamb]
parent = "frame"
place.at = [4.0, 1.1, 0.0]
hinge = { least = 0.0, most = 90.0 }

[entities.door]
parent = "jamb"
place = { at = [0.0, 0.0, 0.5], bearing = 90.0 }
solid.size = [1.0, 2.0, 0.05]
body.kilograms = 30.0
"#;

#[test]
fn a_door_at_rest_is_held_by_nothing_and_hangs_on_its_hinge_again_once_it_wakes() {
    let mut game = begun(A_DOOR);

    let door = named(&game, "door");
    let frame = named(&game, "frame");

    let hangs = |game: &Game| tied_to(&game.world, frame, |_| true).contains(&door);

    goes_on(&mut game, 30);

    let held = hangs(&game);
    let hung_at = height(&game, door);

    rests(&mut game, door);
    goes_on(&mut game, 30);

    let at_rest = hangs(&game);

    wakes(&mut game, door);
    goes_on(&mut game, 60);

    assert_eq!((held, at_rest, hangs(&game)), (true, false, true));
    assert!((height(&game, door) - hung_at).abs() < 0.01);
}

const SOMEONE: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [100.0, 1.0, 100.0]

[entities.someone]
place = {}
walker = {}
person.is_played = true

[entities.eyes]
parent = "someone"
place.at = [0.0, 1.6, 0.0]
view = {}
"#;

#[test]
fn a_person_put_to_rest_takes_no_wishes_and_is_still_looked_from_until_they_wake() {
    let mut game = begun(SOMEONE);

    let someone = named(&game, "someone");
    let eyes = named(&game, "eyes");
    let walks = |game: &mut Game, steps: usize| {
        for _ in 0..steps {
            if let Some(mut walking) = game.world.get_mut::<Walking>(someone) {
                walking.wanted = Vec3::X;
            }

            game.advance(STEP);
        }
    };

    walks(&mut game, 30);
    rests(&mut game, someone);
    goes_on(&mut game, 1);

    let rested_at = game.world.get::<Place>(someone).expect("a place").at;

    walks(&mut game, 30);

    let still_at = game.world.get::<Place>(someone).expect("a place").at;
    let watched = game.world.resource::<Seat>().watches;
    let looked_from = crate::regions::from_where_one_looks(&game.world);

    wakes(&mut game, someone);
    goes_on(&mut game, 30);

    assert_eq!(still_at, rested_at);
    assert_eq!(watched, Some(eyes));
    assert_eq!(looked_from, Some(DVec3::from(rested_at) + DVec3::Y * 1.6));
    assert!(game.world.get::<Walker>(someone).is_some());
    assert!(game.world.get::<Embodied>(someone).is_some());
    assert!(height(&game, someone).abs() < 0.05);
}

#[test]
fn a_still_scene_shows_nothing_of_what_rests_and_moves_it_as_it_is_dragged() {
    let mut game = begun(A_DOOR);

    let jamb = named(&game, "jamb");
    let door = named(&game, "door");

    rests(&mut game, jamb);
    game.stand();
    game.world.get_mut::<Place>(jamb).expect("a place").at = [9.0, 1.1, 0.0];
    game.stand();

    let stands = game.world.get::<Standing>(door).expect("it stands").at;

    assert!(!is_in_sight(&game.world, door));
    assert_eq!(stands.x, 9.0);
}

#[test]
fn time_that_passes_in_long_frames_leaves_the_waits_of_what_rests_as_they_were() {
    let mut game = begun(
        r#"
laurus = "scene"
version = 1

[entities.clock]
place = {}
resting = {}
script.file = "counts.rhai"
"#,
    );

    let clock = named(&game, "clock");

    for _ in 0..20 {
        game.advance(Duration::from_millis(100));
    }

    let has_begun = script_keeps_the(&game.world, clock, "steps");

    wakes(&mut game, clock);

    for _ in 0..20 {
        game.advance(Duration::from_millis(100));
    }

    assert_eq!(has_begun, None);
    assert!(matches!(keeps(&game, clock, "told_at"), Said::Count(_)));
}
