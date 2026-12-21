use std::time::Duration;

use bevy_ecs::{entity::Entity, query::With, world::Mut};
use laurus_input::Player;
use laurus_interface::{
    Button as Pressable, Field, Interface, Panel, Rect, Scrolls, Slider, Words,
};
use laurus_platform::{Button, Event, Key, Modifiers, PadButton, PadId, Position, Press, Size};
use laurus_render::{Area, Seeable};
use laurus_scene::{Clock, Id, Known, Scene};
use laurus_script::{Faults, Scripts};

use super::{
    Chosen, INTERFACE, Pointing, Strokes, Unseen, hears_what_was_seen, looked_for, writes_at,
};
use crate::{
    game::{Bound, Game},
    preferences::Volumes,
};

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
            to: Position { x: 940.0, y: 346.0 },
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
    let mut game = Game::default();

    let scene = Scene::read(A_FORM, game.registry()).expect("a scene");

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
    game.world
        .resource_mut::<Strokes>()
        .hears(events, &|_| None);
    game.world
        .resource_mut::<Pointing>()
        .hears(events, WORLD_IN);

    for event in events {
        game.world.resource_mut::<Bound>().0.hear(event);
    }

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
