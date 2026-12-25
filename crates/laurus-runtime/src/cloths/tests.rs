use std::{
    env, fs,
    path::Path,
    process,
    sync::{
        Arc,
        atomic::{AtomicUsize, Ordering},
    },
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, query::With, world::World};
use glam::{DVec3, Quat, Vec2, Vec3};
use laurus_asset::{Library, Model, Plain, imported};
use laurus_physics::{
    Barrier, Forms, Grows, Hanging as How, Pin, Solid, Sounds as Stuff, Stature, Stem, Thicket,
    Traced,
};
use laurus_scene::{Clock, Dress, Id, Known, Place, Scene, Strewn};
use laurus_script::{Faults, Scripts};
use toml::Table;

use super::{Draped, Hangs, Weaves, joints_of};
use crate::{
    cables::{Slung, SlungAs},
    game::{Game, STEP, Taped},
    models::woven::woven,
    motion::Rigs,
    regions::{LooksBeside, LooksFrom, Regions},
    saves::{comes_back_in, names_what_has_none, section_of},
    shelter::{Sheltered, shelter_is_looked_for},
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

fn over_a_line(text: &str, meets_cloths: bool) -> String {
    format!(
        r#"{text}
[entities.towel]
place = {{ at = [5.0, 1.95, -0.5], pitch = -90.0 }}
model.file = "models/flag.glb"
cloth = {{ drag = 0.0, meets_cloths = {meets_cloths} }}

[entities.clothesline]
place.at = [4.5, 2.0, 0.0]
cable = {{ to = "clothesline-end", length = 2.55, meets_solids = true, meets_cables = true }}

[entities.clothesline-end]
place.at = [7.0, 2.0, 0.0]
"#
    )
}

fn line_as_it_lies(game: &Game) -> SlungAs {
    game.world
        .get::<Slung>(entity(game, "clothesline"))
        .expect("it hangs")
        .lies()
}

#[test]
fn a_cloth_stays_on_a_line_that_meets_it_the_same_at_every_frame_rate_and_else_falls_through() {
    let highest = |game: &Game| {
        hangs(game, "towel")
            .corners()
            .map(|at| at.y)
            .fold(0.0, f64::max)
    };

    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let (mut game, _) = begun_as("cloths.toml", |text| over_a_line(text, true));

        plays_until(&mut game, frame, 300);

        assert!(highest(&game) > 1.6, "{}", highest(&game));

        (hangs(&game, "towel"), line_as_it_lies(&game))
    });
    let (mut through, _) = begun_as("cloths.toml", |text| over_a_line(text, false));

    plays_until(&mut through, A_SIXTIETH, 300);

    assert!(slowest == sixtieth && sixtieth == fast);
    assert!(highest(&through) < 0.2, "{}", highest(&through));
}

