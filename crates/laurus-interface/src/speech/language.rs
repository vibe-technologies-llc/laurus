use icu_decimal::{DecimalFormatter, input::Decimal};
use icu_locale_core::Locale;
use icu_plurals::{PluralCategory, PluralRules, PluralRulesOptions};
use unicode_bidi::{BidiClass, bidi_class};

pub const ENGLISH: &str = "en";

const WRITTEN_FROM_RIGHT_TO_LEFT: [&str; 12] = [
    "ar", "ar-XB", "ckb", "dv", "fa", "he", "ks", "ps", "sd", "syr", "ug", "ur",
];
const FROM_LEFT_TO_RIGHT: char = '\u{200e}';
const FROM_RIGHT_TO_LEFT: char = '\u{200f}';
const APART: [char; 2] = ['\u{2068}', '\u{2069}'];

const EVERY_FORM: [PluralCategory; 6] = [
    PluralCategory::Zero,
    PluralCategory::One,
    PluralCategory::Two,
    PluralCategory::Few,
    PluralCategory::Many,
    PluralCategory::Other,
];

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Form {
    Zero,
    One,
    Two,
    Few,
    Many,
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Number {
    pub is: f64,
    pub decimals: Option<usize>,
}

impl Form {
    pub const ALL: [Self; 6] = [
        Self::Zero,
        Self::One,
        Self::Two,
        Self::Few,
        Self::Many,
        Self::Other,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Zero => "zero",
            Self::One => "one",
            Self::Two => "two",
            Self::Few => "few",
            Self::Many => "many",
            Self::Other => "other",
        }
    }

    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|form| form.name() == name)
    }

    fn of(category: PluralCategory) -> Self {
        let at = EVERY_FORM.iter().position(|one| *one == category);

        at.map_or(Self::Other, |at| Self::ALL[at])
    }
}

impl Number {
    pub fn plainly(&self) -> String {
        let mut written = match self.decimals {
            Some(decimals) => format!("{:.decimals$}", self.is),
            None => self.is.to_string(),
        };

        let is_nothing_below_nothing = written.starts_with('-')
            && written
                .bytes()
                .all(|byte| matches!(byte, b'-' | b'0' | b'.'));

        if is_nothing_below_nothing {
            written.remove(0);
        }

        written
    }

    fn decimal(&self) -> Option<Decimal> {
        self.plainly().parse().ok()
    }
}

fn locale(language: &str) -> Locale {
    language.parse().unwrap_or(Locale::UNKNOWN)
}

fn rules_of(language: &str) -> Option<PluralRules> {
    PluralRules::try_new(locale(language).into(), PluralRulesOptions::default()).ok()
}

pub fn is_written_from_right_to_left(language: &str) -> bool {
    WRITTEN_FROM_RIGHT_TO_LEFT.contains(&language)
}

pub fn form_of(language: &str, number: &Number) -> Form {
    rules_of(language)
        .zip(number.decimal())
        .map_or(Form::Other, |(rules, decimal)| {
            Form::of(rules.category_for(&decimal))
        })
}

pub fn forms_in(language: &str) -> Vec<Form> {
    let mut forms: Vec<Form> = rules_of(language)
        .map(|rules| rules.categories().map(Form::of).collect())
        .unwrap_or_default();

    forms.sort_unstable();

    if forms.is_empty() {
        forms.push(Form::Other);
    }

    forms
}

pub fn number_in(language: &str, number: &Number) -> String {
    let formatter = DecimalFormatter::try_new(locale(language).into(), Default::default()).ok();

    formatter.zip(number.decimal()).map_or_else(
        || number.plainly(),
        |(formatter, decimal)| formatter.format(&decimal).to_string(),
    )
}

fn runs_left(letter: char) -> Option<bool> {
    match bidi_class(letter) {
        BidiClass::L => Some(false),
        BidiClass::R | BidiClass::AL => Some(true),
        _ => None,
    }
}

fn first_that_runs(text: &str) -> Option<bool> {
    let [opens, closes] = APART;
    let mut deep = 0_usize;

    text.chars().find_map(|letter| {
        if letter == opens {
            deep += 1;
        } else if letter == closes {
            deep = deep.saturating_sub(1);
        }

        runs_left(letter).filter(|_| deep == 0)
    })
}

