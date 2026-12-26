use std::{cell::RefCell, collections::BTreeSet};

use laurus_interface::Lettering;

use super::{Alphabet, MARKED, Shifted, capital, marked};
use crate::settings::languages;

const WRITTEN_WITH_THOUSANDS_OF_SIGNS: [&str; 3] = ["ja", "ko", "zh"];
const LATIN_LETTERS: &str = "abcdefghijklmnopqrstuvwxyz";
const BEYOND_THE_LATIN_LETTERS: [(&str, &str); 19] = [
    ("en", ""),
    ("fr", "àâçéèêëîïôùûüÿæœ"),
    ("de", "äöüß"),
    ("es", "áéíñóúü"),
    ("it", "àèéìíòóùú"),
    ("pt", "áâãàçéêíóôõúü"),
    ("nl", "éëïóöü"),
    ("pl", "ąćęłńóśźż"),
    ("cs", "áčďéěíňóřšťúůýž"),
    ("sv", "åäö"),
    ("da", "æøå"),
    ("nb", "æøå"),
    ("fi", "äöåšž"),
    ("hu", "áéíóöőúüű"),
    ("ro", "ăâîșț"),
    ("tr", "çğıöşü"),
    ("vi", VIETNAMESE),
    ("id", ""),
    ("de-AT", "ß"),
];
const VIETNAMESE: &str = "ăâđêôơưàáảãạằắẳẵặầấẩẫậèéẻẽẹềếểễệìíỉĩịòóỏõọồốổỗộờớởỡợùúủũụừứửữựỳýỷỹỵ";
const OTHER_ALPHABETS: [(&str, &str); 8] = [
    ("el", "αβγδεζηθικλμνξοπρσςτυφχψωάέήίόύώϊϋΐΰ"),
    ("ru", "абвгдеёжзийклмнопрстуфхцчшщъыьэюя"),
    ("uk", "абвгґдеєжзиіїйклмнопрстуфхцчшщьюя"),
    ("ar", "ءآأؤإئابةتثجحخدذرزسشصضطظعغفقكلمنهوىي"),
    ("fa", "آابپتثجچحخدذرزژسشصضطظعغفقکگلمنوهیأؤئ"),
    ("he", "אבגדהוזחטיךכלםמןנסעףפץצקרשת"),
    ("hi", "अआइईउऊऋएऐओऔकखगघङचछजझञटठडढणतथदधनपफबभमयरलवशषसहािीुूृेैोौ्ंःँ़"),
    (
        "th",
        "กขฃคฅฆงจฉชซฌญฎฏฐฑฒณดตถทธนบปผฝพฟภมยรฤลฦวศษสหฬอฮะัาำิีึืุูเแโใไๅๆ็่้๊๋์ํฯ",
    ),
];

fn typed_on(alphabet: Alphabet, language: &str) -> BTreeSet<char> {
    let layout = alphabet.layout(Some(language));
    let mut shown: Vec<(char, bool)> = Vec::new();

    for row in layout.rows {
        shown.extend(row.chars().map(|letter| (letter, false)));

        if layout.shifted == Shifted::Capitals {
            shown.extend(row.chars().filter_map(capital).map(|letter| (letter, true)));
        }
    }

    if let Shifted::AnotherPage(page) = layout.shifted {
        shown.extend(
            page.iter()
                .flat_map(|row| row.chars())
                .map(|letter| (letter, true)),
        );
    }

    let held = shown
        .iter()
        .flat_map(|(letter, is_shifted)| marked(*letter, layout.shifted, *is_shifted));

    shown
        .iter()
        .map(|(letter, _)| *letter)
        .chain(held)
        .collect()
}

fn alphabet_of_a_language(language: &str) -> Option<String> {
    let latin = BEYOND_THE_LATIN_LETTERS
        .iter()
        .find(|(of, _)| *of == language)
        .map(|(_, beyond)| format!("{LATIN_LETTERS}{beyond}"));

    latin.or_else(|| {
        OTHER_ALPHABETS
            .iter()
            .find(|(of, _)| *of == language)
            .map(|(_, letters)| (*letters).to_owned())
    })
}

#[test]
fn every_letter_of_the_alphabet_of_each_language_of_the_menu_is_typed_on_its_layer() {
    let written_with_letters = languages()
        .iter()
        .filter(|language| !WRITTEN_WITH_THOUSANDS_OF_SIGNS.contains(language));

    for language in written_with_letters.chain(&["de-AT"]) {
        let letters = alphabet_of_a_language(language)
            .unwrap_or_else(|| panic!("no alphabet of {language} is written down here"));
        let alphabet = Alphabet::of(language);
        let typed = typed_on(alphabet, language);

        let has_capitals = alphabet.layout(Some(language)).shifted == Shifted::Capitals;
        let capitals = letters.chars().filter_map(capital).filter(|_| has_capitals);
        let missed: String = letters
            .chars()
            .chain(capitals)
            .filter(|letter| !typed.contains(letter))
            .collect();

        assert_eq!(missed, "", "{language}");
    }
}

