use std::collections::{BTreeMap, BTreeSet};

use fbx_rs::syntax::{self, Document, Property, supported_version};

use crate::error::{Error, Result};

const MAGIC: &[u8] = b"Kaydara FBX Binary  \0";
const AT_THE_ORDER_OF_BYTES: usize = 22;
const AT_THE_VERSION: usize = 23;
const AFTER_THE_VERSION: usize = 27;
const COUNTS_IN_64_BITS_SINCE: u32 = 7500;
const DEEPEST_LOOKED_INTO: usize = 4;
const NAMES_OF_A_PICTURE: [&[u8]; 5] = [
    b"RelativeFilename",
    b"FileName",
    b"Filename",
    b"RelPath",
    b"Path",
];

enum Word<'a> {
    Number(f64),
    Text(&'a [u8]),
    Bytes(usize),
    Other,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Moves {
    pub translation: [f64; 2],
    pub rotation: f64,
    pub scaling: [f64; 2],
    pub turns_about: [f64; 2],
    pub scales_about: [f64; 2],
    pub is_swapped: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Askew {
    pub translation: [f64; 3],
    pub rotation: [f64; 3],
    pub scaling: [f64; 3],
}

#[derive(Debug)]
pub struct Walked {
    pub centimetres_in_a_unit: f64,
    pub askew: BTreeMap<i64, Askew>,
    pub moves: BTreeMap<i64, Moves>,
    pub pictures: BTreeSet<String>,
    pub says_what_is_smooth: BTreeSet<i64>,
    pub groups_of_levels: BTreeSet<i64>,
    carried: BTreeSet<String>,
    levels: BTreeSet<i64>,
    object: i64,
    names: Vec<String>,
}

struct Binary<'a> {
    bytes: &'a [u8],
    counts_in: usize,
}

struct Header<'a> {
    ends: usize,
    words: usize,
    words_from: usize,
    children_from: usize,
    name: &'a [u8],
}

impl Default for Moves {
    fn default() -> Self {
        Self {
            translation: [0.0; 2],
            rotation: 0.0,
            scaling: [1.0; 2],
            turns_about: [0.0; 2],
            scales_about: [0.0; 2],
            is_swapped: false,
        }
    }
}

impl Default for Askew {
    fn default() -> Self {
        Self {
            translation: [0.0; 3],
            rotation: [0.0; 3],
            scaling: [1.0; 3],
        }
    }
}

impl Default for Walked {
    fn default() -> Self {
        Self {
            centimetres_in_a_unit: 1.0,
            askew: BTreeMap::new(),
            moves: BTreeMap::new(),
            pictures: BTreeSet::new(),
            says_what_is_smooth: BTreeSet::new(),
            groups_of_levels: BTreeSet::new(),
            carried: BTreeSet::new(),
            levels: BTreeSet::new(),
            object: 0,
            names: Vec::new(),
        }
    }
}

impl Word<'_> {
    const fn number(&self) -> Option<f64> {
        match self {
            Self::Number(number) => Some(*number),
            _ => None,
        }
    }

    const fn text(&self) -> Option<&[u8]> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }
}

impl<'a> From<&'a Property<'a>> for Word<'a> {
    fn from(property: &'a Property<'a>) -> Self {
        match property {
            Property::I16(number) => Self::Number(f64::from(*number)),
            Property::Bool(number) | Property::BoolAlt(number) => Self::Number(f64::from(*number)),
            Property::I32(number) => Self::Number(f64::from(*number)),
            Property::F32(bits) => Self::Number(f64::from(f32::from_bits(*bits))),
            Property::F64(bits) => Self::Number(f64::from_bits(*bits)),
            Property::I64(number) => Self::Number(*number as f64),
            Property::String(text) => Self::Text(text),
            Property::Raw(bytes) => Self::Bytes(bytes.len()),
            _ => Self::Other,
        }
    }
}

fn is_looked_into(path: &[&[u8]]) -> bool {
    match path {
        [b"Objects" | b"Connections" | b"GlobalSettings"] => true,
        [
            b"Objects",
            b"Texture" | b"Video" | b"Geometry" | b"NodeAttribute" | b"Model",
        ] => true,

        [b"GlobalSettings", properties] | [b"Objects", b"Texture" | b"Model", properties] => {
            is_a_list_of_properties(properties)
        }

        _ => false,
    }
}

fn is_a_list_of_properties(name: &[u8]) -> bool {
    matches!(name, b"Properties70" | b"Properties60")
}

fn name_of(written: &[u8]) -> Option<String> {
    let name = String::from_utf8_lossy(written).trim().to_owned();

    (!name.is_empty()).then_some(name)
}

