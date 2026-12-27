use std::time::Duration;

use glam::DVec3;
use laurus_physics::Walking;
use laurus_scene::{Between, Place, Scene};

use super::{A_SIXTIETH, after_steps, at, entity, has_arrived, saved, until};
use crate::{
    game::Game,
    navigation::{Navigates, Navigation},
    saves::{changes_in, comes_back_in},
};

const RATES: [u32; 3] = [30, 60, 144];
const METRES_THE_OTHER_LAND_LIES_OFF: f64 = 300.0;
const FACING_EAST: f32 = 90.0;

const TWO_LANDS_FAR_APART: &str = r#"
laurus = "scene"
version = 1

[entities.here]
place.at = [0.0, -0.5, 0.0]
solid.size = [20.0, 1.0, 20.0]

[entities.there]
place.at = [300.0, -0.5, 0.0]
solid.size = [20.0, 1.0, 20.0]
"#;

const HERE: [f64; 3] = [0.0, 0.02, 5.0];
const THERE: [f64; 3] = [302.0, 0.0, 5.0];
const NEAR_END: DVec3 = DVec3::new(2.0, 0.0, -4.0);

fn a_door(more: &str) -> String {
    format!(
        "\n[entities.door]\nplace.at = {:?}\ncrossing = {{ to = [{METRES_THE_OTHER_LAND_LIES_OFF:?}, 0.0, 0.0], by = \"passage\", {more} }}\n",
        NEAR_END.to_array()
    )
}

fn a_guard(at: [f64; 3], to: [f64; 3]) -> String {
    format!("\n[entities.guard]\nplace.at = {at:?}\nwalker = {{}}\nnavigates = {{ to = {to:?} }}\n")
}

fn a_bystander(at: [f64; 3]) -> String {
    format!("\n[entities.bystander]\nplace.at = {at:?}\nwalker = {{}}\n")
}

