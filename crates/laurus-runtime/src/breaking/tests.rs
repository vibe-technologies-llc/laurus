mod asleep;
pub mod flat;
mod further;
mod heaps;
mod let_go;
mod loads;
mod strikes;
mod water;

use std::{
    collections::{BTreeMap, BTreeSet},
    env, fs,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
    time::{Duration, Instant},
};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, query::With};
use glam::{DVec3, Vec3};
use laurus_asset::{Library, MOST_CHIPS, Model, Plain, imported};
use laurus_physics::{
    Blow, Body, Breaks, Contour, Cuts, Forms, Moving, Shard, Solid, bulk_of, weighs,
};
use laurus_scene::{
    Clock, Dress, Id, Known, Lamp, Model as Wears, Place, Scene, Standing, Written,
};
use laurus_script::{Faults, Script, Scripts};
use toml::Table;

use super::{MOST_LOOSE_PIECES, is_struck};
use crate::{
    game::{Game, Taped},
    models::broken::{Broken, Cut, Cuttings, broken, looked_through_as_written},
    motion::stands_now,
    regions::Regions,
    saves::{changes_in, comes_back_in, names_what_has_none, section_of},
};

pub const SLOWEST: Duration = Duration::from_nanos(1_000_000_000 / 30 + 1);
pub const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
pub const FAST: Duration = Duration::from_nanos(1_000_000_000 / 144);
pub const RATES: [Duration; 3] = [SLOWEST, A_SIXTIETH, FAST];

const WALL: &str = "models/wall.glb";
const BREAKS: &str = "scripts/breaks.rhai";
const ALL_IS_BROKEN_AT: u64 = 150;
const MOST_THAT_SETTLING_GIVES_BACK: f64 = 0.002;
const SHARE_A_BALL_HOLDS_IN_ITS_SPIN: f64 = 0.4;
const ALL_LIES_AT: u64 = 420;
const WALLS_IN_A_ROW: usize = 7;
const METRES_BETWEEN_WALLS: f64 = 12.0;

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

struct Workshop {
    folder: PathBuf,
}

impl Workshop {
    fn opened() -> Self {
        let folder = env::temp_dir().join(format!(
            "laurus-breaking-{}-{}",
            process::id(),
            FOLDERS.fetch_add(1, Ordering::Relaxed)
        ));

        fs::create_dir_all(&folder).expect("a folder");

        Self { folder }
    }

    fn library(&self) -> Library {
        Library::in_folder(self.folder.join("library"))
    }

    fn model_of(&self, plain: Plain) -> Model {
        let path = self.folder.join("plain.glb");

        fs::write(&path, plain.as_glb()).expect("a model");

        imported(&path, &self.library()).expect("a model").it
    }

    fn cut(&self, plain: Plain, cuts: Cuts) -> Broken {
        broken(
            self.model_of(plain),
            (plain.name(), &self.library()),
            cuts,
            [0.5; 3],
        )
        .expect("it is cut")
    }
}

