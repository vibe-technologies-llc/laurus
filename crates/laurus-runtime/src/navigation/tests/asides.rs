use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_physics::{Doing, Walking};
use laurus_scene::Scene;

use super::{A_SIXTIETH, after_steps, at, entity, has_arrived, saved, until};
use crate::{
    game::Game,
    navigation::Navigates,
    saves::{changes_in, comes_back_in},
};

const A_PASSAGE: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [8.0, 1.0, 24.0]

[entities.left]
place.at = [-1.35, 1.0, 0.0]
solid.size = [1.0, 2.0, 20.0]

[entities.right]
place.at = [1.35, 1.0, 0.0]
solid.size = [1.0, 2.0, 20.0]

[entities.stands]
place.at = [0.0, 0.02, 0.2]
walker = {}
navigates.to = [0.0, 0.0, 0.0]
"#;

const PASSES: &str = r#"
[entities.passes]
place.at = [0.0, 0.02, 9.0]
walker = {}
navigates.to = [0.0, 0.0, -9.0]
"#;

const A_LADDER_AND_ONE_AT_ITS_FOOT: &str = r#"
laurus = "scene"
version = 1

[entities.floor]
place.at = [0.0, -0.5, 0.0]
solid.size = [40.0, 1.0, 40.0]

[entities.tower]
place.at = [0.0, 1.5, 0.0]
solid.size = [5.0, 3.0, 5.0]

[entities.ladder]
place.at = [0.0, 1.5, 2.55]
solid = { size = [0.6, 3.0, 0.1], is_climbed = true }

[entities.stands]
place.at = [0.0, 0.02, 3.1]
walker = {}
navigates = { to = [0.0, 0.0, 2.95], within = 0.05 }

[entities.passes]
place.at = [0.4, 0.02, 9.0]
walker = {}
navigates.to = [0.0, 3.0, -1.0]
"#;

const WHERE_IT_WAS_SENT: DVec3 = DVec3::ZERO;

fn begun(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn has_stepped_aside(game: &Game) -> bool {
    game.world
        .get::<Navigates>(entity(game, "stands"))
        .is_some_and(|navigates| navigates.stood_at.is_some())
}

fn wants(game: &Game, one: Entity) -> f32 {
    game.world
        .get::<Walking>(one)
        .map_or(0.0, |walking| walking.wanted.length())
}

#[test]
fn one_who_stands_where_it_was_sent_steps_aside_in_a_passage_and_back_once_the_other_is_by() {
    let mut game = begun(&format!("{A_PASSAGE}{PASSES}"));

    let mut farthest_aside = 0.0_f64;

    for _ in 0..15 * 60 {
        game.advance(A_SIXTIETH);

        if has_stepped_aside(&game) {
            farthest_aside = farthest_aside.max(at(&game, "stands").x.abs());
        }
    }

    let stands = at(&game, "stands");

    assert!(has_arrived(&game, "passes"), "{}", at(&game, "passes"));
    assert!((0.1..1.0).contains(&farthest_aside), "{farthest_aside}");
    assert!(!has_stepped_aside(&game));
    assert!(has_arrived(&game, "stands"));
    assert!(stands.distance(WHERE_IT_WAS_SENT) < 0.4, "{stands}");
    assert_eq!(wants(&game, entity(&game, "stands")), 0.0);
}

#[test]
fn one_who_stands_at_the_foot_of_a_ladder_leaves_it_to_who_goes_up() {
    let mut game = begun(A_LADDER_AND_ONE_AT_ITS_FOOT);

    let climbs = until(&mut game, 12, |game| {
        game.world
            .get::<Walking>(entity(game, "passes"))
            .is_some_and(|walking| walking.does() == Doing::Climbing)
    });
    let is_up = until(&mut game, 12, |game| has_arrived(game, "passes"));
    let is_back = until(&mut game, 6, |game| !has_stepped_aside(game));
    let stands = at(&game, "stands");

    assert!(climbs && is_up, "{} {stands}", at(&game, "passes"));
    assert!(is_back, "{stands}");
    assert!(
        stands.distance(DVec3::new(0.0, 0.0, 2.95)) < 0.3,
        "{stands}"
    );
}

#[test]
fn who_steps_aside_does_so_alike_at_every_rate_of_frames() {
    let ends = [30, 60, 144].map(|rate| {
        let mut game = begun(&format!("{A_PASSAGE}{PASSES}"));

        after_steps(&mut game, 7 * 60, |_| {
            std::time::Duration::from_nanos(1_000_000_000 / rate + 1)
        });

        (
            at(&game, "stands"),
            at(&game, "passes"),
            has_stepped_aside(&game),
        )
    });

    assert!(ends[0].2);
    assert_eq!(ends[0], ends[1]);
    assert_eq!(ends[1], ends[2]);
}

#[test]
fn a_save_made_while_one_stands_aside_brings_it_back_to_where_it_stood() {
    let whole = format!("{A_PASSAGE}{PASSES}");
    let mut game = begun(&whole);

    let scene = Scene::read(&whole, game.registry()).expect("a scene");

    assert!(until(&mut game, 12, |game| at(game, "stands").x.abs() > 0.15));

    let section = saved(&mut game, &scene);
    let mut back = Game::default();

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(scene))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);
    back.comes_to_life();
    back.advance(A_SIXTIETH);

    assert!(has_arrived(&back, "stands") && has_stepped_aside(&back));

    let passes = until(&mut back, 30, |game| {
        has_arrived(game, "passes") && !has_stepped_aside(game)
    });
    let stands = at(&back, "stands");

    assert!(passes, "{} {stands}", at(&back, "passes"));
    assert!(stands.distance(WHERE_IT_WAS_SENT) < 0.4, "{stands}");
}

#[test]
fn one_who_is_only_come_up_to_stays_where_it_stands() {
    const COMES_UP_TO_IT: &str = r#"
[entities.passes]
place.at = [0.0, 0.02, 9.0]
walker = {}
navigates = { to = [0.0, 0.0, 0.0], within = 1.2 }
"#;

    let mut game = begun(&format!("{A_PASSAGE}{COMES_UP_TO_IT}"));

    let ever_stepped_aside = until(&mut game, 14, has_stepped_aside);

    assert!(has_arrived(&game, "passes"));
    assert!(!ever_stepped_aside);
}
