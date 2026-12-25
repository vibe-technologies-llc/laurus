use bevy_ecs::hierarchy::ChildOf;
use laurus_interface::Choice;
use laurus_scene::Lamp;
use toml::Table;

use super::*;
use crate::{
    interface::{CARRIES, OPENED, PAGES},
    regions::with_the_regions,
    saves::{changes_in, comes_back_in, names_what_has_none, section_of},
    speech::engine::in_english,
};

const SATCHEL: &str = include_str!("../../../../../scenes/satchel.toml");
const ITS_SCRIPT: &str = include_str!("../../../../../scenes/scripts/satchel.rhai");
const WHERE_THE_SATCHEL_LIES: [(&str, [f32; 4]); 42] = [
    ("window", [508.0, 227.0, 904.0, 626.0]),
    ("tabs", [544.0, 263.0, 832.0, 56.0]),
    ("to-things", [544.0, 263.0, 196.0, 56.0]),
    ("to-settings", [750.0, 263.0, 196.0, 56.0]),
    ("to-notes", [956.0, 263.0, 196.0, 56.0]),
    ("to-help", [1162.0, 263.0, 196.0, 56.0]),
    ("things", [544.0, 341.0, 832.0, 420.0]),
    ("belt", [544.0, 341.0, 300.0, 420.0]),
    ("belt-said", [544.0, 341.0, 300.0, 34.0]),
    ("for-light-row", [544.0, 387.0, 300.0, 112.0]),
    ("for-light", [544.0, 387.0, 112.0, 112.0]),
    ("for-light-said", [674.0, 426.0, 170.0, 34.0]),
    ("for-drink-row", [544.0, 511.0, 300.0, 112.0]),
    ("for-drink", [544.0, 511.0, 112.0, 112.0]),
    ("for-drink-said", [674.0, 550.0, 170.0, 34.0]),
    ("for-any-row", [544.0, 635.0, 300.0, 112.0]),
    ("for-any", [544.0, 635.0, 112.0, 112.0]),
    ("for-any-said", [674.0, 674.0, 170.0, 34.0]),
    ("satchel", [892.0, 341.0, 484.0, 420.0]),
    ("satchel-said", [892.0, 341.0, 484.0, 34.0]),
    ("row-1", [892.0, 387.0, 484.0, 112.0]),
    ("slot-1", [892.0, 387.0, 112.0, 112.0]),
    ("slot-2", [1016.0, 387.0, 112.0, 112.0]),
    ("slot-3", [1140.0, 387.0, 112.0, 112.0]),
    ("slot-4", [1264.0, 387.0, 112.0, 112.0]),
    ("row-2", [892.0, 511.0, 484.0, 112.0]),
    ("slot-5", [892.0, 511.0, 112.0, 112.0]),
    ("slot-6", [1016.0, 511.0, 112.0, 112.0]),
    ("slot-7", [1140.0, 511.0, 112.0, 112.0]),
    ("slot-8", [1264.0, 511.0, 112.0, 112.0]),
    ("row-3", [892.0, 635.0, 484.0, 112.0]),
    ("slot-9", [892.0, 635.0, 112.0, 112.0]),
    ("slot-10", [1016.0, 635.0, 112.0, 112.0]),
    ("slot-11", [1140.0, 635.0, 112.0, 112.0]),
    ("slot-12", [1264.0, 635.0, 112.0, 112.0]),
    ("lantern", [550.0, 393.0, 100.0, 100.0]),
    ("potion", [898.0, 393.0, 100.0, 100.0]),
    ("bread", [1022.0, 393.0, 100.0, 100.0]),
    ("key", [1270.0, 393.0, 100.0, 100.0]),
    ("map", [1146.0, 517.0, 100.0, 100.0]),
    ("coin", [1270.0, 641.0, 100.0, 100.0]),
    ("told", [544.0, 783.0, 832.0, 34.0]),
];

fn with_a_script(scene: &str, file: &str, script: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(scene, game.registry()).expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read(file, script)
        .expect("a script");
    game.begin(&scene).expect("it begins");
    game.advance(A_SIXTIETH);

    game
}