#[test]
fn a_cloth_and_the_line_it_falls_on_go_on_to_the_bit_from_a_save_made_midway() {
    let (mut game, scene) = begun_as("cloths.toml", |text| over_a_line(text, true));

    plays_until(&mut game, A_SIXTIETH, 40);
    names_what_has_none(&mut game.world, &Regions::default());

    let all = ["towel", "clothesline"].map(|name| entity(&game, name));
    let section = section_of(&mut game.world, &scene, &all).to_string();
    let read: Table = section.parse().expect("toml");
    let (mut back, _) = begun_as("cloths.toml", |text| over_a_line(text, true));

    back.world.insert_resource(*game.world.resource::<Clock>());
    comes_back_in(&mut back.world, &read);

    for _ in 0..120 {
        game.advance(STEP);
        back.advance(STEP);
    }

    assert_eq!(hangs(&game, "towel"), hangs(&back, "towel"));
    assert_eq!(line_as_it_lies(&game), line_as_it_lies(&back));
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

const A_FLAG_IN_A_GALE: &str = r#"
laurus = "scene"
version = 1

[wind]
toward = 90.0
speed = 12.0

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [100.0, 1.0, 100.0]

[entities.pole]
place.at = [0.0, 1.6, 0.0]
solid = { shape = "cylinder", size = [0.07, 3.2, 0.07] }

[entities.flag]
parent = "pole"
place.at = [0.04, 0.6, 0.0]
model.file = "models/flag.glb"
cloth = {}

[entities.hoist]
parent = "flag"
pin = { at = [0.0, -0.5, 0.0], size = [0.02, 1.1, 0.1] }
"#;

const WALL_UPWIND: &str = r#"
[entities.wall]
place.at = [-2.0, 1.8, 0.0]
solid.size = [0.2, 3.6, 12.0]
"#;

const WALL_DOWNWIND: &str = r#"
[entities.wall]
place.at = [4.0, 1.5, 0.0]
solid.size = [0.2, 3.0, 6.0]
"#;

const A_HOUSE: &str = r#"
[entities.east]
place.at = [3.0, 1.6, 0.0]
solid.size = [0.2, 3.2, 6.0]

[entities.south]
place.at = [0.0, 1.6, 3.0]
solid.size = [6.0, 3.2, 0.2]

[entities.north]
place.at = [0.0, 1.6, -3.0]
solid.size = [6.0, 3.2, 0.2]

[entities.roof]
place.at = [0.0, 3.3, 0.0]
solid.size = [6.2, 0.2, 6.2]

[entities.west-1]
place.at = [-3.0, 1.6, 1.8]
solid.size = [0.2, 3.2, 2.4]

[entities.west-2]
place.at = [-3.0, 1.6, -1.8]
solid.size = [0.2, 3.2, 2.4]

[entities.west-3]
place.at = [-3.0, 2.8, 0.0]
solid.size = [0.2, 0.8, 1.2]

[entities.door]
place.at = [-3.0, 1.2, 0.0]
solid.size = [0.05, 2.4, 1.2]
"#;

fn in_a_gale(beside: &str) -> (Game, Scene) {
    begun_as("cloths.toml", |_| format!("{A_FLAG_IN_A_GALE}{beside}"))
}

const A_WALL_ON_A_CART_WITH_NO_SOLID: &str = r#"
[entities.cart]
place.at = [-3.0, 0.0, 0.0]

[entities.wall]
parent = "cart"
place.at = [1.0, 1.8, 0.0]
model.file = "models/wall.glb"
"#;

const A_HEDGE: &str = r#"
[entities.ground]
place.at = [0.0, 0.0, 0.0]

[entities.hedge]
parent = "ground"
strewn = { model = "models/bush.glb", a_square_metre = 4.0 }
"#;

struct InAHedge;

impl Grows for InAHedge {
    fn largest(&self) -> f32 {
        1.0
    }

    fn around(&self) -> [Vec3; 2] {
        [Vec3::new(-4.0, 0.0, -30.0), Vec3::new(-3.0, 0.0, 30.0)]
    }

    fn grown_between(&self, least: Vec2, most: Vec2) -> Vec<Stem> {
        (0..240)
            .map(|number| {
                Vec3::new(
                    (number % 2) as f32 * 0.5 - 4.0,
                    0.0,
                    (number / 2) as f32 * 0.5 - 30.0,
                )
            })
            .filter(|at| {
                let at = Vec2::new(at.x, at.z);

                at.cmpge(least).all() && at.cmplt(most).all()
            })
            .map(|at| Stem {
                at,
                turned: Quat::IDENTITY,
                size: 1.0,
                model: 0,
            })
            .collect()
    }
}

fn walls_are_known(game: &mut Game) {
    let corners = [[-1.8, -6.0], [-1.8, 6.0], [1.8, 6.0], [1.8, -6.0]]
        .map(|[y, z]| Vec3::new(0.0, y, z))
        .to_vec();
    let sheet = Traced::all_of(Stuff::Stone, corners, vec![[0, 1, 2], [0, 2, 3]]);

    game.world
        .resource_mut::<Forms>()
        .keep_barrier("models/wall.glb".to_owned(), Barrier::of(sheet, Vec::new()));
}

fn hedges_are_grown(game: &mut Game) {
    let mut hedges = game.world.query_filtered::<Entity, With<Strewn>>();

    for hedge in hedges.iter(&game.world).collect::<Vec<_>>() {
        game.world.entity_mut(hedge).insert((
            Thicket(Arc::new(InAHedge)),
            Stature {
                tall: 2.5,
                wide: 1.0,
            },
        ));
    }
}

fn beside_a_wall_on_a_cart() -> Game {
    let (mut game, _) = in_a_gale(A_WALL_ON_A_CART_WITH_NO_SOLID);

    walls_are_known(&mut game);
    game
}

fn share_of_the_wind(game: &Game, name: &str) -> f64 {
    game.world
        .get::<Sheltered>(entity(game, name))
        .and_then(Sheltered::share_of_the_wind)
        .expect("it is known")
}

fn is_put(game: &mut Game, name: &str, at: [f64; 3]) {
    let entity = entity(game, name);

    game.world.get_mut::<Place>(entity).expect("a place").at = at;
}

fn blown_out_by(hangs: &How) -> f64 {
    hangs.corners().map(|at| at.x).fold(f64::MIN, f64::max)
}

#[test]
fn a_flag_behind_a_wall_hangs_down_alike_at_every_frame_rate_and_one_in_the_open_flies() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let (mut game, _) = in_a_gale(WALL_UPWIND);

        plays_until(&mut game, frame, 300);

        assert!(share_of_the_wind(&game, "flag") < 1e-6);

        hangs(&game, "flag")
    });
    let (mut open, _) = in_a_gale("");
    let (mut before_a_wall, _) = in_a_gale(WALL_DOWNWIND);

    plays_until(&mut open, A_SIXTIETH, 300);
    plays_until(&mut before_a_wall, A_SIXTIETH, 300);

    assert!(slowest == sixtieth && sixtieth == fast);
    assert_eq!(hangs(&open, "flag"), hangs(&before_a_wall, "flag"));
    assert!(blown_out_by(&hangs(&open, "flag")) > 1.2);
    assert!(blown_out_by(&fast) < 1.0, "{}", blown_out_by(&fast));
}

