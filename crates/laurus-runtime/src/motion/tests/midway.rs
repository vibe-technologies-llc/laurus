use std::{sync::Arc, time::Duration};

use bevy_ecs::entity::Entity;
use laurus_scene::{Id, Known, Scene};
use laurus_script::{Faults, Scripts};
use toml::Table;

use super::{FILE, hand, sliding, weights};
use crate::{
    game::Game,
    motion::{Over, Posture, Rigs, Value, graphed},
    regions::with_the_regions,
    saves::{changes_in, comes_back_in, names_what_has_none, section_of},
};

const A_FRAME: Duration = Duration::from_nanos(1_000_000_000 / 60);
const HEADER: &str = "laurus = \"scene\"\nversion = 1\n";
const WAVES: &str = "fn begins() { play_over(me, \"up\"); }";
const FRAMES_TO_THE_END: usize = 40;
const CLOSE_ENOUGH: f32 = 1e-5;

fn arm(lifts: &str, also: &str) -> String {
    format!(
        r#"{HEADER}
[entities.arm]
model.file = "{FILE}"
motion = {{ clip = "arm", blends_over = 0.0 }}
{also}

[entities.rests]
parent = "arm"
state = {{ of = "arm", name = "rests", plays = "out", begins = true }}

[entities.rises]
parent = "arm"
state = {{ of = "arm", name = "rises", plays = "up", loops = false }}

[entities.lifts]
parent = "arm"
way = {{ of = "arm", from = "rests", to = "rises", when = "lift", {lifts} }}

[entities.falls]
parent = "arm"
way = {{ of = "arm", from = "rises", to = "rests", ended = true, over = 0.0 }}

[entities.lift]
parent = "arm"
value = {{ name = "lift", is = "trigger" }}
"#
    )
}

fn made() -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Rigs>()
        .keep(FILE, &mut Arc::new(sliding()));
    game.world
        .resource_mut::<Scripts>()
        .read("wave.rhai", WAVES)
        .expect("a script");
    game
}

fn begun(text: &str) -> (Game, Scene) {
    let mut game = made();

    let scene = Scene::read(text, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");
    (game, scene)
}

fn entity(game: &Game, name: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(name).expect("an id"))
        .expect("an entity")
}

fn played(game: &mut Game, frames: usize) {
    for _ in 0..frames {
        game.advance(A_FRAME);
    }
}

fn lifted(game: &mut Game) {
    let lift = entity(game, "lift");

    game.world.get_mut::<Value>(lift).expect("a value").set = true;
}

pub(super) fn saved(game: &mut Game, scene: &Scene) -> Table {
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

fn loaded(section: &Table, scene: &Scene) -> Game {
    loaded_into(made(), section, scene)
}

pub(super) fn loaded_into(mut back: Game, section: &Table, scene: &Scene) -> Game {
    let changed = changes_in(section, back.registry())
        .and_then(|changes| changes.made_to(scene.clone()))
        .expect("a scene");

    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, section);
    back.comes_to_life();
    back
}

fn goes_on_as_if_it_had_never_been_saved(text: &str, before: impl FnOnce(&mut Game)) {
    let (mut game, scene) = begun(text);

    before(&mut game);

    let section = saved(&mut game, &scene);
    let mut back = loaded(&section, &scene);

    let arm = entity(&game, "arm");
    let arm_again = entity(&back, "arm");

    assert!(section.contains_key("midway"), "{section}");

    for frame in 0..FRAMES_TO_THE_END {
        game.advance(A_FRAME);
        back.advance(A_FRAME);

        let [was, is] = [hand(&game, arm), hand(&back, arm_again)];
        let [was_switching, is_switching] = [(&game, arm), (&back, arm_again)]
            .map(|(game, arm)| graphed(&game.world, arm).map(|graphed| graphed.switching));

        let [had, has] = [weights(&game, arm), weights(&back, arm_again)];

        assert!(was.distance(is) < CLOSE_ENOUGH, "{frame}: {was} {is}");
        assert!(
            (had[0] - has[0]).abs() < CLOSE_ENOUGH,
            "{frame}: {had:?} {has:?}"
        );
        assert_eq!(was_switching, is_switching, "{frame}");
    }
}

#[test]
fn a_game_saved_while_a_switch_eases_by_inertia_comes_back_easing_as_it_would_have() {
    goes_on_as_if_it_had_never_been_saved(&arm("over = 0.5", ""), |game| {
        played(game, 20);
        lifted(game);
        played(game, 8);

        let arm = entity(game, "arm");

        assert!(
            game.world
                .get::<Posture>(arm)
                .is_some_and(Posture::is_eased)
        );
    });
}

#[test]
fn a_game_saved_while_a_way_fades_comes_back_fading_as_it_would_have() {
    goes_on_as_if_it_had_never_been_saved(&arm("over = 0.5, fades = true", ""), |game| {
        played(game, 20);
        lifted(game);
        played(game, 12);

        let arm = entity(game, "arm");
        let shares = game.world.get::<Posture>(arm).expect("a posture").shares();

        assert_eq!(shares.len(), 2, "{shares:?}");
    });
}

#[test]
fn a_game_saved_while_a_fade_goes_on_within_a_fade_comes_back_with_both_as_they_were() {
    let text = format!(
        r#"{}
[entities.sinks]
parent = "arm"
state = {{ of = "arm", name = "sinks", plays = "out" }}

[entities.goes-down]
parent = "arm"
way = {{ of = "arm", from = "rises", to = "sinks", when = "lift", over = 0.6, fades = true }}
"#,
        arm("over = 0.5, fades = true", "")
    );

    goes_on_as_if_it_had_never_been_saved(&text, |game| {
        for frames in [20, 12] {
            played(game, frames);
            lifted(game);
        }

        played(game, 6);

        let arm = entity(game, "arm");
        let shares = game.world.get::<Posture>(arm).expect("a posture").shares();

        assert_eq!(shares.len(), 3, "{shares:?}");
    });
}

#[test]
fn a_game_saved_while_a_clip_played_over_fades_in_comes_back_at_the_fade_it_had() {
    let text = arm("over = 0.0", "script.file = \"wave.rhai\"");

    goes_on_as_if_it_had_never_been_saved(&text, |game| {
        played(game, 6);

        let over = game.world.query::<&Over>().iter(&game.world).count();
        let faults = &game.world.resource::<Faults>().0;

        assert!(faults.is_empty(), "{faults:?}");
        assert_eq!(over, 1);
    });
}

#[test]
fn a_save_written_before_switches_were_kept_loads_and_shows_the_new_state_at_once() {
    let (mut game, scene) = begun(&arm("over = 0.5", ""));

    played(&mut game, 20);
    lifted(&mut game);
    played(&mut game, 8);

    let mut section = saved(&mut game, &scene);

    section.remove("midway");

    let mut back = loaded(&section, &scene);

    let arm = entity(&game, "arm");
    let arm_again = entity(&back, "arm");

    game.advance(A_FRAME);
    back.advance(A_FRAME);

    let posture = back.world.get::<Posture>(arm_again).expect("a posture");
    let [was, is] = [hand(&game, arm), hand(&back, arm_again)];

    assert!(!posture.is_eased());
    assert_eq!(posture.state(), Some("rises"));
    assert!(was.distance(is) > 0.1, "{was} {is}");
    assert!(is.x.abs() < CLOSE_ENOUGH && is.y > 0.0, "{is}");
    assert!(
        game.world
            .get::<Posture>(arm)
            .is_some_and(Posture::is_eased)
    );
}
