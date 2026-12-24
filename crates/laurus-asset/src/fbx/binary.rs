use fbx_rs::syntax::{self, AsciiValue, Document, Property};

const MAGIC: &[u8] = b"Kaydara FBX Binary  \0\x1a\0";
const COUNTS_IN_64_BITS_SINCE: u32 = 7500;
const BYTES_OF_AN_EMPTY_HEADER: usize = 25;
const OF_WHOLE_NUMBERS: [&[u8]; 6] = [
    b"PolygonVertexIndex",
    b"UVIndex",
    b"NormalsIndex",
    b"Materials",
    b"Smoothing",
    b"Indexes",
];

enum Holds {
    Doubles,
    Floats,
    FloatsAsBits,
    Longs,
    Wholes,
}

struct Writing<'a> {
    document: &'a Document<'a>,
    bytes: Vec<u8>,
}

fn holds(name: &[u8]) -> Holds {
    match name {
        b"KeyTime" => Holds::Longs,
        b"KeyValueFloat" => Holds::Floats,
        b"KeyAttrDataFloat" => Holds::FloatsAsBits,
        b"KeyAttrFlags" | b"KeyAttrRefCount" => Holds::Wholes,
        name if OF_WHOLE_NUMBERS.contains(&name) => Holds::Wholes,
        _ => Holds::Doubles,
    }
}

fn number(value: &AsciiValue<'_>) -> f64 {
    match value {
        AsciiValue::I64(number) => *number as f64,
        AsciiValue::F64(bits) => f64::from_bits(*bits),
        AsciiValue::NegativeZero | AsciiValue::Bare(_) => 0.0,
    }
}

fn kept_as_it_is(bytes: &[u8]) -> Vec<u8> {
    const WHAT_FOLLOWS_IS_DEFLATED: [u8; 2] = [0x78, 0x01];
    const ONE_LAST_BLOCK_AS_IT_IS: u8 = 1;

    let length = u16::try_from(bytes.len()).expect("a short array");
    let [low, high] = bytes.iter().fold([1_u32, 0], |[low, high], byte| {
        let low = (low + u32::from(*byte)) % 65_521;

        [low, (high + low) % 65_521]
    });

    [
        &WHAT_FOLLOWS_IS_DEFLATED[..],
        &[ONE_LAST_BLOCK_AS_IT_IS],
        &length.to_le_bytes(),
        &(!length).to_le_bytes(),
        bytes,
        &((high << 16) | low).to_be_bytes(),
    ]
    .concat()
}

fn picture_in(base64: &[u8]) -> Vec<u8> {
    let six = |letter: u8| match letter {
        b'A'..=b'Z' => letter - b'A',
        b'a'..=b'z' => letter - b'a' + 26,
        b'0'..=b'9' => letter - b'0' + 52,
        b'+' => 62,
        _ => 63,
    };

    base64
        .split(|letter| *letter == b'=')
        .next()
        .unwrap_or_default()
        .chunks(4)
        .flat_map(|four| {
            let whole = four.iter().enumerate().fold(0_u32, |whole, (at, letter)| {
                whole | u32::from(six(*letter)) << (18 - 6 * at)
            });

            whole.to_be_bytes()[1..four.len()].to_vec()
        })
        .collect()
}