#[test]
fn a_flag_behind_a_model_with_no_solid_hangs_down_until_it_is_drawn_away_alike_at_every_frame_rate()
{
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let mut game = beside_a_wall_on_a_cart();
        let mut told = Vec::new();

        for (until, cart_at) in [
            (240, [-3.0, 0.0, 30.0]),
            (300, [-3.0, 0.0, 30.0]),
            (420, [-3.0, 0.0, 0.0]),
            (540, [-3.0, 0.0, 0.0]),
        ] {
            plays_until(&mut game, frame, until);
            told.push((share_of_the_wind(&game, "flag"), hangs(&game, "flag")));
            is_put(&mut game, "cart", cart_at);
        }

        told
    });

    let shares: Vec<f64> = fast.iter().map(|(share, _)| *share).collect();

    assert!(slowest == sixtieth && sixtieth == fast);
    assert!(shares[0] < 1e-6 && shares[3] < 1e-6, "{shares:?}");
    assert!(shares[2] > 0.99, "{shares:?}");
    assert!(blown_out_by(&fast[0].1) < 1.0);
    assert!(blown_out_by(&fast[2].1) > 1.2);
}

#[test]
fn a_model_that_is_given_a_solid_or_taken_away_shelters_as_that_says() {
    let share_once = |happens: &dyn Fn(&mut Game)| {
        let mut game = beside_a_wall_on_a_cart();

        plays_until(&mut game, A_SIXTIETH, 60);
        happens(&mut game);
        plays_until(&mut game, A_SIXTIETH, 180);

        share_of_the_wind(&game, "flag")
    };

    let left_alone = share_once(&|_| {});
    let let_through = share_once(&|game| {
        let wall = entity(game, "wall");

        game.world.entity_mut(wall).insert(Solid {
            size: [0.1, 0.1, 0.1],
            lets_through: true,
            ..Solid::default()
        });
    });
    let taken_away = share_once(&|game| {
        let cart = entity(game, "cart");

        game.world.despawn(cart);
    });

    assert!(left_alone < 1e-6, "{left_alone}");
    assert!(let_through > 0.99, "{let_through}");
    assert!(taken_away > 0.99, "{taken_away}");
}

#[test]
fn a_flag_behind_a_hedge_is_blown_less_alike_at_every_frame_rate() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let (mut game, _) = in_a_gale(A_HEDGE);

        hedges_are_grown(&mut game);

        [60, 200].map(|until| {
            plays_until(&mut game, frame, until);
            (share_of_the_wind(&game, "flag"), hangs(&game, "flag"))
        })
    });

    assert!(slowest == sixtieth && sixtieth == fast);
    assert!((0.2..0.8).contains(&fast[1].0), "{}", fast[1].0);
}

#[test]
fn a_flag_hung_where_no_wind_blows_hangs_down_and_does_not_stand_out_as_a_board() {
    let calm = A_FLAG_IN_A_GALE.replace("speed = 12.0", "speed = 0.0");
    let (mut game, _) = begun_as("cloths.toml", |_| calm.clone());

    plays_until(&mut game, A_SIXTIETH, 120);

    let hangs = hangs(&game, "flag");

    assert!(blown_out_by(&hangs) < 1.0, "{}", blown_out_by(&hangs));
    assert!(game.world.get::<Sheltered>(entity(&game, "flag")).is_none());
}

