use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::Duration,
};

use bevy_ecs::entity::Entity;
use glam::Vec3;
use laurus_asset::{Library, Model, imported};
use laurus_core::Hold;
use laurus_physics::{Body, Crumpled, Forms, Innards, Moving, Softened, touching};
use laurus_scene::{Clock, Dress, Hidden, Id, Known, Model as Wears, Place, Resting, Scene};
use laurus_script::{Faults, Scripts};
use toml::Table;

use super::IsShownAsItLies;
use crate::{
    cloths::Draped,
    game::{Game, Taped},
    models::{
        Guise,
        filled::{NotSoft, filled},
    },
    regions::Regions,
    saves::{comes_back_in, names_what_has_none, section_of},
};

const SLOWEST: Duration = Duration::from_nanos(1_000_000_000 / 30 + 1);
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FAST: Duration = Duration::from_nanos(1_000_000_000 / 144);
const SOFT_ONES: [&str; 3] = ["jelly", "cushion", "tyre"];

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

fn scenes() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes")
}

fn model_of(file: &str) -> Model {
    let library = env::temp_dir().join(format!(
        "laurus-softs-{}-{}",
        process::id(),
        FOLDERS.fetch_add(1, Ordering::Relaxed)
    ));
    let model = imported(&scenes().join(file), &Library::in_folder(library.clone()))
        .expect("a model")
        .it;

    fs::remove_dir_all(&library).ok();

    model
}

fn innards_of(file: &str, fine: u32) -> Innards {
    filled(&mut model_of(file), fine).expect("it is filled out")
}

fn begun() -> (Game, Scene) {
    begun_as(str::to_owned)
}

fn begun_as(changed: impl Fn(&str) -> String) -> (Game, Scene) {
    let mut game = Game::default();

    for (file, fine) in [
        ("models/ball.glb", 6),
        ("models/cushion.glb", 7),
        ("models/tyre.glb", 8),
    ] {
        game.world.resource_mut::<Forms>().is_filled_with(
            Dress {
                file: file.to_owned(),
                ..Dress::default()
            },
            fine,
            Some(Arc::new(innards_of(file, fine))),
        );
    }

    for file in ["scripts/rolls.rhai", "scripts/throws-soft.rhai"] {
        let text = fs::read_to_string(scenes().join(file)).expect("a script");

        game.world
            .resource_mut::<Scripts>()
            .read(file, &text)
            .expect("a script");
    }

    let text = fs::read_to_string(scenes().join("soft.toml")).expect("a sample scene");
    let scene = Scene::read(&changed(&text), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    (game, scene)
}

fn entity(game: &Game, name: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("it is known")
}

fn softened<'a>(game: &'a Game, name: &str) -> &'a Softened {
    game.world
        .get::<Softened>(entity(game, name))
        .expect("it is soft")
}

fn lies(game: &Game, name: &str) -> Crumpled {
    softened(game, name).lies().expect("it lies")
}

fn all_lie(game: &Game) -> Vec<Crumpled> {
    SOFT_ONES.map(|name| lies(game, name)).to_vec()
}

fn at(game: &Game, name: &str) -> Vec3 {
    let place = game
        .world
        .get::<Place>(entity(game, name))
        .expect("a place");

    Vec3::from(place.at.map(|along| along as f32))
}

fn plays_until(game: &mut Game, frame: Duration, steps: u64) {
    while game.world.resource::<Clock>().steps < steps {
        game.advance(frame);
    }
}

