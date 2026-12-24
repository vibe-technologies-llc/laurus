use std::{collections::BTreeSet, ops::Range};

use laurus_runtime::SharedValues;
use laurus_script::{
    Sort, Token, is_a_letter_of_a_name,
    offered::{Offer, Offers},
    reading::word_before,
};

use crate::scripts::told::Told;

pub const WORKS_OUT: &str = "surfaceAt";
const MOST_OFFERED: usize = 256;
const OPENS_A_REMARK: &str = "/*";
const CLOSES_A_REMARK: &str = "*/";
const SHARED: &str = "Shared";
const PUNCTUATION: &str = "(){}[];,.:";
const KEYWORDS: [&str; 34] = [
    "bool",
    "break",
    "case",
    "const",
    "continue",
    "default",
    "discard",
    "do",
    "else",
    "enum",
    "extension",
    "false",
    "float",
    "for",
    "func",
    "if",
    "implementing",
    "import",
    "in",
    "inout",
    "int",
    "interface",
    "let",
    "module",
    "out",
    "public",
    "return",
    "static",
    "struct",
    "switch",
    "true",
    "typedef",
    "uint",
    "while",
];
const SIZED: [&str; 4] = ["float", "int", "uint", "bool"];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Belongs {
    Alone,
    AsAMark,
    To(&'static str),
}

#[derive(Clone, Copy, Debug)]
pub struct Word {
    pub name: &'static str,
    pub written: &'static str,
    pub says: &'static str,
    pub belongs: Belongs,
}

pub struct Shelf {
    pub named: &'static str,
    pub words: &'static [Word],
}

const fn alone(name: &'static str, written: &'static str, says: &'static str) -> Word {
    Word {
        name,
        written,
        says,
        belongs: Belongs::Alone,
    }
}

const fn mark(name: &'static str, written: &'static str, says: &'static str) -> Word {
    Word {
        name,
        written,
        says,
        belongs: Belongs::AsAMark,
    }
}

const fn of(
    owner: &'static str,
    name: &'static str,
    written: &'static str,
    says: &'static str,
) -> Word {
    Word {
        name,
        written,
        says,
        belongs: Belongs::To(owner),
    }
}

pub const SHELVES: [Shelf; 7] = [
    Shelf {
        named: "What is written",
        words: &[
            alone(
                "surfaceAt",
                "Surface surfaceAt(Place place, Properties my)",
                "Works the surface out. The one function a material's code must have.",
            ),
            alone(
                "Properties",
                "struct Properties { … };",
                "What whoever wears the material may set. Each is a row of the inspector and a value of the material file.",
            ),
        ],
    },
    Shelf {
        named: "Marks of a property",
        words: &[
            mark(
                "Number",
                "[Number(usual, least, most)] float wet;",
                "A number, what it is unless it is set, and the least and the most it may be.",
            ),
            mark(
                "Colour",
                "[Colour(red, green, blue)] float3 tint;",
                "A colour, linear and of BT.709, and what it is unless it is set.",
            ),
            mark(
                "Switch",
                "[Switch(1)] bool grows;",
                "On or off, and which it is unless it is set.",
            ),
            mark(
                "Picture",
                "[Picture(\"colour\")] Picture bark;",
                "A picture, and what it holds: colour, relief, finish, data or channels.",
            ),
            mark(
                "Shared",
                "[Shared(\"rain\")] float rain;",
                "A value the project shares, by its name: a number, a colour or a switch, set in one place for every material that reads it.",
            ),
            mark(
                "Hint",
                "[Hint(\"How wet it is\")]",
                "What the inspector says of the property.",
            ),
        ],
    },
    Shelf {
        named: "Place, what is known of where the surface is",
        words: &[
            alone(
                "Place",
                "Place place",
                "Where the surface is worked out: for a pixel or for a ray, and the same for both.",
            ),
            of(
                "Place",
                "spot",
                "Spot spot",
                "Where in the pictures, by the first set of coordinates, and how wide what asks sees it.",
            ),
            of(
                "Place",
                "set",
                "Spot set(uint number)",
                "Where in the pictures by another set of coordinates, from 0.",
            ),
            of(
                "Place",
                "world",
                "float3 world",
                "Where in the world, in metres. It goes on without a seam from one thing to the next.",
            ),
            of(
                "Place",
                "fromTheEye",
                "float3 fromTheEye",
                "The way from the eye to the place, in metres.",
            ),
            of(
                "Place",
                "normal",
                "float3 normal",
                "Which way the surface faces, in the world.",
            ),
            of(
                "Place",
                "tangent",
                "float3 tangent",
                "Which way the pictures run to the right, or nothing where the model has none.",
            ),
            of(
                "Place",
                "bitangent",
                "float3 bitangent",
                "Which way the pictures run upwards.",
            ),
            of(
                "Place",
                "own",
                "float3 own()",
                "Where on the thing itself, in metres, so that it moves with it.",
            ),
            of(
                "Place",
                "ownNormal",
                "float3 ownNormal()",
                "Which way the surface faces, seen from the thing itself.",
            ),
            of(
                "Place",
                "seconds",
                "float seconds",
                "The time of the world, which stands still while it does.",
            ),
            of(
                "Place",
                "thing",
                "uint thing",
                "A number that differs from thing to thing.",
            ),
            of(
                "Place",
                "tint",
                "float4 tint()",
                "The colour of the vertices, white where there is none.",
            ),
            of(
                "Place",
                "metresAcross",
                "float metresAcross()",
                "How wide a pixel or a ray is here, in metres.",
            ),
            of(
                "Place",
                "leaned",
                "float3 leaned(float4 relief, float strength)",
                "The normal, leant as a picture of relief says.",
            ),
            of(
                "Place",
                "leantAgainst",
                "float3 leantAgainst(float3 ownSlope)",
                "The normal, leant against how a height of one's own rises along each side of the thing.",
            ),
            of(
                "Place",
                "raisedBy",
                "float3 raisedBy(float here, float right, float down, float metres)",
                "The normal, leant as a height rises to the places stepped to: the height here, at stepped(0) and at stepped(1), and how many metres a height of 1 is.",
            ),
            of(
                "Place",
                "stepped",
                "Place stepped(uint side)",
                "The place a step along the surface, 0 across and 1 down, to look how what is worked out there differs.",
            ),
            of(
                "Place",
                "facedBy",
                "float2 facedBy(float3 leaned, float sharpness)",
                "How squarely that way faces the eye, and its edge where it turns away.",
            ),
            of(
                "Place",
                "alongTurned",
                "float3 alongTurned(float degrees)",
                "The way pictures run across the surface, turned by that many degrees towards the way they run up; what a grain runs along.",
            ),
            of(
                "Place",
                "varied",
                "float3 varied()",
                "The place on the thing itself, moved elsewhere for each thing, so that two of them differ.",
            ),
            of(
                "Place",
                "chance",
                "float chance()",
                "A number from 0 to 1 of the thing's own, the same all over it.",
            ),
            of(
                "Place",
                "ofTheWorld",
                "Sides ofTheWorld(float turnsAMetre)",
                "Pictures laid from three sides by the place in the world, for what has no coordinates.",
            ),
            of(
                "Place",
                "ofItsOwn",
                "Sides ofItsOwn(float turnsAMetre)",
                "Pictures laid from three sides by the place on the thing itself.",
            ),
        ],
    },
    Shelf {
        named: "Spot and pictures",
        words: &[
            alone(
                "Spot",
                "Spot spot",
                "A place in the pictures and how much of them what asks covers, which chooses how fine they are read.",
            ),
            of(
                "Spot",
                "at",
                "float2 at",
                "The coordinates themselves. A picture is read at a spot, as in my.bark.at(place.spot).",
            ),
            of(
                "Spot",
                "over",
                "float2 over",
                "How far they go across a pixel.",
            ),
            of(
                "Spot",
                "under",
                "float2 under",
                "How far they go down a pixel.",
            ),
            of(
                "Spot",
                "level",
                "float level",
                "How far they go across a ray, and below nothing for a pixel.",
            ),
            of(
                "Spot",
                "scaled",
                "Spot scaled(float times)",
                "The same place in pictures repeated so many times.",
            ),
            of(
                "Spot",
                "moved",
                "Spot moved(float2 by)",
                "The same place in pictures moved by so much.",
            ),
            of(
                "Spot",
                "turned",
                "Spot turned(float radians)",
                "The same place in turned pictures.",
            ),
            of(
                "Spot",
                "width",
                "float width()",
                "How much of a picture is covered, to fade out what is finer than that.",
            ),
            of(
                "Picture",
                "isGiven",
                "bool isGiven()",
                "Whether the wearer has given the picture.",
            ),
            of(
                "Picture",
                "reliefAt",
                "float4 reliefAt(Spot spot)",
                "A picture of relief there, and an even surface where none is given.",
            ),
            alone(
                "Sides",
                "Sides sides",
                "Three spots, one a side, and how much of each is seen.",
            ),
            of(
                "Sides",
                "read",
                "float4 read(Picture picture)",
                "The picture, from each side by its share.",
            ),
            of(
                "Sides",
                "shares",
                "float3 shares",
                "How much of each side is seen, which adds up to one.",
            ),
            of(
                "Sides",
                "leaned",
                "float3 leaned(Place place, Picture relief, float strength)",
                "The normal, leant as a picture of relief says from each side by its share.",
            ),
        ],
    },
    Shelf {
        named: "Surface, what is filled",
        words: &[
            alone(
                "Surface",
                "Surface surface = Surface(place);",
                "What the surface is. As it begins it is a grey, rough one.",
            ),
            of(
                "Surface",
                "colour",
                "float3 colour",
                "Its colour, linear and of BT.709, from 0 to 1.",
            ),
            of(
                "Surface",
                "metal",
                "float metal",
                "How much of a metal it is, from 0 to 1.",
            ),
            of(
                "Surface",
                "roughness",
                "float roughness",
                "How rough it is, from 0 to 1.",
            ),
            of(
                "Surface",
                "reflectance",
                "float reflectance",
                "How much it mirrors straight on where it is no metal: 0.04 is glass and most else.",
            ),
            of(
                "Surface",
                "occlusion",
                "float occlusion",
                "How open it lies to light from everywhere, 1 where nothing is in the way.",
            ),
            of(
                "Surface",
                "glow",
                "float3 glow",
                "The light it gives, in nits. It is found by light that happens on it and never aimed at.",
            ),
            of(
                "Surface",
                "alpha",
                "float alpha",
                "How much of it is there: 0 is a hole, 1 is whole, and between that share of it is.",
            ),
            of(
                "Surface",
                "letsThrough",
                "float letsThrough",
                "How much of the light it scatters comes out behind it, as with leaves and cloth, from 0 to 1.",
            ),
            of(
                "Surface",
                "sheen",
                "float3 sheen",
                "The colour of the light its fibres give back where one looks along them, as velvet and wool do; black, it has none.",
            ),
            of(
                "Surface",
                "sheenRoughness",
                "float sheenRoughness",
                "How far the light of its fibres spreads: low, it stays about the edges; high, it lies over all of it.",
            ),
            of(
                "Surface",
                "seeps",
                "float seeps",
                "How much of the light it scatters goes about beneath its surface first and comes out at another place of the same thing, from 0 to 1.",
            ),
            of(
                "Surface",
                "seepsMillimetres",
                "float3 seepsMillimetres",
                "How far red, green and blue light gets in it, in millimetres, before it has turned about.",
            ),
            of(
                "Surface",
                "seepsForward",
                "float seepsForward",
                "How much that light goes on ahead where it turns: 0 is every way alike, towards 1 straight on, below 0 back.",
            ),
            of(
                "Surface",
                "coat",
                "float coat",
                "How much of it lies under a clear coat that mirrors by a finish of its own, as lacquer and the clear over car paint do, from 0 to 1.",
            ),
            of(
                "Surface",
                "coatRoughness",
                "float coatRoughness",
                "How rough that coat is, whatever lies beneath it.",
            ),
            of(
                "Surface",
                "coatNormal",
                "float3 coatNormal",
                "Which way the coat faces in the world; it is the way the corners say, without the relief beneath it, until it is said.",
            ),
            of(
                "Surface",
                "grain",
                "float grain",
                "How far what it mirrors is drawn out along its grain, as on brushed metal and satin, from 0 to 1.",
            ),
            of(
                "Surface",
                "grainAlong",
                "float3 grainAlong",
                "Which way its grain runs in the world; it is the tangent until it is said.",
            ),
            alone(
                "surfaced",
                "Surface surfaced(float3 colour, float metal, float roughness, float reflectance, float occlusion, float3 normal, float3 glow)",
                "A whole surface said at once.",
            ),
            alone(
                "layered",
                "Surface layered(Surface under, Surface over, float share)",
                "One surface laid over another by a share from 0 to 1.",
            ),
        ],
    },
    Shelf {
        named: "Patterns",
        words: &[
            alone(
                "noise",
                "float noise(float3 at)",
                "A smooth pattern without a picture, from 0 to 1, about one hill a unit.",
            ),
            alone(
                "rough",
                "float rough(float3 at, uint octaves)",
                "The same with finer ones upon it, up to 8.",
            ),
            alone(
                "scattered",
                "float scattered(float3 cell)",
                "A number from 0 to 1 that differs from one whole cell to the next.",
            ),
            alone(
                "grained",
                "float grained(float3 at, uint octaves, float width)",
                "The same as rough, from 0 to 1, with what is finer than the width faded out.",
            ),
            alone(
                "celled",
                "float3 celled(float3 at)",
                "Space parted among points strewn about: how far to the nearest, how far to the edge of its cell, and a number of the cell's own.",
            ),
        ],
    },
    Shelf {
        named: "Arithmetic",
        words: &[
            alone(
                "divided",
                "float divided(float one, float other)",
                "One by the other, and nothing where the other is nothing. As float2 and float3 too.",
            ),
            alone(
                "remainder",
                "float remainder(float one, float other)",
                "What is left after dividing, never below nothing. As float2 and float3 too.",
            ),
            alone(
                "powered",
                "float powered(float one, float by)",
                "To a power, and nothing below nothing. As float2 and float3 too.",
            ),
            alone(
                "remapped",
                "float remapped(float value, float2 from, float2 to, bool isHeld)",
                "A number stretched from one range over another, and held within it where it is told to be.",
            ),
            alone(
                "ramped",
                "float3 ramped(float at, bool isEased, float4 stops[COUNT])",
                "What stands at a place along stops: each its place and three numbers.",
            ),
        ],
    },
];

const OF_THE_TONGUE: [Word; 25] = [
    alone("abs", "abs(x)", "Without its sign."),
    alone("clamp", "clamp(x, least, most)", "Held between two."),
    alone("cos", "cos(radians)", "The cosine."),
    alone("cross", "cross(a, b)", "What stands square to both."),
    alone("dot", "dot(a, b)", "How far one goes along the other."),
    alone("exp", "exp(x)", "e to the power."),
    alone("floor", "floor(x)", "The whole number below."),
    alone("fmod", "fmod(x, by)", "What is left after dividing."),
    alone("frac", "frac(x)", "What lies past the whole number."),
    alone("length", "length(v)", "How long it is."),
    alone("lerp", "lerp(from, to, share)", "Between two, by a share."),
    alone("log2", "log2(x)", "The logarithm of base two."),
    alone("max", "max(a, b)", "The greater."),
    alone("min", "min(a, b)", "The lesser."),
    alone("mul", "mul(matrix, v)", "A matrix times a vector."),
    alone("normalize", "normalize(v)", "The same way, of length one."),
    alone("pow", "pow(x, power)", "To a power."),
    alone("reflect", "reflect(way, normal)", "Mirrored."),
    alone("round", "round(x)", "The nearest whole number."),
    alone("saturate", "saturate(x)", "Held between 0 and 1."),
    alone("sign", "sign(x)", "-1, 0 or 1."),
    alone("sin", "sin(radians)", "The sine."),
    alone(
        "smoothstep",
        "smoothstep(from, to, x)",
        "0 to 1, eased at both ends.",
    ),
    alone("sqrt", "sqrt(x)", "The square root."),
    alone(
        "step",
        "step(edge, x)",
        "0 below the edge and 1 from it on.",
    ),
];

fn words() -> impl Iterator<Item = &'static Word> {
    SHELVES
        .iter()
        .flat_map(|shelf| shelf.words)
        .chain(&OF_THE_TONGUE)
}