impl Drop for Workshop {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

pub fn sample(name: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../scenes")
        .join(name);

    fs::read_to_string(path).expect("a sample")
}

fn scene() -> Scene {
    Scene::read(&sample("breaking.toml"), Game::default().registry()).expect("a scene")
}

pub fn scene_of(text: &str) -> Scene {
    Scene::read(text, Game::default().registry()).expect("a scene")
}

fn asks(scene: &mut Scene, name: &str, ask: impl FnOnce(&mut Breaks)) {
    let written = scene.entities.remove(&id(name)).expect("it is there");
    let mut breaks = written.part::<Breaks>().expect("it breaks");

    ask(&mut breaks);
    scene.entities.insert(id(name), written.with(&breaks));
}

fn cuts_of(scene: &Scene) -> BTreeSet<(Dress, Cuts)> {
    scene
        .entities
        .iter()
        .filter_map(|(id, entity)| {
            let dress = entity.part::<Wears>()?.dress();
            let breaks = entity.part::<Breaks>()?;

            Some((dress, breaks.cuts(looked_through_as_written(scene, id))))
        })
        .collect()
}

fn knows_its_pieces(game: &mut Game, scene: &Scene) {
    knows_the_pieces_of(game, scene, |_| true);
}

fn knows_the_pieces_of(game: &mut Game, scene: &Scene, is_known: impl Fn(&str) -> bool) {
    let workshop = Workshop::opened();

    for (dress, cuts) in cuts_of(scene) {
        if !is_known(&dress.file) {
            continue;
        }

        let plain = if dress.file == WALL {
            Plain::Wall
        } else {
            Plain::Crate
        };
        let Broken { cut, forms, .. } = workshop.cut(plain, cuts);

        game.world
            .resource_mut::<Cuttings>()
            .keep(dress.clone(), cuts, cut);
        game.world
            .resource_mut::<Forms>()
            .keep_chips(dress, cuts, forms);
    }

    game.world
        .resource_mut::<Scripts>()
        .read(BREAKS, &sample(BREAKS))
        .expect("a script");
}

pub fn begun(scene: &Scene) -> Game {
    begun_numbered_after(0, scene)
}

pub fn begun_lifted_by(millimetres: u32, scene: &Scene) -> Game {
    let mut scene = scene.clone();

    for written in scene.entities.values_mut() {
        if written.part::<Body>().is_some() {
            let mut place = written.part::<Place>().expect("it stands somewhere");

            place.at[1] += f64::from(millimetres) / 1000.0;
            written.put(&place);
        }
    }

    begun(&scene)
}

pub fn begun_numbered_after(before: usize, scene: &Scene) -> Game {
    let mut game = Game::default();

    knows_its_pieces(&mut game, scene);

    for _ in 0..before {
        game.world.spawn_empty();
    }

    game.begin(scene).expect("it begins");
    game
}

fn id(name: &str) -> Id {
    Id::new(name).expect("an id")
}

pub fn entity(game: &Game, name: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&id(name))
        .expect("it is known")
}

pub fn plays_until(game: &mut Game, frame: Duration, steps: u64) {
    while game.world.resource::<Clock>().steps < steps {
        game.advance(frame);
    }
}

pub fn no_script_failed(game: &Game) {
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

pub fn shards_of(game: &mut Game, name: &str) -> Vec<(Entity, Shard)> {
    let whole = entity(game, name);
    let mut shards = game.world.query::<(Entity, &Shard, &ChildOf)>();

    let mut shards: Vec<(Entity, Shard)> = shards
        .iter(&game.world)
        .filter(|(.., above)| above.parent() == whole)
        .map(|(entity, shard, _)| (entity, shard.clone()))
        .collect();

    shards.sort_by_key(|(_, shard)| shard.number);
    shards
}

type Lies = (u32, u32, Place, Shard);

fn lie(game: &mut Game) -> Vec<Lies> {
    let mut all = game.world.query::<(&Shard, &Place, &Solid)>();

    let mut all: Vec<_> = all
        .iter(&game.world)
        .map(|(shard, place, _)| (shard.seed, shard.number, place.clone(), shard.clone()))
        .collect();

    all.sort_by(|(one_seed, one, at, _), (seed, other, place, _)| {
        (one_seed, one)
            .cmp(&(seed, other))
            .then_with(|| at.at[0].total_cmp(&place.at[0]))
    });
    all
}

fn is_broken(game: &Game, name: &str) -> bool {
    game.world
        .get::<Breaks>(entity(game, name))
        .expect("it breaks")
        .is_broken
}

pub fn section(game: &mut Game, scene: &Scene) -> Table {
    names_what_has_none(&mut game.world, &Regions::default());

    let everyone: Vec<Entity> = game
        .world
        .query_filtered::<Entity, With<Id>>()
        .iter(&game.world)
        .collect();

    section_of(&mut game.world, scene, &everyone)
}

pub fn back_from(section: &Table, scene: &Scene, steps: u64) -> Game {
    back_knowing(|_| true, section, scene, steps)
}

fn back_knowing(
    is_known: impl Fn(&str) -> bool,
    section: &Table,
    scene: &Scene,
    steps: u64,
) -> Game {
    let mut back = Game::default();

    let changed = changes_in(section, back.registry())
        .and_then(|changes| changes.made_to(scene.clone()))
        .expect("a scene");

    knows_the_pieces_of(&mut back, scene, is_known);
    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, section);
    back.world.resource_mut::<Clock>().steps = steps;
    back
}

