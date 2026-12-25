use std::{collections::BTreeMap, path::Path};

use laurus_core::{FARTHEST_ORDER_OF_A_PIECE, MOST_PIECES_OF_A_FIGURE};
use toml::{Table, Value};

use crate::{
    error::{Error, Result},
    header::{headed, undated},
    keys::{Keyed, Keys, Unkeyed},
    manifest::is_a_name_within,
    value::Step,
};

pub const LONGEST_CLIP: f64 = 600.0;
pub const SLOWEST_PACE: f64 = 0.05;
pub const FASTEST_PACE: f64 = 20.0;
pub const MOST_JOINTS_KEYED: usize = 1024;
pub const MOST_MARKS_OF_A_CLIP: usize = 1024;
pub const LONGEST_NAME_OF_A_CLIP: usize = 64;
pub const MOST_OF_A_WEIGHT: f64 = 4.0;

const SMALLEST_SIZE: f64 = 1e-3;
const LARGEST_SIZE: f64 = 1e3;
const KIND: &str = "clip";
const ENDING_OF_THEIR_FOLDER: &str = ".clips";
const ENDING: &str = ".toml";
const FROM: &str = "from";
const FILE: &str = "file";
const CLIP: &str = "clip";
const BEGINS: &str = "begins";
const ENDS: &str = "ends";
const PACE: &str = "pace";
const MIRRORED: &str = "mirrored";
const PAIRS: &str = "pairs";
const LASTS: &str = "lasts";
const JOINS_OVER: &str = "joins_over";
const TRAVELS: &str = "travels";
const JOINTS: &str = "joints";
const ADDS: &str = "adds";
const PLACE: &str = "place";
const TURN: &str = "turn";
const SIZE: &str = "size";
const PIECES: &str = "pieces";
const ORDER: &str = "order";
const SHOWS: &str = "shows";
const SHAPES: &str = "shapes";
const MARKS: &str = "marks";
const SECONDS: &str = "seconds";
const TELLS: &str = "tells";
const ENTERED: &str = "entered";

const STEPS: &[Step] = &[];