impl Word {
    fn is_called(&self) -> bool {
        self.written
            .split_once(self.name)
            .is_some_and(|(_, after)| after.starts_with('('))
    }

    fn sort(&self) -> Sort {
        match self.belongs {
            Belongs::AsAMark => Sort::Hook,
            Belongs::To(_) if !self.is_called() => Sort::Handle,
            Belongs::Alone if self.name.starts_with(char::is_uppercase) => Sort::Part,
            Belongs::Alone | Belongs::To(_) => Sort::Verb,
        }
    }

    pub fn told(&self) -> Told {
        Told {
            written: vec![self.written.to_owned()],
            says: self.says.to_owned(),
            takes: Vec::new(),
            gives: None,
            example: String::new(),
        }
    }

    fn offered(&self) -> Offer {
        let (insert, caret) = if self.is_called() && self.name != WORKS_OUT {
            (format!("{}()", self.name), self.name.len() + 1)
        } else {
            (self.name.to_owned(), self.name.len())
        };

        Offer {
            label: self.name.to_owned(),
            insert,
            caret,
            detail: self.says.to_owned(),
            sort: self.sort(),
        }
    }
}

fn is_sized(word: &str) -> bool {
    SIZED.iter().any(|of| {
        word.strip_prefix(of).is_some_and(|size| {
            matches!(
                size.as_bytes(),
                [b'2'..=b'4'] | [b'2'..=b'4', b'x', b'2'..=b'4']
            )
        })
    })
}

