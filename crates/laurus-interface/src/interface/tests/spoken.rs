use std::{ops::Range, sync::Arc};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};

use super::{SIZE, ink};
use crate::{
    emphasis::UNEMPHASISED,
    faces::{Faces, Inked, Line, Shaped, Unwritten},
    interface::{Interface, Stroke, Way},
    laid::Rect,
    parts::{Button, Field, Follows, Panel, Slider, Words},
    speech::{Lack, Language, Speech, Tongue, Unsaid, Vocabulary},
};

const ARABIC: &str = "arabic.ttf";
const HEBREW: &str = "hebrew.ttf";
const FEW_ARABIC: &[u8] = include_bytes!("../../speech/fonts/few-arabic.ttf");
const FEW_HEBREW: &[u8] = include_bytes!("../../speech/fonts/few-hebrew.ttf");

const IN_ENGLISH: &str = r#"
play = "Play"
name = "Your name"
gold = { one = "{coins} coin", other = "{coins} coins" }
"#;
const IN_ARABIC: &str = r#"
play = "لعب"
name = "اسمك"
gold = { one = "عملة", other = "{coins} عملة" }
"#;

fn tongue(language: Language, says: &str) -> Tongue {
    let words = Vocabulary::read(&format!("laurus = \"words\"\nversion = 1\n{says}"));

    Tongue {
        language,
        of_the_game: vec![Arc::new(words.expect("words"))],
        of_the_engine: None,
    }
}

fn speech() -> Speech {
    Speech::of(
        vec![tongue("ar", IN_ARABIC), tongue("en", IN_ENGLISH)],
        None,
        [
            ("arabic".to_owned(), ARABIC.to_owned()),
            ("hebrew".to_owned(), HEBREW.to_owned()),
        ]
        .into(),
    )
}

fn with_both_fonts() -> Interface {
    let mut interface = Interface::default();

    assert!(interface.give_font(ARABIC, FEW_ARABIC.to_vec()));
    assert!(interface.give_font(HEBREW, FEW_HEBREW.to_vec()));

    interface
}

fn speaks(world: &mut World, language: Language) {
    world.insert_resource(speech().speaking(Some(language)));
}

fn lies(interface: &mut Interface, world: &mut World, of: Entity) -> Rect {
    interface.lays_out(world, SIZE, &|_| None);

    interface.is_laid_in(of).expect("a panel")
}

fn mirrored(rect: &Rect, wide: f32) -> Rect {
    Rect {
        at: [wide - rect.at[0] - rect.size[0], rect.at[1]],
        size: rect.size,
    }
}

fn looked_up(key: &str) -> Words {
    Words {
        key: key.to_owned(),
        ..Words::default()
    }
}

fn shaped(says: &str) -> Arc<Shaped> {
    let mut faces = Faces::default();

    faces.give(ARABIC, FEW_ARABIC.to_vec());
    faces.give(HEBREW, FEW_HEBREW.to_vec());
    faces.follow_the_fonts_of(speech().fonts());

    let shaped = faces.shaped(&Line {
        says,
        font: "",
        size: 32.0,
        within: None,
        across: 0.0,
        emphasised: &UNEMPHASISED,
    });

    assert_eq!(faces.take_what_no_font_writes(), []);

    shaped
}

