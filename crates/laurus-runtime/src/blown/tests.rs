use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
    sync::Arc,
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, query::With};
use glam::DVec3;
use laurus_physics::{Blown, Moving, winds_push};
use laurus_scene::{Clock, Id, Known, Place, Scene, Unfolded, Whole, Wind};

use super::wind_blows_on_bodies;
use crate::{
    course::Kept,
    game::Game,
    prefabs::PrefabFiles,
    regions::with_the_regions,
    roots::Roots,
    saves::{Saved, taken},
    shelter::{Sheltered, shelter_is_looked_for},
    stage::begun_or_come_back,
};

const SLOWEST: Duration = Duration::from_nanos(1_000_000_000 / 30 + 1);
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const FAST: Duration = Duration::from_nanos(1_000_000_000 / 144);
const RATES: [Duration; 3] = [SLOWEST, A_SIXTIETH, FAST];

const BLOWN: [&str; 4] = ["sign", "door", "barrel", "barrel-behind"];
const A_BARREL_SEEN_FROM_THE_SIDE: &str = r#"
laurus = "scene"
version = 1

[flat]

[wind]
toward = 90.0
speed = 10.0

[entities.ground]
place.at = [0.0, -0.5, 0.0]
solid.size = [200.0, 1.0, 1.0]

[entities.barrel]
place.at = [0.0, 0.3, 0.0]
shape = { form = "disc", wide = 0.6, high = 0.6 }
solid.shape = "hull"
body = { kilograms = 9.0, blown = 1.0 }

[entities.arm]
place.at = [-8.0, 4.0, 0.0]
hinge = {}

[entities.sign]
parent = "arm"
place.at = [0.0, -0.4, 0.0]
shape = { wide = 0.1, high = 0.7 }
solid.shape = "hull"
body = { kilograms = 3.0, spin_drag = 0.4, blown = 1.0 }
"#;
const A_LEAF_SEEN_FROM_ABOVE: &str = r#"
laurus = "scene"
version = 1

[flat]
falls = false

[wind]
toward = 90.0
speed = 10.0

[entities.leaf]
shape = { wide = 0.6, high = 0.6 }
solid.shape = "hull"
body = { kilograms = 0.5, drag = 0.5, blown = 1.0 }

[entities.stone]
place.at = [5.0, 6.0, 0.0]
shape = { wide = 0.6, high = 0.6 }
solid.shape = "hull"
body = { kilograms = 0.5, drag = 0.5 }

[entities.wall]
place.at = [-3.0, -6.0, 0.0]
solid.size = [0.3, 5.0, 1.0]

[entities.leaf-behind]
place.at = [-1.5, -6.0, 0.0]
shape = { wide = 0.6, high = 0.6 }
solid.shape = "hull"
body = { kilograms = 0.5, drag = 0.5, blown = 1.0 }
"#;

fn sample() -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../scenes/gale.toml");

    fs::read_to_string(path).expect("a sample")
}

fn begun(text: &str) -> (Game, Scene) {
    let mut game = Game::default();

    let scene = Scene::read(text, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    (game, scene)
}

fn entity(game: &Game, name: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("it is known")
}

fn place(game: &Game, name: &str) -> Place {
    game.world
        .get::<Place>(entity(game, name))
        .expect("it is placed")
        .clone()
}

fn at(game: &Game, name: &str) -> DVec3 {
    DVec3::from(place(game, name).at)
}

fn plays_until(game: &mut Game, frame: Duration, steps: u64) {
    while game.world.resource::<Clock>().steps < steps {
        game.advance(frame);
    }
}

fn blows(game: &mut Game, wind: Wind) {
    let mut winds = game.world.query_filtered::<&mut Wind, With<Whole>>();

    *winds.single_mut(&mut game.world).expect("a wind") = wind;
}

fn is_put(game: &mut Game, name: &str, at: [f64; 3]) {
    let entity = entity(game, name);

    game.world.get_mut::<Place>(entity).expect("a place").at = at;

    if let Some(mut moving) = game.world.get_mut::<Moving>(entity) {
        *moving = Moving::default();
    }
}

fn bearings_of(game: &mut Game, name: &str, steps: u64) -> Vec<f32> {
    let begins = game.world.resource::<Clock>().steps;

    (begins..begins + steps)
        .map(|step| {
            plays_until(game, A_SIXTIETH, step + 1);
            place(game, name).bearing
        })
        .collect()
}

fn least_and_most(all: &[f32]) -> [f32; 2] {
    [
        all.iter().copied().fold(f32::INFINITY, f32::min),
        all.iter().copied().fold(f32::NEG_INFINITY, f32::max),
    ]
}

#[test]
fn a_sign_swings_a_door_is_thrown_open_and_a_barrel_rolls_until_a_wall_shelters_it() {
    let (mut game, _) = begun(&sample());

    let signs = bearings_of(&mut game, "sign", 120);
    let [signs_least, signs_most] = least_and_most(&signs);
    let rolled = at(&game, "barrel");
    let stayed = at(&game, "barrel-behind");
    let doors = bearings_of(&mut game, "door", 240);
    let [doors_least, _] = least_and_most(&doors);
    let swings_on = least_and_most(&bearings_of(&mut game, "door", 60));

    assert!(signs_least < -35.0 && signs_most > -2.0, "{signs:?}");
    assert!(doors_least < -45.0, "{doors:?}");
    assert!(swings_on[1] - swings_on[0] > 2.0, "{swings_on:?}");
    assert!(rolled.x > 0.5, "{rolled}");
    assert!((stayed.x - 3.0).abs() < 0.02, "{stayed}");
}

#[test]
fn what_the_wind_blows_goes_alike_to_the_bit_at_every_frame_rate() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let (mut game, _) = begun(&sample());

        plays_until(&mut game, frame, 300);
        BLOWN.map(|name| place(&game, name))
    });

    assert_eq!(slowest, sixtieth);
    assert_eq!(sixtieth, fast);
}

