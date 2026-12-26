use std::sync::Arc;

use laurus_core::{Asking, Asks, Is, Reading};
use laurus_interface::{Field, Interface, Language, Speech, Stroke, Tongue, Vocabulary, Words};
use laurus_platform::{PadButton, Press};

use super::{
    A_SIXTIETH, Game, Keyboard, begins_typing_with_the_pad, entity, hears, is_asked_of, pad_event,
    pad_hears, reads_the_game, says, taps_the_pad, types_on_the_screen, with_a_form,
};

const LONG_ENOUGH_TO_HOLD: usize = 30;

fn speaking(game: &mut Game, language: Language, fonts: &[&str]) {
    let words =
        Vocabulary::read("laurus = \"words\"\nversion = 1\nhello = \"Hello\"\n").expect("a table");
    let tongue = Tongue {
        language,
        of_the_game: vec![Arc::new(words)],
        of_the_engine: None,
    };
    let fonts = fonts
        .iter()
        .map(|script| ((*script).to_owned(), format!("fonts/{script}.ttf")))
        .collect();

    game.world
        .insert_resource(Speech::of(vec![tongue], None, fonts).speaking(Some(language)));
}

fn with_a_form_in(language: Language, fonts: &[&str]) -> Game {
    let mut game = with_a_form();

    speaking(&mut game, language, fonts);
    game.advance(A_SIXTIETH);

    game
}

fn rows(game: &Game) -> Vec<String> {
    game.world.resource::<Keyboard>().rows_shown()
}

fn offered(game: &Game) -> Vec<String> {
    game.world.resource::<Keyboard>().offered()
}

fn moves_to(game: &mut Game, label: &str) {
    for _ in 0..40 {
        let Some(button) = game.world.resource::<Keyboard>().button_toward(label) else {
            return;
        };

        taps_the_pad(game, button);
    }

    panic!("{label} is not reached");
}

fn holds(game: &mut Game, button: PadButton) {
    pad_hears(game, pad_event(button, Press::Pressed));

    for _ in 0..LONG_ENOUGH_TO_HOLD {
        hears(game, &[]);
    }
}

fn lets_go(game: &mut Game, button: PadButton) {
    pad_hears(game, pad_event(button, Press::Released));
}

fn picks(game: &mut Game, form: &str) {
    for _ in 0..40 {
        if stood_on(game).as_deref() == Some(form) {
            return;
        }

        taps_the_pad(game, PadButton::Right);
    }

    panic!("{form} is not offered in {:?}", offered(game));
}

fn read(game: &Game) -> Reading {
    reads_the_game(&game.world, "A game".into())
}

fn stood_on(game: &Game) -> Option<String> {
    let reading = read(game);
    let on = reading.stands_on?;

    reading
        .parts
        .iter()
        .find(|part| part.id == on)
        .map(|part| part.name.clone())
}

fn typed(game: &Game) -> String {
    game.world
        .get::<Words>(entity(game, "name"))
        .map(|words| words.says.clone())
        .unwrap_or_default()
}

fn is_told(game: &Game, name: &str) -> bool {
    read(game).parts.iter().any(|part| part.name == name)
}

