use std::{
    collections::{BTreeMap, BTreeSet},
    time::{Duration, Instant},
};

use laurus_core::{Property, PropertyKind};
use laurus_runtime::{COLOUR, FLAG, NUMBER, TRIGGER, Value as Valued};
use laurus_scene::{Effect, Id, Part as _, Value};

use crate::{
    bench::Bench,
    document::{Document, Hand},
    graphing::{called, hung_from, put},
    moving::{MOTION, VALUE},
};

const FILE: &str = "file";
const MIND: &str = "mind";
const GIVES_A_VALUE: &str = "give an effect a value";
const LEAVES_A_VALUE: &str = "leave a value to the effect";
const LOOKS_FOR_WHAT_IS_LACKING_EVERY: Duration = Duration::from_millis(500);

#[derive(Clone, Debug, PartialEq)]
pub struct Offer {
    pub property: Property,
    pub value: Value,
    pub are_alike: bool,
    pub is_said: bool,
    pub is_of_another_kind: bool,
}

#[derive(Default)]
pub struct Offering {
    pub offers: Vec<Offer>,
    pub offered_no_longer: BTreeSet<String>,
    lacks: BTreeMap<String, Instant>,
}

struct Below<'a> {
    whose: &'a Id,
    id: &'a Id,
    value: Valued,
}

pub fn usual_of(kind: &PropertyKind) -> Value {
    match kind {
        PropertyKind::Number { usual, .. } => Value::Number(f64::from(*usual)),
        PropertyKind::Colour { usual } => Value::Three(usual.map(f64::from)),
        PropertyKind::Switch { usual } => Value::Flag(*usual),
        PropertyKind::Picture { .. } => Value::Text(String::new()),
    }
}

fn held_as(kind: &PropertyKind, value: &Valued) -> Option<Value> {
    match (kind, value.is.as_str()) {
        (PropertyKind::Number { .. }, NUMBER) => Some(Value::Number(f64::from(value.number))),
        (PropertyKind::Switch { .. }, NUMBER) => Some(Value::Flag(value.number > 0.5)),
        (PropertyKind::Switch { .. }, FLAG | TRIGGER) => Some(Value::Flag(value.set)),
        (PropertyKind::Colour { .. }, COLOUR) => Some(Value::Three(value.colour.map(f64::from))),
        _ => None,
    }
}

fn becomes(held: &mut Valued, value: &Value) {
    match value {
        Value::Number(number) => {
            held.is = NUMBER.to_owned();
            held.number = *number as f32;
        }

        Value::Three(colour) => {
            held.is = COLOUR.to_owned();
            held.colour = colour.map(|part| part as f32);
        }

        Value::Flag(set) => {
            if held.is != TRIGGER {
                held.is = FLAG.to_owned();
            }

            held.set = *set;
        }

        Value::Text(_) | Value::Texts(_) | Value::Nothing => {}
    }
}

fn file_played_by<'a>(document: &'a Document, id: &Id) -> Option<&'a str> {
    let effect = document.scene().entities.get(id)?.parts.get(Effect::NAME)?;

    Some(
        effect
            .get(FILE)
            .and_then(|file| file.as_str())
            .unwrap_or(""),
    )
}

fn below<'a>(document: &'a Document, chosen: &'a BTreeSet<Id>) -> Vec<Below<'a>> {
    document
        .scene()
        .entities
        .iter()
        .filter(|(_, written)| written.parts.contains_key(VALUE))
        .filter_map(|(id, written)| {
            Some(Below {
                whose: chosen.get(written.parent.as_ref()?)?,
                id,
                value: written.part::<Valued>()?,
            })
        })
        .collect()
}

fn what_all_offer(each: &[Vec<Property>]) -> Vec<Property> {
    let Some((first, others)) = each.split_first() else {
        return Vec::new();
    };
    let is_offered_by_all = |property: &&Property| {
        others.iter().all(|other| {
            other
                .iter()
                .any(|other| other.name == property.name && other.kind == property.kind)
        })
    };

    first.iter().filter(is_offered_by_all).cloned().collect()
}

