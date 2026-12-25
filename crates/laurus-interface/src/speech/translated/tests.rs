use std::{collections::BTreeMap, sync::Arc};

use super::{Brought, Refused};
use crate::speech::{
    Language, Said, Speech, Tongue, Vocabulary, Wrong, gettext::Catalogue, language::Form,
};

const ENGLISH: &str = r#"laurus = "words"
version = 1

[menu]
play = "Play"
braces = "{{so}}"

[coins]
have = { zero = "none", by = "coins", one = "{who} has {coins} coin", other = "{who} has {coins} coins" }
"#;
const ARABIC: &str = r#"laurus = "words"
version = 1
menu.play = "العب"
coins.have = { zero = "٠", one = "١", two = "٢", few = "{coins} few {who}", many = "{coins} many {who}", other = "{coins} other {who}" }
"#;
const JAPANESE: &str = r#"laurus = "words"
version = 1
coins.have = "{who} {coins}枚"
"#;

fn table(text: &str) -> Arc<Vocabulary> {
    Arc::new(Vocabulary::read(text).expect("words"))
}

fn speech(tables: &[(Language, &str)]) -> Speech {
    let tongues = tables
        .iter()
        .map(|(language, text)| Tongue {
            language,
            of_the_game: vec![table(text)],
            of_the_engine: None,
        })
        .collect();

    Speech::of(tongues, Some("en"), BTreeMap::new())
}

fn of_all() -> Speech {
    speech(&[("en", ENGLISH), ("ar", ARABIC), ("ja", JAPANESE)])
}

fn keys(speech: &Speech) -> Vec<String> {
    speech.keys().into_iter().map(str::to_owned).collect()
}

fn out(speech: &Speech, language: Language, before: Option<&Catalogue>) -> Catalogue {
    let out = speech.taken_out(language, "Market", &keys(speech), before);

    assert_eq!(Catalogue::read(&out.written()).expect("a catalogue"), out);

    out
}

fn translates(catalogue: &mut Catalogue, key: &str, translated: &[&str]) {
    let entry = catalogue
        .entries
        .iter_mut()
        .find(|entry| entry.key == key)
        .expect("an entry");

    entry.translated = translated.iter().map(|text| (*text).to_owned()).collect();
}

fn counted<const FORMS: usize>(by: Option<&str>, forms: [(Form, &str); FORMS]) -> Said {
    Said::Counted {
        by: by.map(str::to_owned),
        forms: forms
            .into_iter()
            .map(|(form, text)| (form, text.to_owned()))
            .collect(),
    }
}

#[test]
fn what_is_taken_out_and_brought_in_again_changes_nothing_in_any_language() {
    let speech = of_all();

    for (language, forms) in [("en", 2), ("ar", 6), ("ja", 1), ("pl", 4)] {
        let catalogue = out(&speech, language, None);
        let coins = &catalogue.entries[0];

        assert_eq!(coins.key, "coins.have");
        assert_eq!(coins.worded.says, "{who} has {coins} coin");
        assert_eq!(
            coins.worded.of_many.as_deref(),
            Some("{who} has {coins} coins")
        );
        assert_eq!(coins.translated.len(), forms, "{language}");
        assert_eq!(
            speech.brought_in(language, &catalogue),
            Brought::default(),
            "{language}"
        );
        assert_eq!(speech.keys_that_would_be_lost(language, &catalogue), 0);
    }

    let head = &out(&speech, "ar", None).head;

    assert!(head.contains(&("Project-Id-Version".to_owned(), "Market".to_owned())));
    assert!(head.contains(&("Language".to_owned(), "ar".to_owned())));
}

#[test]
fn what_was_translated_is_brought_in_form_by_form_and_only_where_it_differs() {
    let speech = of_all();
    let mut arabic = out(&speech, "ar", None);
    let mut japanese = out(&speech, "ja", None);

    translates(&mut arabic, "menu.braces", &["{{كذا}}"]);
    translates(
        &mut arabic,
        "coins.have",
        &["٠", "١", "٢", "{coins} few {who}", "new {coins} {who}", ""],
    );
    translates(&mut japanese, "coins.have", &["{who}は{coins}枚"]);
    translates(&mut japanese, "menu.play", &["遊ぶ"]);

    assert_eq!(
        speech.brought_in("ar", &arabic).changes,
        [
            (
                "coins.have".to_owned(),
                counted(None, [(Form::Many, "new {coins} {who}")])
            ),
            ("menu.braces".to_owned(), Said::Plain("{{كذا}}".to_owned())),
        ]
        .into()
    );
    assert_eq!(
        speech.brought_in("ja", &japanese).changes,
        [
            (
                "coins.have".to_owned(),
                Said::Plain("{who}は{coins}枚".to_owned())
            ),
            ("menu.play".to_owned(), Said::Plain("遊ぶ".to_owned())),
        ]
        .into()
    );

    let mut polish = out(&speech, "pl", None);

    translates(&mut polish, "coins.have", &["a", "b", "c", "d"]);

    assert_eq!(
        speech.brought_in("pl", &polish).changes,
        [(
            "coins.have".to_owned(),
            counted(
                Some("coins"),
                [
                    (Form::One, "a"),
                    (Form::Few, "b"),
                    (Form::Many, "c"),
                    (Form::Other, "d")
                ]
            )
        )]
        .into()
    );
}