fn begun(more: &str) -> Game {
    let mut game = Game::default();

    let scene =
        Scene::read(&format!("{TWO_LANDS_FAR_APART}{more}"), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    game
}

fn sends(game: &mut Game, id: &str, to: [f64; 3]) {
    let entity = entity(game, id);

    game.world
        .get_mut::<Navigates>(entity)
        .expect("it navigates")
        .to = Some(to);
    game.advance(A_SIXTIETH);
}

fn comes_to(game: &mut Game, to: [f64; 3]) {
    let arrives = until(game, 40, |game| has_arrived(game, "guard"));

    assert!(
        arrives && at(game, "guard").distance(DVec3::from(to)) < 0.4,
        "{}",
        at(game, "guard")
    );
}

fn is_over_there(game: &Game) -> bool {
    at(game, "guard").x > METRES_THE_OTHER_LAND_LIES_OFF / 2.0
}

fn bearing_of(game: &Game) -> f32 {
    game.world
        .get::<Place>(entity(game, "guard"))
        .expect("a place")
        .bearing
}

#[test]
fn a_walker_is_set_down_at_the_far_end_at_once_facing_on_and_walks_on_from_there() {
    let mut game = begun(&format!("{}{}", a_door(""), a_guard(HERE, THERE)));

    let mut was = at(&game, "guard");

    for _ in 0..20 * 60 {
        game.advance(A_SIXTIETH);

        if is_over_there(&game) {
            break;
        }

        was = at(&game, "guard");
    }

    let landed = at(&game, "guard");
    let walking = game.world.get::<Walking>(entity(&game, "guard"));
    let between = game.world.get::<Between>(entity(&game, "guard"));

    assert!(was.distance(NEAR_END) < 0.4, "{was}");
    assert!(
        landed.distance(NEAR_END + DVec3::X * METRES_THE_OTHER_LAND_LIES_OFF) < 0.2,
        "{landed}"
    );
    assert!(walking.is_some_and(|walking| walking.goes().length() < 0.1));
    assert!(between.is_some_and(|between| DVec3::from(between.before.at).distance(landed) < 0.2));
    assert!(
        (bearing_of(&game) - FACING_EAST).abs() < 1.0,
        "{}",
        bearing_of(&game)
    );

    comes_to(&mut game, THERE);

    assert!(
        game.world
            .resource::<Navigation>()
            .laid()
            .iter()
            .any(|tile| tile.distance_to(DVec3::from(THERE)) < 1.0)
    );
}

#[test]
fn a_passage_is_gone_both_ways_and_one_way_only_where_it_is_told_so() {
    let mut both = begun(&format!("{}{}", a_door(""), a_guard(HERE, THERE)));
    let mut one = begun(&format!(
        "{}{}",
        a_door("goes_back = false"),
        a_guard(HERE, THERE)
    ));

    comes_to(&mut both, THERE);
    comes_to(&mut one, THERE);

    sends(&mut both, "guard", HERE);
    sends(&mut one, "guard", HERE);

    comes_to(&mut both, HERE);

    let is_short = until(&mut one, 40, |game| {
        game.world
            .get::<Navigates>(entity(game, "guard"))
            .is_some_and(|navigates| navigates.falls_short)
    });

    assert!(is_short && is_over_there(&one), "{}", at(&one, "guard"));
}

#[test]
fn a_shut_passage_is_not_taken() {
    let mut game = begun(&format!(
        "{}{}",
        a_door("shut = true"),
        a_guard(HERE, THERE)
    ));

    let is_short = until(&mut game, 40, |game| {
        game.world
            .get::<Navigates>(entity(game, "guard"))
            .is_some_and(|navigates| navigates.falls_short)
    });

    assert!(is_short && !is_over_there(&game), "{}", at(&game, "guard"));
}

#[test]
fn nobody_is_set_down_where_somebody_stands_and_who_waits_goes_once_it_is_free() {
    let far_end = [302.0, 0.02, -4.0];
    let mut game = begun(&format!(
        "{}{}{}",
        a_door(""),
        a_guard(HERE, THERE),
        a_bystander(far_end)
    ));

    for _ in 0..7 * 60 {
        game.advance(A_SIXTIETH);

        assert!(!is_over_there(&game), "{}", at(&game, "guard"));
    }

    assert!(
        at(&game, "guard").distance(NEAR_END) < 0.4,
        "{}",
        at(&game, "guard")
    );

    let bystander = entity(&game, "bystander");

    game.world.get_mut::<Place>(bystander).expect("a place").at = [296.0, 0.02, -4.0];

    comes_to(&mut game, THERE);
}

#[test]
fn two_who_go_through_it_toward_one_another_both_arrive() {
    let second = "\n[entities.other]\nplace.at = [301.0, 0.02, 4.0]\nwalker = {}\nnavigates = { to = [1.0, 0.0, 4.0] }\n";
    let mut game = begun(&format!("{}{}{second}", a_door(""), a_guard(HERE, THERE)));

    let arrive = until(&mut game, 60, |game| {
        has_arrived(game, "guard") && has_arrived(game, "other")
    });

    assert!(arrive, "{} {}", at(&game, "guard"), at(&game, "other"));
}

#[test]
fn a_passage_ends_alike_at_every_rate_of_frames() {
    let ends = RATES.map(|rate| {
        let mut game = begun(&format!("{}{}", a_door(""), a_guard(HERE, THERE)));

        after_steps(&mut game, 20 * 60, |_| {
            Duration::from_nanos(u64::from(1_000_000_000 / rate + 1))
        });

        assert!(has_arrived(&game, "guard"));

        at(&game, "guard")
    });

    assert_eq!(ends[0], ends[1]);
    assert_eq!(ends[1], ends[2]);
}

#[test]
fn a_save_made_on_the_way_to_a_passage_goes_through_it_once_loaded() {
    let text = format!(
        "{TWO_LANDS_FAR_APART}{}{}",
        a_door(""),
        a_guard(HERE, THERE)
    );
    let mut game = begun(&format!("{}{}", a_door(""), a_guard(HERE, THERE)));

    let scene = Scene::read(&text, game.registry()).expect("a scene");

    let is_near = until(&mut game, 20, |game| {
        at(game, "guard").distance(NEAR_END) < 1.0
    });
    let section = saved(&mut game, &scene);
    let mut back = Game::default();

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(scene.clone()))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);
    back.comes_to_life();

    assert!(is_near);

    comes_to(&mut back, THERE);
}

#[test]
fn a_walker_in_a_plane_goes_through_a_passage_too() {
    let text = r#"
laurus = "scene"
version = 1
flat = {}

[entities.ground]
place.at = [0.0, -0.5, 0.0]
solid.size = [10.0, 1.0, 1.0]

[entities.shelf]
place.at = [200.0, 3.5, 0.0]
solid.size = [10.0, 1.0, 1.0]

[entities.door]
place.at = [3.0, 0.0, 0.0]
crossing = { to = [195.0, 4.0, 0.0], by = "passage" }

[entities.guard]
place.at = [-3.0, 0.02, 0.0]
walker = {}
navigates.to = [202.0, 4.0, 0.0]
"#;
    let mut game = Game::default();

    let scene = Scene::read(text, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    comes_to(&mut game, [202.0, 4.0, 0.0]);
}