fn owner_before(text: &str, at: usize) -> bool {
    text[..at].trim_end().ends_with('.')
}

fn opens_a_mark(text: &str, at: usize) -> bool {
    text[..at].trim_end().ends_with('[')
}

fn meant(text: &str, span: &Range<usize>) -> Option<&'static Word> {
    let word = &text[span.clone()];
    let is_a_member = owner_before(text, span.start);
    let is_a_mark = opens_a_mark(text, span.start);

    words().find(|known| {
        known.name == word
            && match known.belongs {
                Belongs::To(_) => is_a_member,
                Belongs::AsAMark => is_a_mark,
                Belongs::Alone => !is_a_member && !is_a_mark,
            }
    })
}

fn sort_of(text: &str, span: &Range<usize>) -> Sort {
    let word = &text[span.clone()];

    if KEYWORDS.contains(&word) {
        return Sort::Keyword;
    }

    if is_sized(word) || word == "Picture" && !opens_a_mark(text, span.start) {
        return Sort::Part;
    }

    meant(text, span).map_or(Sort::Name, Word::sort)
}

fn length_while(text: &str, holds: impl Fn(char) -> bool) -> usize {
    text.find(|letter| !holds(letter)).unwrap_or(text.len())
}

fn quoted(text: &str) -> usize {
    let mut is_escaped = false;

    for (at, letter) in text.char_indices().skip(1) {
        match letter {
            '\n' => return at,
            _ if is_escaped => is_escaped = false,
            '\\' => is_escaped = true,
            '"' => return at + 1,
            _ => {}
        }
    }

    text.len()
}

