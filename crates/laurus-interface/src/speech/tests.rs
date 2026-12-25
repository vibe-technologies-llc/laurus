use std::sync::Arc;

use super::{
    Fault, Form, Gap, Incomplete, Lack, Language, Saying, Speech, Tongue, Vocabulary, Wrong,
    given::{Given, Values},
    language::is_written_from_right_to_left,
    made_up::MadeUp,
};
use crate::error::Error;

const ENGLISH: &str = r#"laurus = "words"
version = 1

[menu]
play = "Play"
leave = "Leave"

[coins]
have = { one = "{who} has {coins} coin", other = "{who} has {coins} coins" }
"#;

const POLISH: &str = r#"laurus = "words"
version = 1

[menu]
play = "Graj"

[coins]
have.one = "{who} ma {coins} monetę"
have.few = "{who} ma {coins} monety"
have.many = "{who} ma {coins} monet"
have.other = "{who} ma {coins} monety"
"#;

const ARABIC: &str = r#"laurus = "words"
version = 1

[coins.have]
zero = "ليس لدى {who} عملات"
one = "لدى {who} عملة واحدة"
two = "لدى {who} عملتان"
few = "لدى {who} {coins} عملات"
many = "لدى {who} {coins} عملة"
other = "لدى {who} {coins} عملة"
"#;

fn read(text: &str) -> Arc<Vocabulary> {
    Arc::new(Vocabulary::read(text).expect("words"))
}

fn tongue(language: Language, text: &str) -> Tongue {
    Tongue {
        language,
        of_the_game: vec![read(text)],
        of_the_engine: None,
    }
}

fn speech(made_in: Option<Language>) -> Speech {
    Speech::of(
        vec![
            tongue("ar", ARABIC),
            tongue("en", ENGLISH),
            tongue("pl", POLISH),
        ],
        made_in,
        [].into(),
    )
}

fn coins(count: f64) -> Values {
    [
        ("who".to_owned(), Given::Text("Ada".to_owned())),
        ("coins".to_owned(), Given::number(count)),
    ]
    .into()
}

fn wrong_in(text: &str) -> Vec<(String, Wrong)> {
    Vocabulary::read(&format!("laurus = \"words\"\nversion = 1\n{text}"))
        .expect("words")
        .faults()
        .iter()
        .map(|Fault { key, wrong }| (key.clone(), *wrong))
        .collect()
}

#[test]
fn a_count_is_said_in_the_form_its_language_has_for_it() {
    let says = |language, count| {
        speech(None)
            .speaking(Some(language))
            .says("coins.have", &coins(count))
            .says
            .expect("words")
    };

    assert_eq!(says("en", 1.0), "Ada has 1 coin");
    assert_eq!(says("en", 1200.0), "Ada has 1,200 coins");

    assert_eq!(says("pl", 1.0), "Ada ma 1 monetę");
    assert_eq!(says("pl", 3.0), "Ada ma 3 monety");
    assert_eq!(says("pl", 12.0), "Ada ma 12 monet");
    assert_eq!(says("pl", 1.5), "Ada ma 1,5 monety");

    assert_eq!(says("ar", 0.0), "ليس لدى \u{2068}Ada\u{2069} عملات");
    assert_eq!(says("ar", 2.0), "لدى \u{2068}Ada\u{2069} عملتان");
    assert_eq!(says("ar", 7.0), "لدى \u{2068}Ada\u{2069} 7 عملات");
    assert_eq!(says("ar", 40.0), "لدى \u{2068}Ada\u{2069} 40 عملة");
}

#[test]
fn a_form_for_none_is_said_for_a_count_of_nothing_whether_or_not_the_language_counts_by_it() {
    let english = r#"laurus = "words"
version = 1
coins.have = { zero = "No coins", one = "{coins} coin", other = "{coins} coins" }
apples.have = { one = "{apples} apple", other = "{apples} apples" }
"#;
    let spanish = r#"laurus = "words"
version = 1
coins.have = { zero = "Sin monedas", one = "{coins} moneda", other = "{coins} monedas" }
"#;

    let speech = Speech::of(
        vec![tongue("en", english), tongue("es", spanish)],
        Some("en"),
        [].into(),
    );
    let says = |language, key, value: &str, count| {
        speech
            .speaking(Some(language))
            .says(key, &[(value.to_owned(), Given::number(count))].into())
            .says
            .expect("words")
    };

    assert_eq!(says("en", "coins.have", "coins", 0.0), "No coins");
    assert_eq!(says("en", "coins.have", "coins", -0.0), "No coins");
    assert_eq!(says("en", "coins.have", "coins", 1.0), "1 coin");
    assert_eq!(says("en", "coins.have", "coins", 0.5), "0.5 coins");
    assert_eq!(says("es", "coins.have", "coins", 0.0), "Sin monedas");
    assert_eq!(says("en", "apples.have", "apples", 0.0), "0 apples");
    assert!(speech.incomplete().iter().all(|what| !matches!(
        what.gap,
        Gap::WithoutForm {
            form: Form::Zero,
            ..
        }
    )));
}