fn with_the_satchel() -> Game {
    with_a_script(SATCHEL, "scripts/satchel.rhai", ITS_SCRIPT)
}

fn again_from(tape: &mut Game, with: impl Fn() -> Game) -> Game {
    let mut again = with();

    for taped in tape.recorded() {
        again.replay(&taped);
    }

    again
}

fn chosen(game: &Game, choice: &str) -> String {
    let of = entity(game, choice);

    game.world
        .get::<Choice>(of)
        .expect("a choice")
        .chosen
        .clone()
}

fn lies_in(game: &Game, thing: &str) -> String {
    let parent = game
        .world
        .get::<ChildOf>(entity(game, thing))
        .expect("it hangs from something")
        .parent();

    game.world
        .get::<Id>(parent)
        .expect("an id")
        .as_str()
        .to_owned()
}

fn is_shown(game: &Game, panel: &str) -> bool {
    game.world
        .resource::<Interface>()
        .is_laid_in(entity(game, panel))
        .is_some()
}

fn stands_on(game: &Game) -> String {
    let over = game.world.resource::<Interface>().over();

    over.and_then(|over| game.world.get::<Id>(over))
        .map(|id| id.as_str().to_owned())
        .unwrap_or_default()
}

fn is_in(game: &Game, context: &str) -> bool {
    game.world.resource::<Bound>().0.is_in(context)
}

fn points_at(game: &mut Game, of: &str) {
    let [x, y] = game
        .world
        .resource::<Interface>()
        .is_laid_in(entity(game, of))
        .unwrap_or_else(|| panic!("{of} is not laid out"))
        .middle()
        .map(f64::from);

    hears(
        game,
        &[Event::PointerMoved {
            to: Position { x, y },
        }],
    );
}

fn holds_the_pointer(game: &mut Game, press: Press) {
    hears(
        game,
        &[Event::PointerButton {
            button: Button::Left,
            press,
        }],
    );
}

fn presses(game: &mut Game, of: &str) {
    points_at(game, of);
    holds_the_pointer(game, Press::Pressed);
    holds_the_pointer(game, Press::Released);
}

fn types_the_key(game: &mut Game, pressed: Key) {
    taps(game, Modifiers::default(), pressed);
    hears(game, &[]);
}

fn types_with_control(game: &mut Game, pressed: Key) {
    hears(game, &[key(Key::ControlLeft, Press::Pressed)]);
    types_the_key(game, pressed);
    hears(game, &[key(Key::ControlLeft, Press::Released)]);
}

fn lumens(game: &Game) -> f32 {
    game.world
        .get::<Lamp>(entity(game, "light"))
        .expect("a lamp")
        .lumens
}

#[test]
fn the_satchel_is_gone_through_by_a_pointer_and_the_same_way_again_from_a_tape() {
    let mut game = with_the_satchel();

    game.record();
    presses(&mut game, "to-settings");

    assert!(is_shown(&game, "settings"));
    assert!(!is_shown(&game, "things"));

    presses(&mut game, "colour");

    assert!(is_shown(&game, "colours"));
    assert!(is_in(&game, OPENED));

    presses(&mut game, "amber");
    hears(&mut game, &[]);

    assert!(!is_shown(&game, "colours"));
    assert!(!is_in(&game, OPENED));
    assert_eq!(chosen(&game, "colour"), "amber");

    presses(&mut game, "bright");
    hears(&mut game, &[]);

    assert_eq!(chosen(&game, "strength"), "bright");
    assert_eq!(lumens(&game), 2600.0);

    presses(&mut game, "to-things");
    points_at(&mut game, "lantern");
    holds_the_pointer(&mut game, Press::Pressed);
    points_at(&mut game, "slot-5");

    assert!(
        game.world
            .resource::<Interface>()
            .carries()
            .is_some_and(|carried| carried == entity(&game, "lantern"))
    );

    holds_the_pointer(&mut game, Press::Released);
    hears(&mut game, &[]);

    assert_eq!(lies_in(&game, "lantern"), "slot-5");
    assert_eq!(says(&game, "told"), "Lantern: Slot 5.");
    assert_eq!(lumens(&game), 0.0);

    let again = again_from(&mut game, with_the_satchel);

    assert_eq!(chosen(&again, "colour"), "amber");
    assert_eq!(chosen(&again, "strength"), "bright");
    assert_eq!(lies_in(&again, "lantern"), "slot-5");
    assert_eq!(says(&again, "told"), "Lantern: Slot 5.");
}