fn a_row_of_walls(walls: usize) -> Scene {
    let mut scene = scene();

    let wall = scene.entities.remove(&id("wall")).expect("a wall");
    let place = wall.part::<Place>().expect("a place");

    scene.entities.retain(|id, _| id.as_str() == "floor");

    for nth in 0..walls {
        let [_, height, _] = place.at;
        let at = [0.0, height, -METRES_BETWEEN_WALLS * nth as f64];

        scene.entities.insert(
            id(&format!("wall-{nth}")),
            wall.clone().with(&Place {
                at,
                ..place.clone()
            }),
        );
        scene.entities.insert(
            id(&format!("ball-{nth}")),
            Written::default()
                .with(&Place {
                    at: [0.0, height + 0.3, at[2] + 1.0],
                    scale: 0.36,
                    ..Place::default()
                })
                .with(&Solid {
                    shape: "ball".to_owned(),
                    ..Solid::default()
                })
                .with(&Body {
                    kilograms: Some(150.0),
                    ..Body::default()
                }),
        );
    }

    scene
}

fn struck_together(walls: usize) -> Game {
    let mut game = begun(&a_row_of_walls(walls));

    for nth in 0..walls {
        let ball = entity(&game, &format!("ball-{nth}"));

        game.world.entity_mut(ball).insert(Moving {
            velocity: Vec3::NEG_Z * 15.0,
            ..Moving::default()
        });
    }

    game
}

#[test]
#[ignore = "it measures and proves nothing"]
fn what_a_row_of_walls_struck_together_costs() {
    for walls in [1, 4, 8, 16] {
        let mut slowest = [0.0_f64; 5];

        for slowest in &mut slowest {
            let mut game = struck_together(walls);

            game.advance(A_SIXTIETH);

            while game.world.resource::<Clock>().steps < 40 {
                let began = Instant::now();

                game.advance(A_SIXTIETH);
                *slowest = slowest.max(began.elapsed().as_secs_f64() * 1000.0);
            }
        }

        slowest.sort_by(f64::total_cmp);
        println!("{walls} walls: the slowest step {:.2} ms", slowest[2]);
    }
}

#[test]
fn a_wall_opens_where_it_is_struck_and_stands_around_the_hole() {
    let mut game = begun(&scene());

    plays_until(&mut game, A_SIXTIETH, 60);

    assert!(!is_broken(&game, "wall"));

    plays_until(&mut game, A_SIXTIETH, ALL_LIES_AT);

    let shards = shards_of(&mut game, "wall");
    let stands_at =
        |entity: &Entity| DVec3::from(game.world.get::<Place>(*entity).expect("a place").at);
    let (loose, standing): (Vec<_>, Vec<_>) = shards
        .iter()
        .partition(|(_, shard)| shard.loose_since.is_some());

    no_script_failed(&game);

    assert!(is_broken(&game, "wall"));
    assert!(game.world.get::<Wears>(entity(&game, "wall")).is_none());
    assert!(game.world.get::<Solid>(entity(&game, "wall")).is_none());
    assert!(loose.len() > 5 && standing.len() > 25, "{}", loose.len());
    assert!(
        standing
            .iter()
            .all(|(entity, _)| game.world.get::<Body>(*entity).is_none())
    );
    assert!(
        standing
            .iter()
            .filter(|(entity, _)| stands_at(entity).y < -0.8)
            .count()
            > 6
    );
}