#[test]
fn a_body_that_does_not_say_it_is_blown_goes_as_it_would_were_there_no_wind() {
    let unsaid = sample().replace(", blown = 1.0", "");
    let without = unsaid.replace("[wind]\ntoward = 90.0\nspeed = 10.0\n", "");

    assert_ne!(unsaid, without);

    let [in_a_gale, in_a_calm] = [&unsaid, &without].map(|text| {
        let (mut game, _) = begun(text);

        plays_until(&mut game, A_SIXTIETH, 200);

        let asked = game.world.query::<&Blown>().iter(&game.world).count()
            + game.world.query::<&Sheltered>().iter(&game.world).count();

        (asked, BLOWN.map(|name| place(&game, name)))
    });

    assert_eq!(in_a_gale, in_a_calm);
    assert_eq!(in_a_gale.0, 0);
}

#[test]
fn what_lay_behind_a_wall_is_blown_away_once_the_wall_is_gone_and_lies_still_as_the_wind_drops() {
    let (mut game, _) = begun(&sample());

    plays_until(&mut game, A_SIXTIETH, 240);

    let lay = at(&game, "barrel-behind");

    is_put(&mut game, "wall", [2.2, 1.2, 40.0]);
    is_put(&mut game, "barrel", [2.0, 0.3, -20.0]);
    plays_until(&mut game, A_SIXTIETH, 420);

    let rolled = at(&game, "barrel-behind");

    blows(
        &mut game,
        Wind {
            speed: 0.0,
            ..Wind::default()
        },
    );
    is_put(&mut game, "barrel-behind", lay.to_array());
    plays_until(&mut game, A_SIXTIETH, 1500);

    let before = at(&game, "barrel-behind");

    plays_until(&mut game, A_SIXTIETH, 1560);

    assert!(rolled.x > lay.x + 1.0, "{lay} {rolled}");
    assert_eq!(at(&game, "barrel-behind"), before);
}

#[test]
fn in_a_flat_scene_seen_from_the_side_the_wind_blows_along_it_and_moves_nothing_out_of_its_plane() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let (mut game, _) = begun(A_BARREL_SEEN_FROM_THE_SIDE);

        plays_until(&mut game, frame, 180);
        ["barrel", "sign"].map(|name| place(&game, name))
    });
    let [barrel, sign] = &fast;

    assert!(slowest == sixtieth && sixtieth == fast);
    assert!(barrel.at[0] > 3.0, "{barrel:?}");
    assert!(sign.at[0] > 0.05, "{sign:?}");
    assert_eq!([barrel.at[2], sign.at[2]], [0.0; 2]);
}

#[test]
fn seen_from_above_the_wind_blows_over_the_plane_by_its_bearing_and_a_wall_shelters() {
    let ways = [
        (90.0, DVec3::X),
        (0.0, DVec3::Y),
        (225.0, -(DVec3::X + DVec3::Y)),
    ];

    for (toward, way) in ways {
        let blowing = format!("toward = {toward:?}");
        let (mut game, _) = begun(&A_LEAF_SEEN_FROM_ABOVE.replace("toward = 90.0", &blowing));

        plays_until(&mut game, A_SIXTIETH, 120);

        let went = at(&game, "leaf");
        let astray = went.reject_from(way).length();
        let stayed = at(&game, "stone");
        let [shut_in, blown] = ["leaf-behind", "leaf"].map(|name| at(&game, name).x);

        assert!(went.dot(way.normalize()) > 2.0, "{toward}: {went}");
        assert!(astray < went.length() * 0.4, "{toward}: {went}");
        assert_eq!(went.z.to_bits(), 0.0_f64.to_bits());
        assert_eq!(stayed, DVec3::new(5.0, 6.0, 0.0));

        if way == DVec3::X {
            assert!(shut_in + 1.5 < blown / 3.0, "{shut_in} {blown}");
        }
    }
}