#[test]
fn the_satchel_is_gone_through_by_keys_alone() {
    let mut game = with_the_satchel();

    assert!(is_in(&game, PAGES));

    types_with_control(&mut game, Key::Tab);

    assert_eq!(chosen(&game, "tabs"), "settings");
    assert_eq!(stands_on(&game), "colour");

    types_the_key(&mut game, Key::Enter);

    assert_eq!(stands_on(&game), "candle");

    hears(
        &mut game,
        &[
            key(Key::KeyV, Press::Pressed),
            Event::Typed { what: 'v' },
            key(Key::KeyV, Press::Released),
        ],
    );
    hears(&mut game, &[]);

    assert_eq!(stands_on(&game), "violet");

    types_the_key(&mut game, Key::Enter);

    assert_eq!(chosen(&game, "colour"), "violet");
    assert_eq!(stands_on(&game), "colour");

    types_the_key(&mut game, Key::Enter);
    types_the_key(&mut game, Key::ArrowUp);
    types_the_key(&mut game, Key::Escape);

    assert!(!is_shown(&game, "colours"));
    assert_eq!(chosen(&game, "colour"), "violet");

    types_with_control(&mut game, Key::PageUp);

    assert_eq!(chosen(&game, "tabs"), "things");

    assert_eq!(stands_on(&game), "lantern");

    types_the_key(&mut game, Key::ArrowRight);

    assert_eq!(stands_on(&game), "potion");
    assert!(is_in(&game, CARRIES));

    types_the_key(&mut game, Key::Enter);

    assert_eq!(says(&game, "told"), "Potion: where to?");

    types_the_key(&mut game, Key::ArrowDown);
    types_the_key(&mut game, Key::Enter);

    assert_eq!(lies_in(&game, "potion"), "slot-5");
    assert_eq!(stands_on(&game), "potion");

    types_the_key(&mut game, Key::KeyX);
    types_the_key(&mut game, Key::ArrowDown);
    types_the_key(&mut game, Key::Escape);

    assert_eq!(lies_in(&game, "potion"), "slot-5");
    assert_eq!(says(&game, "told"), "Potion stays where it was.");
    assert_eq!(stands_on(&game), "potion");
}

#[test]
fn the_satchel_is_gone_through_by_a_pad_alone() {
    let mut game = with_the_satchel();

    let taps = |game: &mut Game, buttons: &[PadButton]| {
        for button in buttons {
            taps_the_pad(game, *button);
        }
    };

    taps(&mut game, &[PadButton::RightShoulder]);

    assert_eq!(chosen(&game, "tabs"), "settings");

    taps(&mut game, &[PadButton::South, PadButton::Down]);

    assert_eq!(stands_on(&game), "ember");

    taps(&mut game, &[PadButton::East]);

    assert!(!is_shown(&game, "colours"));
    assert_eq!(chosen(&game, "colour"), "candle");

    taps(
        &mut game,
        &[PadButton::South, PadButton::Down, PadButton::South],
    );

    assert_eq!(chosen(&game, "colour"), "ember");

    taps(
        &mut game,
        &[PadButton::Down, PadButton::Left, PadButton::South],
    );

    assert_eq!(chosen(&game, "strength"), "dim");
    assert_eq!(lumens(&game), 250.0);

    taps(&mut game, &[PadButton::LeftShoulder]);

    assert_eq!(chosen(&game, "tabs"), "things");
    assert_eq!(stands_on(&game), "lantern");

    taps(&mut game, &[PadButton::Right, PadButton::West]);

    assert_eq!(says(&game, "told"), "Potion: where to?");

    taps(&mut game, &[PadButton::Left]);
    hears(&mut game, &[]);

    let refused = stands_on(&game);

    taps(&mut game, &[PadButton::South]);

    assert_eq!(refused, "for-light");
    assert_eq!(lies_in(&game, "potion"), "slot-1");

    taps(
        &mut game,
        &[
            PadButton::West,
            PadButton::Left,
            PadButton::Down,
            PadButton::South,
        ],
    );

    assert_eq!(lies_in(&game, "potion"), "for-drink");

    taps(&mut game, &[PadButton::West, PadButton::West]);

    assert_eq!(lies_in(&game, "potion"), "for-drink");
    assert_eq!(says(&game, "told"), "Potion stays where it was.");
}