#[test]
fn what_breaks_a_wall_goes_on_through_it_with_what_breaking_left_it() {
    const BALL_WEIGHS: f64 = 150.0;
    const BEHIND_THE_WALL: f64 = -2.6;

    for frame in RATES {
        let mut scene = scene();

        scene
            .entities
            .retain(|id, _| ["floor", "wall", "view"].contains(&id.as_str()));

        let mut game = begun(&scene);

        plays_until(&mut game, frame, 65);

        let mut bodies = game.world.query_filtered::<Entity, With<Body>>();

        let ball = bodies.single(&game.world).expect("one ball");
        let speed_of = |game: &Game, entity| {
            game.world
                .get::<Moving>(entity)
                .copied()
                .unwrap_or_default()
                .velocity
                .as_dvec3()
        };

        let came_at = speed_of(&game, ball);
        let came_from = stands_now(&game.world, ball).at.y;
        let brought = 0.5 * BALL_WEIGHS * came_at.length_squared();

        let mut stood_at = BTreeMap::new();

        while stands_now(&game.world, ball).at.z > BEHIND_THE_WALL {
            assert!(game.world.resource::<Clock>().steps < 130, "it goes on");

            game.advance(frame);

            let shards = shards_of(&mut game, "wall");
            let joules = |entity: Entity, kilograms: f64, from: f64| {
                let risen = stands_now(&game.world, entity).at.y - from;

                kilograms * (0.5 * speed_of(&game, entity).length_squared() + 9.81 * risen)
            };
            let of_the_ball = joules(ball, BALL_WEIGHS, came_from);

            let of_the_pieces: f64 = shards
                .iter()
                .filter_map(|(entity, shard)| {
                    let kilograms = game.world.get::<Body>(*entity)?.kilograms?;
                    let from = stood_at
                        .entry(shard.number)
                        .or_insert_with(|| stands_now(&game.world, *entity).at.y);

                    Some(joules(*entity, f64::from(kilograms), *from))
                })
                .sum();

            assert!(
                of_the_ball + of_the_pieces <= brought * 1.01,
                "{of_the_ball} and {of_the_pieces} of {brought}"
            );
        }

        let goes_on_at = speed_of(&game, ball);

        assert!(is_broken(&game, "wall"));
        assert!(goes_on_at.z < 0.05 * came_at.z, "{goes_on_at}");
        assert!(goes_on_at.length() < came_at.length(), "{goes_on_at}");
    }
}

fn walls_broken(game: &Game) -> usize {
    (0..WALLS_IN_A_ROW)
        .filter(|nth| is_broken(game, &format!("wall-{nth}")))
        .count()
}

fn balls_go_through(game: &Game) -> usize {
    (0..WALLS_IN_A_ROW)
        .filter(|nth| {
            let ball = entity(game, &format!("ball-{nth}"));
            let wall = entity(game, &format!("wall-{nth}"));

            stands_now(&game.world, ball).at.z < stands_now(&game.world, wall).at.z - 0.5
        })
        .count()
}

#[test]
fn walls_struck_together_break_a_few_a_step_and_the_same_at_every_frame_rate() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let mut game = struck_together(WALLS_IN_A_ROW);
        let mut pieces = 0;
        let mut steps_that_broke = 0;

        while game.world.resource::<Clock>().steps < 60 {
            let before = game.world.resource::<Clock>().steps;

            game.advance(frame);

            let steps = (game.world.resource::<Clock>().steps - before) as usize;
            let mut shards = game.world.query::<&Shard>();

            let now = shards.iter(&game.world).count();

            assert!(now - pieces <= steps * MOST_CHIPS, "{now} after {pieces}");

            steps_that_broke += usize::from(now > pieces);
            pieces = now;
        }

        assert!(steps_that_broke > 1);
        assert_eq!(walls_broken(&game), WALLS_IN_A_ROW);
        assert_eq!(balls_go_through(&game), WALLS_IN_A_ROW);

        lie(&mut game)
    });

    assert!(slowest == sixtieth && sixtieth == fast);
}