#[test]
fn a_count_goes_by_the_first_number_it_names_or_by_the_one_it_says() {
    let forms = "one = \"{of} of {all}: one\", other = \"{of} of {all}: more\"";
    let text = format!(
        "laurus = \"words\"\nversion = 1\nfirst = {{ {forms} }}\nsaid = {{ by = \"all\", {forms} }}\n"
    );
    let speech = Speech::of(vec![tongue("en", &text)], None, [].into());

    let values: Values = [
        ("of".to_owned(), Given::number(1.0)),
        ("all".to_owned(), Given::number(9.0)),
    ]
    .into();

    assert_eq!(
        speech.says("first", &values).says.as_deref(),
        Some("1 of 9: one")
    );
    assert_eq!(
        speech.says("said", &values).says.as_deref(),
        Some("1 of 9: more")
    );
}

#[test]
fn a_key_one_language_lacks_is_said_in_the_one_the_game_was_made_in_then_english_then_any() {
    let lacking = |instead| {
        vec![Lack::SaidIn {
            language: "ar",
            instead,
        }]
    };

    let answer = speech(None)
        .speaking(Some("ar"))
        .says("menu.play", &Values::new());

    assert_eq!(answer.says.as_deref(), Some("Play"));
    assert_eq!(answer.lacks, lacking("en"));

    let answer = speech(Some("pl"))
        .speaking(Some("ar"))
        .says("menu.play", &Values::new());

    assert_eq!(answer.says.as_deref(), Some("Graj"));
    assert_eq!(answer.lacks, lacking("pl"));

    let answer = speech(Some("pl"))
        .speaking(Some("ar"))
        .says("menu.leave", &Values::new());

    assert_eq!(answer.says.as_deref(), Some("Leave"));

    let answer = speech(None).says("menu.nothing", &Values::new());

    assert_eq!(answer.says, None);
    assert_eq!(answer.lacks, [Lack::Nowhere]);
}

#[test]
fn a_language_no_table_is_of_is_not_spoken_and_lacks_nothing() {
    let asked = speech(Some("pl")).speaking(Some("ja"));

    assert_eq!(asked.language(), "pl");
    assert_eq!(asked.asked(), Some("ja"));
    assert_eq!(asked.says("menu.play", &Values::new()).lacks, []);

    let without_words = Speech::default().speaking(Some("ar"));

    assert_eq!(without_words.language(), "en");
    assert!(!without_words.runs_left());
    assert!(speech(None).speaking(Some("ar")).runs_left());
}

#[test]
fn a_value_that_is_not_given_is_shown_by_its_name_and_told_of() {
    let answer = speech(None).speaking(Some("en")).says(
        "coins.have",
        &[("coins".to_owned(), Given::number(1.0))].into(),
    );

    assert_eq!(answer.says.as_deref(), Some("{who} has 1 coin"));
    assert_eq!(
        answer.lacks,
        [Lack::Ungiven {
            name: "who".to_owned()
        }]
    );
}

#[test]
fn a_game_says_the_engines_words_in_its_own_way_and_what_it_leaves_is_the_engines() {
    let engine =
        "laurus = \"words\"\nversion = 1\nengine.done = \"Done\"\nengine.reset = \"Reset\"\n";
    let games = "laurus = \"words\"\nversion = 1\nengine.done = \"Gotowe\"\n";

    let speech = Speech::of(
        vec![
            Tongue {
                language: "en",
                of_the_game: Vec::new(),
                of_the_engine: Some(read(engine)),
            },
            tongue("pl", games),
        ],
        None,
        [].into(),
    )
    .speaking(Some("pl"));
    let says = |key| speech.says(key, &Values::new());

    assert_eq!(says("engine.done").says.as_deref(), Some("Gotowe"));
    assert_eq!(says("engine.reset").says.as_deref(), Some("Reset"));
    assert_eq!(says("engine.reset").lacks, []);

    assert_eq!(speech.language(), "en");
    assert_eq!(speech.as_it_says("engine.done").language(), "pl");
    assert_eq!(speech.keys().len(), 0);
}

