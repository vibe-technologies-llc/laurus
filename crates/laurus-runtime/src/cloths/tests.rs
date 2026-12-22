use std::{
    env, fs,
    path::Path,
    process,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_asset::{Library, Model, Plain, imported};
use laurus_physics::{Hanging as How, Pin};
use laurus_scene::{Clock, Dress, Id, Known, Place, Scene};
use laurus_script::{Faults, Scripts};
use toml::Table;

use super::{Draped, Hangs, Weaves, joints_of};
use crate::{
    game::{Game, Taped},
    models::woven::woven,
    motion::Rigs,
    regions::{LooksBeside, LooksFrom, Regions},
    saves::{comes_back_in, names_what_has_none, section_of},
};

const SLOWEST: Duration = Duration::from_nanos(1_000_000_000 / 30 + 1);
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FAST: Duration = Duration::from_nanos(1_000_000_000 / 144);
const RATES: [Duration; 3] = [SLOWEST, A_SIXTIETH, FAST];

const METRES_APART_AT_ANOTHER_FRAME_RATE: f64 = 0.12;

type Way<'a> = (&'a str, &'a dyn Fn(&str) -> String);

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

fn model_of(plain: Plain) -> Model {
    let folder = env::temp_dir().join(format!(
        "laurus-cloths-{}-{}",
        process::id(),
        FOLDERS.fetch_add(1, Ordering::Relaxed)
    ));
    let path = folder.join("plain.glb");

    fs::create_dir_all(&folder).expect("a folder");
    fs::write(&path, plain.as_glb()).expect("a model");

    let model = imported(&path, &Library::in_folder(folder.join("library")))
        .expect("a model")
        .it;

    fs::remove_dir_all(&folder).ok();

    model
}

fn begun(sample: &str) -> (Game, Scene) {
    begun_as(sample, str::to_owned)
}

fn begun_as(sample: &str, changed: impl Fn(&str) -> String) -> (Game, Scene) {
    let mut game = Game::default();
    let mut weaves = Weaves::default();

    for (file, plain) in [
        ("models/flag.glb", Plain::Flag),
        ("models/cape.glb", Plain::Cape),
    ] {
        let weave = woven(&mut model_of(plain)).expect("a cloth");

        weaves.keep(
            Dress {
                file: file.to_owned(),
                ..Dress::default()
            },
            &weave.into(),
        );
    }

    game.world.insert_resource(weaves);
    game.world
        .resource_mut::<Rigs>()
        .keep("models/figure.glb", &mut model_of(Plain::Figure).rig);
    game.world
        .resource_mut::<Scripts>()
        .read(
            "scripts/laps.rhai",
            include_str!("../../../../scenes/scripts/laps.rhai"),
        )
        .expect("a script");

    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scenes")
        .join(sample);
    let text = fs::read_to_string(path).expect("a sample scene");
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

fn hangs(game: &Game, name: &str) -> How {
    game.world
        .get::<Hangs>(entity(game, name))
        .and_then(Hangs::lies)
        .expect("it hangs")
        .0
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

fn apart(one: &How, other: &How) -> f64 {
    let far: f64 = one
        .corners()
        .zip(other.corners())
        .map(|(one, other)| one.distance(other))
        .sum();

    far / one.at.len() as f64
}

#[test]
fn a_flag_flies_the_way_the_wind_blows_the_same_at_every_frame_rate() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let (mut game, _) = begun("cloths.toml");

        plays_until(&mut game, frame, 300);

        ["flag", "sheet", "washing"].map(|name| hangs(&game, name))
    });
    let (sum, corners) = fast[0]
        .corners()
        .fold((DVec3::ZERO, 0.0), |(sum, corners), at| {
            (sum + at, corners + 1.0)
        });

    let middle = sum / corners;

    assert!(slowest == sixtieth && sixtieth == fast);
    assert!(middle.x > -1.6 + 0.4, "{middle}");
    assert!(middle.y > 1.6, "{middle}");
}

#[test]
fn a_sheet_thrown_over_a_crate_lies_on_it() {
    let (mut game, _) = begun("cloths.toml");

    plays_until(&mut game, A_SIXTIETH, 480);

    let lies = hangs(&game, "sheet");
    let on_top = lies.corners().filter(|at| at.y > 1.0).count();

    assert!(on_top > 100, "{on_top}");
    assert!(lies.corners().all(|at| (0.0..1.2).contains(&at.y)));
}