#[test]
fn a_flag_in_a_house_is_blown_only_while_its_door_is_open_and_alike_at_every_frame_rate() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let (mut game, _) = in_a_gale(A_HOUSE);
        let mut shares = Vec::new();
        let mut hung = Vec::new();

        for (until, door_at) in [
            (120, [-3.0, 1.2, 1.3]),
            (122, [-3.0, 1.2, 1.3]),
            (240, [-3.0, 1.2, 0.0]),
            (420, [-3.0, 1.2, 0.0]),
        ] {
            plays_until(&mut game, frame, until);
            shares.push(share_of_the_wind(&game, "flag"));
            hung.push(hangs(&game, "flag"));
            is_put(&mut game, "door", door_at);
        }

        (shares, hung)
    });
    let shares = &fast.0;

    assert!(slowest == sixtieth && sixtieth == fast);
    assert!(shares[0] < 1e-6 && shares[3] < 1e-6, "{shares:?}");
    assert!(shares[1] > 0.0 && shares[1] < 0.05, "{shares:?}");
    assert!((0.2..0.8).contains(&shares[2]), "{shares:?}");
}

#[test]
fn a_sheet_nothing_holds_is_sheltered_where_it_drifts_to_alike_at_every_frame_rate() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let loose = format!("{A_FLAG_IN_A_GALE}{WALL_UPWIND}")
            .replace("pin = {", "bone = {")
            .replace("at = [0.0, -0.5, 0.0], size = [0.02, 1.1, 0.1]", "")
            .replace("[0.0, 1.6, 0.0]", "[-1.0, 5.6, 0.0]");
        let (mut game, _) = begun_as("cloths.toml", |_| loose.clone());

        let drifts: Vec<(f64, How)> = [20, 40, 60, 90, 120]
            .into_iter()
            .map(|steps| {
                plays_until(&mut game, frame, steps);
                (share_of_the_wind(&game, "flag"), hangs(&game, "flag"))
            })
            .collect();

        drifts
    });

    let shares: Vec<f64> = fast.iter().map(|(share, _)| *share).collect();

    assert!(slowest == sixtieth && sixtieth == fast);
    assert!(shares.iter().any(|share| *share > 0.99), "{shares:?}");
    assert!(shares.iter().any(|share| *share < 0.9), "{shares:?}");
}

#[test]
fn a_cape_is_sheltered_as_who_wears_it_runs_past_a_wall_alike_at_every_frame_rate() {
    let wall = "\n[entities.wall]\nplace.at = [0.0, 1.5, 0.0]\nsolid.size = [0.2, 3.0, 12.0]\n";
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let (mut game, _) = begun_as("cape.toml", |sample| format!("{sample}{wall}"));

        let shares: Vec<f64> = (1..16)
            .map(|part| {
                plays_until(&mut game, frame, part * 30);
                share_of_the_wind(&game, "cape")
            })
            .collect();

        no_script_failed(&game);
        shares
    });

    assert!(slowest == sixtieth && sixtieth == fast);
    assert!(fast.iter().any(|share| *share > 0.99), "{fast:?}");
    assert!(fast.iter().any(|share| *share < 0.4), "{fast:?}");
}

