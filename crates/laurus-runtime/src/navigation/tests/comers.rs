use std::time::{Duration, Instant};

use glam::{DVec2, DVec3, Vec3};
use laurus_physics::{Moving, Physics};
use laurus_scene::Scene;
use laurus_script::{Faults, Scripts};

use super::{A_SIXTIETH, after_steps, at, entity, has_arrived, until};
use crate::{
    game::Game,
    navigation::{Navigates, Navigation, agents_go, comers::kept_on_the_ground},
};

const HALF_A_WALKER: f64 = 0.25;

const OPEN_GROUND: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [60.0, 1.0, 60.0]
"#;

const A_BRIDGE: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 1.8]
"#;

const WHO_WALKS_EAST: &str = r#"
[entities.guard]
place.at = [-7.0, 0.02, 0.0]
walker = {}
navigates.to = [7.0, 0.0, 0.0]
"#;

const WHO_STANDS: &str = r#"
[entities.guard]
place.at = [0.0, 0.02, 0.0]
walker = {}
navigates.to = [0.0, 0.0, 0.0]
"#;

const A_BARREL: &str = r#"
[entities.barrel]
place = { at = [9.0, 0.32, 0.0], pitch = 90.0 }
solid = { shape = "cylinder", size = [0.6, 0.9, 0.6] }
body = { kilograms = 60.0 }
"#;

const GOES_WEST: &str = r#"
fn each_step(seconds) {
    if me.place.at.x > -18.0 {
        me.place.at -= vec(2.5 * seconds, 0.0, 0.0);
    }
}
"#;

const GOES_ACROSS: &str = r#"
fn each_step(seconds) {
    if me.place.at.z < 14.0 {
        me.place.at += vec(0.0, 0.0, PACE * seconds);
    }
}
"#;

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("trundles.rhai", GOES_WEST)
        .expect("a script");

    for (name, pace) in [("strolls.rhai", "1.2"), ("drives.rhai", "4.0")] {
        game.world
            .resource_mut::<Scripts>()
            .read(name, &GOES_ACROSS.replace("PACE", pace))
            .expect("a script");
    }

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn a_led(id: &str, from: [f64; 3], size: [f64; 3], script: &str) -> String {
    format!(
        "\n[entities.{id}]\nplace.at = {from:?}\nsolid.size = {size:?}\nbody = {{ moves = \"led\" }}\nscript.file = \"{script}\"\n"
    )
}

fn flat(at: DVec3) -> DVec2 {
    DVec2::new(at.x, at.z)
}

fn is_rolled(game: &mut Game, id: &str, velocity: Vec3) {
    game.advance(A_SIXTIETH);

    let rolled = entity(game, id);

    game.world
        .get_mut::<Moving>(rolled)
        .expect("it is a body")
        .velocity = velocity;
}

fn off_a_box(at: DVec3, middle: DVec3, size: [f64; 3]) -> f64 {
    let half = DVec2::new(size[0], size[2]) / 2.0;

    ((flat(at) - flat(middle)).abs() - half)
        .max(DVec2::ZERO)
        .length()
}

fn nearest_while(game: &mut Game, seconds: usize, off: impl Fn(&Game) -> f64) -> f64 {
    let mut nearest = f64::INFINITY;

    for _ in 0..seconds * 60 {
        game.advance(A_SIXTIETH);
        nearest = nearest.min(off(game));
    }

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");

    nearest
}

fn off_the_barrel(game: &Game) -> f64 {
    off_a_box(at(game, "guard"), at(game, "barrel"), [0.6, 0.6, 0.9])
}

#[test]
fn a_barrel_that_rolls_at_a_walker_is_stepped_round_and_rolls_on_untouched() {
    let mut game = begun(&format!("{OPEN_GROUND}{WHO_WALKS_EAST}{A_BARREL}"));

    is_rolled(&mut game, "barrel", Vec3::new(-3.0, 0.0, 0.0));

    let nearest = nearest_while(&mut game, 14, off_the_barrel);
    let barrel = at(&game, "barrel");

    assert!(nearest > HALF_A_WALKER, "{nearest}");
    assert!(barrel.x < -7.0 && barrel.z.abs() < 0.1, "{barrel}");
    assert!(has_arrived(&game, "guard"), "{}", at(&game, "guard"));
}