fn deepest_in_the_runner(game: &Game) -> f64 {
    let cape = entity(game, "cape");
    let hanging = game.world.get::<Hangs>(cape).expect("it hangs");
    let hanging = hanging.0.as_ref().expect("it hangs");
    let limbs = &hanging.shown_with.as_ref().expect("it is shown").limbs;
    let draped = game.world.get::<Draped>(cape).expect("it is shown");
    let share = game.world.resource::<Clock>().share_of_a_step;
    let holders = &hanging.shown_with.as_ref().expect("it is shown").holders;

    let shown = hanging.hung.shown(share, holders, limbs, draped.at);

    shown
        .iter()
        .zip(hanging.hung.weave().at_rest())
        .filter(|(_, rests)| rests.y < 1.44)
        .flat_map(|(at, _)| {
            limbs
                .iter()
                .map(|limb| limb.depth_of(draped.at + at.as_dvec3()))
        })
        .fold(f64::NEG_INFINITY, f64::max)
}

#[test]
fn a_cape_follows_who_runs_and_never_passes_through_them() {
    for frame in RATES {
        let (mut game, _) = begun("cape.toml");
        let mut deepest = f64::NEG_INFINITY;

        plays_until(&mut game, frame, 2);

        while game.world.resource::<Clock>().steps < 360 {
            game.advance(frame);
            deepest = deepest.max(deepest_in_the_runner(&game));
        }

        let runner = entity(&game, "runner");
        let at = DVec3::from(game.world.get::<Place>(runner).expect("a place").at);
        let cape = hangs(&game, "cape");

        let farthest = cape
            .corners()
            .map(|corner| corner.distance(at))
            .fold(0.0, f64::max);

        no_script_failed(&game);

        assert!(!joints_of(&game.world, Some(runner)).is_empty());
        assert!(at.distance(DVec3::X * 8.0) > 1.0, "{at}");
        assert!(farthest < 2.5, "{farthest}");
        assert!(deepest < 0.02, "{frame:?}: {deepest}");
    }
}

#[test]
fn a_cape_hangs_alike_at_every_frame_rate() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let (mut game, _) = begun("cape.toml");

        plays_until(&mut game, frame, 180);
        hangs(&game, "cape")
    });

    for (frame, other) in [(SLOWEST, &slowest), (A_SIXTIETH, &sixtieth)] {
        assert!(
            apart(other, &fast) < METRES_APART_AT_ANOTHER_FRAME_RATE,
            "{frame:?}: {}",
            apart(other, &fast)
        );
    }
}

#[test]
fn a_tape_played_back_hangs_every_cloth_to_the_bit_as_it_was() {
    let (mut game, _) = begun("cape.toml");
    let (mut again, _) = begun("cape.toml");

    game.record();
    plays_until(&mut game, FAST, 120);

    let tape: Vec<Taped> = game.recorded();

    for taped in &tape {
        again.replay(taped);
    }

    assert_eq!(hangs(&game, "cape"), hangs(&again, "cape"));
}

#[test]
fn a_cloth_comes_back_from_a_save_as_it_hung() {
    let (mut game, scene) = begun("cloths.toml");

    plays_until(&mut game, A_SIXTIETH, 200);
    names_what_has_none(&mut game.world, &Regions::default());

    let all: Vec<Entity> = ["flag", "sheet", "washing"]
        .map(|name| entity(&game, name))
        .to_vec();
    let section = section_of(&mut game.world, &scene, &all).to_string();
    let read: Table = section.parse().expect("toml");
    let (mut back, _) = begun("cloths.toml");

    comes_back_in(&mut back.world, &read);
    back.advance(Duration::ZERO);

    for name in ["flag", "sheet", "washing"] {
        assert_eq!(hangs(&game, name), hangs(&back, name));
    }
}

#[test]
fn a_flag_whose_pin_is_let_go_falls_from_where_it_flew() {
    let (mut game, _) = begun("cloths.toml");

    plays_until(&mut game, A_SIXTIETH, 200);

    let flew = hangs(&game, "flag");
    let hoist = entity(&game, "hoist");

    game.world.entity_mut(hoist).remove::<Pin>();
    game.advance(A_SIXTIETH);

    let after = hangs(&game, "flag");

    assert!(apart(&flew, &after) < 0.1, "{}", apart(&flew, &after));

    plays_until(&mut game, A_SIXTIETH, 600);

    assert!(hangs(&game, "flag").corners().all(|at| at.y < 0.5));
}