#[test]
fn a_flag_saved_as_the_wind_comes_to_it_goes_on_from_there_once_loaded() {
    let (mut game, scene) = in_a_gale(A_HOUSE);

    plays_until(&mut game, A_SIXTIETH, 60);
    is_put(&mut game, "door", [-3.0, 1.2, 1.3]);
    plays_until(&mut game, A_SIXTIETH, 70);

    let everyone: Vec<Entity> = game
        .world
        .query::<(Entity, &Id)>()
        .iter(&game.world)
        .map(|(entity, _)| entity)
        .collect();
    let section = section_of(&mut game.world, &scene, &everyone);
    let mut of_an_older_save = section.clone();

    of_an_older_save
        .remove("sheltered")
        .expect("it is kept in the save");

    let [mut back, mut back_from_an_older_save] = [section, of_an_older_save].map(|section| {
        let (mut back, _) = in_a_gale(A_HOUSE);

        comes_back_in(&mut back.world, &section);
        is_put(&mut back, "door", [-3.0, 1.2, 1.3]);
        back
    });
    let mut shares = Vec::new();

    for steps in 1..60 {
        plays_until(&mut game, A_SIXTIETH, 70 + steps);
        plays_until(&mut back, A_SIXTIETH, steps);
        shares.push([&game, &back].map(|game| share_of_the_wind(game, "flag")));
    }

    plays_until(&mut back_from_an_older_save, A_SIXTIETH, 2);

    let comes_to = shares[shares.len() - 1][0];

    assert!(shares[0][0] < comes_to * 0.6, "{shares:?}");
    assert!(shares.iter().all(|[was, is]| was == is), "{shares:?}");
    assert_eq!(
        share_of_the_wind(&back_from_an_older_save, "flag"),
        comes_to
    );
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Upwind {
    Nothing,
    Solids,
    ModelsWithNone,
    Hedges,
}

fn a_field_of_flags(across: usize, upwind: Upwind) -> String {
    let mut field = String::from(
        "laurus = \"scene\"\nversion = 1\n\n[wind]\ntoward = 90.0\nspeed = 8.0\n\n[entities.floor]\nplace.at = [0.0, -0.5, 0.0]\nsolid.size = [2000.0, 1.0, 2000.0]\n",
    );

    for number in 0..across * across {
        let [x, z] = [number % across, number / across].map(|row| row as f64 * 40.0);
        let wall = match upwind {
            Upwind::Nothing => String::new(),
            Upwind::Solids => format!(
                "\n[entities.wall-{number}]\nplace.at = [{}, 2.0, {z:?}]\nsolid.size = [0.3, 4.0, 6.0]\n",
                x - 2.0
            ),
            Upwind::ModelsWithNone => format!(
                "\n[entities.wall-{number}]\nplace.at = [{}, 2.0, {z:?}]\nmodel.file = \"models/wall.glb\"\n",
                x - 2.0
            ),
            Upwind::Hedges => format!(
                "\n[entities.ground-{number}]\nplace.at = [{x:?}, 0.0, {z:?}]\n\n[entities.hedge-{number}]\nparent = \"ground-{number}\"\nstrewn = {{ model = \"models/bush.glb\", a_square_metre = 4.0 }}\n"
            ),
        };

        field.push_str(&format!(
            "\n[entities.pole-{number}]\nplace.at = [{x:?}, 1.6, {z:?}]\nsolid = {{ shape = \"cylinder\", size = [0.07, 3.2, 0.07] }}\n\n[entities.flag-{number}]\nparent = \"pole-{number}\"\nplace.at = [0.04, 1.5, 0.0]\nmodel.file = \"models/flag.glb\"\ncloth = {{}}\n\n[entities.hoist-{number}]\nparent = \"flag-{number}\"\npin = {{ at = [0.0, -0.5, 0.0], size = [0.02, 1.1, 0.1] }}\n{wall}"
        ));
    }

    field
}

fn sorted_milliseconds(rounds: usize, mut goes: impl FnMut()) -> Vec<f64> {
    let mut milliseconds: Vec<f64> = (0..rounds)
        .map(|_| {
            let began = Instant::now();

            goes();
            began.elapsed().as_secs_f64() * 1e3
        })
        .collect();

    milliseconds.sort_by(f64::total_cmp);
    milliseconds
}

fn shelter_is_forgotten(world: &mut World) {
    let mut sheltered = world.query_filtered::<Entity, With<Sheltered>>();

    for entity in sheltered.iter(world).collect::<Vec<_>>() {
        world.entity_mut(entity).remove::<Sheltered>();
    }
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_field_of_flags_costs_a_step() {
    for upwind in [
        Upwind::Nothing,
        Upwind::Solids,
        Upwind::ModelsWithNone,
        Upwind::Hedges,
    ] {
        let (mut game, _) = begun_as("cloths.toml", |_| a_field_of_flags(10, upwind));

        if upwind == Upwind::ModelsWithNone {
            walls_are_known(&mut game);
        }

        hedges_are_grown(&mut game);
        plays_until(&mut game, A_SIXTIETH, 200);

        let steps = sorted_milliseconds(400, || game.advance(A_SIXTIETH));

        println!(
            "a hundred flags, upwind {upwind:?}: {:.3} ms a step, {:.3} at least",
            steps[steps.len() / 2],
            steps[0]
        );

        let asked_again = sorted_milliseconds(400, || shelter_is_looked_for(&mut game.world));
        let asked_anew = sorted_milliseconds(400, || {
            shelter_is_forgotten(&mut game.world);
            shelter_is_looked_for(&mut game.world);
        });

        println!(
            "looking for shelter, upwind {upwind:?}: {:.4} ms where nothing changed, {:.4} by rays",
            asked_again[asked_again.len() / 2],
            asked_anew[asked_anew.len() / 2]
        );
    }
}