#[test]
fn walls_waiting_for_their_turn_to_break_break_after_a_save_as_they_would_have() {
    let scene = a_row_of_walls(WALLS_IN_A_ROW);

    let mut game = struck_together(WALLS_IN_A_ROW);

    while walls_broken(&game) == 0 {
        game.advance(A_SIXTIETH);
    }

    let steps = game.world.resource::<Clock>().steps;
    let kept = section(&mut game, &scene);
    let kept: Table = kept.to_string().parse().expect("toml");
    let before_any_waited = {
        let mut kept = kept.clone();

        kept.remove("about_to_break").expect("some wait");
        kept
    };

    assert!(walls_broken(&game) < WALLS_IN_A_ROW);

    let [back, from_an_older] = [kept, before_any_waited].map(|kept| {
        let mut back = back_from(&kept, &scene, steps);

        plays_until(&mut back, A_SIXTIETH, steps + 60);
        back
    });

    assert_eq!(walls_broken(&back), WALLS_IN_A_ROW);
    assert_eq!(balls_go_through(&back), WALLS_IN_A_ROW);
    assert!(walls_broken(&from_an_older) >= 1);
}

#[test]
fn what_stood_on_what_breaks_falls_with_it() {
    let mut game = begun(&scene());
    let up_at = |game: &Game, name| {
        game.world
            .get::<Place>(entity(game, name))
            .expect("a place")
            .at[1]
    };

    plays_until(&mut game, A_SIXTIETH, 60);

    let [box_from, crate_from] = ["box", "crate-atop"].map(|name| up_at(&game, name));

    plays_until(&mut game, A_SIXTIETH, ALL_LIES_AT);

    let [box_fell, crate_fell] = [
        box_from - up_at(&game, "box"),
        crate_from - up_at(&game, "crate-atop"),
    ];

    assert!(box_fell > 0.5, "{box_fell}");
    assert!(crate_fell > 0.3, "{crate_fell}");
    assert!(is_broken(&game, "crate"));
}

fn spins_with(game: &Game, piece: Entity) -> f64 {
    let Some(Contour::Edges(edges)) = bulk_of(&game.world, piece).map(|bulk| bulk.contour) else {
        return 0.0;
    };
    let spin = game.world.get::<Moving>(piece).copied().unwrap_or_default();

    let corners: Vec<DVec3> = edges.into_iter().flatten().collect();
    let share = 1.0 / corners.len() as f64;

    let middle = corners.iter().sum::<DVec3>() * share;
    let round_squared: f64 = corners
        .iter()
        .map(|corner| corner.distance_squared(middle) * share)
        .sum();

    0.5 * SHARE_A_BALL_HOLDS_IN_ITS_SPIN * round_squared * spin.spin.as_dvec3().length_squared()
}