#[test]
fn a_cloth_no_eye_is_near_waits_and_is_carried_along_with_what_holds_it() {
    let (mut game, _) = begun("cloths.toml");
    let pole = entity(&game, "pole");

    plays_until(&mut game, A_SIXTIETH, 100);
    game.world
        .insert_resource(LooksFrom::Here(DVec3::X * 500.0));
    game.advance(A_SIXTIETH);

    let left = hangs(&game, "flag");

    plays_until(&mut game, A_SIXTIETH, 200);

    assert_eq!(hangs(&game, "flag"), left);

    game.world
        .insert_resource(LooksBeside(vec![DVec3::X * 400.0]));
    plays_until(&mut game, A_SIXTIETH, 210);

    assert_eq!(hangs(&game, "flag"), left);

    game.world.get_mut::<Place>(pole).expect("a place").at[0] += 1.0;
    game.world
        .insert_resource(LooksBeside(vec![DVec3::X * 400.0, DVec3::ZERO]));
    game.advance(A_SIXTIETH);

    let carried = hangs(&game, "flag");

    for (corner, was) in carried.corners().zip(left.corners()) {
        assert!((corner - was - DVec3::X).length() < 0.2);
    }

    plays_until(&mut game, A_SIXTIETH, 300);

    assert_ne!(hangs(&game, "flag"), carried);
}

fn over_the_crate(game: &Game, name: &str) -> f64 {
    let hangs = hangs(game, name);
    let on_top: Vec<f64> = hangs
        .corners()
        .filter(|at| (1.25..1.75).contains(&at.x) && (-0.65..-0.15).contains(&at.z))
        .map(|at| at.y)
        .collect();

    on_top.iter().sum::<f64>() / on_top.len() as f64
}

#[test]
fn a_sheet_thrown_on_another_lies_over_it_the_same_at_every_frame_rate() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let (mut game, _) = begun("cloths.toml");

        plays_until(&mut game, frame, 240);

        let above = over_the_crate(&game, "throw") - over_the_crate(&game, "sheet");

        assert!(above > 0.009, "{above}");

        ["sheet", "throw"].map(|name| hangs(&game, name))
    });

    assert!(slowest == sixtieth && sixtieth == fast);

    let (mut through, _) = begun_as("cloths.toml", |sample| {
        sample.replace("meets_cloths = true", "meets_cloths = false")
    });

    plays_until(&mut through, A_SIXTIETH, 240);

    let above = over_the_crate(&through, "throw") - over_the_crate(&through, "sheet");

    assert!(above < 0.004, "{above}");
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_the_cloths_of_the_samples_cost_a_step() {
    let folds = |sample: &str| {
        sample
            .replace(
                "meets_itself = true,\n    meets_cloths = true",
                "meets_itself = true",
            )
            .replace("cloth = {}", "cloth.meets_itself = true")
            .replace("thick = 0.012", "thick = 0.012, meets_itself = true")
            .replace(
                "cloth.stiff = 0.0",
                "cloth = { stiff = 0.0, meets_itself = true }",
            )
            .replace(
                "cloth.weighs = 0.35",
                "cloth = { weighs = 0.35, meets_itself = true }",
            )
    };
    let meets = |sample: &str| folds(sample).replace("meets_itself", "meets_cloths");
    let meets_neither = |sample: &str| {
        sample
            .replace("meets_itself = true", "meets_itself = false")
            .replace("meets_cloths = true", "meets_cloths = false")
    };

    let ways: [Way<'_>; 3] = [
        ("meeting neither", &meets_neither),
        ("meeting itself", &folds),
        ("meeting others", &meets),
    ];

    for (sample, (how, changed)) in ["cloths.toml", "cape.toml"]
        .into_iter()
        .flat_map(|sample| ways.map(|way| (sample, way)))
    {
        let mut medians: Vec<f64> = (0..5)
            .map(|_| {
                let (mut game, _) = begun_as(sample, changed);

                plays_until(&mut game, A_SIXTIETH, 60);

                let mut frames: Vec<f64> = (0..300)
                    .map(|_| {
                        let began = Instant::now();

                        game.advance(A_SIXTIETH);
                        began.elapsed().as_secs_f64() * 1e3
                    })
                    .collect();

                frames.sort_by(f64::total_cmp);
                frames[frames.len() / 2]
            })
            .collect();

        medians.sort_by(f64::total_cmp);
        println!(
            "{sample} {how}: {:.3} ms a step, {:.3} at least",
            medians[2], medians[0]
        );
    }
}