struct Saves {
    folder: PathBuf,
    files: PrefabFiles,
    began: Arc<Unfolded>,
}

impl Saves {
    fn of(game: &Game, scene: &Scene) -> Self {
        let folder = env::temp_dir().join(format!("laurus-blown-{}", process::id()));

        fs::create_dir_all(&folder).expect("a folder");

        let files = PrefabFiles::within(Roots::of(&folder.join("gale.toml"), None, &folder));
        let began = files
            .clone()
            .to_play(scene, game.registry())
            .expect("a scene");

        Self {
            folder,
            files,
            began: Arc::new(began),
        }
    }

    fn made_of(&self, game: &mut Game) -> String {
        let path = self.folder.join("save.toml");

        with_the_regions(&mut game.world, |regions, world| {
            taken(world, regions, "gale.toml", &self.began, &Kept::default())
        })
        .written_to(&path)
        .expect("it is saved");

        fs::read_to_string(path).expect("a save")
    }

    fn back_from(&self, text: &str) -> Game {
        let path = self.folder.join("again.toml");
        let mut game = Game::default();

        fs::write(&path, text).expect("a save");

        let saved = Saved::read(&path, game.registry(), game.world.resource()).expect("a save");

        begun_or_come_back(&mut game, &self.began, self.files.clone(), Some(saved))
            .expect("it comes back");
        game
    }
}

impl Drop for Saves {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

fn farthest_apart(one: &Game, other: &Game) -> f64 {
    BLOWN
        .map(|name| at(one, name).distance(at(other, name)))
        .into_iter()
        .fold(0.0, f64::max)
}

#[test]
fn a_save_made_after_the_wind_changed_goes_on_in_the_gusts_it_was_made_in() {
    let mut game = Game::default();

    let scene = Scene::read(&sample(), game.registry()).expect("a scene");
    let saves = Saves::of(&game, &scene);

    begun_or_come_back(&mut game, &saves.began, saves.files.clone(), None).expect("it begins");
    plays_until(&mut game, A_SIXTIETH, 60);
    blows(
        &mut game,
        Wind {
            toward: 80.0,
            speed: 8.0,
        },
    );
    plays_until(&mut game, A_SIXTIETH, 100);

    let save = saves.made_of(&mut game);
    let older: String = save
        .lines()
        .filter(|line| !line.starts_with("has_blown"))
        .flat_map(|line| [line, "\n"])
        .collect();
    let mut back = saves.back_from(&save);
    let mut back_from_an_older = saves.back_from(&older);

    assert_ne!(save, older);

    for game in [&mut game, &mut back, &mut back_from_an_older] {
        plays_until(game, A_SIXTIETH, 160);
    }

    let [goes_on, astray] = [&back, &back_from_an_older].map(|other| farthest_apart(&game, other));

    assert!(goes_on < 0.01, "{goes_on}");
    assert!(astray > goes_on * 2.0, "{astray} {goes_on}");
}

fn a_field_of(bodies: usize, body: &str) -> String {
    let mut field = String::from(
        "laurus = \"scene\"\nversion = 1\n\n[wind]\ntoward = 90.0\nspeed = 8.0\n\n[entities.floor]\nplace.at = [0.0, -0.5, 0.0]\nsolid.size = [4000.0, 1.0, 4000.0]\n",
    );

    for number in 0..bodies {
        let [x, z] = [number % 32, number / 32].map(|row| row as f64 * 3.0);

        field.push_str(&format!(
            "\n[entities.barrel-{number}]\nplace = {{ at = [{x:?}, 0.3, {z:?}], pitch = 90.0 }}\nsolid = {{ shape = \"cylinder\", size = [0.6, 0.9, 0.6] }}\nbody = {{ {body} }}\n"
        ));
    }

    field
}

fn least_milliseconds(mut goes: impl FnMut()) -> f64 {
    (0..200)
        .map(|_| {
            let began = Instant::now();

            goes();
            began.elapsed().as_secs_f64() * 1e3
        })
        .fold(f64::INFINITY, f64::min)
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_field_of_blown_bodies_costs_a_step() {
    for bodies in [100, 1000] {
        for (said, body) in [
            ("awake", "kilograms = 9.0, blown = 1.0"),
            ("asleep", "kilograms = 9000.0, blown = 1.0"),
            ("asleep and not blown", "kilograms = 9000.0"),
        ] {
            let (mut game, _) = begun(&a_field_of(bodies, body));

            plays_until(&mut game, A_SIXTIETH, 200);

            let asked = least_milliseconds(|| shelter_is_looked_for(&mut game.world));
            let pushed = least_milliseconds(|| {
                wind_blows_on_bodies(&mut game.world);
                game.world
                    .run_system_cached(winds_push)
                    .expect("it is pushed");
            });
            let step = least_milliseconds(|| game.advance(A_SIXTIETH));

            println!(
                "{bodies} {said}: {step:.3} ms a frame, {asked:.3} asking what shelters, {pushed:.3} pushing"
            );
        }
    }
}