#[test]
fn what_a_language_lacks_beside_the_others_is_told_whole() {
    let polish = "laurus = \"words\"\nversion = 1\nmenu.play = \"Graj {now}\"\ncoins.have = { one = \"{coins}\", other = \"{coins}\" }\nengine.done = \"Gotowe\"\n";
    let speech = Speech::of(
        vec![tongue("en", ENGLISH), tongue("pl", polish)],
        None,
        [].into(),
    );
    let gap = |key: &str, gap| Incomplete {
        language: "pl",
        key: key.to_owned(),
        gap,
    };

    let told = speech.incomplete();

    assert_eq!(
        told,
        [
            gap("coins.have", Gap::WithoutForm { form: Form::Few }),
            gap("coins.have", Gap::WithoutForm { form: Form::Many }),
            gap(
                "coins.have",
                Gap::LeavesOut {
                    name: "who".to_owned(),
                    beside: "en"
                }
            ),
            gap("menu.leave", Gap::Missing { instead: "en" }),
            gap(
                "menu.play",
                Gap::NamesAlone {
                    name: "now".to_owned(),
                    beside: "en"
                }
            ),
        ]
    );
    assert_eq!(
        told[3].to_string(),
        "`menu.leave` is said in `en` and not in `pl`"
    );
}

#[test]
fn a_key_that_makes_no_sense_is_left_out_and_told_of_and_the_rest_is_read() {
    let long = "a".repeat(super::MOST_BYTES_OF_WORDS / 512);
    let deep = format!("{}x = \"deep\"", "a.".repeat(20));

    assert_eq!(
        wrong_in(
            "a = 3\nb = { one = \"x\" }\nc = \"{\"\nd = \"fine\"\ne = { by = \"\", other = \"x\" }"
        ),
        [
            ("a".to_owned(), Wrong::NoText),
            ("b".to_owned(), Wrong::NoFormForTheOthers),
            ("c".to_owned(), Wrong::NamesNoValue),
            ("e".to_owned(), Wrong::CountsWhatIsNoName),
        ]
    );
    assert_eq!(
        wrong_in("a.b = \"x\"\n\"a.b\" = \"y\""),
        [("a.b".to_owned(), Wrong::SaidTwice)]
    );
    assert_eq!(
        wrong_in(&format!("a = \"{long}\"")),
        [("a".to_owned(), Wrong::TooLong)]
    );
    assert!(matches!(&wrong_in(&deep)[..], [(_, Wrong::TooDeep)]));
}

#[test]
fn what_is_no_table_of_words_or_was_written_by_a_newer_laurus_is_refused() {
    for text in [
        "",
        "menu.play = \"Play\"",
        "laurus = \"scene\"\nversion = 1",
        "laurus = \"words\"\nversion = 2",
        "laurus = \"words\"\nversion = 1\n[",
    ] {
        assert!(
            matches!(Vocabulary::read(text), Err(Error::NotWords { .. })),
            "{text}"
        );
    }
}

#[test]
fn a_key_holds_words_or_forms_and_a_table_of_other_names_holds_keys() {
    let words = read(
        "laurus = \"words\"\nversion = 1\n[a]\none = \"1\"\nother = \"n\"\n[b]\none = \"1\"\nlast = \"n\"\n",
    );

    assert!(matches!(words.says("a"), Some(Saying::Counted { .. })));
    assert!(matches!(words.says("b.one"), Some(Saying::Plain(_))));
    assert_eq!(words.keys().collect::<Vec<_>>(), ["a", "b.last", "b.one"]);
}

fn made_up(made_up: MadeUp, made_in: Language) -> Speech {
    speech(Some(made_in)).speaking(Some(made_up.language()))
}

fn letters(says: &str) -> usize {
    says.chars().count()
}

