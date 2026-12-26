use std::time::Duration;

use bevy_ecs::{entity::Entity, query::With, world::Mut};
use laurus_core::{Asking, Asks, Is, ReadId, Reading, Slid};
use laurus_input::Player;
use laurus_interface::{
    Button as Pressable, Field, Interface, Panel, Rect, Scrolls, Slider, Stroke, Words,
};
use laurus_platform::{
    Button, Event, Key, Modifiers, PadButton, PadId, Position, Press, Size, Surrounding,
};
use laurus_render::{Area, Seeable};
use laurus_scene::{Clock, Id, Known, Registry, Scene};
use laurus_script::{Faults, Scripts};

use super::{
    Chosen, INTERFACE, KEYBOARD, Keyboard, Pointing, Strokes, Unseen, hears_what_was_seen,
    looked_for, typed_with, writes_at,
};
use crate::{
    course::{Wish, Wished},
    game::{Bound, Game},
    preferences::Volumes,
    reading::{is_asked_of, reads_the_game},
    subtitles::TypedWith,
};

mod letters;
mod menus;
mod pointing;

const WORLD_IN: Area = Area {
    at: [0, 0],
    size: Size {
        width: 1920,
        height: 1080,
    },
};
const A_SIXTIETH: Duration = Duration::from_nanos(1_000_000_000 / 60 + 1);

fn with_the_sample_menu() -> Game {
    let mut game = Game::default();

    let menu: Scene = Scene::read(
        include_str!("../../../../scenes/menu.toml"),
        game.registry(),
    )
    .expect("a menu");

    game.world
        .resource_mut::<Scripts>()
        .read(
            "scripts/menu.rhai",
            include_str!("../../../../scenes/scripts/menu.rhai"),
        )
        .expect("a script");
    game.world
        .resource_mut::<Scripts>()
        .read(
            "scripts/choices.rhai",
            include_str!("../../../../scenes/scripts/choices.rhai"),
        )
        .expect("a script");
    game.begin(&menu).expect("it begins");

    game
}

fn tap(game: &mut Game, key: Key) {
    for press in [Press::Pressed, Press::Released] {
        game.world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::Key { key, press });
        game.advance(A_SIXTIETH);
    }

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

fn is_open(game: &Game) -> bool {
    let panel = game
        .world
        .resource::<Known>()
        .entity(&Id::new("panel").expect("an id"))
        .expect("it is known");

    game.world.get::<Panel>(panel).expect("a panel").shown
}

#[test]
fn the_sample_menu_is_gone_through_by_its_keys() {
    let mut game = with_the_sample_menu();

    assert!(!is_open(&game));

    tap(&mut game, Key::Escape);

    assert!(is_open(&game));
    assert!(game.world.resource::<Bound>().0.is_in(INTERFACE));

    for key in [
        Key::ArrowDown,
        Key::ArrowDown,
        Key::ArrowLeft,
        Key::ArrowLeft,
    ] {
        tap(&mut game, key);
    }

    let music = game
        .world
        .resource::<Volumes>()
        .of("music")
        .expect("a group");

    assert!((music - 0.9).abs() < 1e-5, "{music}");

    for key in [Key::ArrowUp, Key::Enter] {
        tap(&mut game, key);
    }

    assert!(!is_open(&game));
    assert!(!game.world.resource::<Bound>().0.is_in(INTERFACE));
}

#[test]
fn the_sample_menu_opens_the_settings_for_whoever_has_a_pointer_alone() {
    let mut game = with_the_sample_menu();

    tap(&mut game, Key::Escape);

    let settings = game
        .world
        .resource::<Known>()
        .entity(&Id::new("settings").expect("an id"))
        .expect("it is known");
    let [x, y] = game
        .world
        .resource::<Interface>()
        .is_laid_in(settings)
        .expect("it is laid out")
        .middle();

    game.world.resource_mut::<Pointing>().hears(
        &[Event::PointerMoved {
            to: Position {
                x: f64::from(x),
                y: f64::from(y),
            },
        }],
        WORLD_IN,
    );

    for press in [Press::Pressed, Press::Released] {
        game.world
            .resource_mut::<Bound>()
            .0
            .hear(&Event::PointerButton {
                button: Button::Left,
                press,
            });
        game.advance(A_SIXTIETH);
    }

    assert_eq!(game.world.resource::<Wished>().0, [Wish::OpenSettings]);
}

