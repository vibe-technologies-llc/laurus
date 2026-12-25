use std::{collections::BTreeMap, sync::Arc};

use bevy_ecs::{hierarchy::ChildOf, world::World};
use laurus_fuzz::{Fuzzer, Verdict};

use crate::{
    emphasis::{Emphasis, Emphasised},
    faces::{Faces, Line},
    interface::Interface,
    marked::{Colours, Marking, Named, but_for_marks, marks_in},
    parts::{END, Field, GRID, MIDDLE, MOST_TYPED, Panel, Picture, START, WRAPS, Words},
    speech::{
        Lack, Language, Said, Saying, Speech, Tongue, Vocabulary,
        gettext::Catalogue,
        given::{Values, values_read, values_written},
        keys::Around,
        language::Form,
        made_up::MadeUp,
    },
    typed::{Caret, Composed, Written, after, before, put_in, word_after, word_at, word_before},
};

pub const FEW_LETTERS: &[u8] = include_bytes!("fuzzed/few-letters.ttf");
pub const FEW_SIGNS: &[u8] = include_bytes!("fuzzed/few-signs.ttf");
const SAYS: &str = "AVffi é1/2→ ffA";
const FONT: &str = "font.ttf";
const SIZE: [u32; 2] = [1920, 1080];
const A_WHOLE_SHEET_AND_WHAT_GOES_ON_IT: u64 = 1 << 30;
const ROOM: usize = 40;
const EVERY_EMPHASIS: Emphasis = Emphasis {
    leans: true,
    is_heavy: true,
    is_underlined: true,
    around: Around::Cap,
    colour: None,
};
const MOST_OF_A_TABLE: u64 = 1 << 26;
const SPOKEN: [Language; 3] = ["en", "ar", "fa"];
const A_TABLE: &str = r#"laurus = "words"
version = 1

[menu]
play = "Play {who}, {{again}}"

[coins]
have = { by = "coins", one = "{who} has {coins} coin", other = "{who} has {coins} coins" }
"#;
const ANOTHER_TABLE: &str = r#"laurus = "words"
version = 1
menu.play = "العب"
coins.have.zero = "لا شيء"
coins.have.other = "{coins} עוד"
"#;

fn ink(colour: [f32; 3], opacity: f32) -> [f32; 4] {
    let [red, green, blue] = colour;

    [red, green, blue, opacity]
}

fn shows(words: Words, wide: f32) -> (Panel, Words) {
    (
        Panel {
            wide: Some(wide),
            high: Some(200.0),
            ..Panel::default()
        },
        Words {
            says: SAYS.to_owned(),
            font: FONT.to_owned(),
            ..words
        },
    )
}

#[test]
fn a_font_of_any_bytes_writes_words_or_is_refused() {
    Fuzzer::of_bytes([FEW_LETTERS, FEW_SIGNS])
        .within(A_WHOLE_SHEET_AND_WHAT_GOES_ON_IT)
        .each(|bytes| {
            let mut world = World::new();
            let mut interface = Interface::default();

            if !interface.give_font(FONT, bytes.to_vec()) {
                return Verdict::REFUSED;
            }

            world.spawn(shows(Words::default(), 800.0));
            world.spawn(shows(
                Words {
                    wraps: true,
                    ..Words::default()
                },
                60.0,
            ));

            world.spawn((
                shows(Words::default(), 800.0),
                Emphasised::read([(SAYS, EVERY_EMPHASIS)]).1,
            ));

            interface.lays_out(&mut world, SIZE, &|_| None);
            interface.draws(&ink);

            for corner in &interface.drawn().corners {
                assert!(
                    corner
                        .at
                        .iter()
                        .chain(&corner.within)
                        .all(|part| part.is_finite()),
                    "{corner:?}"
                );
            }

            Verdict::Taken
        });
}