#[test]
fn a_translation_no_table_would_take_is_refused_by_its_key_and_the_rest_is_brought() {
    let speech = of_all();
    let mut arabic = out(&speech, "ar", None);
    let mut polish = out(&speech, "pl", None);

    translates(&mut arabic, "menu.play", &["{"]);
    translates(&mut arabic, "coins.have", &["a", "b", "c"]);
    translates(&mut arabic, "menu.braces", &["fine"]);
    translates(&mut polish, "coins.have", &["a", "b", "c", ""]);
    translates(&mut polish, "menu.play", &["Graj"]);
    polish.entries[2].key = "menu.gone".to_owned();
    polish.entries[2].translated = vec!["x".to_owned()];

    let brought = speech.brought_in("ar", &arabic);

    assert_eq!(
        brought.refused,
        [
            (
                "coins.have".to_owned(),
                Refused::OtherForms { are: 3, needed: 6 }
            ),
            ("menu.play".to_owned(), Refused::Wrong(Wrong::NamesNoValue)),
        ]
    );
    assert_eq!(brought.changes.len(), 1);
    assert_eq!(speech.keys_that_would_be_lost("ar", &arabic), 3);

    let brought = speech.brought_in("pl", &polish);

    assert_eq!(
        brought.refused,
        [
            (
                "coins.have".to_owned(),
                Refused::Wrong(Wrong::NoFormForTheOthers)
            ),
            ("menu.gone".to_owned(), Refused::NobodySays),
        ]
    );
    assert_eq!(speech.keys_that_would_be_lost("pl", &polish), 2);
}

#[test]
fn words_that_changed_since_they_were_told_are_marked_until_somebody_looks_at_them() {
    let before = out(&of_all(), "ar", None);
    let changed = ENGLISH.replace("\"Play\"", "\"Play now\"");
    let speech = speech(&[("en", &changed), ("ar", ARABIC)]);

    let mut told = before.clone();

    told.head
        .push(("Last-Translator".to_owned(), "Someone".to_owned()));
    told.entries[2].notes = vec![" On the first page.".to_owned()];

    let after = out(&speech, "ar", Some(&told));
    let play = &after.entries[2];

    assert_eq!(after.head.last(), told.head.last());
    assert_eq!(play.key, "menu.play");
    assert_eq!(play.notes, [" On the first page."]);
    assert_eq!(play.worded.says, "Play now");
    assert_eq!(
        play.worded_before.as_ref().map(|worded| &*worded.says),
        Some("Play")
    );
    assert!(play.is_fuzzy);
    assert!(!after.entries[0].is_fuzzy && !after.entries[1].is_fuzzy);

    assert_eq!(out(&speech, "ar", Some(&after)), after);
    assert_eq!(speech.brought_in("ar", &after), Brought::default());

    let mut guessed = after;

    translates(&mut guessed, "menu.play", &["العب الآن"]);

    assert_eq!(speech.keys_that_would_be_lost("ar", &guessed), 1);

    let brought = speech.brought_in("ar", &guessed);

    assert!(brought.changes.is_empty());
    assert!(brought.unsure.contains("menu.play"));

    guessed.entries[2].is_fuzzy = false;

    assert_eq!(speech.brought_in("ar", &guessed).changes.len(), 1);
}

#[test]
fn a_guess_for_words_no_table_says_yet_is_kept_when_they_are_taken_out_again() {
    let speech = of_all();
    let mut polish = out(&speech, "pl", None);

    translates(&mut polish, "menu.play", &["Graj?"]);
    polish.entries[3].is_fuzzy = true;

    assert_eq!(speech.keys_that_would_be_lost("pl", &polish), 0);
    assert_eq!(out(&speech, "pl", Some(&polish)), polish);
}