#[test]
fn each_alphabet_lays_its_letters_in_its_own_order_and_types_them_into_a_field() {
    let fonts = ["arabic", "hebrew", "devanagari", "thai"];
    let layers: [(Language, &[&str], &[&str]); 9] = [
        (
            "en",
            &["qwertyuiop", "asdfghjkl", "zxcvbnm"],
            &["q", "a", "m"],
        ),
        (
            "el",
            &["ςερτυθιοπ", "ασδφγηξκλ", "ζχψωβνμ"],
            &["ς", "α", "μ"],
        ),
        (
            "ru",
            &["йцукенгшщзхъ", "фывапролджэ", "ячсмитьбю"],
            &["й", "ф", "ю"],
        ),
        (
            "uk",
            &["йцукенгшщзхї", "фівапролджє", "ячсмитьбю"],
            &["ї", "і", "є"],
        ),
        (
            "ar",
            &["ضصثقفغعهخحجد", "شسيبلاتنمكط", "ئءؤرىةوزظذ"],
            &["ض", "ش", "ئ"],
        ),
        (
            "fa",
            &["ضصثقفغعهخحجچ", "شسیبلاتنمکگ", "ظطزرذدپو"],
            &["پ", "گ", "چ"],
        ),
        (
            "he",
            &["קראטוןםפ", "שדגכעיחלךף", "זסבהנמצתץ"],
            &["ק", "ש", "ז"],
        ),
        ("hi", &["ौैाीूबहगदजड़", "ोे्िुपरकतचट", "ंमनवलसयृ"], &["क", "म", "ा"]),
        (
            "th",
            &["ภถุึคตจขช", "ๆไำพะัีรนยบล", "ฟหกดเ้่าสวง", "ผปแอิืทมใฝ"],
            &["ก", "า", "ภ"],
        ),
    ];

    for (language, expected, typed) in layers {
        let mut game = with_a_form_in(language, &fonts);

        begins_typing_with_the_pad(&mut game);

        let rows = rows(&game);

        assert_eq!(rows[0], "1234567890", "{language}");
        assert_eq!(rows[1..rows.len() - 1], *expected, "{language}");
        assert_eq!(rows[rows.len() - 1], ",.", "{language}");

        types_on_the_screen(&mut game, typed);

        assert_eq!(says(&game, "name"), typed.concat(), "{language}");
    }
}

#[test]
fn a_shifted_page_stands_where_an_alphabet_has_one_and_is_left_after_one_letter() {
    let mut game = with_a_form_in("hi", &["devanagari"]);

    begins_typing_with_the_pad(&mut game);
    types_on_the_screen(&mut game, &["Shift", "अ", "क"]);

    assert_eq!(says(&game, "name"), "अक");

    let mut game = with_a_form_in("el", &[]);

    begins_typing_with_the_pad(&mut game);
    types_on_the_screen(&mut game, &["Shift", "Δ", "α"]);

    assert_eq!(says(&game, "name"), "Δα");

    let mut game = with_a_form_in("ar", &["arabic"]);

    begins_typing_with_the_pad(&mut game);

    assert!(!is_told(&game, "Shift"));
}

#[test]
fn one_key_goes_round_the_alphabets_from_the_language_to_latin_and_passes_over_what_has_no_font() {
    let mut game = with_a_form_in("ru", &[]);

    begins_typing_with_the_pad(&mut game);

    assert!(is_told(&game, "Keyboard on the screen, Cyrillic letters"));
    assert!(is_told(&game, "Latin letters"));

    types_on_the_screen(&mut game, &["ABC", "a"]);

    assert!(is_told(&game, "Keyboard on the screen, Latin letters"));

    types_on_the_screen(&mut game, &["ΑΒΓ", "α", "АБВ", "я"]);

    assert_eq!(says(&game, "name"), "aαя");
    assert!(is_told(&game, "Keyboard on the screen, Cyrillic letters"));

    let mut game = with_a_form_in("he", &[]);

    begins_typing_with_the_pad(&mut game);

    assert!(is_told(&game, "Keyboard on the screen, Latin letters"));
    assert!(is_told(&game, "Greek letters"));
    assert!(!is_told(&game, "Hebrew letters"));

    let mut game = with_a_form_in("th", &["hebrew"]);

    begins_typing_with_the_pad(&mut game);

    assert!(is_told(&game, "Keyboard on the screen, Latin letters"));

    types_on_the_screen(&mut game, &["ΑΒΓ", "АБВ", "אבג", "ש"]);

    assert_eq!(says(&game, "name"), "ש");
    assert!(is_told(&game, "Latin letters"));
}