impl Walked {
    fn begins(&mut self, words: &[Word<'_>]) {
        self.is_done_with_a_picture(false);
        self.object = words
            .first()
            .and_then(Word::number)
            .map_or(0, |id| id as i64);
    }

    fn is_done_with_a_picture(&mut self, is_carried: bool) {
        let names = std::mem::take(&mut self.names);

        if is_carried {
            self.carried.extend(names);
        } else {
            self.pictures.extend(names);
        }
    }

    fn moves_a_picture(&mut self, name: &[u8], numbers: &[f64]) {
        let Some(first) = numbers.first().copied() else {
            return;
        };

        let moves = self.moves.entry(self.object).or_default();
        let pair = [first, numbers.get(1).copied().unwrap_or(first)];

        match name {
            b"Translation" => moves.translation = pair,
            b"Rotation" => moves.rotation = numbers.get(2).copied().unwrap_or(0.0),
            b"Scaling" => moves.scaling = pair,
            b"TextureRotationPivot" => moves.turns_about = pair,
            b"TextureScalingPivot" => moves.scales_about = pair,
            b"UVSwap" => moves.is_swapped = first != 0.0,
            _ => {}
        }
    }

    fn lays_askew(&mut self, name: &[u8], numbers: &[f64]) {
        let Some(three) = numbers.first_chunk().copied() else {
            return;
        };
        let part = |askew: &mut Askew| match name {
            b"GeometricTranslation" => askew.translation = three,
            b"GeometricRotation" => askew.rotation = three,
            _ => askew.scaling = three,
        };

        part(self.askew.entry(self.object).or_default());
    }

    fn property(&mut self, owner: &[u8], words: &[Word<'_>]) {
        let Some(name) = words.first().and_then(Word::text) else {
            return;
        };
        let numbers = || -> Vec<f64> { words.iter().skip(1).filter_map(Word::number).collect() };

        match (owner, name) {
            (b"Texture", _) => self.moves_a_picture(name, &numbers()),

            (b"Model", b"GeometricTranslation" | b"GeometricRotation" | b"GeometricScaling") => {
                self.lays_askew(name, &numbers());
            }

            (b"GlobalSettings", b"UnitScaleFactor") => {
                if let Some(unit) = numbers().first() {
                    self.centimetres_in_a_unit = *unit;
                }
            }

            _ => {}
        }
    }

    fn takes(&mut self, path: &[&[u8]], words: &[Word<'_>]) {
        match path {
            [b"Objects", _] => {
                self.begins(words);

                let class = words.last().and_then(Word::text);

                if path[1] == b"NodeAttribute" && class == Some(b"LodGroup") {
                    self.levels.insert(self.object);
                }
            }

            [b"Objects", b"Texture" | b"Video", name] if NAMES_OF_A_PICTURE.contains(name) => {
                self.names
                    .extend(words.first().and_then(Word::text).and_then(name_of));
            }

            [b"Objects", b"Video", b"Content"] => {
                if matches!(words.first(), Some(Word::Bytes(1..) | Word::Text([_, ..]))) {
                    self.is_done_with_a_picture(true);
                }
            }

            [b"Objects", b"Geometry", b"LayerElementSmoothing"] => {
                self.says_what_is_smooth.insert(self.object);
            }

            [b"Objects", owner @ (b"Texture" | b"Model"), list, _]
            | [owner @ b"GlobalSettings", list, _]
                if is_a_list_of_properties(list) =>
            {
                self.property(owner, words);
            }

            [b"Connections", _] => {
                if let [_, Word::Number(child), Word::Number(parent), ..] = words
                    && self.levels.contains(&(*child as i64))
                {
                    self.groups_of_levels.insert(*parent as i64);
                }
            }

            _ => {}
        }
    }

    fn done(mut self) -> Self {
        self.is_done_with_a_picture(false);
        self.pictures = &self.pictures - &self.carried;
        self.moves.retain(|_, moves| *moves != Moves::default());
        self.askew.retain(|_, askew| *askew != Askew::default());

        self
    }
}

impl<'a> Binary<'a> {
    fn count(&self, at: usize) -> Option<usize> {
        let bytes = self.bytes.get(at..)?;

        if self.counts_in == size_of::<u64>() {
            usize::try_from(u64::from_le_bytes(*bytes.first_chunk()?)).ok()
        } else {
            usize::try_from(u32::from_le_bytes(*bytes.first_chunk()?)).ok()
        }
    }

    fn header(&self, at: usize) -> Option<Header<'a>> {
        let [ends, words, bytes_of_words] =
            [0, 1, 2].map(|part| self.count(at + part * self.counts_in));
        let at_the_name = at + 3 * self.counts_in;
        let letters = usize::from(*self.bytes.get(at_the_name)?);

        let words_from = at_the_name + 1 + letters;

        let ends = ends.filter(|ends| *ends > at && *ends <= self.bytes.len())?;
        let children_from = words_from.checked_add(bytes_of_words?)?;

        Some(Header {
            ends,
            words: words?,
            words_from,
            children_from: Some(children_from).filter(|from| *from <= ends)?,
            name: self.bytes.get(at_the_name + 1..words_from)?,
        })
    }

    fn word(&self, at: &mut usize) -> Option<Word<'a>> {
        let kind = *self.bytes.get(*at)?;
        let bytes = self.bytes.get(*at + 1..)?;

        let long = |at: usize| Some(u32::from_le_bytes(*bytes.get(at..)?.first_chunk()?) as usize);

        let (word, length) = match kind {
            b'Y' => (
                Word::Number(f64::from(i16::from_le_bytes(*bytes.first_chunk()?))),
                2,
            ),
            b'C' | b'B' => (Word::Number(f64::from(*bytes.first()?)), 1),
            b'I' => (
                Word::Number(f64::from(i32::from_le_bytes(*bytes.first_chunk()?))),
                4,
            ),
            b'F' => (
                Word::Number(f64::from(f32::from_le_bytes(*bytes.first_chunk()?))),
                4,
            ),
            b'D' => (Word::Number(f64::from_le_bytes(*bytes.first_chunk()?)), 8),
            b'L' => (
                Word::Number(i64::from_le_bytes(*bytes.first_chunk()?) as f64),
                8,
            ),

            b'S' => {
                let letters = long(0)?;

                (Word::Text(bytes.get(4..4 + letters)?), 4 + letters)
            }

            b'R' => {
                let length = long(0)?;

                (Word::Bytes(length), 4 + length)
            }

            b'f' | b'd' | b'l' | b'i' | b'b' | b'c' => (Word::Other, 12 + long(8)?),
            _ => return None,
        };

        *at += 1 + length;

        Some(word)
    }

    fn words(&self, header: &Header<'a>) -> Vec<Word<'a>> {
        let mut at = header.words_from;
        let mut words = Vec::new();

        while words.len() < header.words && at < header.children_from {
            let Some(word) = self.word(&mut at) else {
                break;
            };

            words.push(word);
        }

        words
    }

    fn walk(&self, range: [usize; 2], path: &mut Vec<&'a [u8]>, walked: &mut Walked) {
        let [mut at, ends] = range;

        while at < ends {
            let Some(header) = self.header(at) else {
                return;
            };

            path.push(header.name);
            walked.takes(path, &self.words(&header));

            if is_looked_into(path) && path.len() < DEEPEST_LOOKED_INTO {
                self.walk([header.children_from, header.ends], path, walked);
            }

            path.pop();
            at = header.ends;
        }
    }
}

fn path_of<'a>(document: &'a Document<'a>, node: usize) -> Option<Vec<&'a [u8]>> {
    let mut path = Vec::with_capacity(DEEPEST_LOOKED_INTO);
    let mut at = Some(node);

    while let Some(node) = at {
        if path.len() == DEEPEST_LOOKED_INTO {
            return None;
        }

        path.push(document.nodes[node].name);
        at = document.nodes[node].parent;
    }

    path.reverse();

    let is_reached = (1..path.len()).all(|above| is_looked_into(&path[..above]));

    is_reached.then_some(path)
}

fn walked_as_parsed(bytes: &[u8], limits: &syntax::Limits) -> Result<Walked> {
    let document = syntax::parse(bytes, limits).map_err(|why| match why {
        syntax::Error::UnsupportedVersion { v } => Error::FbxOfVersion { version: v },
        why => Error::GarbledFbx { why },
    })?;
    let mut walked = Walked::default();

    for (node, about) in document.nodes.iter().enumerate() {
        let Some(path) = path_of(&document, node) else {
            continue;
        };
        let words: Vec<Word<'_>> = document.properties[about.properties.clone()]
            .iter()
            .map(Word::from)
            .collect();

        walked.takes(&path, &words);
    }

    Ok(walked.done())
}

impl Walked {
    pub fn over(bytes: &[u8], limits: &syntax::Limits) -> Result<Self> {
        let is_the_usual_binary =
            bytes.starts_with(MAGIC) && bytes.get(AT_THE_ORDER_OF_BYTES) == Some(&0);
        let version = bytes
            .get(AT_THE_VERSION..)
            .and_then(|bytes| bytes.first_chunk())
            .filter(|_| is_the_usual_binary);

        let Some(version) = version.map(|bytes| u32::from_le_bytes(*bytes)) else {
            return walked_as_parsed(bytes, limits);
        };

        if !supported_version(version) {
            return Err(Error::FbxOfVersion { version });
        }

        let binary = Binary {
            bytes,
            counts_in: if version >= COUNTS_IN_64_BITS_SINCE {
                size_of::<u64>()
            } else {
                size_of::<u32>()
            },
        };
        let mut walked = Self::default();

        binary.walk(
            [AFTER_THE_VERSION, bytes.len()],
            &mut Vec::new(),
            &mut walked,
        );

        Ok(walked.done())
    }
}
