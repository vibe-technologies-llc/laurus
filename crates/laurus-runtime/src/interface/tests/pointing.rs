use laurus_interface::{Interface, Rect, Scrolls, Tick};
use laurus_platform::{Button, Event, Position, Press};
use laurus_scene::Scene;
use laurus_script::Scripts;

use super::{A_SIXTIETH, entity, hears, says};
use crate::game::Game;

const TWO_BUTTONS_AND_A_LIST: &str = r#"
    laurus = "scene"
    version = 1

    [entities.page]
    panel = {}

    [entities.heeds]
    parent = "page"
    panel = { rank = 1 }
    script.file = "heeds.rhai"

    [entities.first]
    parent = "heeds"
    panel = { wide = 300.0, high = 40.0 }
    button.tells = "pressed"
    tick = {}

    [entities.deaf]
    parent = "page"
    panel = { rank = 2 }
    script.file = "deaf.rhai"

    [entities.other]
    parent = "deaf"
    panel = { wide = 300.0, high = 40.0 }
    button.tells = "pressed"

    [entities.list]
    parent = "page"
    panel = { rank = 3, wide = 300.0, high = 100.0 }
    scrolls = {}

    [entities.tall]
    parent = "list"
    panel = { wide = 200.0, high = 400.0 }

    [entities.heard]
    panel.shown = false
    words = {}

    [entities.counted]
    panel.shown = false
    words = {}
"#;

fn with_two_buttons_and_a_list() -> Game {
    let mut game = Game::default();

    let scene = Scene::read(TWO_BUTTONS_AND_A_LIST, game.registry()).expect("a scene");
    let scripts = [
        (
            "heeds.rhai",
            r#"fn told(what, with_it, how) { let to = find("heard"); to.words.says += `[${how}]`; }"#,
        ),
        (
            "deaf.rhai",
            r#"fn told(what, with_it) { let to = find("counted"); to.words.says += "."; }"#,
        ),
    ];

    for (file, text) in scripts {
        game.world
            .resource_mut::<Scripts>()
            .read(file, text)
            .expect("a script");
    }

    game.begin(&scene).expect("it begins");
    game.advance(A_SIXTIETH);

    game
}

fn laid(game: &Game, id: &str) -> Rect {
    let of = entity(game, id);

    game.world
        .resource::<Interface>()
        .is_laid_in(of)
        .expect("it is laid")
}

fn moved_to([x, y]: [f32; 2]) -> Event {
    Event::PointerMoved {
        to: Position {
            x: f64::from(x),
            y: f64::from(y),
        },
    }
}

fn pointer(button: Button, press: Press) -> Event {
    Event::PointerButton { button, press }
}

fn clicks(game: &mut Game, button: Button, id: &str) {
    let at = laid(game, id).middle();

    hears(game, &[moved_to(at), pointer(button, Press::Pressed)]);
    hears(game, &[pointer(button, Press::Released)]);
    hears(game, &[]);
}

#[test]
fn a_second_press_and_a_double_press_are_told_to_who_asks_how_and_to_no_other() {
    let mut game = with_two_buttons_and_a_list();

    game.record();

    for id in ["first", "other"] {
        clicks(&mut game, Button::Left, id);
        clicks(&mut game, Button::Left, id);
        clicks(&mut game, Button::Right, id);
    }

    for _ in 0..3 {
        hears(&mut game, &[]);
    }

    let is_ticked = |game: &Game| {
        let of = entity(game, "first");

        game.world.get::<Tick>(of).expect("a tick").is_ticked
    };

    assert_eq!(says(&game, "heard"), "[][double][second]");
    assert_eq!(says(&game, "counted"), "..");
    assert!(!is_ticked(&game), "the second button turns no tick over");

    let mut again = with_two_buttons_and_a_list();

    for taped in game.recorded() {
        again.replay(&taped);
    }

    assert_eq!(says(&again, "heard"), says(&game, "heard"));
    assert_eq!(says(&again, "counted"), says(&game, "counted"));
}

#[test]
fn the_bar_of_a_list_is_dragged_by_the_pointer_and_the_same_way_again_from_a_tape() {
    let mut game = with_two_buttons_and_a_list();

    game.record();

    let list = laid(&game, "list");
    let on_the_bar = [list.at[0] + list.size[0] - 3.0, list.at[1] + 5.0];
    let at = |game: &Game| {
        let of = entity(game, "list");

        game.world.get::<Scrolls>(of).expect("a list").at
    };

    hears(
        &mut game,
        &[moved_to(on_the_bar), pointer(Button::Left, Press::Pressed)],
    );
    hears(&mut game, &[moved_to([on_the_bar[0] - 500.0, 1070.0])]);

    assert_eq!(at(&game), 300.0);

    hears(&mut game, &[pointer(Button::Left, Press::Released)]);
    hears(&mut game, &[moved_to(on_the_bar)]);

    assert_eq!(at(&game), 300.0);

    let mut again = with_two_buttons_and_a_list();

    for taped in game.recorded() {
        again.replay(&taped);
    }

    assert_eq!(at(&again), 300.0);
}
