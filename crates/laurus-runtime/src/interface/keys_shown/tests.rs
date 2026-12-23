use std::{sync::Arc, time::Duration};

use laurus_input::{Controls, Reads, Source};
use laurus_interface::{
    Around, Interface, Shows, Sign, SignToward, Speech, Tongue, Vocabulary, Words,
};
use laurus_platform::{
    Event, Key, Lean, PadButton, PadId, PadModel, Position, Press, Side, Size, WiredPad,
};
use laurus_render::Area;

use super::{Pads, keys_of};
use crate::{
    game::{Bound, Game, Taped},
    interface::Pointing,
    verbs::SCRIPTED,
};

const PAD: PadId = PadId(0);

fn asking(action: &'static str, reads: Reads) -> Game {
    let mut game = Game::default();

    game.world
        .resource_mut::<Bound>()
        .0
        .also_asks(SCRIPTED, action, reads);

    game
}

fn hears(game: &mut Game, event: Event) {
    game.hear(
        &[event],
        Area::whole(Size {
            width: 1920,
            height: 1080,
        }),
        &|_| None,
    );
}

fn presses(game: &mut Game, button: PadButton) {
    hears(
        game,
        Event::PadButton {
            pad: PAD,
            button,
            press: Press::Pressed,
        },
    );
}

fn letters(game: &Game, action: &str) -> Vec<String> {
    keys_of(&game.world, action)
        .expect("an action")
        .into_iter()
        .map(|shows| shows.letters)
        .collect()
}

fn pad_of(vendor: u16) -> WiredPad {
    WiredPad {
        model: PadModel {
            vendor,
            product: 1,
            version: 1,
        },
        name: "a pad".to_owned(),
        is_known: true,
    }
}

fn with_pads(vendors: &[u16]) -> Game {
    let mut game = asking(
        "open",
        Reads::button([Source::from(Key::KeyE), PadButton::South.into()]),
    );
    let there: Vec<WiredPad> = vendors.iter().map(|vendor| pad_of(*vendor)).collect();

    game.world.resource_mut::<Pointing>().pads = Pads::alike(&there);
    presses(&mut game, PadButton::East);

    game
}

#[test]
fn an_action_shows_the_key_until_a_pad_is_used_and_the_key_again_after_it() {
    let mut game = asking(
        "open",
        Reads::button([Source::from(Key::KeyE), PadButton::South.into()]),
    );
    let place = Sign::Place(SignToward::Down).letter().to_string();

    assert_eq!(letters(&game, "open"), ["E"]);

    presses(&mut game, PadButton::East);

    assert_eq!(letters(&game, "open"), [place.as_str()]);

    hears(
        &mut game,
        Event::PointerMoved {
            to: Position { x: 4.0, y: 4.0 },
        },
    );

    assert_eq!(letters(&game, "open"), [place.as_str()]);

    hears(
        &mut game,
        Event::Key {
            key: Key::KeyQ,
            press: Press::Pressed,
        },
    );

    assert_eq!(letters(&game, "open"), ["E"]);

    let leans = |up| Event::PadStick {
        pad: PAD,
        side: Side::Left,
        to: Lean { right: 0.0, up },
    };

    hears(&mut game, leans(0.2));

    assert_eq!(letters(&game, "open"), ["E"]);

    hears(&mut game, leans(0.9));

    assert_eq!(letters(&game, "open"), [place.as_str()]);
}

#[test]
fn an_action_bound_anew_shows_its_new_key_and_one_bound_to_nothing_says_so() {
    let mut game = asking("open", Reads::button([Key::KeyE]));
    let binds = |controls: &mut Controls, reads| {
        assert!(controls.bind(SCRIPTED, "open", reads));
    };

    binds(
        &mut game.world.resource_mut::<Bound>().0,
        Reads::button([Key::ArrowUp, Key::KeyG]),
    );

    assert_eq!(letters(&game, "open"), ["↑"]);

    presses(&mut game, PadButton::East);

    assert_eq!(letters(&game, "open"), ["↑"]);

    binds(
        &mut game.world.resource_mut::<Bound>().0,
        Reads::button::<Key>([]),
    );

    assert_eq!(letters(&game, "open"), ["Unbound"]);
    assert_eq!(keys_of(&game.world, "opens"), None);
}