pub fn set_apart(language: &str, text: &str) -> String {
    let its_way = is_written_from_right_to_left(language);
    let runs_otherwise = text
        .chars()
        .filter_map(runs_left)
        .any(|runs| runs != its_way);

    if runs_otherwise {
        let [opens, closes] = APART;

        format!("{opens}{text}{closes}")
    } else {
        text.to_owned()
    }
}

pub fn running_as(language: &str, text: String) -> String {
    let its_way = is_written_from_right_to_left(language);
    let begins_otherwise = first_that_runs(&text) != Some(its_way);
    let has_letters_of_its_own = text
        .chars()
        .filter_map(runs_left)
        .any(|runs| runs == its_way);

    if !(begins_otherwise && has_letters_of_its_own) {
        return text;
    }

    let mark = if its_way {
        FROM_RIGHT_TO_LEFT
    } else {
        FROM_LEFT_TO_RIGHT
    };

    format!("{mark}{text}")
}

#[cfg(test)]
mod tests {
    use super::{Form, Number, form_of, forms_in, number_in, running_as, set_apart};

    fn whole(is: f64) -> Number {
        Number { is, decimals: None }
    }

    #[test]
    fn a_count_takes_the_form_its_language_has_for_it() {
        let forms = |language: &str, counts: &[f64]| -> Vec<&str> {
            counts
                .iter()
                .map(|count| form_of(language, &whole(*count)).name())
                .collect()
        };

        assert_eq!(
            forms("en", &[0.0, 1.0, 2.0, 21.0]),
            ["other", "one", "other", "other"]
        );
        assert_eq!(
            forms("pl", &[1.0, 2.0, 5.0, 12.0, 22.0, 1.5]),
            ["one", "few", "many", "many", "few", "other"]
        );
        assert_eq!(
            forms("ar", &[0.0, 1.0, 2.0, 3.0, 11.0, 100.0]),
            ["zero", "one", "two", "few", "many", "other"]
        );
    }

    #[test]
    fn a_language_says_which_forms_it_has_and_one_that_is_unknown_has_one() {
        assert_eq!(forms_in("en"), [Form::One, Form::Other]);
        assert_eq!(
            forms_in("pl"),
            [Form::One, Form::Few, Form::Many, Form::Other]
        );
        assert_eq!(forms_in("ar"), Form::ALL);
        assert_eq!(forms_in("not a language"), [Form::Other]);
    }

    #[test]
    fn a_number_is_written_as_its_language_writes_it() {
        let two = |is| Number {
            is,
            decimals: Some(2),
        };

        assert_eq!(number_in("en", &whole(1_234_567.0)), "1,234,567");
        assert_eq!(number_in("de", &two(1234.5)), "1.234,50");
        assert_eq!(number_in("pl", &two(12_345.678)), "12\u{a0}345,68");
        assert_eq!(number_in("fa", &whole(12.0)), "۱۲");
        assert_eq!(number_in("en", &two(-0.001)), "0.00");
        assert_eq!(number_in("en", &whole(f64::NAN)), "NaN");
    }

    #[test]
    fn what_runs_otherwise_is_set_apart_and_a_line_runs_as_its_language_does() {
        assert_eq!(set_apart("en", "Anna"), "Anna");
        assert_eq!(set_apart("en", "דנה"), "\u{2068}דנה\u{2069}");
        assert_eq!(set_apart("ar", "Anna"), "\u{2068}Anna\u{2069}");
        assert_eq!(set_apart("ar", "12"), "12");

        assert_eq!(
            running_as("ar", "FPS: عالية".to_owned()),
            "\u{200f}FPS: عالية"
        );
        assert_eq!(running_as("ar", "عالية FPS".to_owned()), "عالية FPS");
        assert_eq!(running_as("ar", "Game over!".to_owned()), "Game over!");
        assert_eq!(
            running_as("en", "\u{2068}דנה\u{2069} won".to_owned()),
            "\u{2068}דנה\u{2069} won"
        );
        assert_eq!(running_as("en", "דנה won".to_owned()), "\u{200e}דנה won");
    }
}