#[test]
fn what_was_dropped_breaks_and_its_pieces_never_have_more_energy_than_the_fall_gave() {
    for frame in RATES {
        let mut scene = scene();

        scene
            .entities
            .retain(|id, _| ["floor", "dropped"].contains(&id.as_str()));

        let mut game = begun(&scene);

        let whole = entity(&game, "dropped");
        let fell_from = game.world.get::<Place>(whole).expect("a place").at[1];

        let mut of_the_fall = None;
        let mut left = f64::INFINITY;
        let mut kilograms = 0.0;

        while game.world.resource::<Clock>().steps < ALL_LIES_AT {
            game.advance(frame);

            let shards = shards_of(&mut game, "dropped");

            if shards.is_empty() {
                continue;
            }

            let weighs = |entity: Entity| {
                let body = game.world.get::<Body>(entity).expect("a body");

                f64::from(body.kilograms.expect("it is weighed"))
            };
            let joules: f64 = shards
                .iter()
                .map(|(entity, _)| {
                    let stands = stands_now(&game.world, *entity).at;
                    let moving = game.world.get::<Moving>(*entity).copied();
                    let speed = moving.unwrap_or_default().velocity.as_dvec3();

                    assert!(stands.is_finite() && speed.is_finite());
                    assert!(stands.length() < 100.0, "{stands}");

                    weighs(*entity)
                        * (0.5 * speed.length_squared()
                            + spins_with(&game, *entity)
                            + 9.81 * stands.y)
                })
                .sum();

            kilograms = shards.iter().map(|(entity, _)| weighs(*entity)).sum();

            let given_back = MOST_THAT_SETTLING_GIVES_BACK * *of_the_fall.get_or_insert(joules);

            assert!(joules <= left + given_back, "{joules} after {left}");

            left = left.min(joules);
        }

        assert!(kilograms > 5.0, "{kilograms}");
        assert!(left < 0.1 * kilograms * 9.81 * fell_from, "{left}");
    }
}

#[test]
fn pieces_of_a_loose_hollow_thing_weigh_together_what_it_weighed_and_go_no_faster_than_it_fell() {
    let mut scene = scene();

    scene
        .entities
        .retain(|id, _| ["floor", "dropped"].contains(&id.as_str()));

    let mut game = begun(&scene);

    let whole = entity(&game, "dropped");
    let mut weighed = 0.0;
    let mut fell_at = DVec3::ZERO;

    while !is_broken(&game, "dropped") {
        assert!(game.world.resource::<Clock>().steps < ALL_LIES_AT);

        game.advance(A_SIXTIETH);

        if let Some(kilograms) = weighs(&game.world, whole) {
            weighed = kilograms;
        }

        if let Some(moving) = game.world.get::<Moving>(whole) {
            fell_at = moving.velocity.as_dvec3();
        }
    }

    let pieces: Vec<(f64, DVec3)> = shards_of(&mut game, "dropped")
        .into_iter()
        .map(|(piece, _)| {
            let body = game.world.get::<Body>(piece).expect("a body");
            let moving = game.world.get::<Moving>(piece).expect("it goes");

            (
                f64::from(body.kilograms.expect("it is weighed")),
                moving.velocity.as_dvec3(),
            )
        })
        .collect();

    let together: f64 = pieces.iter().map(|(kilograms, _)| kilograms).sum();
    let carried: DVec3 = pieces
        .iter()
        .map(|(kilograms, velocity)| *velocity * *kilograms)
        .sum();

    let went_on = carried / together;

    assert!(weighed > 100.0, "{weighed}");
    assert!((together - weighed).abs() < 0.01, "{together} of {weighed}");
    assert!(
        went_on.length() <= fell_at.length(),
        "{went_on} after {fell_at}"
    );
}

#[test]
fn what_breaks_lies_the_same_to_the_bit_at_every_frame_rate() {
    let [slowest, sixtieth, fast] = RATES.map(|frame| {
        let mut game = begun(&scene());

        plays_until(&mut game, frame, ALL_LIES_AT);
        lie(&mut game)
    });

    assert!(slowest.len() > 100);
    assert!(slowest == sixtieth && sixtieth == fast);
}

#[test]
fn a_tape_played_back_breaks_all_that_broke_and_lays_it_as_it_lay() {
    let mut game = begun(&scene());
    let mut again = begun(&scene());

    game.record();
    plays_until(&mut game, FAST, ALL_IS_BROKEN_AT);

    let tape: Vec<Taped> = game.recorded();

    for taped in &tape {
        again.replay(taped);
    }

    assert_eq!(lie(&mut game), lie(&mut again));
}

