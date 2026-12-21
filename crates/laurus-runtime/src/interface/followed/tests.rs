use std::time::Duration;

use bevy_ecs::{entity::Entity, world::Mut};
use laurus_interface::{Bar, Interface};
use laurus_scene::{Id, Known, Registry, Scene};
use laurus_script::{Said, Scripts, script_keeps_the};

use super::{Following, Lacks, followed};
use crate::game::Game;

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const SIZE: [u32; 2] = [1920, 1080];
const LIT: [f32; 3] = [1.0, 0.5, 0.25];
const WHOLE_BAR: f32 = 200.0 * 12.0;
const A_HUD: &str = r#"laurus = "scene"
version = 1

[entities.hud]
panel = { stands = "top-left", gap = 10.0 }
script = { file = "hud.rhai" }

[entities.health]
parent = "hud"
bar = { colour = [1.0, 0.5, 0.25] }
follows = { variable = "health", most = 100.0 }

[entities.stamina]
parent = "hud"
bar = { colour = [1.0, 0.5, 0.25] }
follows = { variable = "stamina" }

[entities.mana]
parent = "hud"
bar = { colour = [1.0, 0.5, 0.25] }
follows = { variable = "mana" }
"#;
const HUD_SCRIPT: &str = r#"
let health = 100;
let mana = "full";

fn each_frame(seconds) { health -= 10; }
"#;

fn ink(colour: [f32; 3], opacity: f32) -> [f32; 4] {
    let [red, green, blue] = colour;

    [red, green, blue, opacity]
}

fn playing(scene: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read("hud.rhai", HUD_SCRIPT)
        .expect("a script");
    game.begin(&scene).expect("it begins");

    game
}

fn entity(game: &Game, id: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is known")
}

fn lit_of(game: &mut Game, of: Entity) -> f32 {
    game.world
        .resource_scope(|world, mut interface: Mut<'_, Interface>| {
            interface.lays_out(world, SIZE, &|_| None);
            interface.draws(&ink);

            let rect = interface.is_laid_in(of).expect("a bar");
            let drawn = interface.drawn();

            drawn
                .corners
                .as_chunks::<4>()
                .0
                .iter()
                .filter(|four| {
                    four.iter().all(|corner| {
                        corner.colour == ink(LIT, 1.0)
                            && corner.at[1] >= rect.at[1]
                            && corner.at[1] <= rect.at[1] + rect.size[1]
                    })
                })
                .map(|four| (four[3].at[0] - four[0].at[0]) * (four[3].at[1] - four[0].at[1]))
                .sum()
        })
}

fn health_of(game: &Game) -> f64 {
    match script_keeps_the(&game.world, entity(game, "hud"), "health") {
        Some(Said::Count(count)) => count as f64,
        kept => panic!("health is kept as a count, not {kept:?}"),
    }
}

#[test]
fn a_bar_follows_what_the_script_above_it_keeps_from_frame_to_frame() {
    let mut game = playing(A_HUD);

    let health = entity(&game, "health");
    let mut seen = Vec::new();

    for _ in 0..3 {
        game.advance(A_SIXTIETH);

        let kept = health_of(&game);

        seen.push(kept);

        assert_eq!(lit_of(&mut game, health), WHOLE_BAR * kept as f32 / 100.0);
    }

    assert!(seen.is_sorted_by(|one, next| one > next), "{seen:?}");
    assert_eq!(
        game.world.get::<Bar>(health).map(|bar| bar.share),
        Some(1.0)
    );
}

#[test]
fn what_no_script_keeps_or_is_no_number_is_said_once_and_shows_nothing() {
    let mut game = playing(A_HUD);

    let [stamina, mana] = ["stamina", "mana"].map(|id| entity(&game, id));

    *game.world.resource_mut::<Following>() = Following::default();

    let (_, first) = followed(&mut game.world);
    let mut said_again = Vec::new();

    for _ in 0..3 {
        game.advance(A_SIXTIETH);
        said_again.extend(followed(&mut game.world).1);
    }

    let lacking: Vec<(Entity, Lacks)> = first
        .iter()
        .map(|unfollowed| (unfollowed.of, unfollowed.lacks))
        .collect();

    assert_eq!(
        lacking,
        [(stamina, Lacks::NoScriptKeepsIt), (mana, Lacks::NoNumber)]
    );
    assert!(said_again.is_empty(), "{said_again:?}");
    assert_eq!(game.world.resource::<Following>().0.len(), 2);
    assert_eq!(lit_of(&mut game, stamina), 0.0);
    assert_eq!(lit_of(&mut game, mana), 0.0);
}

#[test]
fn a_bar_written_with_its_scene_follows_the_same_value_once_it_is_read_again() {
    let mut game = playing(A_HUD);

    game.advance(A_SIXTIETH);

    let written = game
        .world
        .resource_scope(|world, registry: Mut<'_, Registry>| {
            Scene::of(world, &registry).written(&registry)
        });

    let mut again = playing(&written);

    again.advance(A_SIXTIETH);

    let health = entity(&again, "health");
    let kept = health_of(&again);

    assert!(
        written.contains(r#"follows = { most = 100.0, variable = "health" }"#),
        "{written}"
    );
    assert!(!written.contains("share"), "{written}");
    assert_eq!(lit_of(&mut again, health), WHOLE_BAR * kept as f32 / 100.0);
}