#[test]
fn the_signs_and_back_keep_the_alphabet_that_was_shown() {
    let mut game = with_a_form_in("el", &[]);

    begins_typing_with_the_pad(&mut game);
    types_on_the_screen(&mut game, &["?123"]);

    assert!(is_told(&game, "Keyboard on the screen, Signs"));
    assert!(!is_told(&game, "Cyrillic letters"));

    types_on_the_screen(&mut game, &["!", "ΑΒΓ", "β"]);

    assert_eq!(says(&game, "name"), "!β");
}

#[test]
fn a_short_press_types_the_plain_letter_as_it_is_pressed() {
    let mut game = with_a_form();

    begins_typing_with_the_pad(&mut game);
    moves_to(&mut game, "e");
    pad_hears(&mut game, pad_event(PadButton::South, Press::Pressed));

    assert_eq!(says(&game, "name"), "e");

    lets_go(&mut game, PadButton::South);

    for _ in 0..LONG_ENOUGH_TO_HOLD {
        hears(&mut game, &[]);
    }

    assert_eq!(says(&game, "name"), "e");
    assert!(!game.world.resource::<Keyboard>().is_offering());
}

#[test]
fn a_held_letter_offers_its_marked_forms_and_letting_go_types_the_one_picked() {
    let mut game = with_a_form();

    game.record();
    begins_typing_with_the_pad(&mut game);
    types_on_the_screen(&mut game, &["r"]);
    moves_to(&mut game, "e");
    holds(&mut game, PadButton::South);

    assert_eq!(says(&game, "name"), "re");
    assert!(offered(&game).starts_with(&["è".to_owned(), "é".to_owned()]));
    assert_eq!(stood_on(&game).as_deref(), Some("e"));
    assert!(!is_told(&game, "1"));

    picks(&mut game, "é");

    assert_eq!(says(&game, "name"), "re");

    lets_go(&mut game, PadButton::South);

    assert_eq!(says(&game, "name"), "ré");
    assert!(offered(&game).is_empty());
    assert!(is_told(&game, "1"));
    assert_eq!(stood_on(&game).as_deref(), Some("e"));

    let tape = game.recorded();
    let stroked: Vec<Stroke> = tape
        .iter()
        .flat_map(|taped| taped.strokes.made().to_vec())
        .collect();

    assert_eq!(
        stroked,
        [
            Stroke::Letter('r'),
            Stroke::Letter('e'),
            Stroke::TakesBack {
                before: 1,
                after: 0
            },
            Stroke::Letter('é')
        ]
    );

    let mut again = with_a_form();

    for taped in &tape {
        again.replay(taped);

        assert!(!again.world.resource::<Keyboard>().is_up());
    }

    assert_eq!(says(&again, "name"), "ré");
}

#[test]
fn a_held_letter_let_go_of_with_no_form_picked_stays_as_it_was_typed() {
    let mut game = with_a_form();

    begins_typing_with_the_pad(&mut game);
    moves_to(&mut game, "a");
    holds(&mut game, PadButton::South);
    taps_the_pad(&mut game, PadButton::Right);
    taps_the_pad(&mut game, PadButton::Left);

    assert_eq!(stood_on(&game).as_deref(), Some("a"));

    lets_go(&mut game, PadButton::South);

    assert_eq!(says(&game, "name"), "a");
    assert!(offered(&game).is_empty());

    holds(&mut game, PadButton::South);
    taps_the_pad(&mut game, PadButton::Right);
    taps_the_pad(&mut game, PadButton::East);
    lets_go(&mut game, PadButton::South);

    assert_eq!(says(&game, "name"), "aa");
    assert!(game.world.resource::<Keyboard>().is_up());
}

#[test]
fn the_button_free_for_marked_letters_offers_them_at_once_and_types_only_what_is_picked() {
    let mut game = with_a_form();

    begins_typing_with_the_pad(&mut game);
    moves_to(&mut game, "n");
    pad_hears(&mut game, pad_event(PadButton::West, Press::Pressed));

    assert_eq!(offered(&game), ["ñ", "ń", "ň"]);
    assert_eq!(typed(&game), "");

    lets_go(&mut game, PadButton::West);

    assert_eq!(typed(&game), "");
    assert!(offered(&game).is_empty());

    pad_hears(&mut game, pad_event(PadButton::West, Press::Pressed));
    taps_the_pad(&mut game, PadButton::Left);
    lets_go(&mut game, PadButton::West);

    assert_eq!(says(&game, "name"), "ň");

    moves_to(&mut game, "k");
    pad_hears(&mut game, pad_event(PadButton::West, Press::Pressed));

    assert!(offered(&game).is_empty());
}