fn from_left_to_right<'a>(says: &'a str, parts: &[&'a str]) -> Vec<&'a str> {
    let shaped = shaped(says);
    let lies = |part: &str| {
        let begins = says.find(part).expect("a part of what is said");
        let of: Range<usize> = begins..begins + part.len();

        match shaped.spans(says, of)[..] {
            [span] => span.ends[0],
            ref spans => panic!("{part} lies in {spans:?}"),
        }
    };
    let mut parts = parts.to_vec();

    parts.sort_by(|one, other| lies(one).total_cmp(&lies(other)));

    parts
}

#[test]
fn arabic_and_hebrew_run_from_right_to_left_around_latin_and_digits_that_do_not() {
    assert_eq!(
        from_left_to_right("لديك 12 عملة", &["لديك", "1", "2", "عملة"]),
        ["عملة", "1", "2", "لديك"]
    );
    assert_eq!(
        from_left_to_right("הדלת Exit 7 פתוחה", &["הדלת", "Ex", "it", "7", "פתוחה"]),
        ["פתוחה", "Ex", "it", "7", "הדלת"]
    );
    assert_eq!(
        from_left_to_right(
            "Say שלום or مرحبا twice",
            &["Say", "שלום", "or", "مرحبا", "twice"]
        ),
        ["Say", "שלום", "or", "مرحبا", "twice"]
    );
    assert_eq!(
        from_left_to_right("\u{200f}\u{2068}Anna\u{2069}: 3", &["Anna", ":", "3"]),
        ["3", ":", "Anna"]
    );
}

#[test]
fn a_sign_of_another_font_stays_where_the_letters_of_its_word_run_to() {
    assert_eq!(
        from_left_to_right("أيها الغريب!", &["أيها", "الغريب", "!"]),
        ["!", "الغريب", "أيها"]
    );
    assert_eq!(
        from_left_to_right("(أيها) \"שלום\"؟", &["(", "أيها", ")", "שלום", "؟"]),
        ["؟", "שלום", ")", "أيها", "("]
    );
    assert_eq!(
        from_left_to_right("Say שלום! or not", &["Say", "שלום", "!", "or"]),
        ["Say", "שלום", "!", "or"]
    );
}

#[test]
fn arabic_letters_are_joined_to_the_ones_beside_them() {
    let wide = |says| shaped(says).size[0];

    let joined = wide("ععع");
    let apart = wide("ع\u{200c}ع\u{200c}ع");

    assert_ne!(joined, apart);
    assert!(wide("لا") < wide("ل") + wide("ا"));
}

#[test]
fn a_letter_no_font_has_is_told_of_once_for_its_script_and_one_that_is_not_seen_never() {
    let mut world = World::new();
    let mut interface = with_both_fonts();

    speaks(&mut world, "en");

    for says in ["שלום \u{2068}\u{200f}أ\u{2069}", "漢", "漢字", "ไทย"] {
        world.spawn(Words {
            says: says.to_owned(),
            ..Words::default()
        });
    }

    interface.lays_out(&mut world, SIZE, &|_| None);

    let mut told = interface.take_what_no_font_writes();

    told.sort_by_key(|one| one.script);

    assert_eq!(
        told,
        [
            Unwritten {
                letter: '漢',
                script: "Han"
            },
            Unwritten {
                letter: 'ไ',
                script: "Thai"
            },
        ]
    );

    interface.lays_out(&mut world, SIZE, &|_| None);

    assert_eq!(interface.take_what_no_font_writes(), []);
}

#[test]
fn the_font_of_a_script_is_asked_for_when_a_letter_of_it_is_shown_and_not_before() {
    let mut world = World::new();
    let mut interface = Interface::default();

    speaks(&mut world, "en");
    world.spawn(looked_up("play"));

    interface.lays_out(&mut world, SIZE, &|_| None);

    assert_eq!(interface.fonts_lacking(), [].into());

    speaks(&mut world, "ar");

    interface.lays_out(&mut world, SIZE, &|_| None);

    assert_eq!(interface.fonts_lacking(), [ARABIC.to_owned()].into());
    assert_eq!(interface.take_what_no_font_writes(), []);
}

#[test]
fn words_by_a_key_follow_the_language_and_words_as_they_are_written_do_not() {
    let mut world = World::new();
    let mut interface = with_both_fonts();

    let by_a_key = world.spawn(looked_up("play")).id();
    let as_written = world
        .spawn(Words {
            says: "play".to_owned(),
            ..Words::default()
        })
        .id();

    let mut wide = |language| {
        speaks(&mut world, language);

        [by_a_key, as_written].map(|of| lies(&mut interface, &mut world, of).size[0])
    };

    let english = wide("en");
    let arabic = wide("ar");

    assert_ne!(english[0], arabic[0]);
    assert_eq!(english[1], arabic[1]);
    assert_eq!(wide("en"), english);
}

#[test]
fn a_followed_number_is_a_value_the_words_name_and_one_that_is_gone_says_nothing() {
    let mut world = World::new();
    let mut interface = with_both_fonts();

    let follows = Follows {
        variable: "coins".to_owned(),
        ..Follows::default()
    };
    let gold = world.spawn(looked_up("gold")).id();
    let written = world
        .spawn(Words {
            says: "1 coin".to_owned(),
            ..Words::default()
        })
        .id();

    speaks(&mut world, "en");

    interface.follows([(gold, follows.shows(1.0))].into());

    let one = lies(&mut interface, &mut world, gold).size;

    assert_eq!(one, lies(&mut interface, &mut world, written).size);
    assert_eq!(interface.take_what_is_newly_unsaid(), []);

    interface.follows([(gold, follows.shows_nothing())].into());
    interface.lays_out(&mut world, SIZE, &|_| None);

    assert_ne!(
        interface.is_laid_in(gold).map(|rect| rect.size[0]),
        Some(one[0])
    );
}

#[test]
fn a_value_that_is_not_given_is_told_of_once_what_is_shown_was_given_its_values() {
    let mut world = World::new();
    let mut interface = Interface::default();

    speaks(&mut world, "en");
    world.spawn(looked_up("gold"));

    interface.lays_out(&mut world, SIZE, &|_| None);

    assert_eq!(interface.take_what_is_newly_unsaid(), []);

    interface.follows([].into());

    for told in [1, 0] {
        interface.lays_out(&mut world, SIZE, &|_| None);

        assert_eq!(interface.take_what_is_newly_unsaid().len(), told);
    }
}

#[test]
fn a_key_no_table_has_shows_what_is_written_or_itself_and_is_told_of_once() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let of_itself = world.spawn(looked_up("nowhere")).id();
    let written = world
        .spawn(Words {
            says: "Written".to_owned(),
            ..looked_up("nowhere")
        })
        .id();
    let plainly = ["nowhere", "Written"].map(|says| {
        world
            .spawn(Words {
                says: says.to_owned(),
                ..Words::default()
            })
            .id()
    });

    speaks(&mut world, "en");

    let mut wide = |of| lies(&mut interface, &mut world, of).size[0];

    assert_eq!([of_itself, written].map(&mut wide), plainly.map(&mut wide));
    assert_eq!(
        interface.take_what_is_newly_unsaid(),
        [Unsaid {
            key: "nowhere".to_owned(),
            lacks: Lack::Nowhere
        }]
    );
}