#[test]
fn a_place_that_a_script_refuses_puts_back_what_is_set_down_there() {
    let mut game = with_the_satchel();

    presses(&mut game, "potion");
    presses(&mut game, "slot-2");
    hears(&mut game, &[]);

    assert_eq!(lies_in(&game, "potion"), "slot-1");
    assert_eq!(says(&game, "told"), "Potion stays where it was.");

    presses(&mut game, "potion");
    presses(&mut game, "slot-3");
    hears(&mut game, &[]);

    assert_eq!(lies_in(&game, "potion"), "slot-3");
}

#[test]
fn the_satchel_is_told_to_a_reader_and_gone_through_by_one() {
    let mut game = with_the_satchel();

    game.world.insert_resource(in_english().clone());

    let read = |game: &Game, name: &str| {
        reads_the_game(&game.world, "A game".into())
            .parts
            .into_iter()
            .find(|part| part.name == name && !matches!(part.is, Is::Words | Is::Group))
            .unwrap_or_else(|| panic!("no {name}"))
    };
    let asks = |game: &mut Game, name: &str, what: Asks| {
        let of = read(game, name).id;

        is_asked_of(&mut game.world, Asking { of, what });

        for _ in 0..3 {
            hears(game, &[]);
        }
    };

    assert_eq!(read(&game, "The lamp").is, Is::Tab { is_open: false });
    assert!(
        read(&game, "Potion")
            .described
            .contains("smells of cherries"),
        "{:?}",
        read(&game, "Potion")
    );
    assert!(read(&game, "Potion").described.contains("Can be picked up"));

    asks(&mut game, "Potion", Asks::ChoosesIt);

    assert_eq!(
        read(&game, "Belt, for a light").is,
        Is::Place { takes: Some(false) }
    );

    asks(&mut game, "Belt, for food or drink", Asks::ChoosesIt);

    assert_eq!(lies_in(&game, "potion"), "for-drink");

    asks(&mut game, "The lamp", Asks::ChoosesIt);
    asks(&mut game, "Its colour", Asks::ChoosesIt);

    assert!(matches!(
        read(&game, "Its colour").is,
        Is::Opens { is_open: true }
    ));
    assert_eq!(
        read(&game, "Candle").is,
        Is::Option {
            is_chosen: true,
            is_in_a_list: true
        }
    );

    asks(&mut game, "Moon", Asks::ChoosesIt);

    assert_eq!(chosen(&game, "colour"), "moon");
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
fn what_was_chosen_and_set_down_is_the_same_after_a_save_and_no_list_is_open() {
    let mut game = with_the_satchel();

    presses(&mut game, "coin");
    presses(&mut game, "slot-9");
    presses(&mut game, "to-settings");
    presses(&mut game, "colour");
    presses(&mut game, "gold");
    presses(&mut game, "colour");

    assert!(is_shown(&game, "colours"));

    let scene = Scene::read(SATCHEL, game.registry()).expect("a scene");
    let section = saved(&mut game, &scene);
    let mut back = Game::default();

    let changed = changes_in(&section, back.registry())
        .and_then(|changes| changes.made_to(scene))
        .expect("a scene");

    back.world
        .resource_mut::<Scripts>()
        .read("scripts/satchel.rhai", ITS_SCRIPT)
        .expect("a script");
    back.fill(&changed).expect("it is filled");
    comes_back_in(&mut back.world, &section);
    back.comes_to_life();
    hears(&mut back, &[]);

    assert_eq!(chosen(&back, "tabs"), "settings");
    assert_eq!(chosen(&back, "colour"), "gold");
    assert_eq!(lies_in(&back, "coin"), "slot-9");
    assert!(is_shown(&back, "settings"));
    assert!(!is_shown(&back, "colours"));
}

const A_LIST_IN_A_GAME: &str = r#"
    laurus = "scene"
    version = 1

    [entities.weather]
    panel = {}
    words.says = "Weather"
    choice = { chosen = "rain", tells = "weather" }
    button = {}
    script.file = "a.rhai"

    [entities.kinds]
    parent = "weather"
    panel = {}
    aside = {}

    [entities.rain]
    parent = "kinds"
    panel.rank = 1
    words.says = "Rain"
    option.means = "rain"
    button = {}

    [entities.snow]
    parent = "kinds"
    panel.rank = 2
    words.says = "Snow"
    option.means = "snow"
    button = {}

    [entities.heard]
    panel.stands = "top"
    words = {}
"#;

#[test]
fn an_open_list_keeps_letters_and_escape_from_the_game_and_a_choice_is_told_once() {
    let begins = || {
        with_a_script(
            A_LIST_IN_A_GAME,
            "a.rhai",
            r#"
            fn begins() { asks("menu", "Escape, KeyS"); }
            fn hears(what) {
                let heard = find("heard");

                heard.words.says += what;
            }
            fn each_frame(seconds) { if pressed("menu") { hears("menu "); } }
            fn told(what, with_it) { hears(what + "=" + me.choice.chosen + " "); }
            "#,
        )
    };

    let mut game = begins();

    presses(&mut game, "weather");
    hears(
        &mut game,
        &[
            key(Key::KeyS, Press::Pressed),
            Event::Typed { what: 's' },
            key(Key::KeyS, Press::Released),
        ],
    );
    hears(&mut game, &[]);

    assert_eq!(stands_on(&game), "snow");
    assert_eq!(says(&game, "heard"), "");

    types_the_key(&mut game, Key::Escape);

    assert!(!is_shown(&game, "kinds"));
    assert_eq!(says(&game, "heard"), "");

    types_the_key(&mut game, Key::Escape);

    assert_eq!(says(&game, "heard"), "menu ");

    presses(&mut game, "weather");
    presses(&mut game, "snow");
    hears(&mut game, &[]);
    presses(&mut game, "weather");
    presses(&mut game, "snow");
    hears(&mut game, &[]);

    assert_eq!(says(&game, "heard"), "menu weather=snow ");
}

#[test]
fn a_script_stands_on_a_button_and_chooses_it_as_whoever_plays_would() {
    let mut game = with_a_script(
        A_LIST_IN_A_GAME,
        "a.rhai",
        r#"
        fn begins() {
            me.choose();
            find("snow").stand_on();
        }
        "#,
    );

    hears(&mut game, &[]);

    assert!(is_shown(&game, "kinds"));
    assert_eq!(stands_on(&game), "snow");
}

#[test]
fn the_satchel_is_laid_out_to_the_point_where_it_was_before_rows_could_wrap() {
    let game = with_the_satchel();
    let interface = game.world.resource::<Interface>();

    for (id, [left, top, wide, high]) in WHERE_THE_SATCHEL_LIES {
        let rect = interface
            .is_laid_in(entity(&game, id))
            .unwrap_or_else(|| panic!("{id} is not laid out"));

        assert_eq!((rect.at, rect.size), ([left, top], [wide, high]), "{id}");
    }
}

const OVER_A_MENU: &str = r#"laurus = "scene"
version = 1

[entities.said]
words.says = ""

[entities.first]
script.file = "scripts/asks.rhai"
panel = { stands = "left", gap = 10.0, wide = 200.0 }

[entities.first-play]
parent = "first"
panel = { rank = 1, high = 50.0 }
button.tells = "first-play"

[entities.first-quit]
parent = "first"
panel = { rank = 2, high = 50.0 }
button.tells = "quit"

[entities.second]
script.file = "scripts/asks.rhai"
panel = { stands = "right", gap = 10.0, wide = 200.0 }

[entities.second-play]
parent = "second"
panel = { rank = 1, high = 50.0 }
button.tells = "second-play"

[entities.question]
script.file = "scripts/asks.rhai"
panel = { rank = 9, stands = "middle", wide = 200.0, keeps_to_itself = true, shown = false }

[entities.no]
parent = "question"
panel = { rank = 1, high = 50.0 }
button.tells = "no"
"#;

const ASKS: &str = r#"
fn stands_on(what, button) {
    let said = find("said");

    said.words.says = `${said.words.says} ${me.id}:${what}:${button.id}`;
}

fn told(what, button) {
    let question = find("question");

    if what == "quit" {
        question.panel.shown = true;
    }

    if what == "no" {
        question.panel.shown = false;
    }
}
"#;

fn with_a_question() -> Game {
    with_a_script(OVER_A_MENU, "scripts/asks.rhai", ASKS)
}

fn said(game: &Game) -> String {
    game.world
        .get::<Words>(entity(game, "said"))
        .expect("words")
        .says
        .split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn scripts_above_a_button_hear_once_as_it_comes_to_be_stood_on() {
    let mut game = with_a_question();

    tap(&mut game, Key::ArrowDown);

    assert_eq!(said(&game), "first:first-play:first-play");

    for _ in 0..5 {
        game.advance(A_SIXTIETH);
    }

    assert_eq!(said(&game), "first:first-play:first-play");

    tap(&mut game, Key::ArrowRight);

    assert_eq!(
        said(&game),
        "first:first-play:first-play second:second-play:second-play"
    );
}

#[test]
fn a_question_a_script_shows_holds_keys_pad_and_pointer_until_it_hides_it() {
    let mut game = with_a_question();

    tap(&mut game, Key::ArrowDown);
    tap(&mut game, Key::ArrowDown);
    tap(&mut game, Key::Enter);
    game.advance(A_SIXTIETH);
    game.advance(A_SIXTIETH);

    assert_eq!(stands_on(&game), "no");
    assert!(said(&game).ends_with("question:no:no"), "{}", said(&game));

    points_at(&mut game, "second-play");

    for press in [Press::Pressed, Press::Released] {
        game.world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::PointerButton {
                button: Button::Left,
                press,
            });
        game.world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::PadButton {
                pad: PadId(1),
                button: PadButton::Down,
                press,
            });
        game.advance(A_SIXTIETH);
    }

    assert_eq!(stands_on(&game), "no");
    assert!(!said(&game).ends_with("second-play"), "{}", said(&game));
    assert!(game.world.resource::<Bound>().0.is_in(INTERFACE));

    tap(&mut game, Key::Enter);
    game.advance(A_SIXTIETH);
    game.advance(A_SIXTIETH);

    assert_eq!(stands_on(&game), "first-quit");
    assert!(
        said(&game).ends_with("first:quit:first-quit"),
        "{}",
        said(&game)
    );
}

#[test]
fn a_button_despawned_while_it_is_held_down_leaves_nothing_hanging() {
    let mut game = with_a_question();

    tap(&mut game, Key::ArrowDown);

    game.world.resource_mut::<Bound>().0.hear(&Event::Key {
        key: Key::Enter,
        press: Press::Pressed,
    });
    game.advance(A_SIXTIETH);

    let play = entity(&game, "first-play");

    game.world.despawn(play);

    for _ in 0..3 {
        game.advance(A_SIXTIETH);
    }

    assert_eq!(stands_on(&game), "");
}