fn number(text: &str) -> usize {
    let mut before = ' ';

    text.char_indices()
        .find(|(_, letter)| {
            let is_of_a_power = matches!(before, 'e' | 'E') && matches!(letter, '+' | '-');
            let goes_on = letter.is_ascii_alphanumeric() || *letter == '.' || is_of_a_power;

            before = *letter;

            !goes_on
        })
        .map_or(text.len(), |(at, _)| at)
}

fn next_token(text: &str, at: usize, letter: char) -> Token {
    let left = &text[at..];
    let is_a_number = letter.is_ascii_digit()
        || letter == '.' && left[1..].starts_with(|next: char| next.is_ascii_digit());

    let (sort, length) = if left.starts_with("//") {
        (Sort::Remark, left.find('\n').unwrap_or(left.len()))
    } else if let Some(within) = left.strip_prefix(OPENS_A_REMARK) {
        let ends = within
            .find(CLOSES_A_REMARK)
            .map(|ends| OPENS_A_REMARK.len() + ends + CLOSES_A_REMARK.len());

        (Sort::Remark, ends.unwrap_or(left.len()))
    } else if letter == '"' {
        (Sort::Text, quoted(left))
    } else if is_a_number {
        (Sort::Number, number(left))
    } else if letter == '#' {
        (
            Sort::Keyword,
            1 + length_while(&left[1..], is_a_letter_of_a_name),
        )
    } else if is_a_letter_of_a_name(letter) {
        let length = length_while(left, is_a_letter_of_a_name);

        (sort_of(text, &(at..at + length)), length)
    } else if PUNCTUATION.contains(letter) {
        (Sort::Punctuation, letter.len_utf8())
    } else {
        (Sort::Operator, letter.len_utf8())
    };

    Token {
        sort,
        span: at..at + length,
    }
}

