use bevy_ecs::entity::Entity;
use glam::{DVec3, Vec3};
use laurus_physics::{Doing, Walker, Walking};
use laurus_scene::{Id, Known, Place, Scene};
use laurus_script::Scripts;
use toml::{Table, Value};

use super::midway::{loaded_into, saved};
use crate::game::{Game, STEP};

const HEADER: &str = "laurus = \"scene\"\nversion = 1\n";
const GROUND: &str = r#"
[entities.ground]
place.at = [0.0, -0.5, 0.0]
solid.size = [100.0, 1.0, 100.0]
"#;
const LADDER: &str = r#"
[entities.ledge]
place.at = [4.0, 1.5, 0.0]
solid.size = [4.0, 3.0, 4.0]

[entities.ladder]
place.at = [1.95, 1.5, 0.0]
solid = { size = [0.1, 3.0, 0.6], is_climbed = true }
"#;
const HIGH_EDGE: &str = r#"
[entities.ledge]
place.at = [4.0, 1.25, 0.0]
solid.size = [4.0, 2.5, 4.0]
"#;
const SOMEONE: &str = "
[entities.someone]
place.at = [0.8, 0.02, 0.0]
";
const AHEAD: Vec3 = Vec3::new(1.5, 0.0, 0.0);
const STEPS_GONE_ON: usize = 60;
const ALIKE_WITHIN: f64 = 1e-6;

fn made() -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Scripts>()
        .read(
            "sets-off.rhai",
            "fn begins() { walk(me, vec(0.0, 0.0, 3.0)); }",
        )
        .expect("a script");
    game
}

fn begun(parts: &str) -> (Game, Scene) {
    let mut game = made();

    let scene = Scene::read(&format!("{HEADER}{GROUND}{parts}"), game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    (game, scene)
}

fn someone(game: &Game) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new("someone").expect("an id"))
        .expect("someone")
}

fn walking(game: &Game) -> Walking {
    *game.world.get(someone(game)).expect("they walk")
}

fn at(game: &Game) -> DVec3 {
    let place: &Place = game.world.get(someone(game)).expect("a place");

    DVec3::from(place.at)
}

fn wants(game: &mut Game, wanted: Vec3) {
    let someone = someone(game);

    game.world
        .get_mut::<Walking>(someone)
        .expect("they walk")
        .wanted = wanted;
}

fn steps(game: &mut Game, steps: usize) {
    for _ in 0..steps {
        game.advance(STEP);
    }
}

fn goes_on_as_the_one_that_was_saved_did(mut game: Game, scene: &Scene) -> Game {
    let section = saved(&mut game, scene);
    let mut back = loaded_into(made(), &section, scene);

    for step in 0..STEPS_GONE_ON {
        steps(&mut game, 1);
        steps(&mut back, 1);

        let [was, is] = [&game, &back].map(at);

        assert!(was.distance(is) < ALIKE_WITHIN, "{step}: {was} {is}");
        assert_eq!(
            walking(&back).does(),
            walking(&game).does(),
            "{step}: {was}"
        );
    }

    back
}

fn on_the_ladder() -> (Game, Scene) {
    let (mut game, scene) = begun(&format!("{LADDER}{SOMEONE}walker = {{}}\n"));

    steps(&mut game, 1);
    wants(&mut game, AHEAD);
    steps(&mut game, 120);
    wants(&mut game, Vec3::ZERO);
    steps(&mut game, 10);

    assert_eq!(walking(&game).does(), Doing::Climbing);

    (game, scene)
}

#[test]
fn a_game_saved_on_a_ladder_comes_back_holding_it_and_climbs_on() {
    let (game, scene) = on_the_ladder();
    let held = at(&game);

    let mut back = goes_on_as_the_one_that_was_saved_did(game, &scene);

    assert!(at(&back).distance(held) < 1e-3, "{held} {}", at(&back));

    wants(&mut back, AHEAD);
    steps(&mut back, 180);

    assert!((at(&back).y - 3.0).abs() < 0.03, "{}", at(&back));
}

#[test]
fn a_game_saved_hanging_from_an_edge_comes_back_hanging_and_is_pulled_up() {
    let (mut game, scene) = begun(&format!(
        "{HIGH_EDGE}{SOMEONE}walker = {{ reaches = 2.1 }}\n"
    ));

    steps(&mut game, 1);
    wants(&mut game, AHEAD);
    steps(&mut game, 45);

    let figure = someone(&game);

    game.world
        .get_mut::<Walking>(figure)
        .expect("they walk")
        .leaps = 4.0;

    for _ in 0..60 {
        steps(&mut game, 1);

        if walking(&game).does() == Doing::Hanging {
            break;
        }
    }

    wants(&mut game, Vec3::ZERO);
    steps(&mut game, 30);

    assert_eq!(walking(&game).does(), Doing::Hanging);

    let mut back = goes_on_as_the_one_that_was_saved_did(game, &scene);

    assert_eq!(walking(&back).does(), Doing::Hanging);

    wants(&mut back, AHEAD);
    steps(&mut back, 90);

    assert_eq!(walking(&back).does(), Doing::OnFoot);
    assert!((at(&back).y - 2.5).abs() < 0.03, "{}", at(&back));
}

#[test]
fn who_a_script_set_walking_once_walks_on_after_the_game_was_saved() {
    let (mut game, scene) = begun(&format!(
        "{SOMEONE}walker = {{}}\nscript.file = \"sets-off.rhai\"\n"
    ));

    steps(&mut game, 40);

    let pace = walking(&game).goes().z;
    let back = goes_on_as_the_one_that_was_saved_did(game, &scene);

    assert!(pace > 2.0, "{pace}");
    assert!((walking(&back).goes().z - 3.0).abs() < 0.01);
}

#[test]
fn who_is_saved_in_a_leap_flies_on_and_lands_where_they_would_have() {
    let (mut game, scene) = begun(&format!("{SOMEONE}walker = {{}}\n"));

    steps(&mut game, 1);
    wants(&mut game, Vec3::new(0.0, 0.0, 4.0));
    steps(&mut game, 60);

    let figure = someone(&game);

    game.world
        .get_mut::<Walking>(figure)
        .expect("they walk")
        .leaps = 4.0;
    steps(&mut game, 15);

    assert_eq!(walking(&game).does(), Doing::InTheAir);

    let back = goes_on_as_the_one_that_was_saved_did(game, &scene);

    assert_eq!(walking(&back).does(), Doing::OnFoot);
}

#[test]
fn a_save_from_before_a_walkers_pace_was_kept_comes_back_with_them_standing() {
    let (mut game, scene) = on_the_ladder();

    let mut section = saved(&mut game, &scene);

    let Some(Value::Table(kept)) = section.remove("walking") else {
        panic!("no walker is kept: {section}");
    };

    assert_eq!(kept.keys().collect::<Vec<_>>(), ["someone"]);

    let mut back = loaded_into(made(), &section, &scene);

    steps(&mut back, 90);

    assert_eq!(walking(&back).does(), Doing::OnFoot);
    assert!(at(&back).y < 0.03);
    assert!(back.world.get::<Walker>(someone(&back)).is_some());

    let nothing_more = Table::from_iter([("walking".to_owned(), "nonsense".into())]);

    section.extend(nothing_more);

    let mut back = loaded_into(made(), &section, &scene);

    steps(&mut back, 90);

    assert_eq!(walking(&back).does(), Doing::OnFoot);
}
