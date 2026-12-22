use std::time::Duration;

use bevy_ecs::{entity::Entity, world::Mut};
use laurus_interface::{Interface, Panel, Sees};
use laurus_scene::{Clock, Decal, Id, Known, Scene};
use laurus_script::{Said, Scripts, script_keeps_the};

use super::asks_for_less_motion;
use crate::{game::Game, interface::Pointing};

const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);
const SIZE: [u32; 2] = [1920, 1080];
const NEAR_ENOUGH: f32 = 1e-4;
const A_PANEL: &str = r#"laurus = "scene"
version = 1

[entities.hud]
panel = { stands = "top-left", wide = 200.0, high = 100.0, opacity = 1.0 }
script = { file = "eases.rhai" }
"#;
const TURNED_BACK: &str = r#"laurus = "scene"
version = 1

[entities.hud]
panel = { stands = "top-left", wide = 200.0, high = 100.0, opacity = 1.0 }
script = { file = "eases.rhai", turns_back_at = 32 }
"#;
const EASES: &str = r#"
let frames = 0;
let turns_back_at = 0;
let refused = false;

fn each_frame(seconds) {
    frames += 1;

    if frames == 1 {
        me.fade(0.0, 1.0, "linear");
        slide(me, 120, -60, 1.0, "linear");

        try { me.grow(2.0, 1.0, "bounce"); } catch { refused = true; }
    }

    if frames == turns_back_at {
        me.fade(1.0, 1.0, "linear");
    }
}
"#;

fn ink(colour: [f32; 3], opacity: f32) -> [f32; 4] {
    let [red, green, blue] = colour;

    [red, green, blue, opacity]
}

fn playing(scene: &str) -> (Game, Entity) {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read("eases.rhai", EASES)
        .expect("a script");
    game.begin(&scene).expect("it begins");

    let hud = game
        .world
        .resource::<Known>()
        .entity(&Id::new("hud").expect("an id"))
        .expect("it is known");

    (game, hud)
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Seen {
    opacity: f32,
    at: [f32; 2],
}

fn seen(game: &mut Game, of: Entity) -> Seen {
    game.world
        .resource_scope(|world, mut interface: Mut<'_, Interface>| {
            interface.lays_out(world, SIZE, &|_| None);
            interface.draws(&ink);

            Seen {
                opacity: interface.drawn().corners[0].colour[3],
                at: interface.is_laid_in(of).expect("a panel").at,
            }
        })
}

fn since_the_start(game: &Game) -> f32 {
    game.world.resource::<Clock>().since_the_start.as_secs_f32()
}

fn as_eased(began: f32, now: f32) -> Seen {
    let share = (now - began).min(1.0);

    Seen {
        opacity: 1.0 - share,
        at: [120.0 * share, -60.0 * share],
    }
}

fn is_near(seen: Seen, meant: Seen) -> bool {
    (seen.opacity - meant.opacity).abs() < NEAR_ENOUGH
        && seen
            .at
            .iter()
            .zip(meant.at)
            .all(|(seen, meant)| (seen - meant).abs() < 0.5)
}

#[test]
fn a_panel_only_fades_where_a_person_asked_for_less_motion_and_scripts_are_told() {
    let (mut game, hud) = playing(A_PANEL);

    game.world.resource_mut::<Pointing>().moves_less = true;

    let began = since_the_start(&game);

    for _ in 0..4 {
        game.advance(A_SIXTIETH);
    }

    let now = seen(&mut game, hud);
    let meant = Seen {
        opacity: as_eased(began, since_the_start(&game)).opacity,
        at: [120.0, -60.0],
    };

    assert!(now.opacity > 0.5);
    assert!(
        is_near(now, meant) || now.at == meant.at,
        "{now:?} {meant:?}"
    );
    assert!(asks_for_less_motion(&game.world));
}