pub fn tokens_in(text: &str) -> Vec<Token> {
    let mut tokens = Vec::new();
    let mut at = 0;

    while let Some(letter) = text[at..].chars().next() {
        if letter.is_whitespace() {
            at += letter.len_utf8();

            continue;
        }

        let token = next_token(text, at, letter);

        at = token.span.end;
        tokens.push(token);
    }

    tokens
}

pub fn span_at(text: &str, line: usize, column: usize) -> Range<usize> {
    let mut lines = text.split_inclusive('\n');

    let begins: usize = lines
        .by_ref()
        .take(line.saturating_sub(1))
        .map(str::len)
        .sum();
    let within = lines.next().unwrap_or_default().trim_end();

    let at = begins
        + within
            .char_indices()
            .nth(column.saturating_sub(1))
            .map_or(within.len(), |(at, _)| at);

    tokens_in(text)
        .into_iter()
        .find(|token| token.span.contains(&at))
        .map_or(at..at, |token| token.span)
}

fn named_in<'a>(text: &'a str, tokens: &[Token], but: &Range<usize>) -> BTreeSet<&'a str> {
    tokens
        .iter()
        .filter(|token| token.sort == Sort::Name && token.span != *but)
        .map(|token| &text[token.span.clone()])
        .collect()
}

