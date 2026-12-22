use std::{ops::Range, path::PathBuf};

use laurus_fuzz::{Fuzzer, Verdict};
use laurus_runtime::Game;
use laurus_script::Hook;

use super::{
    offered::{hint_at, offered},
    reach::Shared,
    reading::{Lexed, Read},
    told::{Goes, goes_from, told_at},
};

const SEED: &str = "let opens_by = 1.2;
let is_open = false;
const LIMIT = 8;

fn begins() {
    asks(\"open\", \"KeyE\");
}

fn swings(by) {
    me.place.bearing = by;
    me.lamp = #{ lumens: by * 2.0 };
}

fn each_frame(seconds) {
    let lamp = find(\"lamp\");
    let all = me.children;

    // turns the door
    if pressed(\"open\") { is_open = !is_open; }

    print(`door at ${me.place.at} and ${all[0].name}`);
    swings(opens_by);
    helps(1, vec(2, 3, 4));
    me.helps(opens_by);
}

fn touches(other) {
    play(\"thud.ogg\", stands_at(me), -6);
}
";
const WORDS: [&str; 33] = [
    "helps",
    "helps(1,",
    "fn helps(a) {}",
    "me",
    "this",
    ".",
    "(",
    ")",
    "[",
    "]",
    "{",
    "}",
    "#{",
    ",",
    ";",
    ":",
    "\"",
    "`",
    "${",
    "'",
    "//",
    "/*",
    "*/",
    "fn ",
    "let ",
    "const ",
    "place",
    "children",
    "parent",
    "lumens",
    "at",
    "vec",
    "\u{e9}",
];
const MOST_CARETS: usize = 48;

fn carets_in(text: &str) -> impl Iterator<Item = usize> + '_ {
    let step = (text.len() / MOST_CARETS).max(1);

    (0..=text.len())
        .step_by(step)
        .chain([text.len()])
        .filter(|caret| text.is_char_boundary(*caret))
}

fn lies_within(text: &str, span: &Range<usize>) -> bool {
    text.get(span.clone()).is_some()
}

#[test]
fn what_is_offered_hinted_told_and_gone_to_in_any_text_lies_within_it() {
    let scripting = Game::default().scripting();
    let words = scripting
        .verbs
        .iter()
        .map(|verb| verb.name)
        .chain(Hook::ALL.map(Hook::name))
        .chain(WORDS)
        .map(str::to_owned)
        .collect::<Vec<_>>();

    let shared =
        [("helps", 1), ("helps", 2), ("swings", 1), ("swings", 0)].map(|(name, takes)| Shared {
            file: "helps.rhai".to_owned(),
            path: PathBuf::from("/helps.rhai"),
            name: name.to_owned(),
            takes: vec!["by".to_owned(); takes],
            is_of_what_it_is_called_on: takes == 1,
        });

    Fuzzer::of_text([SEED], words).texts(|text| {
        let lexed = Lexed::of(&scripting, text);
        let read = Read::of(&scripting, text, &lexed, &shared);

        for caret in carets_in(text) {
            let offers = offered(&read, caret);

            assert!(lies_within(text, &(offers.from..caret)), "{offers:?}");
            assert!(
                offers
                    .offers
                    .iter()
                    .all(|offer| offer.insert.is_char_boundary(offer.caret)),
                "{offers:?}"
            );

            hint_at(&read, caret);

            if let Some((span, _)) = told_at(&read, caret) {
                assert!(lies_within(text, &span), "{span:?}");
            }

            match goes_from(&read, caret) {
                Some(Goes::Within(span)) => assert!(lies_within(text, &span), "{span:?}"),

                Some(Goes::Into { path, name, takes }) => {
                    assert!(shared.iter().any(|shared| shared.path == path
                        && shared.name == name
                        && shared.takes.len() == takes))
                }

                Some(Goes::To(_)) | None => {}
            }
        }

        Verdict::Taken
    });
}