#[test]
fn a_barrel_that_rolls_at_one_who_stands_is_let_by_and_the_place_taken_again() {
    let mut game = begun(&format!("{OPEN_GROUND}{WHO_STANDS}{A_BARREL}"));

    assert!(until(&mut game, 3, |game| has_arrived(game, "guard")));

    is_rolled(&mut game, "barrel", Vec3::new(-3.0, 0.0, 0.0));

    let nearest = nearest_while(&mut game, 12, off_the_barrel);
    let barrel = at(&game, "barrel");
    let stands = at(&game, "guard");

    assert!(nearest > HALF_A_WALKER, "{nearest}");
    assert!(barrel.x < -5.0 && barrel.z.abs() < 0.1, "{barrel}");
    assert!(stands.length() < 0.4, "{stands}");
    assert!(
        game.world
            .get::<Navigates>(entity(&game, "guard"))
            .is_some_and(|navigates| navigates.stood_at.is_none())
    );
}

#[test]
fn a_cart_and_a_car_that_are_led_across_a_way_are_kept_clear_of_from_end_to_end() {
    for (from, size, script) in [
        ([0.0, 0.6, -5.5], [1.2, 1.2, 1.6], "strolls.rhai"),
        ([1.0, 0.75, -20.0], [1.8, 1.4, 4.5], "drives.rhai"),
    ] {
        let mut game = begun(&format!(
            "{OPEN_GROUND}{WHO_WALKS_EAST}{}",
            a_led("cart", from, size, script)
        ));

        let nearest = nearest_while(&mut game, 20, |game| {
            off_a_box(at(game, "guard"), at(game, "cart"), size)
        });

        assert!(nearest > HALF_A_WALKER, "{script}: {nearest}");
        assert!(has_arrived(&game, "guard"), "{}", at(&game, "guard"));
    }
}

#[test]
fn a_pebble_and_what_goes_over_the_head_are_not_stepped_aside_of() {
    const A_PEBBLE: &str = r#"
[entities.barrel]
place.at = [9.0, 0.12, 0.05]
solid = { shape = "ball", size = [0.2, 0.2, 0.2] }
body = { kilograms = 5.0 }
"#;

    let overhead = a_led("load", [0.0, 3.0, -5.0], [2.0, 1.0, 2.0], "strolls.rhai");
    let mut game = begun(&format!(
        "{OPEN_GROUND}{WHO_WALKS_EAST}{A_PEBBLE}{overhead}"
    ));

    is_rolled(&mut game, "barrel", Vec3::new(-3.0, 0.0, 0.0));

    let mut farthest = 0.0_f64;

    for _ in 0..14 * 60 {
        game.advance(A_SIXTIETH);
        farthest = farthest.max(at(&game, "guard").z.abs());
    }

    assert!(has_arrived(&game, "guard"), "{}", at(&game, "guard"));
    assert!(farthest < 0.1, "{farthest}");
}

#[test]
fn nobody_steps_off_a_bridge_out_of_the_way_of_what_comes() {
    let cart = a_led("cart", [9.0, 0.7, -0.4], [1.2, 1.2, 1.4], "trundles.rhai");
    let mut game = begun(&format!("{A_BRIDGE}{WHO_WALKS_EAST}{cart}"));

    let mut lowest = f64::INFINITY;

    for _ in 0..14 * 60 {
        game.advance(A_SIXTIETH);
        lowest = lowest.min(at(&game, "guard").y);
    }

    assert!(lowest > -0.05, "{lowest}");
    assert!(has_arrived(&game, "guard"), "{}", at(&game, "guard"));
}