pub fn works_out_a_surface(text: &str) -> bool {
    tokens_in(text)
        .iter()
        .any(|token| text[token.span.clone()] == *WORKS_OUT)
}

fn begins_a_shared_name(text: &str, token: &Token) -> bool {
    let before = text[..token.span.start].trim_end();

    token.sort == Sort::Text
        && before
            .strip_suffix('(')
            .map(str::trim_end)
            .and_then(|before| before.strip_suffix(SHARED))
            .is_some_and(|before| before.trim_end().ends_with('['))
}

fn shared_names(
    text: &str,
    tokens: &[Token],
    caret: usize,
    shared: &SharedValues,
) -> Option<Offers> {
    let named = tokens
        .iter()
        .find(|token| token.span.start < caret && caret <= token.span.end)
        .filter(|token| begins_a_shared_name(text, token))?;
    let from = named.span.start + 1;
    let begun = text[from..caret].to_lowercase();

    let offers = shared
        .each()
        .filter(|(name, _)| name.to_lowercase().starts_with(&begun) && **name != text[from..caret])
        .map(|(name, value)| Offer {
            label: name.to_owned(),
            insert: name.to_owned(),
            caret: name.len(),
            detail: if value.hint.is_empty() {
                format!("A {} the project shares", value.is.kind().name())
            } else {
                value.hint.clone()
            },
            sort: Sort::Text,
        })
        .take(MOST_OFFERED)
        .collect();

    Some(Offers { from, offers })
}

pub fn offered(text: &str, tokens: &[Token], caret: usize, shared: &SharedValues) -> Offers {
    if let Some(offers) = shared_names(text, tokens, caret, shared) {
        return offers;
    }

    let from = word_before(text, caret);
    let begun = text[from..caret].to_lowercase();
    let is_a_member = owner_before(text, from);
    let is_a_mark = opens_a_mark(text, from);

    let is_in_no_code = tokens.iter().any(|token| {
        matches!(token.sort, Sort::Remark | Sort::Text | Sort::Number)
            && token.span.start < caret
            && caret <= token.span.end
    });

    if is_in_no_code || begun.is_empty() && !is_a_member {
        return Offers::default();
    }

    let fits = |name: &str| name.to_lowercase().starts_with(&begun);
    let is_to_be_said = |word: &&Word| match word.belongs {
        Belongs::To(_) => is_a_member,
        Belongs::AsAMark => is_a_mark,
        Belongs::Alone => !is_a_member && !is_a_mark,
    };

    let known: Vec<&Word> = words()
        .filter(is_to_be_said)
        .filter(|word| fits(word.name))
        .collect();
    let of_its_own = named_in(text, tokens, &(from..caret))
        .into_iter()
        .filter(|name| !is_a_mark && fits(name) && *name != &text[from..caret])
        .filter(|name| known.iter().all(|word| word.name != *name))
        .map(|name| Offer {
            label: name.to_owned(),
            insert: name.to_owned(),
            caret: name.len(),
            detail: "Of this file".to_owned(),
            sort: Sort::Name,
        });

    Offers {
        from,
        offers: of_its_own
            .chain(known.iter().map(|word| word.offered()))
            .take(MOST_OFFERED)
            .collect(),
    }
}