impl Writing<'_> {
    fn array(&mut self, name: &[u8], values: &[AsciiValue<'_>]) {
        let numbers = values.iter().map(number);

        let (kind, bytes): (u8, Vec<u8>) = match holds(name) {
            Holds::Doubles => (b'd', numbers.flat_map(f64::to_le_bytes).collect()),
            Holds::Floats => (
                b'f',
                numbers
                    .flat_map(|number| (number as f32).to_le_bytes())
                    .collect(),
            ),
            Holds::FloatsAsBits => (
                b'f',
                numbers
                    .flat_map(|number| (number as i32).to_le_bytes())
                    .collect(),
            ),
            Holds::Longs => (
                b'l',
                numbers
                    .flat_map(|number| (number as i64).to_le_bytes())
                    .collect(),
            ),
            Holds::Wholes => (
                b'i',
                numbers
                    .flat_map(|number| (number as i32).to_le_bytes())
                    .collect(),
            ),
        };
        let is_deflated = values.len() > 4;

        let bytes = if is_deflated {
            kept_as_it_is(&bytes)
        } else {
            bytes
        };

        self.bytes.push(kind);

        for count in [
            values.len() as u32,
            u32::from(is_deflated),
            bytes.len() as u32,
        ] {
            self.bytes.extend(count.to_le_bytes());
        }

        self.bytes.extend(bytes);
    }

    fn text(&mut self, kind: u8, text: &[u8]) {
        self.bytes.push(kind);
        self.bytes.extend((text.len() as u32).to_le_bytes());
        self.bytes.extend(text);
    }

    fn property(&mut self, name: &[u8], at: usize, is_named: bool, property: &Property<'_>) {
        match property {
            Property::I64(number) if at == 0 || !is_named => {
                self.bytes.push(b'L');
                self.bytes.extend(number.to_le_bytes());
            }

            Property::I64(number) => {
                self.bytes.push(b'I');
                self.bytes.extend((*number as i32).to_le_bytes());
            }

            Property::F64(bits) => {
                self.bytes.push(b'D');
                self.bytes.extend(bits.to_le_bytes());
            }

            Property::String(text) if name == b"Content" => {
                self.text(b'R', &picture_in(text));
            }

            Property::String(text) => match text.windows(2).position(|two| two == b"::") {
                Some(at) => {
                    let whole = [&text[at + 2..], b"\0\x01", &text[..at]].concat();

                    self.text(b'S', &whole);
                }

                None => self.text(b'S', text),
            },

            Property::AsciiArray(values) => self.array(name, values),
            Property::AsciiBare(_) => self.bytes.extend(b"C\x01"),
            _ => self.bytes.extend(b"C\0"),
        }
    }

    fn node(&mut self, number: usize) {
        let document = self.document;
        let node = &document.nodes[number];

        let properties = &document.properties[node.properties.clone()];
        let starts = self.bytes.len();
        let is_64_bits = document.version >= COUNTS_IN_64_BITS_SINCE;

        assert!(is_64_bits, "only the later kind is written");

        self.bytes.extend([0; BYTES_OF_AN_EMPTY_HEADER - 1]);
        self.bytes.push(node.name.len() as u8);
        self.bytes.extend(node.name);

        let words_from = self.bytes.len();

        for (at, property) in properties.iter().enumerate() {
            self.property(node.name, at, node.name == b"P", property);
        }

        let bytes_of_words = self.bytes.len() - words_from;

        let children: Vec<usize> = document
            .nodes
            .iter()
            .enumerate()
            .filter(|(_, child)| child.parent == Some(number))
            .map(|(child, _)| child)
            .collect();

        for child in &children {
            self.node(*child);
        }

        if !children.is_empty() {
            self.bytes.extend([0; BYTES_OF_AN_EMPTY_HEADER]);
        }

        let ends = self.bytes.len();

        for (at, count) in [ends, properties.len(), bytes_of_words]
            .into_iter()
            .enumerate()
        {
            let at = starts + at * size_of::<u64>();

            self.bytes[at..at + size_of::<u64>()].copy_from_slice(&(count as u64).to_le_bytes());
        }
    }
}

pub fn as_binary(text: &str) -> Vec<u8> {
    let document = syntax::parse(text.as_bytes(), &syntax::Limits::default()).expect("a document");

    let mut writing = Writing {
        document: &document,
        bytes: MAGIC.to_vec(),
    };

    writing.bytes.extend(document.version.to_le_bytes());

    for (number, node) in document.nodes.iter().enumerate() {
        if node.parent.is_none() {
            writing.node(number);
        }
    }

    writing.bytes.extend([0; BYTES_OF_AN_EMPTY_HEADER]);
    writing.bytes
}

#[cfg(test)]
mod tests {
    use std::fs;

    use fbx_rs::syntax::Limits;
    use laurus_fuzz::Scratch;

    use super::as_binary;
    use crate::{
        brought::imported,
        fbx::walked::{Askew, Walked},
        library::Library,
    };

    const SMALL: &str = include_str!("../../tests/brought/small.fbx");

    #[test]
    fn what_is_walked_over_in_a_binary_file_is_what_is_in_the_same_text() {
        let limits = Limits::default();

        let walked = Walked::over(SMALL.as_bytes(), &limits).expect("a text");
        let binary = Walked::over(&as_binary(SMALL), &limits).expect("a binary");

        assert_eq!(format!("{walked:?}"), format!("{binary:?}"));

        assert_eq!(walked.centimetres_in_a_unit, 2.54);
        assert_eq!(walked.moves[&400].scaling, [2.0, 3.0]);
        assert_eq!(walked.moves[&400].rotation, 30.0);
        assert_eq!(
            walked.askew[&204],
            Askew {
                rotation: [0.0, 90.0, 0.0],
                scaling: [1.0, 1.0, 2.0],
                ..Askew::default()
            }
        );
        assert!(walked.pictures.iter().any(|name| name == "checks.png"));
        assert!(!walked.pictures.contains("rough.png"));
        assert_eq!(walked.says_what_is_smooth, [103].into());
        assert_eq!(walked.groups_of_levels, [203].into());
    }

    #[test]
    fn a_binary_file_is_the_model_the_same_text_is() {
        let scratch = Scratch::made();
        let library = Library::in_folder(scratch.path("library"));
        let picture = fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/tests/brought/checks.png"
        ));

        scratch.write("checks.png", &picture.expect("a picture"));

        let [text, binary] = [
            ("text.fbx", SMALL.as_bytes()),
            ("binary.fbx", &as_binary(SMALL)),
        ]
        .map(|(name, bytes)| {
            imported(&scratch.write(name, bytes), &library)
                .expect("a model")
                .it
        });

        assert_eq!(text.textures.len(), 2);
        assert_eq!(text.rig.clips.len(), 1);
        assert_eq!(text.rig.morphs.len(), 2);
        assert_eq!(text, binary);
    }
}