#[test]
fn each_kind_of_pad_shows_its_buttons_as_they_are_written_on_it_and_several_kinds_by_their_place() {
    const MICROSOFT: u16 = 0x045e;
    const NINTENDO: u16 = 0x057e;
    const SONY: u16 = 0x054c;

    let place = Sign::Place(SignToward::Down).letter().to_string();
    let lettered = |letter: &str| Shows {
        letters: letter.to_owned(),
        around: Around::Disc,
        called: letter.to_owned(),
    };
    let shown = |vendors: &[u16]| keys_of(&with_pads(vendors).world, "open").expect("an action");

    assert_eq!(shown(&[MICROSOFT]), [lettered("A")]);
    assert_eq!(shown(&[NINTENDO, NINTENDO]), [lettered("B")]);

    for vendors in [&[][..], &[SONY], &[MICROSOFT, NINTENDO]] {
        let shown = shown(vendors);

        assert_eq!(shown.len(), 1);
        assert_eq!(shown[0].letters, place);
        assert_eq!(shown[0].called, "Pad South");
    }
}

#[test]
fn a_way_to_go_shows_its_keys_as_they_lie_and_a_whole_stick_as_one() {
    let [left, right, back, forward] = Source::four_ways_of(Side::Left);
    let keys = [Key::KeyA, Key::KeyD, Key::KeyS, Key::KeyW].map(Source::from);

    let mut game = asking(
        "go",
        Reads::way(
            [keys[0], left],
            [keys[1], right],
            [keys[2], back],
            [keys[3], forward],
        ),
    );

    assert_eq!(letters(&game, "go"), ["W", "A", "S", "D"]);

    presses(&mut game, PadButton::East);

    assert_eq!(letters(&game, "go"), [format!("L{}", Sign::Stick.letter())]);
}

#[test]
fn two_keys_together_are_both_shown_and_named() {
    let saves = Source::from(Key::ControlLeft).held_with(Key::KeyS.into());
    let game = asking("keep", Reads::button(saves));

    assert_eq!(letters(&game, "keep"), ["Ctrl", "+", "S"]);
}

#[test]
fn every_key_and_button_has_letters_and_a_name() {
    for sign_or_cap in [
        "Space",
        "ShiftRight",
        "MouseLeft",
        "MouseMiddle",
        "Mouse7",
        "WheelUp",
        "PenTip",
        "TabletButton3",
        "PadGuide",
        "PadLeftTrigger",
        "PadRightStick",
        "PadRightStickUp",
        "PadUp",
    ] {
        let source = Source::named(sign_or_cap).expect(sign_or_cap);
        let game = asking("does", Reads::button([source]));
        let shown = keys_of(&game.world, "does").expect("an action");

        assert_eq!(shown.len(), 1, "{sign_or_cap}");
        assert!(!shown[0].letters.is_empty(), "{sign_or_cap}");
        assert!(
            shown[0].called.is_ascii() && !shown[0].called.is_empty(),
            "{sign_or_cap}: {}",
            shown[0].called
        );
    }
}

#[test]
fn words_of_a_game_show_the_key_and_a_tape_shows_the_one_that_was_shown() {
    let shown = |game: &mut Game| -> usize {
        let words = game
            .world
            .spawn(Words {
                says: "{open}".to_owned(),
                ..Words::default()
            })
            .id();

        game.world.resource_scope(
            |world, mut interface: bevy_ecs::world::Mut<'_, Interface>| {
                interface.lays_out(world, [1920, 1080], &|_| None);
            },
        );

        let wide = game
            .world
            .resource::<Interface>()
            .is_laid_in(words)
            .expect("it is laid out")
            .size[0];

        game.world.despawn(words);

        wide as usize
    };
    let bound = || {
        asking(
            "open",
            Reads::button([Source::from(Key::ShiftRight), PadButton::South.into()]),
        )
    };
    let mut game = bound();

    let by_a_key = shown(&mut game);

    game.record();
    presses(&mut game, PadButton::East);
    game.advance(Duration::from_millis(16));

    let by_a_pad = shown(&mut game);
    let tape: Vec<Taped> = game.recorded();
    let mut again = bound();

    again.replay(&tape[0]);

    assert!(by_a_key > by_a_pad && by_a_pad > 0, "{by_a_key} {by_a_pad}");
    assert_eq!(shown(&mut again), by_a_pad);
}

#[test]
fn a_table_says_the_name_of_a_key_in_its_own_language() {
    const IN_FRENCH: &str = r#"
laurus = "words"
version = 1
engine.source = { space = "Espace", padsouth = "Bouton du bas" }
"#;

    let mut game = asking(
        "leap",
        Reads::button([Source::from(Key::Space), PadButton::South.into()]),
    );
    let french = Tongue {
        language: "fr",
        of_the_game: vec![Arc::new(Vocabulary::read(IN_FRENCH).expect("words"))],
        of_the_engine: None,
    };

    game.world
        .insert_resource(Speech::of(vec![french], None, [].into()).speaking(Some("fr")));

    let called = |game: &Game| keys_of(&game.world, "leap").expect("an action")[0].clone();

    assert_eq!(called(&game).letters, "Espace");

    presses(&mut game, PadButton::East);

    assert_eq!(called(&game).called, "Bouton du bas");
}