#[test]
fn a_shifted_letter_that_is_held_offers_capitals() {
    let mut game = with_a_form();

    begins_typing_with_the_pad(&mut game);
    types_on_the_screen(&mut game, &["Shift"]);
    moves_to(&mut game, "O");
    holds(&mut game, PadButton::South);

    assert_eq!(says(&game, "name"), "O");

    picks(&mut game, "Ö");
    lets_go(&mut game, PadButton::South);

    assert_eq!(says(&game, "name"), "Ö");

    types_on_the_screen(&mut game, &["Shift"]);
    moves_to(&mut game, "U");
    pad_hears(&mut game, pad_event(PadButton::West, Press::Pressed));
    picks(&mut game, "Ü");
    lets_go(&mut game, PadButton::West);

    assert_eq!(says(&game, "name"), "ÖÜ");

    types_on_the_screen(&mut game, &["b"]);

    assert_eq!(says(&game, "name"), "ÖÜb");
}

#[test]
fn a_marked_sign_takes_only_itself_back_from_the_letter_it_stands_on() {
    let mut game = with_a_form_in("hi", &["devanagari"]);

    begins_typing_with_the_pad(&mut game);
    types_on_the_screen(&mut game, &["क"]);
    moves_to(&mut game, "ा");
    holds(&mut game, PadButton::South);

    assert_eq!(says(&game, "name"), "का");

    picks(&mut game, "ॉ");
    lets_go(&mut game, PadButton::South);

    assert_eq!(says(&game, "name"), "कॉ");
}

#[test]
fn a_full_field_loses_nothing_to_a_marked_form_it_has_no_room_for() {
    let mut game = with_a_form();

    let name = entity(&game, "name");

    game.world.get_mut::<Field>(name).expect("a field").most = 1;
    begins_typing_with_the_pad(&mut game);
    types_on_the_screen(&mut game, &["x"]);
    moves_to(&mut game, "e");
    holds(&mut game, PadButton::South);
    picks(&mut game, "é");
    lets_go(&mut game, PadButton::South);

    assert_eq!(says(&game, "name"), "x");
}

#[test]
fn moving_before_a_letter_is_held_long_enough_offers_nothing() {
    let mut game = with_a_form();

    begins_typing_with_the_pad(&mut game);
    moves_to(&mut game, "e");
    pad_hears(&mut game, pad_event(PadButton::South, Press::Pressed));
    taps_the_pad(&mut game, PadButton::Right);

    for _ in 0..LONG_ENOUGH_TO_HOLD {
        hears(&mut game, &[]);
    }

    assert!(!game.world.resource::<Keyboard>().is_offering());
    assert_eq!(says(&game, "name"), "e");
}

#[test]
fn a_reader_is_told_the_letters_offered_by_name_and_picks_one() {
    let mut game = with_a_form();

    begins_typing_with_the_pad(&mut game);
    moves_to(&mut game, "c");
    pad_hears(&mut game, pad_event(PadButton::West, Press::Pressed));

    let reading = read(&game);
    let form = reading
        .parts
        .iter()
        .find(|part| part.name == "č")
        .expect("the form is told");

    assert!(matches!(form.is, Is::Button));
    assert_eq!(form.says, "");

    is_asked_of(
        &mut game.world,
        Asking {
            of: form.id,
            what: Asks::ChoosesIt,
        },
    );
    game.advance(A_SIXTIETH);

    assert_eq!(says(&game, "name"), "č");
    assert!(offered(&game).is_empty());
    assert!(game.world.resource::<Interface>().typed_in().is_some());
}