fn no_script_failed(game: &Game) {
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

#[test]
fn what_is_soft_goes_alike_to_the_bit_at_every_frame_rate() {
    let [slowest, sixtieth, fast] = [SLOWEST, A_SIXTIETH, FAST].map(|frame| {
        let (mut game, _) = begun();

        plays_until(&mut game, frame, 240);
        no_script_failed(&game);

        (all_lie(&game), at(&game, "crate"), at(&game, "hub"))
    });

    assert!(slowest == sixtieth && sixtieth == fast);
}

#[test]
fn the_crate_lies_on_the_cushion_the_tyre_rolls_and_all_come_to_rest() {
    let (mut game, _) = begun();
    let began_at = at(&game, "hub");

    while game.world.resource::<Clock>().steps < 1200 {
        game.advance(A_SIXTIETH);

        if SOFT_ONES
            .iter()
            .all(|name| softened(&game, name).is_at_rest())
        {
            break;
        }
    }

    let on = at(&game, "crate");
    let rolled_to = at(&game, "hub");

    assert!(on.y > 0.4 && on.y < 0.62, "{on}");
    assert!(rolled_to.z > began_at.z + 2.0, "{rolled_to}");
    assert!((rolled_to.y - 0.32).abs() < 0.06, "{rolled_to}");

    for name in SOFT_ONES {
        assert!(softened(&game, name).is_at_rest(), "{name}");
    }

    game.advance(A_SIXTIETH);

    assert!(
        game.world
            .get::<IsShownAsItLies>(entity(&game, "jelly"))
            .is_some()
    );
}

#[test]
fn what_is_soft_goes_as_it_went_on_a_tape() {
    let (mut game, _) = begun();
    let (mut again, _) = begun();

    game.record();

    for frame in [SLOWEST, FAST, A_SIXTIETH].into_iter().cycle().take(240) {
        game.advance(frame);
    }

    let tape: Vec<Taped> = game.recorded();

    for taped in &tape {
        again.replay(taped);
    }

    assert_eq!(all_lie(&game), all_lie(&again));
}

#[test]
fn what_is_soft_comes_back_from_a_save_as_it_lay_and_goes_on_the_same() {
    let alone = |text: &str| {
        [
            ("body.kilograms = 12.0", "body.moves = \"led\""),
            (
                "body = { kilograms = 6.0, kept_from_turning = \"yz\" }",
                "body.moves = \"led\"",
            ),
            ("script.file = \"scripts/rolls.rhai\"\n", ""),
            ("script.file = \"scripts/throws-soft.rhai\"\n", ""),
        ]
        .into_iter()
        .fold(text.to_owned(), |text, (said, instead)| {
            assert!(text.contains(said), "{said}");

            text.replace(said, instead)
        })
    };
    let (mut game, scene) = begun_as(alone);

    plays_until(&mut game, A_SIXTIETH, 30);
    names_what_has_none(&mut game.world, &Regions::default());

    let all: Vec<Entity> = SOFT_ONES.map(|name| entity(&game, name)).to_vec();
    let section = section_of(&mut game.world, &scene, &all).to_string();
    let read: Table = section.parse().expect("toml");
    let (mut back, _) = begun_as(alone);

    for name in ["jelly", "cushion"] {
        let place = game
            .world
            .get::<Place>(entity(&game, name))
            .expect("a place")
            .clone();
        let one = entity(&back, name);

        back.world.entity_mut(one).insert(place);
    }

    comes_back_in(&mut back.world, &read);

    for step in 1..=60 {
        for game in [&mut game, &mut back] {
            let steps = game.world.resource::<Clock>().steps;

            plays_until(game, A_SIXTIETH, steps + 1);
        }

        for name in SOFT_ONES {
            let (one, other) = (lies(&game, name), lies(&back, name));

            assert_eq!(one.from, other.from, "{name} after {step} steps");
            assert_eq!(one.turned, other.turned, "{name} after {step} steps");
            assert_eq!(one.at, other.at, "{name} after {step} steps");
            assert_eq!(one, other, "{name} after {step} steps");
        }
    }
}

#[test]
fn a_save_that_knows_of_nothing_soft_or_says_what_makes_no_sense_begins_it_as_it_is_made() {
    for said in ["", "[softs]\njelly = { at = [0, 0] }", "softs = 3"] {
        let (mut game, _) = begun();
        let (mut fresh, _) = begun();
        let read: Table = said.parse().expect("toml");

        comes_back_in(&mut game.world, &read);

        for game in [&mut game, &mut fresh] {
            plays_until(game, A_SIXTIETH, 5);
        }

        assert_eq!(all_lie(&game), all_lie(&fresh), "{said}");
    }
}

#[test]
fn what_is_soft_waits_out_of_play_as_it_lay_and_goes_on_from_there() {
    let (mut game, _) = begun();
    let jelly = entity(&game, "jelly");

    plays_until(&mut game, A_SIXTIETH, 20);

    let lay = lies(&game, "jelly");

    game.world.entity_mut(jelly).insert(Resting { rests: true });
    plays_until(&mut game, A_SIXTIETH, 80);

    assert!(game.world.get::<Softened>(jelly).is_none());

    game.world.entity_mut(jelly).remove::<(Resting, Hidden)>();
    game.advance(A_SIXTIETH);
    game.advance(A_SIXTIETH);

    let now = lies(&game, "jelly");
    let farthest = lay
        .at
        .iter()
        .zip(&now.at)
        .map(|(one, other)| one.distance(*other))
        .fold(0.0, f32::max);

    assert!(farthest < 0.05, "{farthest}");
}

#[test]
fn a_script_pushes_what_is_soft_and_hears_what_it_touches() {
    let (mut game, _) = begun();

    game.world
        .resource_mut::<Scripts>()
        .read(
            "scripts/shoves.rhai",
            "let touched = 0; let done = false;
            fn begins() { set_velocity(me, vec(0, 0, 0)); }
            fn touches(other) { touched += 1; }
            fn each_step(seconds) {
                if !done && touched > 0 { done = true; push(me, vec(0, 300, 0)); }
            }",
        )
        .expect("a script");

    let jelly = entity(&game, "jelly");

    game.world.entity_mut(jelly).insert(laurus_script::Script {
        file: "scripts/shoves.rhai".to_owned(),
        ..laurus_script::Script::default()
    });

    let mut highest = 0.0_f32;

    for _ in 0..80 {
        game.advance(A_SIXTIETH);
        highest = highest.max(at(&game, "jelly").y);
    }

    let floor = entity(&game, "floor");

    no_script_failed(&game);

    assert!(highest > 0.6, "{highest}");

    plays_until(&mut game, A_SIXTIETH, 400);

    assert!(touching(&game.world, jelly).contains(&floor));
}

#[test]
fn a_body_beside_it_keeps_it_stiff_and_it_is_drawn_as_it_was_made() {
    let (mut game, _) = begun();
    let jelly = entity(&game, "jelly");

    plays_until(&mut game, A_SIXTIETH, 5);

    assert!(game.world.get::<Draped>(jelly).is_some());

    game.world.entity_mut(jelly).insert(Body::default());
    plays_until(&mut game, A_SIXTIETH, 8);
    game.advance(A_SIXTIETH);

    assert!(game.world.get::<Softened>(jelly).is_none());
    assert!(game.world.get::<Draped>(jelly).is_none());
}

#[test]
fn every_corner_of_a_drawn_model_is_held_by_the_nodes_around_it() {
    let mut model = model_of("models/tyre.glb");

    let innards = filled(&mut model, 6).expect("it is filled out");
    let corners: usize = model
        .meshes
        .iter()
        .map(|mesh| mesh.holds.len() / Hold::FIRST.packed().len())
        .sum();

    assert_eq!(corners, innards.holds().len());
    assert!(corners > 0);
    assert!(innards.holds().iter().all(|hold| {
        let whole: f32 = hold.shares.iter().sum();

        (whole - 1.0).abs() < 1e-5
            && hold
                .joints
                .iter()
                .all(|joint| usize::from(*joint) < innards.nodes())
    }));
}

#[test]
fn a_model_held_by_joints_is_not_made_soft() {
    assert_eq!(
        filled(&mut model_of("models/figure.glb"), 4).err(),
        Some(NotSoft::IsPosed)
    );
}

#[test]
fn a_model_is_brought_for_each_fineness_it_is_worn_at() {
    let (game, _) = begun();
    let worn = |name: &str| {
        let entity = game.world.entity(entity(&game, name));

        assert!(entity.contains::<Wears>());
        Guise::worn_on(entity)
    };

    assert_eq!(worn("jelly"), Guise::Soft { fine: 6 });
    assert_eq!(worn("cushion"), Guise::Soft { fine: 7 });
    assert_eq!(worn("crate"), Guise::Whole);
}

#[test]
fn what_is_thrown_at_the_jelly_is_thrown_back_and_the_jelly_quivers() {
    let (mut game, _) = begun();

    plays_until(&mut game, A_SIXTIETH, 90);

    let stood = at(&game, "jelly");

    plays_until(&mut game, A_SIXTIETH, 130);

    let moving = game
        .world
        .get::<Moving>(entity(&game, "jelly"))
        .expect("it moves");

    assert!(
        at(&game, "jelly").distance(stood) > 0.01 || moving.velocity.length() > 0.05,
        "{moving:?}"
    );
}