fn offer(property: Property, chosen: &BTreeSet<Id>, below: &[Below<'_>]) -> Offer {
    let usual = usual_of(&property.kind);
    let said: Vec<Option<Option<Value>>> = chosen
        .iter()
        .map(|id| {
            below
                .iter()
                .rfind(|below| below.whose == id && below.value.name == property.name)
                .map(|below| held_as(&property.kind, &below.value))
        })
        .collect();
    let mut values = said
        .iter()
        .map(|said| said.as_ref().and_then(Option::as_ref).unwrap_or(&usual));

    let first = values.next().unwrap_or(&usual).clone();
    let are_alike = values.all(|value| *value == first);

    Offer {
        value: first,
        are_alike,
        is_said: said.iter().any(Option::is_some),
        is_of_another_kind: said.iter().flatten().any(Option::is_none),
        property,
    }
}

impl Offering {
    pub fn is_nothing(&self) -> bool {
        self.offers.is_empty() && self.offered_no_longer.is_empty()
    }

    fn may_look_for(&self, file: &str) -> bool {
        self.lacks
            .get(file)
            .is_none_or(|looked_at| looked_at.elapsed() >= LOOKS_FOR_WHAT_IS_LACKING_EVERY)
    }

    fn becomes_what_is_offered(&mut self, document: &Document, chosen: &BTreeSet<Id>) {
        self.offers.clear();
        self.offered_no_longer.clear();

        let each: Option<Vec<Vec<Property>>> = chosen
            .iter()
            .map(|id| {
                let effect = document.effect(file_played_by(document, id)?)?;

                Some(effect.nodes().offers_an_effect())
            })
            .collect();
        let Some(each) = each else {
            return;
        };
        let below = below(document, chosen);

        self.offers = what_all_offer(&each)
            .into_iter()
            .map(|property| offer(property, chosen, &below))
            .collect();

        for (id, offered) in chosen.iter().zip(&each) {
            let entity = document.scene().entities.get(id);
            let goes_by_values_otherwise = entity.is_some_and(|written| {
                [MOTION, MIND]
                    .iter()
                    .any(|part| written.parts.contains_key(*part))
            });

            if goes_by_values_otherwise {
                continue;
            }

            let is_offered = |name: &str| offered.iter().any(|property| property.name == name);
            let no_longer = below
                .iter()
                .filter(|below| below.whose == id && !is_offered(&below.value.name))
                .map(|below| below.value.name.clone());

            self.offered_no_longer.extend(no_longer);
        }
    }
}

impl Bench {
    pub fn follows_what_effects_offer(&mut self) {
        let files: BTreeSet<String> = self
            .document
            .iter()
            .flat_map(|document| {
                self.chosen
                    .iter()
                    .filter_map(|id| file_played_by(document, id))
            })
            .filter(|file| !file.is_empty())
            .map(str::to_owned)
            .collect();

        for file in files {
            let is_known = self
                .document
                .as_ref()
                .is_some_and(|document| document.effect(&file).is_some());

            if is_known || !self.offering.may_look_for(&file) {
                continue;
            }

            let stands = self.stands_of(&file);
            let is_taken_in = self
                .document
                .as_mut()
                .zip(stands)
                .is_some_and(|(document, stands)| document.takes_in_an_effect(&stands).is_ok());

            if is_taken_in {
                self.offering.lacks.remove(&file);
            } else {
                self.offering.lacks.insert(file, Instant::now());
            }
        }

        if let Some(document) = &self.document {
            self.offering
                .becomes_what_is_offered(document, &self.chosen);
        }
    }

    pub fn gives_the_effects(&mut self, name: &str, value: &Value, hand: Hand) {
        let Some(document) = &mut self.document else {
            return;
        };

        for whose in &self.chosen {
            let held: Vec<(Id, Valued)> = below(document, &BTreeSet::from([whose.clone()]))
                .into_iter()
                .filter(|below| below.value.name == name)
                .map(|below| (below.id.clone(), below.value))
                .collect();

            if held.is_empty() {
                let mut begins = Valued {
                    name: name.to_owned(),
                    ..Valued::default()
                };
                let Some(id) = document.unused(&called(&[whose.as_str(), name])) else {
                    continue;
                };

                becomes(&mut begins, value);
                document.edit(GIVES_A_VALUE, Some(hand), |editing| {
                    editing.put(&id, hung_from(whose, VALUE, &begins));
                });

                continue;
            }

            document.edit(GIVES_A_VALUE, Some(hand), |editing| {
                for (id, mut valued) in held {
                    becomes(&mut valued, value);

                    if let Some(written) = editing.entity(&id) {
                        put(written, VALUE, &valued);
                    }
                }
            });
        }
    }

    pub fn leaves_to_the_effects(&mut self, name: &str) {
        let Some(document) = &mut self.document else {
            return;
        };
        let held: Vec<Id> = below(document, &self.chosen)
            .into_iter()
            .filter(|below| below.value.name == name)
            .map(|below| below.id.clone())
            .collect();
        let entities = &document.scene().entities;

        let (is_nothing_else, holds_more): (Vec<Id>, Vec<Id>) = held.into_iter().partition(|id| {
            let has_only_its_value = entities
                .get(id)
                .is_some_and(|written| written.parts.len() == 1 && written.from.is_none());

            has_only_its_value
                && !entities
                    .values()
                    .any(|written| written.parent.as_ref() == Some(id))
        });

        document.edit(LEAVES_A_VALUE, None, |editing| {
            for id in &is_nothing_else {
                editing.take(id);
            }

            for id in &holds_more {
                if let Some(written) = editing.entity(id) {
                    written.parts.remove(VALUE);
                }
            }
        });
    }
}