#[test]
fn words_of_any_letters_are_shaped_gone_through_and_written_into() {
    let mut faces = Faces::default();

    faces.give(FONT, FEW_LETTERS.to_vec());

    let faces = std::cell::RefCell::new(faces);

    Fuzzer::of_text(
        [
            "abאבגcd 👨‍👩‍👧e\u{301}🇵🇱z",
            "one,  two żółw\r\n\tthree",
            "नमस्ते ไทย 漢字\u{200d}",
        ],
        ["\u{2029}", "\u{202e}", "ﷺ", "👩🏽‍🚀", "\u{feff}", "ก็็็็็", "अ्"],
    )
    .no_larger_than(1 << 12)
    .texts(|says| {
        let mut faces = faces.borrow_mut();

        let places = [0, 1, says.len() / 2, says.len(), says.len() + 9, usize::MAX];

        faces.another_frame();

        for at in places {
            assert!(before(says, at) <= says.len() && says.is_char_boundary(before(says, at)));
            assert!(says.is_char_boundary(after(says, at)));
            assert!(says.is_char_boundary(word_before(says, at)));
            assert!(says.is_char_boundary(word_after(says, at)));
            assert!(says.get(word_at(says, at)).is_some());

            let caret = Caret {
                at,
                from: says.len() / 3,
            };
            let composed = Composed::of(says, Some([at, says.len() / 3]));
            let mut text = says.chars().take(ROOM).collect::<String>();
            let (_, emphasised) = Emphasised::read([
                (says.get(..at / 2).unwrap_or(says), Emphasis::default()),
                (says, EVERY_EMPHASIS),
            ]);

            let stands = put_in(&mut text, caret, says, ROOM);

            assert!(text.chars().count() <= ROOM && text.is_char_boundary(stands.at));

            for field in [(false, 1), (true, 1), (false, 4)].map(|(is_secret, lines)| Field {
                is_secret,
                lines,
                ..Field::default()
            }) {
                let words = Words {
                    says: text.clone(),
                    ..Words::default()
                };
                let written = Written::of(
                    &field,
                    Some(&words),
                    composed.as_ref().map(|composed| (stands.at, composed)),
                );
                let shaped = faces.shaped(&Line {
                    says: &written.words.says,
                    font: FONT,
                    size: 24.0,
                    within: written.is_of_lines().then_some(60.0),
                    across: 0.0,
                    emphasised: &emphasised,
                });

                let line = written.lines(&shaped, [0.0; 2]);
                let spans = written
                    .lit(&shaped, stands)
                    .into_iter()
                    .chain(written.underlined(&shaped));

                assert!(spans.flat_map(|span| span.ends).all(f32::is_finite));
                assert!(line.x_of(stands.at).is_finite());
                assert!(line.nearest_to([7.0, 40.0]) <= text.len());
                assert!(line.left_of(stands.at) <= text.len());
                assert!(
                    line.rows_on(stands.at, 1, 7.0)
                        .is_none_or(|at| at <= text.len())
                );
                assert!(
                    line.ends_of_the_row(stands.at)
                        .iter()
                        .all(|at| *at <= text.len())
                );

                if let Some(composed) = &composed {
                    assert!(composed.says.chars().count() <= MOST_TYPED);

                    written.caret_of(&shaped, composed);
                }
            }
        }

        Verdict::Taken
    });
}

#[test]
fn words_marked_in_any_way_are_read_into_what_is_shown_and_what_is_told() {
    Fuzzer::of_text(
        [
            "a <b>b <c warn>c</c></b> <<d",
            "<u><i></u></i> </c <c  > 1 < 2",
        ],
        ["<b>", "</c>", "<<", "<c warn>", ">"],
    )
    .texts(|text| {
        let colours = Colours::read("warn = [1, 0, 0]").expect("colours");
        let mut marking = Marking::over(Named::These(&colours));
        let mut shown = String::new();

        marking.reads(text, |piece, _| shown.push_str(piece));

        assert!(shown.len() <= text.len());

        marks_in(text);
        but_for_marks(text, str::to_owned);
        Colours::read(text);

        Verdict::Taken
    });
}