#[test]
fn words_told_in_the_language_a_game_is_made_in_and_left_as_they_were_never_undo_a_later_change() {
    let mut told = out(&of_all(), "en", None);
    let changed = ENGLISH
        .replace("\"Play\"", "\"Play now\"")
        .replace("{coins} coins\"", "{coins} gold coins\"");
    let speech = speech(&[("en", &changed)]);

    assert_eq!(speech.keys_that_would_be_lost("en", &told), 0);
    assert_eq!(speech.brought_in("en", &told), Brought::default());

    let again = out(&speech, "en", Some(&told));

    assert!(again.entries.iter().all(|entry| !entry.is_fuzzy));

    translates(&mut told, "menu.play", &["Begin"]);

    assert_eq!(
        speech.brought_in("en", &told).changes,
        [("menu.play".to_owned(), Said::Plain("Begin".to_owned()))].into()
    );
}

const NONE: &str = "coins.have#zero";

fn entry<'a>(catalogue: &'a Catalogue, key: &str) -> Option<&'a crate::speech::gettext::Entry> {
    catalogue.entries.iter().find(|entry| entry.key == key)
}

#[test]
fn a_form_for_none_goes_out_as_an_entry_of_its_own_where_the_language_does_not_count_by_it() {
    let speech = of_all();

    let english = out(&speech, "en", None);
    let none = entry(&english, NONE).expect("an entry for none");

    assert_eq!(none.worded.says, "none");
    assert_eq!(none.worded.of_many, None);
    assert_eq!(none.translated, ["none"]);
    assert_eq!(
        entry(&out(&speech, "ja", None), NONE)
            .expect("an entry")
            .translated,
        [""]
    );
    assert!(entry(&out(&speech, "ar", None), NONE).is_none());

    let older = Catalogue {
        entries: english
            .entries
            .iter()
            .filter(|entry| entry.key != NONE)
            .cloned()
            .collect(),
        ..english.clone()
    };

    assert_eq!(speech.brought_in("en", &older), Brought::default());
    assert_eq!(out(&speech, "en", Some(&older)), english);
}

#[test]
fn a_form_for_none_translated_comes_in_beside_the_other_forms_and_is_kept() {
    let speech = of_all();
    let mut polish = out(&speech, "pl", None);
    let mut japanese = out(&speech, "ja", None);

    translates(&mut polish, "coins.have", &["a", "b", "c", "d"]);
    translates(&mut polish, NONE, &["zilch"]);
    translates(&mut japanese, NONE, &["なし"]);

    assert_eq!(
        speech.brought_in("pl", &polish).changes,
        [(
            "coins.have".to_owned(),
            counted(
                Some("coins"),
                [
                    (Form::Zero, "zilch"),
                    (Form::One, "a"),
                    (Form::Few, "b"),
                    (Form::Many, "c"),
                    (Form::Other, "d")
                ]
            )
        )]
        .into()
    );
    assert_eq!(
        speech.brought_in("ja", &japanese).changes,
        [(
            "coins.have".to_owned(),
            counted(
                Some("coins"),
                [(Form::Zero, "なし"), (Form::Other, "{who} {coins}枚")]
            )
        )]
        .into()
    );
    assert_eq!(speech.keys_that_would_be_lost("ja", &japanese), 1);

    let changes = speech.brought_in("ja", &japanese).changes;
    let written = Vocabulary::amended(JAPANESE, &changes, &[]).expect("a table");
    let after = speech_of_a_table_brought_in(&written);
    let again = out(&after, "ja", Some(&japanese));

    assert_eq!(entry(&again, NONE).expect("an entry").translated, ["なし"]);
    assert_eq!(after.brought_in("ja", &again), Brought::default());
}

#[test]
fn a_form_for_none_of_a_language_nothing_else_was_said_in_is_refused_by_its_entry() {
    let speech = of_all();
    let mut polish = out(&speech, "pl", None);

    translates(&mut polish, NONE, &["zilch"]);

    assert_eq!(
        speech.brought_in("pl", &polish).refused,
        [(NONE.to_owned(), Refused::Wrong(Wrong::NoFormForTheOthers))]
    );
}

fn speech_of_a_table_brought_in(japanese: &str) -> Speech {
    speech(&[("en", ENGLISH), ("ar", ARABIC), ("ja", japanese)])
}

#[test]
fn marks_are_taken_out_for_translators_and_brought_in_again_as_they_are() {
    let speech = speech(&[(
        "en",
        "laurus = \"words\"\nversion = 1\nstop = \"<c warn><b>Stop</b></c> <<here>\"\n",
    )]);

    let catalogue = out(&speech, "de", None);

    assert_eq!(
        catalogue.entries[0].worded.says,
        "<c warn><b>Stop</b></c> <<here>"
    );

    let mut translated = catalogue;

    translates(
        &mut translated,
        "stop",
        &["<c warn><b>Halt</b></c> <<hier>"],
    );

    assert_eq!(
        speech.brought_in("de", &translated).changes,
        [(
            "stop".to_owned(),
            Said::Plain("<c warn><b>Halt</b></c> <<hier>".to_owned())
        )]
        .into()
    );
}
