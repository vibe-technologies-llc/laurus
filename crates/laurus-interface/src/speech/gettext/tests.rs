use super::{Catalogue, Entry, Slip, Worded};
use crate::error::Error;

const FROM_A_TOOL: &str = r##"# Said by hand, and kept.
#, fuzzy
msgid ""
msgstr ""
"Language: pl\n"
"X-Generator: a tool\n"
"no colon in this one\n"

#. A remark for whoever translates, which nobody writes back.
#: scene.toml:3
#~ msgid "gone"
#~ msgstr "zniknęło"

# See the picture.
#, fuzzy, c-format
#| msgid "Play it"
msgctxt "menu.play"
msgid "Play"
msgstr "Graj"

msgctxt "coins"
msgid "{coins} coin"
msgid_plural "{coins} coins"
msgstr[0] "{coins} moneta"
msgstr[1] ""
"{coins} \"mon"
"ety\"\n"
"i\\\t\x41\101"
"##;

fn slip_in(text: &str) -> (usize, Slip) {
    match Catalogue::read(text) {
        Err(Error::NoCatalogue { line, slip }) => (line, slip),
        read => panic!("{read:?}"),
    }
}

#[test]
fn a_catalogue_a_tool_wrote_is_read_with_what_was_noted_in_it_and_written_as_the_same() {
    let read = Catalogue::read(FROM_A_TOOL).expect("a catalogue");
    let expected = Catalogue {
        head: vec![
            ("Language".to_owned(), "pl".to_owned()),
            ("X-Generator".to_owned(), "a tool".to_owned()),
        ],
        notes: vec![" Said by hand, and kept.".to_owned()],
        entries: vec![
            Entry {
                key: "menu.play".to_owned(),
                worded: Worded {
                    says: "Play".to_owned(),
                    of_many: None,
                },
                worded_before: Some(Worded {
                    says: "Play it".to_owned(),
                    of_many: None,
                }),
                translated: vec!["Graj".to_owned()],
                is_fuzzy: true,
                notes: vec![" See the picture.".to_owned()],
            },
            Entry {
                key: "coins".to_owned(),
                worded: Worded {
                    says: "{coins} coin".to_owned(),
                    of_many: Some("{coins} coins".to_owned()),
                },
                translated: vec![
                    "{coins} moneta".to_owned(),
                    "{coins} \"monety\"\ni\\\tAA".to_owned(),
                ],
                ..Entry::default()
            },
        ],
    };

    assert_eq!(read, expected);

    let written = read.written();

    assert_eq!(Catalogue::read(&written).expect("a catalogue"), read);
    assert_eq!(
        Catalogue::read(&written.replace('\n', "\r\n")).expect("a catalogue"),
        read
    );
    assert!(written.contains("\"i\\\\\\tAA\"\n"), "{written}");
}

#[test]
fn what_is_no_catalogue_is_refused_by_its_line_and_what_is_wrong_there() {
    for (text, line, slip) in [
        ("words", 1, Slip::NoKeyword),
        ("msgid x", 1, Slip::NotInQuotes),
        ("msgid \"x", 1, Slip::NotInQuotes),
        ("msgid \"x\\\"", 1, Slip::NotInQuotes),
        ("msgid \"a\" \"b\"", 1, Slip::NotInQuotes),
        ("msgid \"\\q\"", 1, Slip::NoSuchEscape),
        ("msgid \"\\777\"", 1, Slip::NoSuchEscape),
        ("msgid \"\\x\"", 1, Slip::NoSuchEscape),
        ("\"x\"", 1, Slip::OutOfOrder),
        ("msgstr \"x\"", 1, Slip::OutOfOrder),
        (
            "msgctxt \"a\"\nmsgid \"x\"\nmsgstr[0] \"\"",
            3,
            Slip::OutOfOrder,
        ),
        (
            "msgctxt \"a\"\nmsgid \"x\"\nmsgid_plural \"x\"\nmsgstr[1] \"\"",
            4,
            Slip::OutOfOrder,
        ),
        ("msgid \"x\"\nmsgstr \"y\"", 3, Slip::WithoutAKey),
        ("msgctxt \"a\"\nmsgid \"x\"", 3, Slip::NotTranslatedAnywhere),
        (
            "msgctxt \"a\"\nmsgid \"x\"\nmsgstr \"\"\nmsgctxt \"a\"\nmsgid \"x\"\nmsgstr \"\"",
            7,
            Slip::SaidTwice,
        ),
    ] {
        assert_eq!(slip_in(text), (line, slip), "{text}");
    }

    let long = format!("msgid \"{}\"", "a".repeat(1 << 16));
    let forms: String = (0..9).map(|at| format!("msgstr[{at}] \"\"\n")).collect();

    assert_eq!(slip_in(&long), (1, Slip::TooLong));
    assert_eq!(
        slip_in(&format!(
            "msgctxt \"a\"\nmsgid \"x\"\nmsgid_plural \"y\"\n{forms}"
        )),
        (10, Slip::TooManyForms)
    );
}