#[test]
fn a_script_fades_and_moves_a_panel_over_frames_and_paused_time_holds_it() {
    let (mut game, hud) = playing(A_PANEL);

    let began = since_the_start(&game);
    let authored = seen(&mut game, hud);

    for _ in 0..30 {
        game.advance(A_SIXTIETH);
    }

    let half_way = seen(&mut game, hud);
    let half_way_meant = as_eased(began, since_the_start(&game));

    game.world.resource_mut::<Clock>().is_paused = true;

    for _ in 0..30 {
        game.advance(A_SIXTIETH);
    }

    let paused = seen(&mut game, hud);

    game.world.resource_mut::<Clock>().is_paused = false;

    for _ in 0..60 {
        game.advance(A_SIXTIETH);
    }

    let done = seen(&mut game, hud);

    assert_eq!(
        authored,
        Seen {
            opacity: 1.0,
            at: [0.0; 2]
        }
    );
    assert!(
        is_near(half_way, half_way_meant),
        "{half_way:?} {half_way_meant:?}"
    );
    assert_eq!(paused, half_way);
    assert_eq!(
        done,
        Seen {
            opacity: 0.0,
            at: [120.0, -60.0]
        }
    );
    assert_eq!(
        game.world.get::<Panel>(hud).map(|panel| panel.opacity),
        Some(1.0)
    );
    assert_eq!(
        script_keeps_the(&game.world, hud, "refused"),
        Some(Said::Flag(true))
    );
}

#[test]
fn a_fade_a_script_turns_back_mid_way_turns_from_where_it_stands() {
    let (mut game, hud) = playing(TURNED_BACK);

    let mut opacities = Vec::new();

    for _ in 0..90 {
        game.advance(A_SIXTIETH);
        opacities.push(seen(&mut game, hud).opacity);
    }

    let [before, turned, after] = [29, 30, 31].map(|frame| opacities[frame]);
    let a_frame = A_SIXTIETH.as_secs_f32();

    assert!(opacities[..30].is_sorted_by(|one, next| one > next));
    assert!(opacities[30..].is_sorted_by(|one, next| one < next));
    assert!(
        (before - turned).abs() < a_frame + NEAR_ENOUGH,
        "{before} {turned}"
    );
    assert!(
        (after - turned - (1.0 - turned) * a_frame).abs() < NEAR_ENOUGH,
        "{turned} {after}"
    );
    assert!(*opacities.last().expect("frames") < 1.0);
}

#[test]
fn a_script_takes_a_colour_by_what_it_means_as_whoever_plays_is_shown_it() {
    let mut game = Game::default();

    let scene = Scene::read(
        r#"laurus = "scene"
version = 1

[entities.danger]
style.otherwise = "danger-otherwise"
words = { says = "", colour = [1.0, 0.25, 0.0] }

[entities.danger-otherwise]
style = {}
words = { says = "", colour = [0.0, 0.25, 1.0] }

[entities.beacon]
decal = {}
script = { file = "warns.rhai" }
"#,
        game.registry(),
    )
    .expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read(
            "warns.rhai",
            r#"
let refused = 0;

fn each_frame(seconds) {
    me.decal.tint = find("danger").colour_seen("words");
    refused = 0;

    try { find("danger").colour_seen("panel"); } catch { refused += 1; }
    try { find("danger").colour_seen("lamp"); } catch { refused += 1; }
}
"#,
        )
        .expect("a script");
    game.begin(&scene).expect("it begins");

    let beacon = game
        .world
        .resource::<Known>()
        .entity(&Id::new("beacon").expect("an id"))
        .expect("it is known");

    let mut lit = |sees| {
        game.world.resource_mut::<Pointing>().sees = sees;
        game.advance(A_SIXTIETH);

        assert_eq!(
            script_keeps_the(&game.world, beacon, "refused"),
            Some(Said::Count(2))
        );

        game.world.get::<Decal>(beacon).expect("a decal").tint
    };

    assert_eq!(lit(Sees::AsItIsMade), [1.0, 0.25, 0.0]);
    assert_eq!(lit(Sees::Otherwise), [0.0, 0.25, 1.0]);
}
