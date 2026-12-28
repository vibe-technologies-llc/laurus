use std::ops::Range;

use laurus_runtime::Said;
use laurus_scene::{Registry, Scene};
use toml::Value;

use crate::filing::BETWEEN_CLIPS;

const ENTITIES: &str = "entities";
const LANE: &str = "lane";
const KEYS: &str = "keys";
const A_QUOTE: char = '"';
const AN_ESCAPE: char = '\\';
const MULTILINE_QUOTES: [&str; 2] = ["\"\"\"", "'''"];

pub fn anew_value(said: &Said, names: [&str; 2]) -> String {
    respelt(said, &said.is, names)
}

pub fn may_say(held: &str, clip: &str) -> bool {
    let without = [clip, ""];

    respelt_among(held, without) != held || respelt_in_keys(held, without) != held
}

pub fn respelt_in_text(
    text: &str,
    registry: &Registry,
    said: &[&Said],
    names: [&str; 2],
) -> Option<String> {
    let document = toml_edit::Document::parse(text).ok()?;
    let mut expected = Scene::read(text, registry).ok()?;
    let mut spliced: Vec<(Range<usize>, String)> = Vec::new();

    for said in said {
        let entity = said.entity.as_ref()?;

        let held = document
            .get(ENTITIES)?
            .get(entity.as_str())?
            .get(&said.part)?
            .get(&said.field)?;

        if held.as_str() != Some(said.is.as_str()) {
            return None;
        }

        let span = held.span()?;
        let written = text.get(span.clone())?;
        let quotes = quotes_around(written);

        let within = written.get(quotes..written.len().checked_sub(quotes)?)?;

        spliced.push((
            span.start + quotes..span.end - quotes,
            respelt(said, within, names),
        ));

        expected
            .entities
            .get_mut(entity)?
            .parts
            .get_mut(&said.part)?
            .insert(said.field.clone(), Value::String(anew_value(said, names)));
    }

    spliced.sort_by_key(|(span, _)| span.start);

    let mut anew = text.to_owned();

    for (span, becomes) in spliced.into_iter().rev() {
        anew.replace_range(span, &becomes);
    }

    (Scene::read(&anew, registry).ok()? == expected).then_some(anew)
}

fn quotes_around(written: &str) -> usize {
    let is_multiline = MULTILINE_QUOTES
        .iter()
        .any(|quotes| written.starts_with(quotes));

    if is_multiline { 3 } else { 1 }
}

fn respelt(said: &Said, held: &str, names: [&str; 2]) -> String {
    if said.part == LANE && said.field == KEYS {
        respelt_in_keys(held, names)
    } else {
        respelt_among(held, names)
    }
}

fn respelt_in_keys(keys: &str, names: [&str; 2]) -> String {
    keys.split(A_QUOTE)
        .enumerate()
        .map(|(at, piece)| {
            let is_quoted = at % 2 == 1;

            if !is_quoted {
                return piece.to_owned();
            }

            match piece.strip_suffix(AN_ESCAPE) {
                Some(within) => format!("{}{AN_ESCAPE}", respelt_among(within, names)),
                None => respelt_among(piece, names),
            }
        })
        .collect::<Vec<_>>()
        .join(&A_QUOTE.to_string())
}

fn respelt_among(held: &str, [was, anew]: [&str; 2]) -> String {
    if held == was {
        return anew.to_owned();
    }

    held.split(BETWEEN_CLIPS)
        .map(|one| {
            if one.trim() == was {
                one.replacen(was, anew, 1)
            } else {
                one.to_owned()
            }
        })
        .collect::<Vec<_>>()
        .join(&BETWEEN_CLIPS.to_string())
}
