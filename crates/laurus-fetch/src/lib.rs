mod again;
mod ambient_cg;
mod archive;
mod error;
#[cfg(test)]
mod fuzzed;
mod names;
mod poly_haven;
mod reach;
mod staging;

use std::cmp::Ordering;

pub use crate::{
    again::{Digests, digests_in, standing_as_in},
    error::{Error, Result},
    reach::{Address, Reach, Stop, Through},
    staging::{Came, Going, Staged, Standing, staged},
};
use crate::{ambient_cg::AmbientCg, poly_haven::PolyHaven};

pub const LICENCE: &str = "CC0-1.0";
pub const OFFERS_A_PAGE: usize = 60;
pub const MOST_BYTES_OF_AN_ASSET: u64 = 2 << 30;

const MOST_BYTES_OF_A_PICTURE: u64 = 2 << 20;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Giver {
    PolyHaven,
    AmbientCg,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    Model,
    Material,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Asked {
    pub kind: Kind,
    pub words: String,
    pub from: usize,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub giver: Giver,
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub by: String,
    pub pictured: Option<Address>,
    pub metres: Option<[f32; 2]>,
    forms: Vec<Form>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Page {
    pub offers: Vec<Offer>,
    pub all: usize,
    pub next: Option<usize>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Coding {
    Jpg,
    Png,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Map {
    Colour,
    Relief,
    Rough,
    Metal,
    RoughAndMetal,
    LetsThrough,
    Glow,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Part {
    address: Address,
    bytes: u64,
    digest: Option<[u8; 16]>,
    named: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) enum Holds {
    Model { itself: Part, beside: Vec<Part> },
    Maps(Vec<(Map, Part)>),
    Archive(Part),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    pub thousands: u32,
    pub coding: Coding,
    pub bytes: u64,
    pub(crate) holds: Holds,
}

pub trait Gives: Send {
    fn offers(&mut self, asked: &Asked, reach: &Reach, stop: &Stop) -> Result<Page>;

    fn forms(&mut self, offer: &Offer, reach: &Reach, stop: &Stop) -> Result<Vec<Form>>;
}

impl Giver {
    pub const ALL: [Self; 2] = [Self::PolyHaven, Self::AmbientCg];

    pub const fn named(self) -> &'static str {
        match self {
            Self::PolyHaven => "Poly Haven",
            Self::AmbientCg => "ambientCG",
        }
    }

    pub const fn word(self) -> &'static str {
        match self {
            Self::PolyHaven => "poly-haven",
            Self::AmbientCg => "ambientcg",
        }
    }

    pub const fn gives(self) -> &'static [Kind] {
        match self {
            Self::PolyHaven => &[Kind::Model, Kind::Material],
            Self::AmbientCg => &[Kind::Material],
        }
    }

    pub fn opened(self) -> Box<dyn Gives> {
        match self {
            Self::PolyHaven => Box::<PolyHaven>::default(),
            Self::AmbientCg => Box::new(AmbientCg),
        }
    }
}

impl Offer {
    pub fn page(&self) -> String {
        match self.giver {
            Giver::PolyHaven => format!("https://polyhaven.com/a/{}", self.id),
            Giver::AmbientCg => format!("https://ambientcg.com/a/{}", self.id),
        }
    }

    pub fn picture(&self, reach: &Reach, stop: &Stop) -> Result<Option<Vec<u8>>> {
        self.pictured
            .as_ref()
            .map(|address| reach.bytes(address, MOST_BYTES_OF_A_PICTURE, stop))
            .transpose()
    }
}

impl Coding {
    pub const fn word(self) -> &'static str {
        match self {
            Self::Jpg => "jpg",
            Self::Png => "png",
        }
    }
}

impl Map {
    const fn stem(self) -> &'static str {
        match self {
            Self::Colour => "colour",
            Self::Relief => "relief",
            Self::Rough => "rough",
            Self::Metal => "metal",
            Self::RoughAndMetal => "rough_and_metal",
            Self::LetsThrough => "lets_through",
            Self::Glow => "glow",
        }
    }

    pub(crate) fn file(self, coding: Coding) -> String {
        format!("{}.{}", self.stem(), coding.word())
    }
}

impl Holds {
    fn bytes(&self) -> Option<u64> {
        let parts: Vec<&Part> = match self {
            Self::Model { itself, beside } => beside.iter().chain([itself]).collect(),
            Self::Maps(maps) => maps.iter().map(|(_, part)| part).collect(),
            Self::Archive(part) => vec![part],
        };

        parts
            .iter()
            .try_fold(0_u64, |sum, part| sum.checked_add(part.bytes))
    }
}

impl Form {
    pub(crate) fn of(thousands: u32, coding: Coding, holds: Holds) -> Option<Self> {
        let bytes = holds
            .bytes()
            .filter(|bytes| (1..=MOST_BYTES_OF_AN_ASSET).contains(bytes))?;

        Some(Self {
            thousands,
            coding,
            bytes,
            holds,
        })
    }

    pub fn word(&self) -> String {
        format!("{}k-{}", self.thousands, self.coding.word())
    }

    pub fn named(&self) -> String {
        self.word().replace('-', " ").to_uppercase()
    }

    fn by_size(&self, other: &Self) -> Ordering {
        (self.coding, self.thousands).cmp(&(other.coding, other.thousands))
    }
}

pub(crate) fn in_order(mut forms: Vec<Form>, id: &str) -> Result<Vec<Form>> {
    forms.sort_by(Form::by_size);
    forms.dedup_by(|one, other| one.by_size(other).is_eq());

    if forms.is_empty() {
        Err(Error::InNoFormReadHere { id: id.to_owned() })
    } else {
        Ok(forms)
    }
}

pub(crate) fn thousands_in(word: &str) -> Option<u32> {
    const MOST_THOUSANDS: u32 = 16;

    word.strip_suffix(['k', 'K'])?
        .parse()
        .ok()
        .filter(|thousands| (1..=MOST_THOUSANDS).contains(thousands))
}

pub(crate) fn metres_of([across, along]: [f64; 2], in_a_metre: f64) -> Option<[f32; 2]> {
    const SMALLEST: f32 = 0.01;
    const LARGEST: f32 = 1000.0;

    let metres = [across, along].map(|side| (side / in_a_metre) as f32);

    metres
        .iter()
        .all(|side| (SMALLEST..=LARGEST).contains(side))
        .then_some(metres)
}