pub fn told_at(text: &str, tokens: &[Token], offset: usize) -> Option<(Range<usize>, Told)> {
    let token = tokens.iter().find(|token| token.span.contains(&offset))?;
    let is_a_word = matches!(
        token.sort,
        Sort::Verb | Sort::Hook | Sort::Handle | Sort::Part
    );

    meant(text, &token.span)
        .filter(|_| is_a_word)
        .map(|word| (token.span.clone(), word.told()))
}

#[cfg(test)]
mod tests {
    use std::{env, fs, process};

    use laurus_render::VOCABULARY;
    use laurus_runtime::{Opened, Roots, SharedValues};
    use laurus_script::Sort;

    use super::{SHELVES, offered, span_at, tokens_in, told_at, works_out_a_surface};

    const MOSS: &str = "import laurus;\n\nstruct Properties\n{\n    [Number(0.5, 0.0, 1.0)]\n    [Hint(\"How wet\")]\n    float wet;\n};\n\nSurface surfaceAt(Place place, Properties my)\n{\n    Surface surface = Surface(place);\n\n    surface.colour = lerp(0.1, 2e-1, my.wet); // dark\n\n    return surface;\n}\n";
    const OF_THE_JOINT: [&str; 7] = [
        "SharedAttribute",
        "NumberAttribute",
        "ColourAttribute",
        "SwitchAttribute",
        "PictureAttribute",
        "HintAttribute",
        "WordsOf",
    ];
    const CALLED_BY_THE_JOINT: [&str; 9] = [
        "propertiesOf",
        "placeOf",
        "laurusCut",
        "laurusCutInTime",
        "laurusLets",
        "laurusSheens",
        "laurusSeeps",
        "laurusCoats",
        "laurusGrains",
    ];

    fn sort_of(word: &str) -> Vec<Sort> {
        tokens_in(MOSS)
            .into_iter()
            .filter(|token| MOSS[token.span.clone()] == *word)
            .map(|token| token.sort)
            .collect()
    }