#[test]
fn what_broke_comes_back_from_a_save_in_the_same_pieces_and_goes_on_from_there() {
    let scene = scene();
    let mut game = begun(&scene);

    plays_until(&mut game, A_SIXTIETH, ALL_IS_BROKEN_AT);

    let section = section(&mut game, &scene);
    let read: Table = section.to_string().parse().expect("toml");
    let mut back = back_from(&read, &scene, ALL_IS_BROKEN_AT);

    let there = lie(&mut back);

    assert_eq!(there, lie(&mut game));
    assert!(is_broken(&back, "wall") && is_broken(&back, "crate"));

    plays_until(&mut back, A_SIXTIETH, ALL_IS_BROKEN_AT + 20 * 60);
    plays_until(&mut game, A_SIXTIETH, ALL_IS_BROKEN_AT + 20 * 60);

    let stand = |game: &mut Game| -> Vec<(u32, u32)> {
        lie(game)
            .into_iter()
            .filter(|(.., shard)| shard.loose_since.is_none())
            .map(|(seed, number, ..)| (seed, number))
            .collect()
    };

    no_script_failed(&back);

    assert!(lie(&mut back).len() < there.len());
    assert_eq!(stand(&mut back), stand(&mut game));
}

#[test]
fn a_script_strikes_what_breaks_and_hears_that_it_broke() {
    const STRIKES: &str = r#"
let was_enough = [];

fn begins() {
    let wall = find("wall");

    was_enough.push(strike(wall, stands_at(wall), vec(0.0, 0.0, -20.0)));
    was_enough.push(strike(wall, stands_at(wall), vec(0.0, 0.0, -400.0)));
}

fn told(what, with_it) {
    if what == "broke" && with_it == find("wall") {
        me.place.at = vec(if was_enough == [false, true] { 1.0 } else { 0.0 }, 1.0, 1.0);
    }
}
"#;

    let mut scene = scene();

    scene
        .entities
        .retain(|id, _| ["floor", "wall"].contains(&id.as_str()));
    scene.entities.insert(
        id("yard"),
        Written::default().with(&Place::default()).with(&Script {
            file: "strikes.rhai".to_owned(),
            ..Script::default()
        }),
    );
    scene.entities.get_mut(&id("wall")).expect("a wall").parent = Some(id("yard"));

    let mut game = Game::default();

    knows_its_pieces(&mut game, &scene);
    game.world
        .resource_mut::<Scripts>()
        .read("strikes.rhai", STRIKES)
        .expect("a script");
    game.begin(&scene).expect("it begins");
    plays_until(&mut game, A_SIXTIETH, 5);

    let yard = game
        .world
        .get::<Place>(entity(&game, "yard"))
        .expect("a place")
        .at;

    no_script_failed(&game);

    assert!(is_broken(&game, "wall"));
    assert_eq!(yard, [1.0; 3]);
}

#[test]
fn what_hung_from_a_wall_hangs_from_the_piece_it_was_at() {
    let mut scene = scene();

    scene.entities.insert(
        id("lamp"),
        Written {
            parent: Some(id("wall")),
            ..Written::default()
        }
        .with(&Place {
            at: [-1.8, 0.9, 0.2],
            ..Place::default()
        })
        .with(&Lamp::default()),
    );

    let mut game = begun(&scene);

    let lamp = entity(&game, "lamp");
    let hung = stands_now(&game.world, lamp).at;

    plays_until(&mut game, A_SIXTIETH, ALL_LIES_AT);

    let above = game.world.get::<ChildOf>(lamp).expect("it hangs").parent();

    assert!(game.world.get::<Shard>(above).is_some());
    assert!(stands_now(&game.world, lamp).at.distance(hung) < 1e-6);
}

