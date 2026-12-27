use std::time::Duration;

use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_navigation::TileAt;
use laurus_physics::Solid;
use laurus_scene::{Clock, Id, Known, Place, Scene};
use laurus_script::{Faults, Scripts};
use toml::Table;

use super::{Navigates, Navigation};
use crate::{
    game::Game,
    regions::with_the_regions,
    saves::{changes_in, comes_back_in, names_what_has_none, section_of},
};

mod asides;
mod at_rest;
mod comers;
mod flat;
mod footings;
mod heaps;
mod leaves;
mod lifts;
mod links;
mod narrow;
mod passage;
mod room;
mod ropes;

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const SECONDS: usize = 60;

const A_COURSE: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [8.0, -0.5, 8.0]
solid.size = [40.0, 1.0, 40.0]

[entities.wall]
place.at = [4.0, 1.0, 6.0]
solid.size = [2.0, 2.0, 12.0]

[entities.platform]
place.at = [14.0, 0.5, 20.0]
solid.size = [6.0, 1.0, 6.0]

[entities.step-1]
place.at = [14.5, 0.1, 12.5]
solid.size = [3.0, 0.2, 1.0]

[entities.step-2]
place.at = [14.5, 0.2, 13.5]
solid.size = [3.0, 0.4, 1.0]

[entities.step-3]
place.at = [14.5, 0.3, 14.5]
solid.size = [3.0, 0.6, 1.0]

[entities.step-4]
place.at = [14.5, 0.4, 15.5]
solid.size = [3.0, 0.8, 1.0]

[entities.step-5]
place.at = [14.5, 0.5, 16.5]
solid.size = [3.0, 1.0, 1.0]
"#;

const A_GUARD: &str = r#"
[entities.guard]
place.at = [0.0, 0.02, 4.0]
walker = {}
navigates.to = [14.0, 1.0, 21.0]
"#;

const ON_THE_PLATFORM: DVec3 = DVec3::new(14.0, 1.0, 21.0);

const SENDS_ITSELF: &str = r#"
let sent = false;

fn each_step(seconds) {
    if sent { return; }

    let points = path(me, vec(14.0, 1.0, 21.0));

    if type_of(points) == "array" && points.len() >= 3 {
        go_to(me, points[points.len() - 1]);
        sent = true;
    }
}

fn told(what, with_it) {
    if what == "arrived" && arrived(me) {
        let flag = find("flag");

        flag.place.at = vec(0.0, 5.0, 0.0);
        stop(me);
    }
}
"#;

const LED: &str = r#"
[entities.guard]
place.at = [0.0, 0.02, 4.0]
walker = {}
navigates = {}
script.file = "sends.rhai"

[entities.flag]
place.at = [0.0, 0.0, 0.0]
"#;

fn read(scene: &str, game: &Game) -> Scene {
    Scene::read(&format!("{A_COURSE}{scene}"), game.registry()).expect("a scene")
}

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read("sends.rhai", SENDS_ITSELF)
        .expect("a script");

    let scene = read(scene, &game);

    game.begin(&scene).expect("it begins");
    game
}

fn entity(game: &Game, id: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is known")
}

fn at(game: &Game, id: &str) -> DVec3 {
    DVec3::from(
        game.world
            .get::<Place>(entity(game, id))
            .expect("a place")
            .at,
    )
}

fn has_arrived(game: &Game, id: &str) -> bool {
    game.world
        .get::<Navigates>(entity(game, id))
        .is_some_and(|navigates| navigates.arrived)
}

fn until(game: &mut Game, most_seconds: usize, holds: impl Fn(&Game) -> bool) -> bool {
    for _ in 0..most_seconds * SECONDS {
        if holds(game) {
            return true;
        }

        game.advance(A_SIXTIETH);
    }

    holds(game)
}

#[test]
fn an_agent_walks_round_the_wall_and_up_the_stair_to_where_it_was_sent() {
    let mut game = begun(A_GUARD);

    let arrives = until(&mut game, 40, |game| has_arrived(game, "guard"));
    let ends = at(&game, "guard");

    assert!(arrives, "{ends}");
    assert!(ends.distance(ON_THE_PLATFORM) < 0.4, "{ends}");
    assert!(!game.world.resource::<Navigation>().laid().is_empty());
}

