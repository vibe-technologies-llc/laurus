use std::{cmp::Reverse, collections::BTreeMap};

use serde::Deserialize;

use crate::{
    Address, Asked, Coding, Form, Giver, Gives, Holds, Kind, OFFERS_A_PAGE, Offer, Page, Part,
    Reach, Stop,
    error::{Error, Result},
    in_order, metres_of,
    names::{is_a_word, said_plainly},
    thousands_in,
};

const ASKED: &str = "ambientcg.com";
const HOSTS: &[&str] = &[
    ASKED,
    "acg-media.struffelproductions.com",
    "acg-download.struffelproductions.com",
];
const ASSETS: &str = "https://ambientcg.com/api/v3/assets";
const SAYS: &str = "title,dimensions,downloads,thumbnails";
const SMALL_PICTURE: &str = "256-WEBP";
const ZIP: &str = "zip";
const MOST_BYTES_OF_A_PAGE: u64 = 4 << 20;
const LETTERS_OF_A_NAME: usize = 120;
const CENTIMETRES_IN_A_METRE: f64 = 100.0;

#[derive(Default, Deserialize)]
#[serde(default)]
struct Size {
    width: f64,
    height: f64,
}

#[derive(Deserialize)]
struct Download {
    attributes: String,
    extension: String,
    url: String,
    size: u64,
}

#[derive(Deserialize)]
struct Listed {
    id: String,
    title: String,
    #[serde(default)]
    dimensions: Size,
    #[serde(default)]
    downloads: Vec<Download>,
    #[serde(default)]
    thumbnails: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    total_results: usize,
    assets: Vec<Listed>,
}

pub struct AmbientCg;

const fn word_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Model => "3d-model",
        Kind::Material => "material",
        Kind::Sky => "hdri",
    }
}

fn coding_of(word: &str) -> Option<Coding> {
    match word {
        "JPG" => Some(Coding::Jpg),
        "PNG" => Some(Coding::Png),
        _ => None,
    }
}

fn quality_of(word: &str) -> Option<u8> {
    match word {
        "LQ" => Some(1),
        "SQ" => Some(2),
        "HQ" => Some(3),
        _ => None,
    }
}

fn size_and_coding(kind: Kind, attributes: &str) -> Option<(u8, &str, Coding)> {
    match kind {
        Kind::Model => {
            let (first, rest) = attributes.split_once('-')?;

            if let Some((size, coding)) = rest.split_once('-') {
                Some((quality_of(first)?, size, coding_of(coding)?))
            } else {
                Some((0, first, coding_of(rest)?))
            }
        }

        Kind::Material => {
            let (size, coding) = attributes.split_once('-')?;

            Some((0, size, coding_of(coding)?))
        }

        Kind::Sky => (!attributes.contains('-')).then_some((0, attributes, Coding::Exr)),
    }
}

fn form_of(kind: Kind, id: &str, download: &Download) -> Option<(u8, Form)> {
    let (quality, size, coding) = size_and_coding(kind, &download.attributes)?;

    if download.extension != ZIP {
        return None;
    }

    let archive = Part {
        address: Address::within(HOSTS, &download.url).ok()?,
        bytes: download.size,
        digest: None,
        named: format!("{id}.{ZIP}"),
    };
    let holds = match kind {
        Kind::Model => Holds::ModelInAnArchive(archive),
        Kind::Material => Holds::Archive(archive),
        Kind::Sky => Holds::SkyInAnArchive {
            itself: format!("{id}.{}", coding.word()),
            archive,
        },
    };

    Some((quality, Form::of(thousands_in(kind, size)?, coding, holds)?))
}

fn offered(kind: Kind, listed: Listed) -> Offer {
    let pictured = listed
        .thumbnails
        .get(SMALL_PICTURE)
        .and_then(|address| Address::within(HOSTS, address).ok());
    let mut forms: Vec<(u8, Form)> = listed
        .downloads
        .iter()
        .filter_map(|download| form_of(kind, &listed.id, download))
        .collect();

    forms.sort_by_key(|(quality, _)| Reverse(*quality));

    Offer {
        giver: Giver::AmbientCg,
        kind,
        name: said_plainly(&listed.title, LETTERS_OF_A_NAME),
        by: Giver::AmbientCg.named().to_owned(),
        pictured,
        metres: (kind == Kind::Material)
            .then(|| {
                metres_of(
                    [listed.dimensions.width, listed.dimensions.height],
                    CENTIMETRES_IN_A_METRE,
                )
            })
            .flatten(),
        forms: forms.into_iter().map(|(_, form)| form).collect(),
        id: listed.id,
    }
}

pub fn page_in(kind: Kind, from: usize, bytes: &[u8]) -> Result<Page> {
    let answer: Answer = serde_json::from_slice(bytes).map_err(|source| Error::NotUnderstood {
        host: ASKED.to_owned(),
        source: Box::new(source),
    })?;

    let to = from.saturating_add(OFFERS_A_PAGE);
    let goes_on = to < answer.total_results && !answer.assets.is_empty();

    Ok(Page {
        offers: answer
            .assets
            .into_iter()
            .filter(|listed| is_a_word(&listed.id))
            .map(|listed| offered(kind, listed))
            .collect(),
        all: answer.total_results,
        next: goes_on.then_some(to),
    })
}

impl Gives for AmbientCg {
    fn offers(&mut self, asked: &Asked, reach: &Reach, stop: &Stop) -> Result<Page> {
        let word = word_of(asked.kind);
        let [limit, offset] = [OFFERS_A_PAGE, asked.from].map(|number| number.to_string());

        let mut says = vec![
            ("type", word),
            ("sort", "popular"),
            ("limit", limit.as_str()),
            ("offset", offset.as_str()),
            ("include", SAYS),
        ];

        if !asked.words.trim().is_empty() {
            says.push(("q", asked.words.trim()));
        }

        let address = Address::within(HOSTS, ASSETS)?.asking(&says);

        page_in(
            asked.kind,
            asked.from,
            &reach.bytes(&address, MOST_BYTES_OF_A_PAGE, stop)?,
        )
    }

    fn forms(&mut self, offer: &Offer, _: &Reach, _: &Stop) -> Result<Vec<Form>> {
        in_order(offer.forms.clone(), &offer.id)
    }
}