#[test]
fn a_table_of_any_words_is_said_in_any_language_or_refused() {
    let values = values_read("coins = 3\nwho = \"Anna\"").expect("values");

    Fuzzer::of_text(
        [A_TABLE, ANOTHER_TABLE],
        [
            "{",
            "}",
            "{{",
            "{who}",
            "other = \"\"",
            "by = \"\"",
            "[a.b]",
            "a.a.a.a.",
            "\\u2068",
            "\"\"\"",
        ],
    )
    .within(MOST_OF_A_TABLE)
    .texts(|text| {
        let Ok(words) = Vocabulary::read(text) else {
            return Verdict::REFUSED;
        };

        let words = Arc::new(words);
        let tongues = SPOKEN.map(|language| Tongue {
            language,
            of_the_game: vec![Arc::clone(&words)],
            of_the_engine: None,
        });
        let speech = Speech::of(tongues.into(), None, [].into());

        for asked in SPOKEN {
            let speech = speech.speaking(Some(asked));

            for key in words.keys() {
                let said = speech.says(key, &values);

                assert!(said.says.is_some(), "{key}");
                assert!(!said.lacks.contains(&Lack::Nowhere), "{key}");
                assert!(speech.says(key, &Values::new()).says.is_some());
            }
        }

        for key in words.keys() {
            assert!(words.says(key).is_some_and(|saying| match saying {
                Saying::Plain(_) => true,
                Saying::Counted { forms, .. } => !forms.is_empty(),
            }));
        }

        speech.incomplete();

        for made_up in MadeUp::ALL {
            let speech = speech.speaking(Some(made_up.language()));

            for key in words.keys() {
                assert!(speech.says(key, &values).says.is_some(), "{key}");
            }
        }

        Verdict::Taken
    });
}

#[test]
fn a_table_of_any_words_is_written_into_and_says_that_too_or_refuses() {
    let changes: BTreeMap<String, Said> = [
        ("menu.play", Said::Plain("Graj \"{who}\"\n".to_owned())),
        ("menu.more.words", Said::Plain("Więcej".to_owned())),
        (
            "coins.have",
            Said::Counted {
                by: None,
                forms: [
                    (Form::Few, "{coins} monety".to_owned()),
                    (Form::Other, "{coins} monet".to_owned()),
                ]
                .into(),
            },
        ),
    ]
    .map(|(key, said)| (key.to_owned(), said))
    .into();

    Fuzzer::of_text(
        [A_TABLE, ANOTHER_TABLE],
        [
            "\r\n",
            "[menu.more]",
            "[[coins]]",
            "more.words = 3",
            "\"menu.play\" = \"\"",
            "'''",
            "# a remark",
            "few = \"x\",",
            "{ }",
        ],
    )
    .within(MOST_OF_A_TABLE)
    .texts(|text| {
        let Ok(before) = Vocabulary::read(text) else {
            return Verdict::REFUSED;
        };
        let Ok(amended) = Vocabulary::amended(text, &changes, &[]) else {
            return Verdict::REFUSED;
        };

        let after = Vocabulary::read(&amended).expect("a table");

        for key in changes.keys() {
            assert!(after.says(key).is_some(), "{key}");
        }

        for key in before.keys().filter(|key| !changes.contains_key(*key)) {
            assert_eq!(before.says(key), after.says(key), "{key}");
        }

        assert_eq!(
            Vocabulary::amended(&amended, &changes, &[]).ok(),
            Some(amended)
        );

        Verdict::Taken
    });
}

#[test]
fn a_catalogue_of_any_text_is_read_and_written_as_the_same_and_brought_in_or_refused() {
    let words = Arc::new(Vocabulary::read(A_TABLE).expect("words"));
    let speech = Speech::of(
        vec![Tongue {
            language: "en",
            of_the_game: vec![words],
            of_the_engine: None,
        }],
        None,
        [].into(),
    );
    let keys = ["menu.play", "coins.have"].map(str::to_owned);

    let mut translated = speech.taken_out("pl", "A game", &keys, None);

    translated.entries[0].translated = vec!["Graj {who}".to_owned()];
    translated.entries[1].translated = ["a", "b", "c", "d"].map(str::to_owned).into();
    translated.entries[1].notes = vec![" Of gold.".to_owned()];
    translated.entries[1].worded_before = Some(translated.entries[0].worded.clone());

    Fuzzer::of_text(
        [
            speech.taken_out("en", "", &keys, None).written(),
            translated.written(),
        ],
        [
            "#, fuzzy\n",
            "#| msgid \"",
            "msgctxt \"",
            "msgid_plural \"",
            "msgstr[4] \"",
            "\\x7f",
            "\\177",
            "\\\\",
            "\"\n\"",
            "{",
        ],
    )
    .no_larger_than(1 << 14)
    .texts(|text| {
        let Ok(read) = Catalogue::read(text) else {
            return Verdict::REFUSED;
        };

        assert_eq!(Catalogue::read(&read.written()).ok().as_ref(), Some(&read));

        for language in SPOKEN {
            let brought = speech.brought_in(language, &read);

            if let Ok(table) = Vocabulary::amended(&Vocabulary::begun(), &brought.changes, &keys) {
                let table = Vocabulary::read(&table).expect("a table");

                assert_eq!(table.faults(), []);
                assert_eq!(table.keys().count(), brought.changes.len());
            }

            speech.taken_out(language, "A game", &keys, Some(&read));
        }

        Verdict::Taken
    });
}

