use std::{
    cmp::Reverse,
    collections::{BTreeMap, BTreeSet},
};

use serde::{Deserialize, de::IgnoredAny};

use crate::{
    Address, Asked, Coding, Form, Giver, Gives, Holds, Kind, Map, OFFERS_A_PAGE, Offer, Page, Part,
    Reach, Stop,
    error::{Error, Result},
    in_order, metres_of,
    names::{a_word, beside_a_model, is_a_word, said_plainly},
    thousands_in,
};

const ASKED: &str = "api.polyhaven.com";
const HOSTS: &[&str] = &[ASKED, "cdn.polyhaven.com", "dl.polyhaven.org"];
const ASSETS: &str = "https://api.polyhaven.com/assets";
const FILES: &str = "https://api.polyhaven.com/files";
const MOST_BYTES_OF_A_LIST: u64 = 16 << 20;
const MOST_BYTES_OF_THE_FILES: u64 = 4 << 20;
const LETTERS_OF_A_NAME: usize = 120;
const MILLIMETRES_IN_A_METRE: f64 = 1000.0;
const GLTF: &str = "gltf";

#[derive(Deserialize)]
struct Listed {
    name: String,
    #[serde(default)]
    authors: BTreeMap<String, IgnoredAny>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    categories: Vec<String>,
    #[serde(default)]
    dimensions: Vec<f64>,
    #[serde(default)]
    download_count: u64,
    #[serde(default)]
    thumbnail_url: String,
}

#[derive(Deserialize)]
struct Lying {
    url: String,
    size: u64,
    md5: String,
}

#[derive(Deserialize)]
struct LyingWithOthers {
    #[serde(flatten)]
    itself: Lying,
    #[serde(default)]
    include: BTreeMap<String, Lying>,
}

type BySize<File> = BTreeMap<String, BTreeMap<String, File>>;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Files {
    #[serde(rename = "Diffuse")]
    colour: BySize<Lying>,
    #[serde(rename = "nor_gl")]
    relief: BySize<Lying>,
    #[serde(rename = "Rough")]
    rough: BySize<Lying>,
    #[serde(rename = "arm")]
    rough_and_metal: BySize<Lying>,
    gltf: BySize<LyingWithOthers>,
    hdri: BySize<Lying>,
}

struct Kept {
    offer: Offer,
    sought_in: String,
}

#[derive(Default)]
pub struct PolyHaven {
    kept: BTreeMap<Kind, Vec<Kept>>,
}

fn understood<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> Result<T> {
    serde_json::from_slice(bytes).map_err(|source| Error::NotUnderstood {
        host: ASKED.to_owned(),
        source: Box::new(source),
    })
}

const fn word_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Model => "models",
        Kind::Material => "textures",
        Kind::Sky => "hdris",
    }
}

fn offered(kind: Kind, id: String, listed: Listed) -> (u64, Kept) {
    let by: Vec<&str> = listed.authors.keys().map(String::as_str).collect();
    let sought_in = [&[listed.name.clone()][..], &listed.tags, &listed.categories]
        .concat()
        .join(" ")
        .to_lowercase();
    let metres = match (kind, listed.dimensions.as_slice()) {
        (Kind::Material, [across, along, ..]) => {
            metres_of([*across, *along], MILLIMETRES_IN_A_METRE)
        }

        _ => None,
    };

    let offer = Offer {
        giver: Giver::PolyHaven,
        kind,
        name: said_plainly(&listed.name, LETTERS_OF_A_NAME),
        by: said_plainly(&by.join(", "), LETTERS_OF_A_NAME),
        pictured: Address::within(HOSTS, &listed.thumbnail_url).ok(),
        metres,
        forms: Vec::new(),
        id,
    };

    (listed.download_count, Kept { offer, sought_in })
}

fn listed(kind: Kind, bytes: &[u8]) -> Result<Vec<Kept>> {
    let all: BTreeMap<String, Listed> = understood(bytes)?;

    let mut kept: Vec<(u64, Kept)> = all
        .into_iter()
        .filter(|(id, _)| is_a_word(id))
        .map(|(id, listed)| offered(kind, id, listed))
        .collect();

    kept.sort_by_key(|(taken, _)| Reverse(*taken));

    Ok(kept.into_iter().map(|(_, kept)| kept).collect())
}

fn page_of(kept: &[Kept], asked: &Asked) -> Page {
    let words = asked.words.to_lowercase();
    let found: Vec<&Kept> = kept
        .iter()
        .filter(|kept| {
            words
                .split_whitespace()
                .all(|word| kept.sought_in.contains(word))
        })
        .collect();
    let to = asked.from.saturating_add(OFFERS_A_PAGE);

    Page {
        offers: found
            .iter()
            .skip(asked.from)
            .take(OFFERS_A_PAGE)
            .map(|kept| kept.offer.clone())
            .collect(),
        all: found.len(),
        next: (to < found.len()).then_some(to),
    }
}

fn digest_in(hex: &str) -> Option<[u8; 16]> {
    let (pairs, []) = hex.as_bytes().as_chunks::<2>() else {
        return None;
    };
    let digits = |pair: &[u8; 2]| {
        let [high, low] = pair.map(|digit| char::from(digit).to_digit(16));

        u8::try_from(high? * 16 + low?).ok()
    };

    let bytes: Option<Vec<u8>> = pairs.iter().map(digits).collect();

    bytes?.try_into().ok()
}