    fn names_told() -> Vec<&'static str> {
        SHELVES
            .iter()
            .flat_map(|shelf| shelf.words)
            .map(|word| word.name)
            .collect()
    }

    fn names_public_in(module: &str) -> Vec<&str> {
        module
            .lines()
            .filter_map(|line| line.trim().strip_prefix("public "))
            .filter(|line| !line.starts_with("__init"))
            .filter_map(|line| {
                let head = line.split(['(', ';', '<']).next()?;

                head.split_whitespace().last()
            })
            .collect()
    }

    #[test]
    fn the_text_of_a_surface_is_coloured_by_what_each_word_is() {
        assert_eq!(sort_of("import"), [Sort::Keyword]);
        assert_eq!(sort_of("Number"), [Sort::Hook]);
        assert_eq!(sort_of("\"How wet\""), [Sort::Text]);
        assert_eq!(sort_of("lerp"), [Sort::Verb]);
        assert_eq!(sort_of("colour"), [Sort::Handle]);
        assert_eq!(sort_of("wet"), [Sort::Name, Sort::Name]);
        assert_eq!(sort_of("2e-1"), [Sort::Number]);
        assert_eq!(sort_of("// dark"), [Sort::Remark]);
        assert_eq!(sort_of("Place"), [Sort::Part]);
    }

    #[test]
    fn after_a_dot_members_are_offered_and_elsewhere_what_stands_alone() {
        let at = |wrote: &str| {
            let text = format!("{MOSS}{wrote}");
            let offers = offered(
                &text,
                &tokens_in(&text),
                text.len(),
                &SharedValues::default(),
            );

            offers
                .offers
                .into_iter()
                .map(|offer| offer.label)
                .collect::<Vec<_>>()
        };

        assert!(at("my.we").contains(&"wet".to_owned()));
        assert!(at("place.").contains(&"fromTheEye".to_owned()));
        assert!(!at("place.").contains(&"noise".to_owned()));
        assert_eq!(at("noi"), ["noise"]);
        assert_eq!(at("[Swi"), ["Switch"]);
        assert!(at("// noi").is_empty());
        assert!(at("").is_empty());
    }

    #[test]
    fn within_the_quotes_of_a_shared_name_the_values_of_the_project_are_offered() {
        let folder = env::temp_dir().join(format!("laurus-names-{}", process::id()));

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(
            folder.join("project.toml"),
            "laurus = \"project\"\nversion = 1\nname = \"Wet\"\nvalues = \"values.toml\"\n",
        )
        .expect("a project");
        fs::write(
            folder.join("values.toml"),
            "laurus = \"values\"\nversion = 1\n[values.rain]\nis = \"number\"\nhint = \"How hard\"\n[values.team]\nis = \"colour\"\n",
        )
        .expect("values");

        let opened = Opened::at(&folder).ok();
        let roots = Roots::of(&folder.join("scene.toml"), opened.as_ref(), &folder);
        let shared = SharedValues::of(&roots);

        fs::remove_dir_all(&folder).ok();

        let at = |before: &str, after: &str| {
            let text = format!("struct Properties\n{{\n    {before}{after}");
            let caret = text.len() - after.len();

            let offers = offered(&text, &tokens_in(&text), caret, &shared);

            offers
                .offers
                .into_iter()
                .map(|offer| {
                    (
                        text[offers.from..caret].to_owned(),
                        offer.label,
                        offer.detail,
                    )
                })
                .collect::<Vec<_>>()
        };
        let named =
            |begun: &str, name: &str, says: &str| [begun, name, says].map(str::to_owned).into();

        assert_eq!(
            at("[Shared(\"", "\")] float wet;"),
            [
                named("", "rain", "How hard"),
                named("", "team", "A colour the project shares")
            ]
        );
        assert_eq!(at("[Shared( \"Ra", ""), [named("Ra", "rain", "How hard")]);
        assert_eq!(at("[Hint(\"ra", "\")]"), []);
        assert_eq!(at("[Shared(\"rain\"", ")]"), []);
    }

    #[test]
    fn a_place_the_compiler_tells_is_the_word_that_stands_there() {
        assert_eq!(&MOSS[span_at(MOSS, 7, 11)], "wet");
        assert_eq!(span_at(MOSS, 900, 4), MOSS.len()..MOSS.len());
        assert_eq!(span_at("", 0, 0), 0..0);
    }

    #[test]
    fn a_word_pointed_at_says_what_it_is() {
        let tokens = tokens_in(MOSS);
        let at = MOSS.find("lerp").expect("a word");

        let (span, said) = told_at(MOSS, &tokens, at + 1).expect("told");

        assert_eq!(&MOSS[span], "lerp");
        assert_eq!(said.written, ["lerp(from, to, share)"]);
        assert!(told_at(MOSS, &tokens, 0).is_none());
    }

    #[test]
    fn the_text_that_works_a_surface_out_is_told_from_one_that_others_import() {
        assert!(works_out_a_surface(MOSS));
        assert!(!works_out_a_surface(
            "import laurus; // surfaceAt is elsewhere"
        ));
    }

    #[test]
    fn everything_the_vocabulary_offers_is_told_and_nothing_it_does_not() {
        let public = names_public_in(VOCABULARY.module);
        let told = names_told();

        for name in &public {
            let is_of_the_joint = OF_THE_JOINT.contains(name) || CALLED_BY_THE_JOINT.contains(name);
            let is_of_a_mark = [
                "usual", "least", "most", "red", "green", "blue", "holds", "says", "name",
            ]
            .contains(name);
            let is_a_side = ["x", "y", "z"].contains(name);

            assert!(
                is_of_the_joint || is_of_a_mark || is_a_side || told.contains(name),
                "{name} is in the vocabulary and told nowhere"
            );
        }

        for name in told {
            let is_written_by_the_person = ["surfaceAt", "Properties"].contains(&name);
            let is_a_mark = OF_THE_JOINT.contains(&format!("{name}Attribute").as_str());

            assert!(
                is_written_by_the_person || is_a_mark || public.contains(&name),
                "{name} is told and is not in the vocabulary"
            );
        }
    }
}