#[test]
fn the_engines_own_fonts_draw_every_letter_of_the_layers_shown_without_a_project() {
    let lettering = RefCell::new(Lettering::default());
    let draws = |letters: &str| lettering.borrow_mut().missed_in(letters).is_empty();

    let drawn: Vec<Alphabet> = Alphabet::ALL
        .into_iter()
        .filter(|alphabet| alphabet.can_be_shown(|letter| draws(&letter.to_string())))
        .collect();

    assert_eq!(
        drawn,
        [Alphabet::Latin, Alphabet::Greek, Alphabet::Cyrillic]
    );

    for (alphabet, language) in [
        (Alphabet::Latin, "en"),
        (Alphabet::Greek, "el"),
        (Alphabet::Cyrillic, "ru"),
        (Alphabet::Cyrillic, "uk"),
    ] {
        let letters: String = typed_on(alphabet, language).into_iter().collect();

        assert!(draws(&letters), "{language}");
    }
}

#[test]
fn a_page_of_shifted_letters_is_as_long_row_for_row_as_the_one_it_takes_the_place_of() {
    let long =
        |rows: &[&str]| -> Vec<usize> { rows.iter().map(|row| row.chars().count()).collect() };

    for alphabet in Alphabet::ALL {
        let layout = alphabet.layout(None);

        if let Shifted::AnotherPage(page) = layout.shifted {
            assert_eq!(long(page), long(layout.rows), "{alphabet:?}");
        }
    }
}

#[test]
fn no_letter_is_said_twice_to_have_marked_forms_and_none_is_among_its_own() {
    let letters: BTreeSet<char> = MARKED.iter().map(|(letter, _)| *letter).collect();

    assert_eq!(letters.len(), MARKED.len());

    for (letter, forms) in MARKED {
        let each: BTreeSet<char> = forms.chars().collect();

        assert_eq!(each.len(), forms.chars().count(), "{letter}");
        assert!(!each.contains(&letter), "{letter}");
    }
}

#[test]
fn a_shifted_letter_offers_capitals_and_only_where_its_alphabet_has_them() {
    let capitals = Shifted::Capitals;

    assert!(marked('e', capitals, false).contains(&'é'));
    assert!(marked('E', capitals, true).contains(&'É'));
    assert!(marked('S', capitals, true).contains(&'ẞ'));
    assert!(marked('I', capitals, true).contains(&'İ'));
    assert_eq!(marked('Ι', capitals, true), ['Ί', 'Ϊ']);
    assert_eq!(marked('ा', Shifted::Nothing, false), ['ॉ']);
    assert!(marked('k', capitals, false).is_empty());

    for alphabet in [Alphabet::Arabic, Alphabet::Hebrew] {
        assert_eq!(alphabet.layout(None).shifted, Shifted::Nothing);
    }
}

#[test]
fn the_layer_of_a_language_is_the_alphabet_it_is_written_in() {
    for (language, alphabet) in [
        ("en", Alphabet::Latin),
        ("vi", Alphabet::Latin),
        ("klingon", Alphabet::Latin),
        ("ja", Alphabet::Latin),
        ("el", Alphabet::Greek),
        ("ru", Alphabet::Cyrillic),
        ("uk_UA", Alphabet::Cyrillic),
        ("ar-XB", Alphabet::Arabic),
        ("fa", Alphabet::Arabic),
        ("he", Alphabet::Hebrew),
        ("hi", Alphabet::Devanagari),
        ("th", Alphabet::Thai),
    ] {
        assert_eq!(Alphabet::of(language), alphabet, "{language}");
    }
}

#[test]
fn going_round_begins_with_the_language_and_goes_on_to_latin_and_passes_over_what_is_not_shown() {
    let is_shown = |alphabet| !matches!(alphabet, Alphabet::Arabic | Alphabet::Thai);

    assert_eq!(
        Alphabet::round(Alphabet::Cyrillic, is_shown),
        [
            Alphabet::Cyrillic,
            Alphabet::Latin,
            Alphabet::Greek,
            Alphabet::Hebrew,
            Alphabet::Devanagari,
        ]
    );
    assert_eq!(
        Alphabet::round(Alphabet::Latin, |_| false),
        [Alphabet::Latin]
    );
}