#[test]
fn a_row_begins_at_the_right_in_a_language_that_does_and_stands_across_the_screen() {
    let mut world = World::new();
    let mut interface = with_both_fonts();

    let row = world
        .spawn(Panel {
            holds: "across".to_owned(),
            stands: "bottom-left".to_owned(),
            apart: 30.0,
            gap: 10.0,
            within: 5.0,
            ..Panel::default()
        })
        .id();
    let [first, second] = [(1, 100.0), (2, 260.0)].map(|(rank, wide)| {
        world
            .spawn((
                Panel {
                    rank,
                    wide: Some(wide),
                    high: Some(50.0),
                    ..Panel::default()
                },
                Button::default(),
                ChildOf(row),
            ))
            .id()
    });

    let all = [row, first, second];
    let mut laid = |world: &mut World, language| {
        speaks(world, language);

        all.map(|of| lies(&mut interface, world, of))
    };

    let english = laid(&mut world, "en");
    let arabic = laid(&mut world, "ar");

    let wide = SIZE[0] as f32;

    assert_eq!(arabic, english.each_ref().map(|rect| mirrored(rect, wide)));
    assert!(arabic[1].at[0] > arabic[2].at[0]);

    world.get_mut::<Panel>(row).expect("a row").mirrors = false;

    assert_eq!(laid(&mut world, "ar"), english);
}

#[test]
fn a_game_with_no_words_by_a_key_is_laid_as_ever_whatever_language_is_asked_for() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let panel = world
        .spawn((
            Panel {
                stands: "left".to_owned(),
                ..Panel::default()
            },
            Words {
                says: "Score {coins} שלום".to_owned(),
                ..Words::default()
            },
        ))
        .id();

    let before = lies(&mut interface, &mut world, panel);

    world.insert_resource(Speech::default().speaking(Some("ar")));

    assert_eq!(lies(&mut interface, &mut world, panel), before);
    assert_eq!(interface.take_what_is_newly_unsaid(), []);
}