impl Lying {
    fn named(&self, named: String) -> Result<Part> {
        let digest = digest_in(&self.md5).ok_or_else(|| Error::OfAnotherDigest {
            file: named.clone(),
        })?;

        Ok(Part {
            address: Address::within(HOSTS, &self.url)?,
            bytes: self.size,
            digest: Some(digest),
            named,
        })
    }
}

fn model_of(id: &str, lying: &LyingWithOthers) -> Result<Holds> {
    let itself = lying.itself.named(format!("{id}.{GLTF}"))?;
    let beside = lying
        .include
        .iter()
        .map(|(name, lying)| lying.named(beside_a_model(name)?.to_owned()))
        .collect::<Result<Vec<_>>>()?;
    let mut names = BTreeSet::new();

    for part in &beside {
        if !names.insert(part.named.to_lowercase()) {
            return Err(Error::NotAName {
                name: part.named.clone(),
            });
        }
    }

    Ok(Holds::Model { itself, beside })
}

fn models_of(id: &str, files: &Files) -> Vec<Form> {
    files
        .gltf
        .iter()
        .filter_map(|(size, by_coding)| {
            let holds = model_of(id, by_coding.get(GLTF)?)
                .inspect_err(|error| {
                    tracing::debug!(
                        error = error as &dyn std::error::Error,
                        id,
                        size,
                        "a form of a model is passed over"
                    );
                })
                .ok()?;

            Form::of(thousands_in(Kind::Model, size)?, Coding::Jpg, holds)
        })
        .collect()
}

fn maps_of(files: &Files, size: &str, coding: Coding) -> Option<Holds> {
    let part = |map: Map, by_size: &BySize<Lying>| {
        by_size
            .get(size)?
            .get(coding.word())?
            .named(map.file(coding))
            .ok()
            .map(|part| (map, part))
    };
    let roughness =
        part(Map::RoughAndMetal, &files.rough_and_metal).or_else(|| part(Map::Rough, &files.rough));

    let maps = [
        Some(part(Map::Colour, &files.colour)?),
        part(Map::Relief, &files.relief),
        roughness,
    ];

    Some(Holds::Maps(maps.into_iter().flatten().collect()))
}

fn materials_of(files: &Files) -> Vec<Form> {
    files
        .colour
        .keys()
        .flat_map(|size| [Coding::Jpg, Coding::Png].map(|coding| (size, coding)))
        .filter_map(|(size, coding)| {
            Form::of(
                thousands_in(Kind::Material, size)?,
                coding,
                maps_of(files, size, coding)?,
            )
        })
        .collect()
}

fn skies_of(id: &str, files: &Files) -> Vec<Form> {
    let lies_in = |size: &str, lying: &BTreeMap<String, Lying>, coding: Coding| {
        let part = lying
            .get(coding.word())?
            .named(format!("{id}.{}", coding.word()))
            .ok()?;

        Form::of(thousands_in(Kind::Sky, size)?, coding, Holds::Sky(part))
    };

    files
        .hdri
        .iter()
        .filter_map(|(size, lying)| {
            [Coding::Hdr, Coding::Exr]
                .into_iter()
                .filter_map(|coding| lies_in(size, lying, coding))
                .min_by_key(|form| form.bytes)
        })
        .collect()
}

pub fn forms_in(kind: Kind, id: &str, bytes: &[u8]) -> Result<Vec<Form>> {
    let files: Files = understood(bytes)?;
    let forms = match kind {
        Kind::Model => models_of(id, &files),
        Kind::Material => materials_of(&files),
        Kind::Sky => skies_of(id, &files),
    };

    in_order(forms, id)
}

#[cfg(test)]
pub fn offers_in(kind: Kind, bytes: &[u8]) -> Result<Vec<Offer>> {
    Ok(listed(kind, bytes)?
        .into_iter()
        .map(|kept| kept.offer)
        .collect())
}

impl Gives for PolyHaven {
    fn offers(&mut self, asked: &Asked, reach: &Reach, stop: &Stop) -> Result<Page> {
        if let Some(kept) = self.kept.get(&asked.kind) {
            return Ok(page_of(kept, asked));
        }

        let address = Address::within(HOSTS, ASSETS)?.asking(&[("type", word_of(asked.kind))]);
        let bytes = reach.bytes(&address, MOST_BYTES_OF_A_LIST, stop)?;
        let kept = listed(asked.kind, &bytes)?;
        let page = page_of(&kept, asked);

        self.kept.insert(asked.kind, kept);

        Ok(page)
    }

    fn forms(&mut self, offer: &Offer, reach: &Reach, stop: &Stop) -> Result<Vec<Form>> {
        let id = a_word(&offer.id)?;
        let address = Address::within(HOSTS, &format!("{FILES}/{id}"))?;
        let bytes = reach.bytes(&address, MOST_BYTES_OF_THE_FILES, stop)?;

        forms_in(offer.kind, id, &bytes)
    }
}