#[test]
fn a_step_aside_that_would_lead_off_the_ground_goes_along_its_edge() {
    const STEPS_ASIDE: DVec2 = DVec2::new(0.6, 1.2);

    let mut game = begun(&format!("{A_BRIDGE}{WHO_WALKS_EAST}"));

    after_steps(&mut game, 30, |_| A_SIXTIETH);

    let mesh = game
        .world
        .resource::<Navigation>()
        .meshes()
        .next()
        .expect("a mesh");
    let kept = |across: f64| {
        kept_on_the_ground(
            mesh,
            DVec3::new(0.0, 0.0, across),
            HALF_A_WALKER,
            STEPS_ASIDE,
        )
    };

    let beside_the_edge = kept(0.7);

    assert_eq!(kept(0.0), STEPS_ASIDE);
    assert!(beside_the_edge.y < 0.1, "{beside_the_edge}");
    assert!(
        (beside_the_edge.x - STEPS_ASIDE.x).abs() < 0.1,
        "{beside_the_edge}"
    );
}

#[test]
fn what_comes_is_stepped_round_alike_at_every_rate_of_frames() {
    let ends = [30, 60, 144].map(|rate| {
        let mut game = begun(&format!(
            "{OPEN_GROUND}{WHO_WALKS_EAST}{}",
            a_led("cart", [0.0, 0.6, -5.5], [1.2, 1.2, 1.6], "strolls.rhai")
        ));

        after_steps(&mut game, 6 * 60, |_| {
            Duration::from_nanos(1_000_000_000 / rate + 1)
        });

        at(&game, "guard")
    });

    assert!(ends[0].x > -2.0 && ends[0].z.abs() > 0.05, "{}", ends[0]);
    assert_eq!(ends[0], ends[1]);
    assert_eq!(ends[1], ends[2]);
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_hundred_among_twenty_things_that_move_cost() {
    let crowd: String = (0..100)
        .map(|nth| {
            let (row, side) = (nth / 10, nth % 10);

            let [x, z] = [
                f64::from(row) * 1.5 - 7.0,
                f64::from(side) * 1.5 - 7.0,
            ];

            format!(
                "\n[entities.one-{nth}]\nplace.at = [{x:?}, 0.02, {z:?}]\nwalker = {{}}\nnavigates.to = [{:?}, 0.0, {:?}]\n",
                -x, -z
            )
        })
        .collect();
    let things: String = (0..20)
        .map(|nth| {
            let x = f64::from(nth) * 2.6 - 25.0;

            a_led(
                &format!("cart-{nth}"),
                [x, 0.6, -14.0 - f64::from(nth % 4)],
                [1.2, 1.2, 3.0],
                "strolls.rhai",
            )
        })
        .collect();

    for (what, scene) in [
        ("nothing that moves", format!("{OPEN_GROUND}{crowd}")),
        ("twenty carts", format!("{OPEN_GROUND}{crowd}{things}")),
        ("twenty carts and nobody", format!("{OPEN_GROUND}{things}")),
    ] {
        let mut game = begun(&scene);

        after_steps(&mut game, 120, |_| A_SIXTIETH);

        let mut took: Vec<[Duration; 2]> = (0..300)
            .map(|_| {
                game.advance(A_SIXTIETH);

                let leads = Instant::now();

                game.world
                    .run_system_cached(agents_go)
                    .expect("they are led");

                let leads = leads.elapsed();
                let notes = Instant::now();

                game.world.resource_mut::<Physics>().notes_what_lies();

                [leads, notes.elapsed()]
            })
            .collect();

        let median = |took: &mut Vec<[Duration; 2]>, which: usize| {
            took.sort_by_key(|took| took[which]);
            took[took.len() / 2][which].as_secs_f64() * 1e6
        };

        println!(
            "a hundred among {what}: {:.0} us to lead them and {:.0} us to note what lies, a step",
            median(&mut took, 0),
            median(&mut took, 1)
        );
    }
}