#[derive(Clone, Debug, PartialEq)]
pub struct TakenFrom {
    pub file: String,
    pub clip: String,
    pub begins: f64,
    pub ends: Option<f64>,
    pub pace: f64,
    pub mirrored: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Began {
    Nothing { lasts: f64 },
    Clip(TakenFrom),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Channel {
    Turn,
    Place,
    Size,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyedJoint {
    pub adds: bool,
    pub place: Keys,
    pub turn: Keys,
    pub size: Keys,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Swapped {
    Order,
    Picture,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct KeyedPiece {
    pub order: Keys,
    pub shows: Keys,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct MarkOfAClip {
    pub seconds: f64,
    pub tells: String,
    pub lasts: f64,
    pub entered: String,
}

#[derive(Clone, Debug, PartialEq)]
pub struct MadeClip {
    pub origin: Began,
    pub pairs: BTreeMap<String, String>,
    pub joins_over: f64,
    pub travels: String,
    pub joints: BTreeMap<String, KeyedJoint>,
    pub pieces: BTreeMap<String, KeyedPiece>,
    pub shapes: BTreeMap<String, Keys>,
    pub marks: Vec<MarkOfAClip>,
    besides: Table,
}

pub fn folder_of_the_clips_of(model: &str) -> String {
    let (folder, name) = model
        .rfind('/')
        .map_or(("", model), |slash| model.split_at(slash + 1));
    let stem = name.rfind('.').filter(|dot| *dot > 0);

    format!(
        "{folder}{}{ENDING_OF_THEIR_FOLDER}",
        &name[..stem.unwrap_or(name.len())]
    )
}

pub fn file_of_a_made_clip(model: &str, clip: &str) -> String {
    format!("{}/{clip}{ENDING}", folder_of_the_clips_of(model))
}

pub fn may_name_a_clip(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= LONGEST_NAME_OF_A_CLIP
        && !name.starts_with('.')
        && name.trim() == name
        && !name
            .chars()
            .any(|letter| letter.is_control() || matches!(letter, '/' | '\\' | ':'))
}

pub fn name_of_a_made_clip(file: &Path) -> Option<&str> {
    let folder = file.parent()?.file_name()?.to_str()?;
    let name = file.file_name()?.to_str()?.strip_suffix(ENDING)?;

    (folder.len() > ENDING_OF_THEIR_FOLDER.len()
        && folder.ends_with(ENDING_OF_THEIR_FOLDER)
        && may_name_a_clip(name))
    .then_some(name)
}

const fn wrong(key: &'static str) -> Error {
    Error::SaysWrong { kind: KIND, key }
}

fn said<T>(
    table: &mut Table,
    key: &'static str,
    understood: impl FnOnce(Value) -> Option<T>,
) -> Result<Option<T>> {
    table
        .remove(key)
        .map(|said| understood(said).ok_or(wrong(key)))
        .transpose()
}

fn text(said: Value) -> Option<String> {
    match said {
        Value::String(text) => Some(text),
        _ => None,
    }
}

fn table(said: Value) -> Option<Table> {
    match said {
        Value::Table(table) => Some(table),
        _ => None,
    }
}

fn flag(said: Value) -> Option<bool> {
    said.as_bool()
}

fn number_within(least: f64, most: f64) -> impl Fn(Value) -> Option<f64> {
    move |said| {
        let number = match said {
            Value::Float(number) => number,
            Value::Integer(number) => number as f64,
            _ => return None,
        };

        (least..=most).contains(&number).then_some(number)
    }
}

fn a_moment(said: Value) -> Option<f64> {
    number_within(0.0, LONGEST_CLIP)(said)
}

fn keys_within(
    table: &mut Table,
    (joint, channel): (&str, Channel),
    is_within: impl Fn(f64) -> bool,
) -> Result<Keys> {
    let unkeyed = |why| Error::JointUnkeyed {
        joint: joint.to_owned(),
        channel: channel.word(),
        why,
    };
    let written = said(table, channel.word(), text)?.unwrap_or_default();

    let keys = Keys::read(&written).map_err(unkeyed)?;

    for (key, held) in keys.iter().enumerate() {
        let Keyed::Three(three) = held.is else {
            return Err(unkeyed(Unkeyed::NotThree));
        };

        if !three.into_iter().all(&is_within) {
            return Err(unkeyed(Unkeyed::OutOfRange { line: key + 1 }));
        }
    }

    Ok(keys)
}

impl Channel {
    pub const ALL: [Self; 3] = [Self::Turn, Self::Place, Self::Size];

    pub const fn word(self) -> &'static str {
        match self {
            Self::Turn => TURN,
            Self::Place => PLACE,
            Self::Size => SIZE,
        }
    }

    pub const fn as_it_was(self) -> [f64; 3] {
        match self {
            Self::Turn | Self::Place => [0.0; 3],
            Self::Size => [1.0; 3],
        }
    }

    pub fn held(self, value: [f64; 3]) -> [f64; 3] {
        match self {
            Self::Turn | Self::Place => value,
            Self::Size => value.map(|part| part.clamp(SMALLEST_SIZE, LARGEST_SIZE)),
        }
    }

    pub fn may_be(self, value: [f64; 3]) -> bool {
        match self {
            Self::Turn | Self::Place => value.iter().all(|part| part.is_finite()),
            Self::Size => value.iter().all(|part| is_a_size(*part)),
        }
    }
}

fn is_a_size(part: f64) -> bool {
    (SMALLEST_SIZE..=LARGEST_SIZE).contains(&part)
}

impl Default for TakenFrom {
    fn default() -> Self {
        Self {
            file: String::new(),
            clip: String::new(),
            begins: 0.0,
            ends: None,
            pace: 1.0,
            mirrored: false,
        }
    }
}

impl TakenFrom {
    fn read(mut table: Table) -> Result<Self> {
        let file = said(&mut table, FILE, text)?.unwrap_or_default();

        if !file.is_empty() && !is_a_name_within(&file) {
            return Err(Error::LeadsOut { path: file });
        }

        let taken = Self {
            file,
            clip: said(&mut table, CLIP, text)?.ok_or(wrong(CLIP))?,
            begins: said(&mut table, BEGINS, number_within(0.0, 1e6))?.unwrap_or(0.0),
            ends: said(&mut table, ENDS, number_within(0.0, 1e6))?,
            pace: said(&mut table, PACE, number_within(SLOWEST_PACE, FASTEST_PACE))?.unwrap_or(1.0),
            mirrored: said(&mut table, MIRRORED, flag)?.unwrap_or(false),
        };

        if taken.ends.is_some_and(|ends| ends < taken.begins) {
            return Err(wrong(ENDS));
        }

        Ok(taken)
    }

    fn written(&self) -> Table {
        let mut table = Table::from_iter([(CLIP.to_owned(), self.clip.clone().into())]);

        if !self.file.is_empty() {
            table.insert(FILE.to_owned(), self.file.clone().into());
        }

        if self.begins > 0.0 {
            table.insert(BEGINS.to_owned(), self.begins.into());
        }

        if let Some(ends) = self.ends {
            table.insert(ENDS.to_owned(), ends.into());
        }

        if self.pace.total_cmp(&1.0).is_ne() {
            table.insert(PACE.to_owned(), self.pace.into());
        }

        if self.mirrored {
            table.insert(MIRRORED.to_owned(), true.into());
        }

        table
    }
}

impl KeyedJoint {
    pub const fn keys(&self, channel: Channel) -> &Keys {
        match channel {
            Channel::Turn => &self.turn,
            Channel::Place => &self.place,
            Channel::Size => &self.size,
        }
    }

    pub const fn keys_mut(&mut self, channel: Channel) -> &mut Keys {
        match channel {
            Channel::Turn => &mut self.turn,
            Channel::Place => &mut self.place,
            Channel::Size => &mut self.size,
        }
    }

    pub fn has_no_keys(&self) -> bool {
        Channel::ALL
            .into_iter()
            .all(|channel| self.keys(channel).count() == 0)
    }

    fn read(joint: &str, written: Value) -> Result<Self> {
        let Value::Table(mut table) = written else {
            return Err(wrong(JOINTS));
        };

        Ok(Self {
            adds: said(&mut table, ADDS, flag)?.unwrap_or(false),
            place: keys_within(&mut table, (joint, Channel::Place), |_| true)?,
            turn: keys_within(&mut table, (joint, Channel::Turn), |_| true)?,
            size: keys_within(&mut table, (joint, Channel::Size), is_a_size)?,
        })
    }

    fn written(&self) -> Table {
        let mut table = Table::new();

        if self.adds {
            table.insert(ADDS.to_owned(), true.into());
        }

        for channel in Channel::ALL {
            let keys = self.keys(channel);

            if keys.count() > 0 {
                table.insert(channel.word().to_owned(), keys.written().into());
            }
        }

        table
    }
}

fn keys_of_a_piece(table: &mut Table, piece: &str, swapped: Swapped) -> Result<Keys> {
    let unkeyed = |why| Error::PieceUnkeyed {
        piece: piece.to_owned(),
        swapped: swapped.word(),
        why,
    };
    let written = said(table, swapped.word(), text)?.unwrap_or_default();

    let keys = Keys::read(&written).map_err(unkeyed)?;

    for (key, held) in keys.iter().enumerate() {
        swapped
            .may_be(&held.is)
            .then_some(())
            .ok_or_else(|| unkeyed(swapped.is_no_value_of(key + 1)))?;
    }

    Ok(keys)
}

fn keys_of_a_shape(shape: &str, written: Value) -> Result<Keys> {
    let Value::String(written) = written else {
        return Err(Error::ShapeNotKeys {
            shape: shape.to_owned(),
        });
    };
    let unkeyed = |why| Error::ShapeUnkeyed {
        shape: shape.to_owned(),
        why,
    };

    let keys = Keys::read(&written).map_err(unkeyed)?;

    for (key, held) in keys.iter().enumerate() {
        is_a_weight(&held.is)
            .then_some(())
            .ok_or_else(|| unkeyed(Unkeyed::NotAWeight { line: key + 1 }))?;
    }

    Ok(keys)
}

pub fn is_a_weight(value: &Keyed) -> bool {
    matches!(value, Keyed::Number(weight) if weight.abs() <= MOST_OF_A_WEIGHT)
}

impl Swapped {
    pub const ALL: [Self; 2] = [Self::Order, Self::Picture];

    pub const fn word(self) -> &'static str {
        match self {
            Self::Order => ORDER,
            Self::Picture => SHOWS,
        }
    }

    pub fn may_be(self, value: &Keyed) -> bool {
        match (self, value) {
            (Self::Order, Keyed::Number(order)) => {
                order.fract() == 0.0 && order.abs() <= f64::from(FARTHEST_ORDER_OF_A_PIECE)
            }

            (Self::Picture, Keyed::Text(name)) => !name.is_empty(),
            _ => false,
        }
    }

    const fn is_no_value_of(self, line: usize) -> Unkeyed {
        match self {
            Self::Order => Unkeyed::NotAnOrder { line },
            Self::Picture => Unkeyed::NotAPicture { line },
        }
    }
}

impl KeyedPiece {
    pub const fn keys(&self, swapped: Swapped) -> &Keys {
        match swapped {
            Swapped::Order => &self.order,
            Swapped::Picture => &self.shows,
        }
    }

    pub const fn keys_mut(&mut self, swapped: Swapped) -> &mut Keys {
        match swapped {
            Swapped::Order => &mut self.order,
            Swapped::Picture => &mut self.shows,
        }
    }

    pub fn has_no_keys(&self) -> bool {
        Swapped::ALL
            .into_iter()
            .all(|swapped| self.keys(swapped).count() == 0)
    }

    fn read(piece: &str, written: Value) -> Result<Self> {
        let Value::Table(mut table) = written else {
            return Err(wrong(PIECES));
        };

        Ok(Self {
            order: keys_of_a_piece(&mut table, piece, Swapped::Order)?,
            shows: keys_of_a_piece(&mut table, piece, Swapped::Picture)?,
        })
    }

    fn written(&self) -> Table {
        Swapped::ALL
            .into_iter()
            .filter(|swapped| self.keys(*swapped).count() > 0)
            .map(|swapped| {
                (
                    swapped.word().to_owned(),
                    self.keys(swapped).written().into(),
                )
            })
            .collect()
    }
}

impl MarkOfAClip {
    fn read(written: Value) -> Result<Self> {
        let Value::Table(mut table) = written else {
            return Err(wrong(MARKS));
        };

        Ok(Self {
            seconds: said(&mut table, SECONDS, a_moment)?.unwrap_or(0.0),
            tells: said(&mut table, TELLS, text)?.unwrap_or_default(),
            lasts: said(&mut table, LASTS, a_moment)?.unwrap_or(0.0),
            entered: said(&mut table, ENTERED, text)?.unwrap_or_default(),
        })
    }

    fn written(&self) -> Table {
        let mut table = Table::from_iter([(SECONDS.to_owned(), self.seconds.into())]);

        for (key, word) in [(TELLS, &self.tells), (ENTERED, &self.entered)] {
            if !word.is_empty() {
                table.insert(key.to_owned(), word.clone().into());
            }
        }

        if self.lasts > 0.0 {
            table.insert(LASTS.to_owned(), self.lasts.into());
        }

        table
    }
}

impl MadeClip {
    fn of(origin: Began) -> Self {
        Self {
            origin,
            pairs: BTreeMap::new(),
            joins_over: 0.0,
            travels: String::new(),
            joints: BTreeMap::new(),
            pieces: BTreeMap::new(),
            shapes: BTreeMap::new(),
            marks: Vec::new(),
            besides: Table::new(),
        }
    }

    pub fn from_nothing(lasts: f64) -> Self {
        Self::of(Began::Nothing { lasts })
    }

    pub fn from_a_clip(clip: &str) -> Self {
        Self::of(Began::Clip(TakenFrom {
            clip: clip.to_owned(),
            ..TakenFrom::default()
        }))
    }

    pub const fn taken(&self) -> Option<&TakenFrom> {
        match &self.origin {
            Began::Clip(taken) => Some(taken),
            Began::Nothing { .. } => None,
        }
    }

    pub fn read(written: &str) -> Result<Self> {
        let mut says = undated(written, KIND, STEPS)?;

        let from = said(&mut says, FROM, table)?
            .map(TakenFrom::read)
            .transpose()?;
        let lasts = said(&mut says, LASTS, a_moment)?;
        let origin = match (from, lasts) {
            (Some(taken), None) => Began::Clip(taken),
            (None, Some(lasts)) if lasts > 0.0 => Began::Nothing { lasts },
            _ => return Err(wrong(LASTS)),
        };

        let pairs = said(&mut says, PAIRS, table)?
            .unwrap_or_default()
            .into_iter()
            .map(|(one, other)| Ok((one, text(other).ok_or(wrong(PAIRS))?)))
            .collect::<Result<BTreeMap<_, _>>>()?;
        let joins_over = said(&mut says, JOINS_OVER, a_moment)?.unwrap_or(0.0);
        let travels = said(&mut says, TRAVELS, text)?.unwrap_or_default();

        let keyed = said(&mut says, JOINTS, table)?.unwrap_or_default();

        if keyed.len() > MOST_JOINTS_KEYED || pairs.len() > MOST_JOINTS_KEYED {
            return Err(wrong(JOINTS));
        }

        let joints = keyed
            .into_iter()
            .map(|(joint, written)| {
                let keyed = KeyedJoint::read(&joint, written)?;

                Ok((joint, keyed))
            })
            .collect::<Result<BTreeMap<_, _>>>()?;

        let swapped = said(&mut says, PIECES, table)?.unwrap_or_default();

        if swapped.len() > MOST_PIECES_OF_A_FIGURE {
            return Err(wrong(PIECES));
        }

        let pieces = swapped
            .into_iter()
            .map(|(piece, written)| {
                let keyed = KeyedPiece::read(&piece, written)?;

                Ok((piece, keyed))
            })
            .collect::<Result<BTreeMap<_, _>>>()?;

        let shaped = said(&mut says, SHAPES, table)?.unwrap_or_default();

        if shaped.len() > MOST_JOINTS_KEYED {
            return Err(wrong(SHAPES));
        }

        let shapes = shaped
            .into_iter()
            .map(|(shape, written)| {
                let keys = keys_of_a_shape(&shape, written)?;

                Ok((shape, keys))
            })
            .collect::<Result<BTreeMap<_, _>>>()?;

        let marks = said(&mut says, MARKS, |said| match said {
            Value::Array(marks) if marks.len() <= MOST_MARKS_OF_A_CLIP => Some(marks),
            _ => None,
        })?
        .unwrap_or_default()
        .into_iter()
        .map(MarkOfAClip::read)
        .collect::<Result<Vec<_>>>()?;

        Ok(Self {
            origin,
            pairs,
            joins_over,
            travels,
            joints,
            pieces,
            shapes,
            marks,
            besides: says,
        })
    }

    pub fn written(&self) -> String {
        let mut says = Table::new();

        match &self.origin {
            Began::Nothing { lasts } => says.insert(LASTS.to_owned(), (*lasts).into()),
            Began::Clip(taken) => says.insert(FROM.to_owned(), taken.written().into()),
        };

        if self.joins_over > 0.0 {
            says.insert(JOINS_OVER.to_owned(), self.joins_over.into());
        }

        if !self.travels.is_empty() {
            says.insert(TRAVELS.to_owned(), self.travels.clone().into());
        }

        if !self.pairs.is_empty() {
            let pairs: Table = self
                .pairs
                .iter()
                .map(|(one, other)| (one.clone(), other.clone().into()))
                .collect();

            says.insert(PAIRS.to_owned(), pairs.into());
        }

        if !self.joints.is_empty() {
            let joints: Table = self
                .joints
                .iter()
                .map(|(joint, keyed)| (joint.clone(), keyed.written().into()))
                .collect();

            says.insert(JOINTS.to_owned(), joints.into());
        }

        if !self.pieces.is_empty() {
            let pieces: Table = self
                .pieces
                .iter()
                .map(|(piece, keyed)| (piece.clone(), keyed.written().into()))
                .collect();

            says.insert(PIECES.to_owned(), pieces.into());
        }

        if !self.shapes.is_empty() {
            let shapes: Table = self
                .shapes
                .iter()
                .map(|(shape, keys)| (shape.clone(), keys.written().into()))
                .collect();

            says.insert(SHAPES.to_owned(), shapes.into());
        }

        if !self.marks.is_empty() {
            let marks: Vec<Value> = self
                .marks
                .iter()
                .map(|mark| mark.written().into())
                .collect();

            says.insert(MARKS.to_owned(), marks.into());
        }

        says.extend(self.besides.clone());

        format!("{}\n{says}", headed(KIND, STEPS))
    }
}

#[cfg(test)]
pub mod tests;