#[test]
fn what_was_struck_before_its_pieces_were_cut_breaks_once_they_are() {
    let mut scene = scene();

    scene
        .entities
        .retain(|id, _| ["floor", "wall"].contains(&id.as_str()));

    let mut game = Game::default();

    game.begin(&scene).expect("it begins");

    let wall = entity(&game, "wall");
    let blow = Blow {
        at: DVec3::new(-0.8, 1.4, -1.5),
        impulse: DVec3::Z * -500.0,
    };

    assert!(is_struck(&mut game.world, wall, blow));

    plays_until(&mut game, A_SIXTIETH, 30);

    assert!(!is_broken(&game, "wall"));

    knows_its_pieces(&mut game, &scene);
    game.advance(A_SIXTIETH);

    assert!(is_broken(&game, "wall"));
}

#[test]
fn a_model_that_cannot_be_cut_never_breaks() {
    let mut scene = scene();

    scene
        .entities
        .retain(|id, _| ["floor", "dropped"].contains(&id.as_str()));

    let mut game = begun(&scene);

    for (dress, cuts) in cuts_of(&scene) {
        game.world
            .resource_mut::<Cuttings>()
            .keep(dress, cuts, Cut::NotAtAll);
    }

    plays_until(&mut game, A_SIXTIETH, ALL_LIES_AT);

    assert!(!is_broken(&game, "dropped"));
    assert!(game.world.get::<Wears>(entity(&game, "dropped")).is_some());
    assert!(shards_of(&mut game, "dropped").is_empty());
}

#[test]
fn pieces_go_when_their_time_is_up_and_the_whole_stays_as_what_broke() {
    let mut scene = scene();

    let dropped = scene.entities.get_mut(&id("dropped")).expect("a crate");
    let breaks = Breaks {
        goes_after: 2.0,
        ..dropped.part::<Breaks>().expect("it breaks")
    };

    *dropped = dropped.clone().with(&breaks);

    let mut game = begun(&scene);

    plays_until(&mut game, A_SIXTIETH, 120);

    let all = shards_of(&mut game, "dropped").len();

    plays_until(&mut game, A_SIXTIETH, 60 * 5);

    assert!(all > 20, "{all}");
    assert!(shards_of(&mut game, "dropped").is_empty());
    assert!(is_broken(&game, "dropped"));
}

#[test]
fn no_more_pieces_lie_loose_than_may_and_the_first_to_come_loose_go_first() {
    const TOO_MANY: usize = 8;

    let mut game = Game::default();

    for number in 0..MOST_LOOSE_PIECES + TOO_MANY {
        game.world.spawn((
            Standing::default(),
            Place::default(),
            Body::default(),
            Shard {
                number: number as u32,
                loose_since: Some(number as f64 * 1e-3),
                ..Shard::default()
            },
        ));
    }

    plays_until(&mut game, A_SIXTIETH, 60);

    let mut left = game.world.query::<&Shard>();

    let left: BTreeSet<u32> = left.iter(&game.world).map(|shard| shard.number).collect();

    assert_eq!(left.len(), MOST_LOOSE_PIECES);
    assert_eq!(left.first(), Some(&(TOO_MANY as u32)));
}

#[test]
fn a_crate_said_to_be_broken_falls_to_pieces_where_it_stands_with_no_speed_of_its_own() {
    let mut scene = scene();

    scene
        .entities
        .retain(|id, _| ["floor", "crate"].contains(&id.as_str()));

    let mut game = begun(&scene);

    plays_until(&mut game, A_SIXTIETH, 30);

    let broken = entity(&game, "crate");

    game.world
        .get_mut::<Breaks>(broken)
        .expect("it breaks")
        .is_broken = true;
    game.advance(A_SIXTIETH);

    let shards = shards_of(&mut game, "crate");

    assert!(shards.len() > 20);

    for (shard, is) in shards {
        let moving = game.world.get::<Moving>(shard).expect("it is loose");

        assert!(is.loose_since.is_some());
        assert!(moving.velocity.length() < 0.5, "{}", moving.velocity);
    }
}