#[test]
fn a_script_sends_a_walker_along_the_path_it_asked_for_and_hears_it_arrive() {
    let mut game = begun(LED);

    let is_told = until(&mut game, 40, |game| at(game, "flag").y > 4.0);
    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(is_told, "{}", at(&game, "guard"));
    assert!(at(&game, "guard").distance(ON_THE_PLATFORM) < 0.4);
    assert!(
        game.world
            .get::<Navigates>(entity(&game, "guard"))
            .is_some_and(|navigates| navigates.to.is_none())
    );
}

fn after_steps(game: &mut Game, steps: u64, frame: impl Fn(u64) -> Duration) {
    let mut frames = 0;

    while game.world.resource::<Clock>().steps < steps {
        game.advance(frame(frames));
        frames += 1;
    }
}

#[test]
fn the_same_tape_plays_the_same_way_at_any_rate_of_frames() {
    const STEPS: u64 = 12 * 60;

    let mut smooth = begun(A_GUARD);
    let mut rough = begun(A_GUARD);
    let mut replayed = begun(A_GUARD);

    rough.record();
    after_steps(&mut smooth, STEPS, |_| A_SIXTIETH);
    after_steps(&mut rough, STEPS, |frame| {
        Duration::from_micros(4_000 + 1_300 * (frame % 9))
    });

    for taped in rough.recorded() {
        replayed.replay(&taped);
    }

    let ends = at(&smooth, "guard");

    assert!(ends.distance(DVec3::new(0.0, 0.0, 4.0)) > 5.0, "{ends}");
    assert_eq!(ends, at(&rough, "guard"));
    assert_eq!(ends, at(&replayed, "guard"));
}