#[test]
fn a_slider_grows_from_the_right_where_it_is_mirrored_and_goes_the_way_it_is_pushed() {
    let mut world = World::new();
    let mut interface = with_both_fonts();

    let slider = world
        .spawn((
            Panel {
                wide: Some(400.0),
                high: Some(40.0),
                ..Panel::default()
            },
            Slider {
                least: 0.0,
                most: 10.0,
                step: 1.0,
                at: 5.0,
                ..Slider::default()
            },
            Button::default(),
        ))
        .id();
    let stands = |world: &World| world.get::<Slider>(slider).expect("a slider").at;

    speaks(&mut world, "ar");

    let rect = lies(&mut interface, &mut world, slider);
    let [_, middle] = rect.middle();

    interface.points_at(Some(rect.middle()));
    interface.moves(&mut world, Way::Left);

    assert_eq!(stands(&world), 6.0);

    interface.moves(&mut world, Way::Right);
    interface.moves(&mut world, Way::Right);

    assert_eq!(stands(&world), 4.0);

    interface.presses(&mut world, [rect.at[0] + 2.0, middle], true);

    assert_eq!(stands(&world), 10.0);
}

#[test]
fn a_field_begins_at_the_right_and_its_caret_goes_by_sight() {
    let mut world = World::new();
    let mut interface = with_both_fonts();

    let field = world
        .spawn((
            Panel {
                wide: Some(400.0),
                high: Some(40.0),
                ..Panel::default()
            },
            Field {
                hint_key: "name".to_owned(),
                ..Field::default()
            },
            Words::default(),
            Button::default(),
        ))
        .id();

    speaks(&mut world, "ar");

    let rect = lies(&mut interface, &mut world, field);

    interface.points_at(Some(rect.middle()));
    interface.chooses(&mut world);
    interface.lays_out(&mut world, SIZE, &|_| None);

    let caret = |interface: &mut Interface, world: &mut World| {
        interface.lays_out(world, SIZE, &|_| None);
        interface.draws(&ink);

        interface.writes_at().expect("a caret").caret.at[0]
    };

    let empty = caret(&mut interface, &mut world);

    for letter in "عمل".chars() {
        interface.types(&mut world, Stroke::Letter(letter));
    }

    let after = caret(&mut interface, &mut world);

    for letter in " Ab".chars() {
        interface.types(&mut world, Stroke::Letter(letter));
    }

    let after_latin = caret(&mut interface, &mut world);

    assert!(empty > rect.middle()[0] + 150.0);
    assert!(after < empty);
    assert!(after_latin > rect.at[0] && after_latin < empty);
    assert_eq!(interface.take_what_is_newly_unsaid(), []);
}

#[test]
fn words_are_inked_from_the_right_for_what_draws_without_an_interface() {
    let mut interface = Interface::default();

    let without_its_font = interface.inks("عمل", 24.0, &speech());

    assert_eq!(interface.fonts_lacking(), [ARABIC.to_owned()].into());
    assert!(interface.give_font(ARABIC, FEW_ARABIC.to_vec()));

    let arabic = interface.inks("عمل\nAb", 24.0, &speech());
    let latin = interface.inks("Ab", 24.0, &speech());
    let is_inked = |inked: &Inked| inked.pixels.iter().any(|pixel| pixel[3] > 200);
    let is_as_large_as_it_says = |inked: &Inked| {
        let [wide, high] = inked.size;

        inked.pixels.len() == (wide * high) as usize
    };

    assert_ne!(without_its_font.pixels, arabic.pixels);
    assert!(is_inked(&arabic) && is_inked(&latin));
    assert!(is_as_large_as_it_says(&arabic) && is_as_large_as_it_says(&latin));
    assert!(arabic.runs_left && !latin.runs_left);
    assert_eq!(interface.inks("", 24.0, &speech()).size[0], 0);
}
