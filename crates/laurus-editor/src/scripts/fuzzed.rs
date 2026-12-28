use std::{ops::Range, path::PathBuf};

use laurus_fuzz::{Fuzzer, Verdict};
use laurus_runtime::{Game, SharedValues};
use laurus_script::{
    Hook,
    offered::{hint_at, offered},
    reading::{Lexed, Read, Shared},
};

use super::{
    slang::{self, names, names::Imported, outline::Surface},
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

fn touches(other, blow) {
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

                Some(Goes::At { path, span }) => panic!("{path:?} {span:?}"),
                Some(Goes::To(_)) | None => {}
            }
        }

        Verdict::Taken
    });
}

const SEED_OF_A_SURFACE: &str = "import laurus;

static const float DEEP = 2, FAR = 3;

struct Stone
{
    float2 number;

    float half(float by) { return number.x * by; }
};

float warped(float3 at, float by) { for (int i = 0; i < 2; i++) { at += by; } return at.x; }

struct Properties
{
    [Number(0.5, 0.0, 1.0)]
    [Hint(\"How wet\\n it is\")]
    float wet;
};

Surface surfaceAt(Place place, Properties my)
{
    Surface surface = Surface(place);

    /* dark */
    surface.colour = lerp(0.1, 2e-1, my.wet); // where wet
    surface.normal = place.leaned(float4(1.0), .5);
    Stone stone;
    float a[2] = { 1, 2 }, b = warped(my.wet, stone.half(DEEP));
    surface.metal = brought(a[0], noise(float3(b, FAR, 0)));

    return surface;
}
";

#[test]
fn what_is_coloured_offered_and_told_in_the_text_of_any_surface_lies_within_it() {
    let words = slang::SHELVES
        .iter()
        .flat_map(|shelf| shelf.words)
        .map(|word| word.name)
        .chain(WORDS)
        .chain(["#include", "[", "float3", "1e", "surfaceAt", "\\"])
        .chain([
            "struct",
            "typedef",
            "static const",
            "func",
            "->",
            "<",
            ">",
            "=",
            "my.",
            "Properties",
        ])
        .collect::<Vec<_>>();

    let brought = Imported {
        path: PathBuf::from("/brought.slang"),
        file: "brought.slang".to_owned(),
        surface: Surface::of("float brought(float one, float other) { return one; }\n"),
    };
    let imported = [brought];

    Fuzzer::of_text([SEED_OF_A_SURFACE], words).texts(|text| {
        let tokens = slang::tokens_in(text);
        let mut before = 0;

        for token in &tokens {
            assert!(token.span.start >= before && token.span.end > token.span.start);
            assert!(lies_within(text, &token.span), "{:?}", token.span);

            before = token.span.end;
        }

        for caret in carets_in(text) {
            let offers = slang::offered(text, &tokens, caret, &SharedValues::default());

            assert!(lies_within(text, &(offers.from..caret)), "{offers:?}");

            if let Some((span, _)) = slang::told_at(text, &tokens, caret) {
                assert!(lies_within(text, &span), "{span:?}");
            }

            names::hint_at(text, &tokens, caret, &imported);

            match names::goes_from(text, &tokens, caret, &imported) {
                Some(Goes::Within(span)) => assert!(lies_within(text, &span), "{span:?}"),

                Some(Goes::At { path, span }) => {
                    assert_eq!(path, imported[0].path);
                    assert!(lies_within(&imported[0].surface.text, &span), "{span:?}");
                }

                Some(goes) => panic!("{goes:?}"),
                None => {}
            }
        }

        for (line, column) in [(1, 1), (7, 9), (usize::MAX, usize::MAX), (0, 0)] {
            assert!(lies_within(text, &slang::span_at(text, line, column)));
        }

        Verdict::Taken
    });
}