#[test]
fn two_crowds_of_walkers_crossing_pass_one_another_and_all_arrive() {
    let mut scene = String::from(
        "laurus = \"scene\"\nversion = 1\n\n[entities.floor]\nplace.at = [0.0, -0.5, 0.0]\nsolid.size = [40.0, 1.0, 40.0]\n",
    );
    let mut goals = Vec::new();

    for one in 0..4 {
        let across = f64::from(one) * 1.2 - 1.8;

        for (id, from, to) in [
            (
                format!("east-{one}"),
                [-8.0, 0.02, across],
                [8.0, 0.0, across],
            ),
            (
                format!("north-{one}"),
                [across, 0.02, -8.0],
                [across, 0.0, 8.0],
            ),
        ] {
            scene.push_str(&format!(
                "\n[entities.{id}]\nplace.at = {from:?}\nwalker = {{}}\nnavigates.to = {to:?}\n"
            ));
            goals.push((id, DVec3::from(to)));
        }
    }

    let mut game = Game::default();

    let scene = Scene::read(&scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    let mut closest = f64::INFINITY;

    for _ in 0..(40 * SECONDS) {
        game.advance(A_SIXTIETH);

        let places: Vec<DVec3> = goals.iter().map(|(id, _)| at(&game, id)).collect();

        for (index, one) in places.iter().enumerate() {
            for other in &places[index + 1..] {
                closest = closest.min(one.with_y(0.0).distance(other.with_y(0.0)));
            }
        }

        if goals.iter().all(|(id, _)| has_arrived(&game, id)) {
            break;
        }
    }

    for (id, goal) in &goals {
        assert!(has_arrived(&game, id), "{id} is at {}", at(&game, id));
        assert!(
            at(&game, id).with_y(0.0).distance(*goal) < 0.4,
            "{id} is at {}",
            at(&game, id)
        );
    }

    assert!(closest > 0.45, "{closest}");
}

#[test]
fn tiles_come_with_what_is_solid_and_go_with_it_and_a_way_over_them_goes_too() {
    let mut game = begun(A_GUARD);
    let beyond = TileAt { x: 2, z: 0 };
    let far = DVec3::new(40.0, 0.0, 8.0);

    after_steps(&mut game, 10, |_| A_SIXTIETH);

    let way_far = |game: &Game| {
        game.world
            .resource::<Navigation>()
            .meshes()
            .next()
            .is_some_and(|mesh| mesh.way(DVec3::new(0.0, 0.0, 14.0), far).is_ok())
    };

    assert!(!game.world.resource::<Navigation>().laid().contains(&beyond));
    assert!(!way_far(&game));

    let land = game
        .world
        .spawn((
            Place {
                at: [38.0, -0.5, 8.0],
                ..Place::default()
            },
            Solid {
                size: [20.0, 1.0, 40.0],
                ..Solid::default()
            },
        ))
        .id();

    after_steps(&mut game, 20, |_| A_SIXTIETH);

    assert!(game.world.resource::<Navigation>().laid().contains(&beyond));
    assert!(way_far(&game));

    game.world.despawn(land);
    after_steps(&mut game, 30 + 60, |_| A_SIXTIETH);

    assert!(!game.world.resource::<Navigation>().laid().contains(&beyond));
    assert!(!way_far(&game));
}

fn saved(game: &mut Game, scene: &Scene) -> Table {
    with_the_regions(&mut game.world, |regions, world| {
        names_what_has_none(world, regions);
    });

    let everyone: Vec<Entity> = game
        .world
        .query::<(Entity, &Id)>()
        .iter(&game.world)
        .map(|(entity, _)| entity)
        .collect();

    section_of(&mut game.world, scene, &everyone)
}

#[test]
fn a_save_keeps_where_a_walker_was_sent_and_it_goes_on_there_once_loaded() {
    const AT_FIRST: &str = "\n[entities.guard]\nplace.at = [0.0, 0.02, 4.0]\nwalker = {}\n";

    let mut game = begun(AT_FIRST);

    let scene = read(AT_FIRST, &game);

    game.world
        .entity_mut(entity(&game, "guard"))
        .insert(Navigates {
            to: Some(ON_THE_PLATFORM.to_array()),
            ..Navigates::default()
        });
    after_steps(&mut game, 120, |_| A_SIXTIETH);

    let section = saved(&mut game, &scene);
    let mut back = Game::default();

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(scene.clone()))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);
    back.comes_to_life();

    let was = at(&back, "guard");
    let arrives = until(&mut back, 40, |game| has_arrived(game, "guard"));

    assert!(was.distance(DVec3::new(0.0, 0.0, 4.0)) > 1.0, "{was}");
    assert!(arrives, "{}", at(&back, "guard"));
    assert!(at(&back, "guard").distance(ON_THE_PLATFORM) < 0.4);
}

#[test]
fn the_sample_crowd_crosses_through_its_wall_and_climbs_its_stair() {
    const CROSSING: [&str; 10] = [
        "west-1", "west-2", "west-3", "west-4", "west-5", "east-1", "east-2", "east-3", "east-4",
        "climber",
    ];

    let mut game = Game::default();

    let scene = Scene::read(
        include_str!("../../../../scenes/crowd.toml"),
        game.registry(),
    )
    .expect("the sample");

    game.world
        .resource_mut::<Scripts>()
        .read(
            "scripts/crosses.rhai",
            include_str!("../../../../scenes/scripts/crosses.rhai"),
        )
        .expect("its script");
    game.begin(&scene).expect("it begins");

    let began: Vec<DVec3> = CROSSING.iter().map(|id| at(&game, id)).collect();
    let mut crossed = [false; CROSSING.len()];
    let mut highest = f64::MIN;

    for _ in 0..60 * SECONDS {
        game.advance(A_SIXTIETH);

        for ((id, began), crossed) in CROSSING.iter().zip(&began).zip(&mut crossed) {
            let now = at(&game, id);

            *crossed |= now.x * began.x < 0.0 && now.x.abs() > began.x.abs() - 1.0;
        }

        highest = highest.max(at(&game, "climber").y);
    }

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
    assert!(crossed.iter().all(|crossed| *crossed), "{crossed:?}");
    assert!(highest > 0.9, "{highest}");
}