fn clicks(game: &mut Game, button: &str) {
    let entity = game
        .world
        .resource::<Known>()
        .entity(&Id::new(button).expect("an id"))
        .expect("it is known");
    let [x, y] = game
        .world
        .resource::<Interface>()
        .is_laid_in(entity)
        .expect("it is laid out")
        .middle();

    let moves = Event::PointerMoved {
        to: Position {
            x: f64::from(x),
            y: f64::from(y),
        },
    };

    for press in [Press::Pressed, Press::Released] {
        let button = Event::PointerButton {
            button: Button::Left,
            press,
        };

        game.hear(&[moves.clone(), button], WORLD_IN, &|_| None);
        game.advance(A_SIXTIETH);
    }

    game.advance(A_SIXTIETH);

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

#[test]
fn the_sample_menu_has_a_page_of_settings_and_keys_made_of_the_verbs() {
    let mut game = with_the_sample_menu();

    tap(&mut game, Key::Escape);
    clicks(&mut game, "choices");
    clicks(&mut game, "chosen-subtitles");

    let says = |game: &Game, id: &str| {
        let entity = game
            .world
            .resource::<Known>()
            .entity(&Id::new(id).expect("an id"))
            .expect("it is known");

        game.world.get::<Words>(entity).expect("words").says.clone()
    };

    assert_eq!(says(&game, "chosen-subtitles"), "Subtitles: Off");

    clicks(&mut game, "chosen-words");

    assert_eq!(says(&game, "chosen-words"), "Larger words: 125%");

    clicks(&mut game, "chosen-menu-key");

    for press in [Press::Pressed, Press::Released] {
        game.hear(
            &[Event::Key {
                key: Key::KeyM,
                press,
            }],
            WORLD_IN,
            &|_| None,
        );
        game.advance(A_SIXTIETH);
    }

    assert!(
        says(&game, "chosen-menu-key").ends_with("M, Unbound")
            || says(&game, "chosen-menu-key").contains('M')
    );

    clicks(&mut game, "chosen-back");
}

#[test]
fn a_scene_from_before_styles_is_held_and_written_as_it_was() {
    let mut game = with_the_sample_menu();

    let text = include_str!("../../../../scenes/menu.toml");
    let menu = Scene::read(text, game.registry()).expect("a scene");
    let now = game
        .world
        .resource_scope(|world, registry: Mut<'_, Registry>| Scene::of(world, &registry));

    for (id, written) in &menu.entities {
        let parts = &now.entities[id].parts;

        for (part, table) in &written.parts {
            let known = game.registry().part(part).expect("a part");

            for field in known.fields {
                assert_eq!(
                    known.within(&parts[part], field.name),
                    known.within(table, field.name),
                    "{id} {part} {}",
                    field.name
                );
            }
        }
    }

    assert!(
        now.entities
            .values()
            .all(|one| !one.parts.contains_key("wears"))
    );
}

#[test]
fn the_sample_menu_is_answered_by_the_pad_of_any_player_and_by_one_that_is_nobodys() {
    for pad in [1, 2, 3].map(PadId) {
        let mut game = with_the_sample_menu();

        let press = |game: &mut Game, pad: PadId, button: PadButton| {
            for press in [Press::Pressed, Press::Released] {
                game.world
                    .resource_mut::<Bound>()
                    .0
                    .hear(&Event::PadButton { pad, button, press });
                game.advance(A_SIXTIETH);
            }
        };

        game.world
            .resource_mut::<Bound>()
            .0
            .ask_for_players(Player::numbered(2).expect("a player"));

        for pad in [1, 2].map(PadId) {
            press(&mut game, pad, PadButton::Back);
        }

        tap(&mut game, Key::Escape);

        assert!(is_open(&game));

        press(&mut game, pad, PadButton::Down);
        press(&mut game, pad, PadButton::Up);
        press(&mut game, pad, PadButton::South);

        assert!(!is_open(&game), "{pad:?}");
    }
}

#[test]
fn a_button_is_chosen_where_the_pointer_presses_and_the_same_way_when_played_again() {
    let world_in = Area {
        at: [300, 100],
        size: Size {
            width: 1280,
            height: 720,
        },
    };
    let mut game = with_the_sample_menu();

    game.record();
    tap(&mut game, Key::Escape);
    game.world.resource_mut::<Pointing>().hears(
        &[Event::PointerMoved {
            to: Position { x: 940.0, y: 305.0 },
        }],
        world_in,
    );
    game.world
        .resource_mut::<Bound>()
        .0
        .hear(&Event::PointerButton {
            button: Button::Left,
            press: Press::Pressed,
        });
    game.advance(A_SIXTIETH);

    let chosen = game.world.resource::<Chosen>().clone();
    let over = game.world.resource::<Interface>().over();

    assert_eq!(chosen.0.len(), 1);
    assert_eq!(chosen.0.first().copied(), over);
    assert!(!is_open(&game));

    let mut again = with_the_sample_menu();

    for taped in game.recorded() {
        again.replay(&taped);
    }

    assert_eq!(*again.world.resource::<Chosen>(), chosen);
    assert!(!is_open(&again));
}

fn lowest_button(game: &mut Game) -> (Entity, Rect) {
    let world = &mut game.world;
    let mut buttons = world.query_filtered::<Entity, With<Pressable>>();

    let buttons: Vec<Entity> = buttons.iter(world).collect();
    let interface = world.resource::<Interface>();

    buttons
        .into_iter()
        .filter_map(|button| Some((button, interface.is_laid_in(button)?)))
        .max_by(|(_, one), (_, other)| one.at[1].total_cmp(&other.at[1]))
        .expect("a button")
}

#[test]
fn a_button_under_larger_words_is_chosen_where_it_stands_then_and_the_same_way_when_played_again() {
    let mut game = with_the_sample_menu();

    game.record();
    tap(&mut game, Key::Escape);

    let (_, as_made) = lowest_button(&mut game);

    game.world.resource_mut::<Pointing>().words_are_larger_by = 2.0;
    game.advance(A_SIXTIETH);

    let (lowest, larger) = lowest_button(&mut game);
    let [x, y] = larger.middle().map(f64::from);

    assert!(larger.size[1] > as_made.size[1]);
    assert!(!as_made.holds(larger.middle()));

    hears(
        &mut game,
        &[
            Event::PointerMoved {
                to: Position { x, y },
            },
            Event::PointerButton {
                button: Button::Left,
                press: Press::Pressed,
            },
        ],
    );

    assert_eq!(game.world.resource::<Chosen>().0, [lowest]);

    let mut again = with_the_sample_menu();

    for taped in game.recorded() {
        again.replay(&taped);
    }

    assert_eq!(again.world.resource::<Chosen>().0, [lowest]);
}

const A_FORM: &str = r#"
    laurus = "scene"
    version = 1

    [entities.form]
    panel = {}
    script.file = "a.rhai"

    [entities.name]
    parent = "form"
    panel = { rank = 1, wide = 300.0 }
    field = { hint = "Your name" }
    button.tells = "named"

    [entities.loud]
    parent = "form"
    panel = { rank = 2 }
    slider = { step = 0.01 }
    button.tells = "louder"

    [entities.named]
    panel.shown = false
    words = {}

    [entities.paused]
    panel.shown = false
    words = {}
"#;

fn with_a_form() -> Game {
    with_a_form_of(A_FORM)
}

fn with_a_form_of(form: &str) -> Game {
    let mut game = Game::default();

    let scene = Scene::read(form, game.registry()).expect("a scene");

    game.world
        .resource_mut::<Scripts>()
        .read(
            "a.rhai",
            r#"
            fn begins() { asks("menu", "KeyP, Escape"); }
            fn each_frame(seconds) {
                let paused = find("paused");

                if pressed("menu") { paused.words.says += "!"; }
            }
            fn told(what, with_it) {
                let named = find("named");

                if what == "named" { named.words.says = with_it.words.says; }
            }
            "#,
        )
        .expect("a script");
    game.begin(&scene).expect("it begins");
    game.advance(A_SIXTIETH);

    game
}

fn entity(game: &Game, id: &str) -> Entity {
    game.world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is known")
}

fn hears(game: &mut Game, events: &[Event]) {
    game.hear(events, WORLD_IN, &|_| None);

    game.advance(A_SIXTIETH);

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

fn key(key: Key, press: Press) -> Event {
    Event::Key { key, press }
}

fn says(game: &Game, id: &str) -> String {
    let of = entity(game, id);

    game.world.get::<Words>(of).expect("words").says.clone()
}

#[test]
fn what_is_typed_into_a_box_is_heard_by_nothing_else_and_typed_again_when_played_again() {
    let mut game = with_a_form();

    game.record();

    for pressed in [Key::ArrowDown, Key::Enter] {
        hears(&mut game, &[key(pressed, Press::Pressed)]);
        hears(&mut game, &[key(pressed, Press::Released)]);
    }

    hears(
        &mut game,
        &[
            key(Key::KeyP, Press::Pressed),
            Event::Typed { what: 'P' },
            key(Key::KeyP, Press::Released),
            Event::Typed { what: 'a' },
            key(Key::Enter, Press::Pressed),
        ],
    );

    let name = entity(&game, "name");

    assert_eq!(says(&game, "name"), "Pa");
    assert_eq!(game.world.resource::<Chosen>().0, [name]);

    for _ in 0..4 {
        hears(&mut game, &[]);
    }

    assert_eq!(game.world.resource::<Interface>().typed_in(), None);
    assert_eq!(says(&game, "paused"), "");
    assert_eq!(says(&game, "named"), "Pa");

    let mut again = with_a_form();

    for taped in game.recorded() {
        again.replay(&taped);
    }

    assert_eq!(says(&again, "name"), "Pa");
    assert_eq!(says(&again, "named"), "Pa");
}

#[test]
fn a_way_that_is_held_goes_on_by_itself_though_the_game_is_paused() {
    let mut game = with_a_form();

    game.world.resource_mut::<Clock>().is_paused = true;
    hears(&mut game, &[key(Key::ArrowDown, Press::Pressed)]);
    hears(&mut game, &[key(Key::ArrowDown, Press::Released)]);
    hears(&mut game, &[key(Key::ArrowDown, Press::Pressed)]);
    hears(&mut game, &[key(Key::ArrowDown, Press::Released)]);
    hears(&mut game, &[key(Key::ArrowRight, Press::Pressed)]);

    let loud = entity(&game, "loud");
    let at = |game: &Game| game.world.get::<Slider>(loud).expect("a slider").at;

    assert!((at(&game) - 0.01).abs() < 1e-6);

    for _ in 0..60 {
        hears(&mut game, &[]);
    }

    assert!((0.06..0.1).contains(&at(&game)), "{}", at(&game));
}

const SHIFT: Modifiers = Modifiers {
    shift: true,
    control: false,
    alt: false,
    logo: false,
};
const CONTROL: Modifiers = Modifiers {
    shift: false,
    control: true,
    ..SHIFT
};

fn taps(game: &mut Game, held: Modifiers, pressed: Key) {
    hears(
        game,
        &[
            Event::Modified(held),
            key(pressed, Press::Pressed),
            key(pressed, Press::Released),
            Event::Modified(Modifiers::default()),
        ],
    );
}

fn typed_again(game: &mut Game) -> Game {
    let mut again = with_a_form();

    for taped in game.recorded() {
        again.replay(&taped);
    }

    again
}

fn copied(game: &mut Game) -> Option<String> {
    game.world.resource_mut::<Interface>().take_what_is_copied()
}

#[test]
fn what_is_composed_copied_and_pasted_is_heard_again_from_a_tape_alone() {
    let mut game = with_a_form();

    game.record();

    for pressed in [Key::ArrowDown, Key::Enter] {
        taps(&mut game, Modifiers::default(), pressed);
    }

    let composing = |says: &str| Event::Composing {
        says: says.to_owned(),
        caret: Some([says.len(); 2]),
    };

    hears(&mut game, &[composing("ni")]);

    assert_eq!(says(&game, "name"), "");
    assert!(writes_at(&mut game.world, WORLD_IN).is_some());

    hears(
        &mut game,
        &[
            composing("niho"),
            Event::Written {
                says: "日本 go".to_owned(),
            },
        ],
    );
    taps(&mut game, CONTROL, Key::ArrowLeft);

    for _ in 0..2 {
        taps(&mut game, SHIFT, Key::ArrowLeft);
    }

    taps(&mut game, CONTROL, Key::KeyX);

    let cut = copied(&mut game);

    assert_eq!(cut.as_deref(), Some("本 "));

    taps(&mut game, CONTROL, Key::KeyV);

    assert!(
        game.world
            .resource_mut::<Strokes>()
            .takes_the_wish_to_paste()
    );

    game.world
        .resource_mut::<Strokes>()
        .pastes(&format!("{}\n", cut.expect("a text").repeat(2)));
    hears(&mut game, &[]);

    assert_eq!(says(&game, "name"), "日本 本  go");

    taps(&mut game, Modifiers::default(), Key::Enter);

    let again = typed_again(&mut game);

    assert_eq!(says(&again, "name"), "日本 本  go");
    assert_eq!(says(&again, "named"), "日本 本  go");
}

#[test]
fn an_input_method_is_told_what_a_field_says_and_takes_letters_back_out_of_it() {
    let mut game = with_a_form();

    game.record();

    for pressed in [Key::ArrowDown, Key::Enter] {
        taps(&mut game, Modifiers::default(), pressed);
    }

    let written = |says: &str| Event::Written {
        says: says.to_owned(),
    };

    hears(&mut game, &[written("にほん")]);

    let around = |game: &mut Game| {
        writes_at(&mut game.world, WORLD_IN)
            .expect("it is typed in")
            .around
    };

    assert_eq!(around(&mut game), Some(Surrounding::of("にほん", 9, 9)));

    hears(
        &mut game,
        &[
            Event::TakenBack {
                before: 3,
                after: 0,
            },
            written("日本"),
        ],
    );

    assert_eq!(says(&game, "name"), "日本");
    assert_eq!(around(&mut game), Some(Surrounding::of("日本", 6, 6)));
    assert_eq!(says(&typed_again(&mut game), "name"), "日本");

    let name = entity(&game, "name");

    game.world
        .get_mut::<Field>(name)
        .expect("a field")
        .is_secret = true;
    hears(&mut game, &[]);

    assert_eq!(around(&mut game), None);
}

#[test]
fn a_double_press_and_a_press_with_shift_choose_a_part_the_same_way_again_from_a_tape() {
    let mut game = with_a_form();

    game.record();

    for pressed in [Key::ArrowDown, Key::Enter] {
        taps(&mut game, Modifiers::default(), pressed);
    }

    hears(&mut game, &[]);

    let begins = writes_at(&mut game.world, WORLD_IN).expect("it is typed in");
    let press = |past: f64, held: Modifiers| {
        [
            Event::Modified(held),
            Event::PointerMoved {
                to: Position {
                    x: begins.caret.x + past,
                    y: begins.caret.y + begins.high / 2.0,
                },
            },
            Event::PointerButton {
                button: Button::Left,
                press: Press::Pressed,
            },
        ]
    };
    let letting_go = [Event::PointerButton {
        button: Button::Left,
        press: Press::Released,
    }];

    hears(&mut game, &press(2.0, Modifiers::default()));
    hears(&mut game, &letting_go);
    hears(
        &mut game,
        &[Event::Written {
            says: "one two".to_owned(),
        }],
    );

    for _ in 0..30 {
        hears(&mut game, &[]);
    }

    for _ in 0..2 {
        hears(&mut game, &press(8.0, Modifiers::default()));
        hears(&mut game, &letting_go);
    }

    taps(&mut game, CONTROL, Key::KeyC);

    assert_eq!(copied(&mut game).as_deref(), Some("one"));

    hears(&mut game, &[Event::Typed { what: '1' }]);

    for _ in 0..30 {
        hears(&mut game, &[]);
    }

    hears(&mut game, &press(0.0, SHIFT));
    hears(&mut game, &letting_go);
    hears(&mut game, &[Event::Typed { what: '!' }]);

    assert_eq!(says(&game, "name"), "! two");
    assert_eq!(says(&typed_again(&mut game), "name"), "! two");
}

fn selected(game: &mut Game) -> Option<String> {
    game.world
        .resource_scope(|world, mut interface: Mut<'_, Interface>| {
            interface.take_what_is_selected(world)
        })
}

#[test]
fn what_is_chosen_is_offered_as_the_selection_and_a_secret_never_is() {
    let mut game = with_a_form();

    for pressed in [Key::ArrowDown, Key::Enter] {
        taps(&mut game, Modifiers::default(), pressed);
    }

    hears(
        &mut game,
        &[Event::Written {
            says: "one two".to_owned(),
        }],
    );

    assert_eq!(selected(&mut game), None);

    taps(&mut game, CONTROL, Key::KeyA);

    assert_eq!(selected(&mut game).as_deref(), Some("one two"));
    assert_eq!(selected(&mut game), None);

    let name = entity(&game, "name");
    let mut field = game.world.get_mut::<Field>(name);

    field.as_mut().expect("a field").is_secret = true;
    taps(&mut game, CONTROL, Key::KeyA);

    assert_eq!(selected(&mut game), None);
}

#[test]
fn a_middle_press_over_a_field_pastes_the_selection_there_and_is_heard_again_from_a_tape_alone() {
    let mut game = with_a_form();

    game.record();

    for pressed in [Key::ArrowDown, Key::Enter] {
        taps(&mut game, Modifiers::default(), pressed);
    }

    hears(
        &mut game,
        &[
            Event::Written {
                says: "one two".to_owned(),
            },
            key(Key::Enter, Press::Pressed),
        ],
    );

    assert_eq!(game.world.resource::<Interface>().typed_in(), None);

    let name = entity(&game, "name");
    let field = game
        .world
        .resource::<Interface>()
        .is_laid_in(name)
        .expect("a field");
    let at = [field.at[0] + 1.0, field.middle()[1]];
    let middle = |press| Event::PointerButton {
        button: Button::Middle,
        press,
    };

    hears(
        &mut game,
        &[
            Event::PointerMoved {
                to: Position {
                    x: f64::from(at[0]),
                    y: f64::from(at[1]),
                },
            },
            middle(Press::Pressed),
        ],
    );

    let mut strokes = game.world.resource_mut::<Strokes>();

    assert!(strokes.takes_the_wish_to_paste_the_selection());
    assert!(!strokes.takes_the_wish_to_paste_the_selection());
    assert!(!strokes.takes_the_wish_to_paste());

    strokes.pastes_at(at, "a\nb ");
    hears(&mut game, &[middle(Press::Released)]);

    assert_eq!(says(&game, "name"), "a b one two");
    assert_eq!(game.world.resource::<Interface>().typed_in(), Some(name));
    assert_eq!(says(&typed_again(&mut game), "name"), "a b one two");
}

const A_DOOR: &str = r#"
    laurus = "scene"
    version = 1

    [entities.floor]
    place.at = [0.0, -0.5, 0.0]
    solid.size = [50.0, 1.0, 50.0]

    [entities.someone]
    person = { is_played = true }
    place = {}
    walker = {}

    [entities.eyes]
    parent = "someone"
    place.at = [0.0, 1.6, 0.0]
    view = {}

    [entities.door]
    place.at = [0.0, 1.6, -5.0]
    panel = { wide = 200.0, high = 60.0 }
    label.must_be_seen = true
    button.tells = "opened"
"#;

fn with_a_door() -> Game {
    let mut game = Game::default();

    let scene = Scene::read(A_DOOR, game.registry()).expect("a scene");

    game.begin(&scene).expect("it begins");

    game
}

#[test]
fn what_the_picture_hid_cannot_be_chosen_and_is_hidden_again_when_played_again() {
    let mut game = with_a_door();

    let door = entity(&game, "door");
    let presses = |game: &mut Game| {
        tap(game, Key::ArrowDown);
        tap(game, Key::Enter);
        tap(game, Key::Escape);

        game.world.resource::<Interface>().over()
    };
    let shows = |game: &mut Game, share: f32| {
        let seen = Seeable {
            whose: door.to_bits(),
            share,
        };

        hears_what_was_seen(&mut game.world, &[seen]);

        game.world.resource::<Unseen>().0.len()
    };

    for _ in 0..2 {
        game.advance(A_SIXTIETH);
    }

    let [sight] = looked_for(&mut game.world, WORLD_IN.size)[..] else {
        panic!("one door to look for");
    };

    assert_eq!(sight.whose, door.to_bits());
    assert!((sight.metres_ahead - 5.0).abs() < 1e-3, "{sight:?}");

    game.record();

    assert_eq!(shows(&mut game, 0.1), 1);
    assert_eq!(presses(&mut game), None);
    assert!(!game.world.resource::<Bound>().0.is_in(INTERFACE));

    assert_eq!(shows(&mut game, 0.4), 1, "half of it must be seen again");
    assert_eq!(shows(&mut game, 0.6), 0);
    assert_eq!(shows(&mut game, 0.4), 0);

    let hidden = game.recorded();
    let mut again = with_a_door();

    for taped in &hidden {
        again.replay(taped);
    }

    assert_eq!(again.world.resource::<Interface>().over(), None);
    assert_eq!(presses(&mut game), Some(door));
}

#[test]
fn a_list_alone_is_read_by_a_key_that_is_held_and_the_same_way_again_from_a_tape() {
    let begun = || {
        let mut game = Game::default();

        let scene = Scene::read(
            r#"
            laurus = "scene"
            version = 1

            [entities.list]
            panel = { wide = 300.0, high = 200.0 }
            scrolls.takes_the_keys = true

            [entities.long]
            parent = "list"
            panel.high = 2000.0
            "#,
            game.registry(),
        )
        .expect("a scene");

        game.begin(&scene).expect("it begins");

        game
    };
    let at = |game: &Game| {
        game.world
            .get::<Scrolls>(entity(game, "list"))
            .expect("a list")
            .at
    };

    let mut game = begun();

    game.record();
    hears(&mut game, &[key(Key::ArrowDown, Press::Pressed)]);

    assert_eq!(at(&game), 90.0);

    for _ in 0..60 {
        hears(&mut game, &[]);
    }

    let read = at(&game);

    assert!((600.0..900.0).contains(&read), "{read}");

    let mut again = begun();

    for taped in game.recorded() {
        again.replay(&taped);
    }

    assert_eq!(at(&again), read);
}

fn pad_event(button: PadButton, press: Press) -> Event {
    Event::PadButton {
        pad: PadId(1),
        button,
        press,
    }
}

fn pad_hears(game: &mut Game, event: Event) {
    game.hear(&[event], WORLD_IN, &|_| None);
    game.advance(A_SIXTIETH);

    let faults = &game.world.resource::<Faults>().0;

    assert!(faults.is_empty(), "{faults:?}");
}

fn taps_the_pad(game: &mut Game, button: PadButton) {
    for press in [Press::Pressed, Press::Released] {
        pad_hears(game, pad_event(button, press));
    }
}

fn begins_typing_with_the_pad(game: &mut Game) {
    taps_the_pad(game, PadButton::Down);
    taps_the_pad(game, PadButton::South);

    assert_eq!(
        game.world.resource::<Interface>().typed_in(),
        Some(entity(game, "name"))
    );
}

fn types_on_the_screen(game: &mut Game, labels: &[&str]) {
    for label in labels {
        for _ in 0..40 {
            let Some(button) = game.world.resource::<Keyboard>().button_toward(label) else {
                break;
            };

            taps_the_pad(game, button);
        }

        assert!(game.world.resource::<Keyboard>().is_up(), "{label}");
        assert_eq!(
            game.world.resource::<Keyboard>().button_toward(label),
            None,
            "{label}"
        );

        taps_the_pad(game, PadButton::South);
    }
}

#[test]
fn a_pad_that_chooses_a_field_brings_the_keyboard_and_types_into_it_and_the_tape_needs_none() {
    let mut game = with_a_form();

    game.record();
    begins_typing_with_the_pad(&mut game);

    let name = entity(&game, "name");
    let screen = game.world.resource::<Pointing>().screen;

    assert!(game.world.resource::<Keyboard>().is_up());
    assert!(game.world.resource::<Bound>().0.is_in(KEYBOARD));
    assert!(
        game.world
            .resource::<Keyboard>()
            .room_below(screen)
            .is_some_and(|room| (200.0..540.0).contains(&room))
    );

    assert_eq!(
        typed_with(&game.world, screen),
        game.world
            .resource::<Keyboard>()
            .room_below(screen)
            .map(|room_below| TypedWith {
                room_below,
                into: game.world.resource::<Interface>().is_laid_in(name),
            })
    );
    assert!(typed_with(&game.world, screen).is_some_and(|typed| typed.into.is_some()));

    types_on_the_screen(&mut game, &["Shift", "A", "b", "1"]);

    assert_eq!(says(&game, "name"), "Ab1");
    assert_eq!(game.world.resource::<Interface>().typed_in(), Some(name));

    pad_hears(&mut game, pad_event(PadButton::Start, Press::Pressed));

    assert_eq!(game.world.resource::<Chosen>().0, [name]);

    pad_hears(&mut game, pad_event(PadButton::Start, Press::Released));

    for _ in 0..3 {
        hears(&mut game, &[]);
    }

    assert_eq!(game.world.resource::<Interface>().typed_in(), None);
    assert!(!game.world.resource::<Keyboard>().is_up());
    assert_eq!(typed_with(&game.world, screen), None);
    assert!(!game.world.resource::<Bound>().0.is_in(KEYBOARD));
    assert!(game.world.resource::<Bound>().0.is_in(INTERFACE));
    assert_eq!(says(&game, "named"), "Ab1");

    let tape = game.recorded();
    let strokes: Vec<Stroke> = tape
        .iter()
        .flat_map(|taped| taped.strokes.made().to_vec())
        .collect();

    assert_eq!(
        strokes,
        [
            Stroke::Letter('A'),
            Stroke::Letter('b'),
            Stroke::Letter('1'),
            Stroke::Done
        ]
    );

    let mut again = with_a_form();

    for taped in &tape {
        again.replay(taped);

        assert!(!again.world.resource::<Keyboard>().is_up());
    }

    assert_eq!(says(&again, "name"), "Ab1");
    assert_eq!(says(&again, "named"), "Ab1");
    assert_eq!(again.world.resource::<Interface>().typed_in(), None);
}

fn with_a_form_of_lines() -> Game {
    let mut game = with_a_form();

    let name = entity(&game, "name");

    game.world.get_mut::<Field>(name).expect("a field").lines = 3;

    game
}

#[test]
fn a_pad_writes_a_new_line_only_in_a_field_that_has_several() {
    let mut game = with_a_form();

    begins_typing_with_the_pad(&mut game);

    let has_the_key = |game: &Game| {
        reads_the_game(&game.world, "A game".into())
            .parts
            .iter()
            .any(|part| part.name == "New line")
    };

    assert!(!has_the_key(&game));

    let mut game = with_a_form_of_lines();

    begins_typing_with_the_pad(&mut game);

    assert!(has_the_key(&game));

    types_on_the_screen(&mut game, &["a", "New line", "b"]);

    assert_eq!(says(&game, "name"), "a\nb");

    types_on_the_screen(&mut game, &["Done"]);

    assert_eq!(game.world.resource::<Interface>().typed_in(), None);
}

#[test]
fn enter_breaks_a_line_where_a_field_has_several_and_is_done_with_it_once_control_is_held() {
    let mut game = with_a_form_of_lines();

    let name = entity(&game, "name");
    let enters = |press| Event::Key {
        key: Key::Enter,
        press,
    };

    begins_typing_with_the_pad(&mut game);
    game.record();

    hears(
        &mut game,
        &[Event::Typed { what: 'a' }, enters(Press::Pressed)],
    );
    hears(
        &mut game,
        &[
            enters(Press::Released),
            Event::Written {
                says: "b\nc".into(),
            },
        ],
    );

    assert_eq!(says(&game, "name"), "a\nb\nc");
    assert_eq!(game.world.resource::<Interface>().typed_in(), Some(name));

    let control = Modifiers {
        control: true,
        ..Modifiers::default()
    };

    hears(
        &mut game,
        &[Event::Modified(control), enters(Press::Pressed)],
    );

    assert_eq!(game.world.resource::<Interface>().typed_in(), None);

    hears(
        &mut game,
        &[
            Event::Modified(Modifiers::default()),
            enters(Press::Released),
        ],
    );

    assert_eq!(says(&game, "name"), "a\nb\nc");
    assert_eq!(game.world.resource::<Interface>().typed_in(), None);
}

#[test]
fn a_press_of_a_key_never_brings_the_keyboard_on_the_screen() {
    let mut game = with_a_form();

    taps_the_pad(&mut game, PadButton::Down);
    taps(&mut game, Modifiers::default(), Key::Enter);

    let name = entity(&game, "name");
    let screen = game.world.resource::<Pointing>().screen;

    assert_eq!(game.world.resource::<Interface>().typed_in(), Some(name));
    assert!(!game.world.resource::<Keyboard>().is_up());
    assert!(!game.world.resource::<Bound>().0.is_in(KEYBOARD));
    assert_eq!(game.world.resource::<Keyboard>().room_below(screen), None);

    hears(&mut game, &[Event::Typed { what: 'k' }]);
    taps_the_pad(&mut game, PadButton::South);

    assert_eq!(says(&game, "name"), "k");
    assert!(!game.world.resource::<Keyboard>().is_up());
}

fn with_a_name_given(says: &str) -> Game {
    let mut game = with_a_form();

    let name = entity(&game, "name");

    game.world.entity_mut(name).insert(Words {
        says: says.to_owned(),
        ..Words::default()
    });
    game.advance(A_SIXTIETH);

    game
}

#[test]
fn east_deletes_and_on_an_empty_box_gives_back_what_stood_there_as_escape_does() {
    let mut game = with_a_name_given("Ann");

    begins_typing_with_the_pad(&mut game);
    types_on_the_screen(&mut game, &["x"]);

    assert_eq!(says(&game, "name"), "Annx");

    for _ in 0..4 {
        taps_the_pad(&mut game, PadButton::East);
    }

    assert_eq!(says(&game, "name"), "");
    assert!(game.world.resource::<Keyboard>().is_up());

    taps_the_pad(&mut game, PadButton::East);

    assert_eq!(says(&game, "name"), "Ann");
    assert_eq!(game.world.resource::<Interface>().typed_in(), None);
    assert!(game.world.resource::<Chosen>().0.is_empty());

    hears(&mut game, &[]);

    assert!(!game.world.resource::<Keyboard>().is_up());
    assert_eq!(says(&game, "named"), "");
}

#[test]
fn back_gives_back_what_stood_there_and_the_shoulders_move_the_caret() {
    let mut game = with_a_name_given("Ann");

    begins_typing_with_the_pad(&mut game);
    types_on_the_screen(&mut game, &["?123", "!"]);

    assert_eq!(says(&game, "name"), "Ann!");

    taps_the_pad(&mut game, PadButton::LeftShoulder);
    taps_the_pad(&mut game, PadButton::LeftShoulder);
    taps_the_pad(&mut game, PadButton::RightShoulder);
    types_on_the_screen(&mut game, &["ABC", "Shift", "Z"]);

    assert_eq!(says(&game, "name"), "AnnZ!");

    taps_the_pad(&mut game, PadButton::Back);

    assert_eq!(says(&game, "name"), "Ann");
    assert_eq!(game.world.resource::<Interface>().typed_in(), None);
    assert!(game.world.resource::<Chosen>().0.is_empty());
}

#[test]
fn a_secret_shows_dots_while_the_keyboard_types_it() {
    let mut game = with_a_form();

    let name = entity(&game, "name");
    let ink = |colour: [f32; 3], opacity: f32| {
        let [red, green, blue] = colour;

        [red, green, blue, opacity]
    };
    let drawn_at = |game: &mut Game| {
        game.world
            .resource_scope(|world, mut interface: Mut<'_, Interface>| {
                interface.lays_out(world, [1920, 1080], &|_| None);
                interface.draws(&ink);
            });

        game.world
            .resource::<Interface>()
            .drawn()
            .corners
            .iter()
            .map(|corner| corner.at)
            .collect::<Vec<_>>()
    };

    game.world
        .get_mut::<Field>(name)
        .expect("a field")
        .is_secret = true;
    begins_typing_with_the_pad(&mut game);
    types_on_the_screen(&mut game, &["Shift", "A", "b", "1"]);
    taps_the_pad(&mut game, PadButton::Start);
    hears(&mut game, &[]);

    assert_eq!(says(&game, "name"), "Ab1");

    let secret = drawn_at(&mut game);

    game.world
        .get_mut::<Field>(name)
        .expect("a field")
        .is_secret = false;
    game.world.get_mut::<Words>(name).expect("words").says = "•••".to_owned();

    assert!(!secret.is_empty());
    assert_eq!(drawn_at(&mut game), secret);
}

#[test]
fn what_is_taken_by_the_keyboard_is_not_heard_by_the_buttons_beneath() {
    let mut game = with_a_form();

    begins_typing_with_the_pad(&mut game);

    let loud = entity(&game, "loud");
    let before = game.world.get::<Slider>(loud).expect("a slider").at;

    for _ in 0..3 {
        taps_the_pad(&mut game, PadButton::Right);
    }

    assert_eq!(game.world.get::<Slider>(loud).expect("a slider").at, before);
    assert!(game.world.resource::<Chosen>().0.is_empty());
    assert_eq!(
        game.world.resource::<Interface>().typed_in(),
        Some(entity(&game, "name"))
    );
}

#[test]
fn a_field_low_on_the_screen_stays_in_sight_above_the_keyboard() {
    let low = A_FORM.replace(
        "[entities.form]\n    panel = {}",
        "[entities.form]\n    panel = { stands = \"bottom\" }",
    );
    let mut game = with_a_form_of(&low);

    let name = entity(&game, "name");
    let at_the_bottom = |game: &Game| {
        let field = game
            .world
            .resource::<Interface>()
            .is_laid_in(name)
            .expect("a field");

        field.at[1] + field.size[1]
    };

    hears(&mut game, &[]);

    let before = at_the_bottom(&game);

    begins_typing_with_the_pad(&mut game);
    hears(&mut game, &[]);

    let screen = game.world.resource::<Pointing>().screen;
    let room = game
        .world
        .resource::<Keyboard>()
        .room_below(screen)
        .expect("a keyboard");

    assert!(before > 1080.0 - room);
    assert!(at_the_bottom(&game) <= 1080.0 - room);

    taps_the_pad(&mut game, PadButton::Start);
    hears(&mut game, &[]);

    assert_eq!(at_the_bottom(&game), before);
}

#[test]
fn the_keyboard_follows_how_large_words_are_and_stays_on_the_screen() {
    let room = |larger: f32| {
        let mut game = with_a_form();

        game.world.resource_mut::<Pointing>().words_are_larger_by = larger;
        begins_typing_with_the_pad(&mut game);
        types_on_the_screen(&mut game, &["Shift", "W"]);

        assert_eq!(says(&game, "name"), "W");

        let screen = game.world.resource::<Pointing>().screen;

        game.world
            .resource::<Keyboard>()
            .room_below(screen)
            .expect("a keyboard")
    };

    let plain = room(1.0);
    let larger = room(2.0);

    assert!(larger > plain, "{larger} {plain}");
    assert!(larger < 1080.0, "{larger}");
}

#[test]
fn the_sample_menu_is_told_to_a_reader_and_gone_through_by_one() {
    let mut game = with_the_sample_menu();
    let read = |game: &Game| {
        let world = &game.world;

        world
            .resource::<Interface>()
            .reads(world, "A game".to_owned())
    };
    let named = |reading: &Reading, name: &str| {
        reading
            .parts
            .iter()
            .find(|part| part.name == name && !matches!(part.is, Is::Words))
            .unwrap_or_else(|| panic!("no {name} in {reading:?}"))
            .clone()
    };

    game.advance(A_SIXTIETH);

    let closed = read(&game);

    tap(&mut game, Key::Escape);

    let opened = read(&game);
    let music = named(&opened, "Music");

    assert_eq!(closed.parts, []);
    assert_eq!(named(&opened, "Go on").is, Is::Button);
    assert!(matches!(music.is, Is::Slider(Slid { most: 1.0, .. })));

    for asking in [
        Asking {
            of: music.id,
            what: Asks::SetsItTo(0.25),
        },
        Asking {
            of: named(&opened, "Go on").id,
            what: Asks::ChoosesIt,
        },
        Asking {
            of: ReadId(u64::MAX),
            what: Asks::ChoosesIt,
        },
    ] {
        is_asked_of(&mut game.world, asking);
    }

    let made = game.world.resource::<Strokes>().made().to_vec();

    game.advance(A_SIXTIETH);

    let volume = game.world.resource::<Volumes>().of("music");

    assert_eq!(volume, Some(0.25));
    assert!(!is_open(&game));
    assert_eq!(
        made,
        ["music", "go-on"]
            .map(|id| Id::new(id).expect("an id"))
            .into_iter()
            .zip([Asks::SetsItTo(0.25), Asks::ChoosesIt])
            .map(|(id, asks)| Stroke::AsksOf { id, asks })
            .collect::<Vec<_>>()
    );
}

#[test]
fn the_keyboard_on_the_screen_is_told_to_a_reader_and_typed_on_by_one() {
    let mut game = with_a_form();
    let is_told = |game: &Game, name: &str| {
        reads_the_game(&game.world, "A game".into())
            .parts
            .iter()
            .any(|part| part.name == name)
    };

    assert!(!is_told(&game, "Keyboard on the screen, Latin letters"));

    begins_typing_with_the_pad(&mut game);

    let presses = |game: &mut Game, name: &str| {
        let reading = reads_the_game(&game.world, "A game".into());
        let of = reading
            .parts
            .iter()
            .find(|part| part.name == name && !matches!(part.is, Is::Field(_)))
            .unwrap_or_else(|| panic!("no {name}"))
            .id;

        is_asked_of(
            &mut game.world,
            Asking {
                of,
                what: Asks::ChoosesIt,
            },
        );
        hears(game, &[]);

        let reading = reads_the_game(&game.world, "A game".into());

        assert_eq!(reading.stands_on, Some(of), "{name}");
    };

    assert!(is_told(&game, "Keyboard on the screen, Latin letters"));

    game.record();

    for key in [
        "Shift",
        "A",
        "b",
        "Signs",
        "Question mark",
        "Full stop",
        "Delete",
    ] {
        presses(&mut game, key);
    }

    assert_eq!(says(&game, "name"), "Ab?");
    assert!(is_told(&game, "Letters") && !is_told(&game, "Signs"));

    let before = reads_the_game(&game.world, "A game".into()).stands_on;

    taps_the_pad(&mut game, PadButton::Left);

    assert_ne!(
        reads_the_game(&game.world, "A game".into()).stands_on,
        before
    );

    let strokes: Vec<Stroke> = game
        .recorded()
        .iter()
        .flat_map(|taped| taped.strokes.made().to_vec())
        .collect();

    assert_eq!(strokes.len(), 5, "{strokes:?}");
}