#[test]
fn a_made_up_language_is_accented_longer_and_bracketed_and_keeps_its_values_whole() {
    let english = speech(None);
    let accented = made_up(MadeUp::LongerAndAccented, "en");

    let says = |count| {
        accented
            .says("coins.have", &coins(count))
            .says
            .expect("words")
    };

    assert_eq!(says(1.0), "[Ada ĥåš 1 çöîñ öñé ţŵö]");
    assert_eq!(says(1200.0), "[Ada ĥåš 1,200 çöîñš öñé ţŵö]");
    assert_eq!(
        accented.says("coins.have", &Values::new()).says.as_deref(),
        Some("[{who} ĥåš {coins} çöîñš öñé ţŵö]")
    );

    for key in english.keys() {
        let plainly = letters(&english.says(key, &Values::new()).says.expect("words"));
        let longer = letters(&accented.says(key, &Values::new()).says.expect("words"));

        assert!(longer * 3 >= plainly * 4, "{key}: {plainly} {longer}");
    }

    let long = "It is well said that a market is a place where many people talk at once. ";
    let text = format!("laurus = \"words\"\nversion = 1\nlong = \"{long}\"\n");
    let long_words = Speech::of(vec![tongue("en", &text)], None, [].into());
    let longer = letters(
        &long_words
            .speaking(Some("en-XA"))
            .says("long", &Values::new())
            .says
            .expect("words"),
    );

    assert!(longer * 3 >= letters(long) * 4 && longer * 2 <= letters(long) * 3);
}

#[test]
fn a_made_up_language_counts_as_the_one_the_game_is_made_in_and_lacks_what_that_one_does() {
    let accented = made_up(MadeUp::LongerAndAccented, "pl");
    let says = |count| {
        accented
            .says("coins.have", &coins(count))
            .says
            .expect("words")
    };

    assert_eq!(says(3.0), "[Ada ɱå 3 ɱöñéţý öñé ţŵö]");
    assert_eq!(says(12.0), "[Ada ɱå 12 ɱöñéţ öñé ţŵö]");
    assert_eq!(says(1.5), "[Ada ɱå 1,5 ɱöñéţý öñé ţŵö]");
    assert_eq!(accented.language(), "pl");
    assert!(!accented.runs_left());

    let answer = accented.says("menu.leave", &Values::new());

    assert_eq!(answer.says.as_deref(), Some("[Ļéåṽé öñé]"));
    assert_eq!(
        answer.lacks,
        [Lack::SaidIn {
            language: "pl",
            instead: "en"
        }]
    );
}

#[test]
fn words_no_table_has_stay_as_they_are_in_a_made_up_language_and_empty_ones_stay_empty() {
    let accented = made_up(MadeUp::LongerAndAccented, "en");

    assert_eq!(accented.says("menu.nothing", &Values::new()).says, None);

    let empty = Speech::of(
        vec![tongue(
            "en",
            "laurus = \"words\"\nversion = 1\nnone = \"\"\n",
        )],
        None,
        [].into(),
    )
    .speaking(Some("en-XA"));

    assert_eq!(empty.says("none", &Values::new()).says.as_deref(), Some(""));
}

#[test]
fn a_made_up_language_that_runs_left_turns_each_word_and_the_layout_and_no_value() {
    let turned = made_up(MadeUp::TurnedAround, "en");

    assert!(turned.runs_left());
    assert_eq!(turned.language(), "en");
    assert_eq!(
        turned.says("coins.have", &coins(3.0)).says.as_deref(),
        Some(
            "\u{2068}Ada\u{2069} \u{200f}\u{202e}has\u{202c}\u{200f} 3 \u{200f}\u{202e}coins\u{202c}\u{200f}"
        )
    );

    let without_words = Speech::default().speaking(Some("ar-XB"));

    assert!(!without_words.runs_left());
}

#[test]
fn a_made_up_language_is_known_by_its_code_in_any_case_and_is_none_of_a_game() {
    assert_eq!(MadeUp::named("EN-xa"), Some(MadeUp::LongerAndAccented));
    assert_eq!(MadeUp::named("ar-XB"), Some(MadeUp::TurnedAround));
    assert_eq!(MadeUp::named("en"), None);

    for made_up in MadeUp::ALL {
        let speech = speech(None).speaking(Some(made_up.language()));

        assert_eq!(speech.languages_of_the_game(), ["ar", "en", "pl"]);
        assert_eq!(
            is_written_from_right_to_left(made_up.language()),
            made_up == MadeUp::TurnedAround
        );
    }
}

#[test]
fn a_translation_marked_unlike_the_line_it_translates_is_found() {
    let english = "laurus = \"words\"\nversion = 1\nstop = \"<b>Stop</b>\"\ngo = \"<i>Go</i>\"\n";
    let german = "laurus = \"words\"\nversion = 1\nstop = \"Halt\"\ngo = \"<i>Los</i>\"\n";

    let speech = Speech::of(
        vec![tongue("en", english), tongue("de", german)],
        Some("en"),
        [].into(),
    );

    let gaps: Vec<Incomplete> = speech.incomplete();

    assert_eq!(
        gaps,
        [Incomplete {
            language: "de",
            key: "stop".to_owned(),
            gap: Gap::MarksDiffer { beside: "en" },
        }]
    );
}