#[test]
fn values_of_any_text_are_read_back_as_they_are_written_or_refused() {
    Fuzzer::of_text(
        ["coins = 3\nshare = 0.25\nwho = \"Anna\""],
        [
            "nan",
            "-0.0",
            "1e308",
            "0x7fffffffffffffff",
            "\"\"\"",
            "[a]",
            "'",
            "= 1\n",
        ],
    )
    .texts(|text| {
        let Some(values) = values_read(text) else {
            return Verdict::REFUSED;
        };

        assert_eq!(values_read(&values_written(&values)), Some(values));

        Verdict::Taken
    });
}

const LONGEST_FUZZED: f32 = 1e5;
const PICTURE_FILE: &str = "sheet.png";

fn word_at_byte(bytes: &[u8], at: usize) -> u32 {
    u32::from_le_bytes(std::array::from_fn(|index| {
        bytes.get(at + index).copied().unwrap_or_default()
    }))
}

fn length_at_byte(bytes: &[u8], at: usize) -> f32 {
    let length = f32::from_bits(word_at_byte(bytes, at));

    if length.is_finite() {
        length.abs().min(LONGEST_FUZZED)
    } else {
        0.0
    }
}

#[test]
fn rows_grids_and_sheets_of_any_numbers_are_laid_out_and_drawn() {
    Fuzzer::of_bytes([[1_u8; 48], [0x40; 48]]).each(|bytes| {
        let mut world = World::new();
        let mut interface = Interface::default();

        let holds = [WRAPS, GRID][usize::from(bytes.first().is_some_and(|byte| byte % 2 == 1))];
        let stands = [START, MIDDLE, END][usize::from(bytes.get(1).map_or(0, |byte| byte % 3))];

        let above = world
            .spawn(Panel {
                holds: holds.to_owned(),
                rows_stand: stands.to_owned(),
                columns: word_at_byte(bytes, 1) as i32,
                wide: Some(length_at_byte(bytes, 5)).filter(|wide| *wide > 1.0),
                gap: length_at_byte(bytes, 9),
                within: length_at_byte(bytes, 13),
                within_across: Some(length_at_byte(bytes, 17)),
                apart_across: Some(length_at_byte(bytes, 21)),
                ..Panel::default()
            })
            .id();

        for rank in 0..5 {
            world.spawn((
                Panel {
                    rank,
                    apart: length_at_byte(bytes, 25),
                    ..Panel::default()
                },
                Picture {
                    file: PICTURE_FILE.to_owned(),
                    columns: word_at_byte(bytes, 29),
                    rows: word_at_byte(bytes, 33),
                    frame: word_at_byte(bytes, 37),
                    turned: f32::from_bits(word_at_byte(bytes, 41)),
                    edge: length_at_byte(bytes, 44),
                    ..Picture::default()
                },
                ChildOf(above),
            ));
        }

        interface.lays_out(&mut world, SIZE, &|_| None);
        interface.give_picture(PICTURE_FILE, [64, 32]);
        interface.lays_out(&mut world, SIZE, &|_| None);
        interface.draws(&ink);

        for corner in &interface.drawn().corners {
            assert!(
                corner
                    .at
                    .iter()
                    .chain(&corner.within)
                    .all(|part| part.is_finite()),
                "{corner:?}"
            );
        }

        Verdict::Taken
    });
}
