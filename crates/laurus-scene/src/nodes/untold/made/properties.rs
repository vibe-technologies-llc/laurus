use std::rc::Rc;

use super::{Frame, Made, Teller};
use crate::{
    material::Values,
    nodes::{
        FARTHEST, FILE, HINT, HOLDS, HOLDS_COLOUR, Node, OF, OFFERED, READS, Sort, USUAL,
        may_name_a_node,
        told::called,
        untold::{
            report::NotUntold,
            terms::{Term, Ty},
            tree::{Attribute, Field, Said},
        },
    },
    value::Value,
};

pub fn node_name_of(name: &str) -> String {
    let mut kept = String::with_capacity(name.len() + 4);
    let mut is_after_a_small_one = false;

    for letter in name.chars() {
        if letter == '_' {
            if !kept.ends_with('-') && !kept.is_empty() {
                kept.push('-');
            }

            is_after_a_small_one = false;
            continue;
        }

        if letter.is_ascii_uppercase() && is_after_a_small_one {
            kept.push('-');
        }

        is_after_a_small_one = letter.is_ascii_lowercase() || letter.is_ascii_digit();

        if letter.is_ascii_alphanumeric() {
            kept.push(letter.to_ascii_lowercase());
        }
    }

    let kept = kept
        .trim_start_matches(|first: char| !first.is_ascii_lowercase())
        .trim_end_matches('-');
    let kept: String = kept.chars().take(32).collect();
    let kept = kept.trim_end_matches('-');

    if may_name_a_node(kept) {
        kept.to_owned()
    } else {
        "value".to_owned()
    }
}

fn number_of(said: &Said) -> Option<f64> {
    let Said::Number {
        digits,
        is_negative,
    } = said
    else {
        return None;
    };

    let digits = digits.trim_end_matches(['f', 'F', 'u', 'U', 'h', 'H', 'l', 'L']);
    let number = digits.parse::<f64>().ok()?;
    let number = if *is_negative { -number } else { number };

    (number.abs() <= FARTHEST).then_some(number)
}

fn found<'a>(attributes: &'a [Attribute], name: &str) -> Option<&'a Attribute> {
    attributes.iter().find(|attribute| &*attribute.name == name)
}

fn numbers_of(attribute: &Attribute, count: usize) -> Option<Vec<f64>> {
    let numbers: Option<Vec<f64>> = attribute.says.iter().map(number_of).collect();

    numbers.filter(|numbers| numbers.len() == count)
}

fn words_of(attribute: &Attribute) -> Option<&str> {
    match attribute.says.as_slice() {
        [Said::Words(words)] => Some(words),
        _ => None,
    }
}

fn kind_of(ty: &Ty) -> Option<&'static str> {
    match ty {
        Ty::Float(1) => Some("number"),
        Ty::Float(3) => Some("colour"),
        Ty::Bool(1) => Some("switch"),
        _ => None,
    }
}

impl Teller<'_> {
    fn property_of(&self, field: &Field) -> Option<Node> {
        let ty = Ty::named(&field.of);
        let attributes = &field.attributes;
        let hint = found(attributes, "Hint").and_then(words_of);

        let mut node = if let Some(shared) = found(attributes, "Shared") {
            Node::new(Sort::Shared)
                .saying(READS, words_of(shared)?)
                .saying(OF, kind_of(&ty)?)
        } else {
            match ty {
                Ty::Float(1) => {
                    let [usual, least, most] = numbers_of(found(attributes, "Number")?, 3)?
                        .try_into()
                        .ok()?;

                    if least >= most {
                        return None;
                    }

                    Node::new(Sort::Number)
                        .saying(USUAL, usual)
                        .saying("least", least)
                        .saying("most", most)
                }

                Ty::Float(3) => {
                    let colour: [f64; 3] = numbers_of(found(attributes, "Colour")?, 3)?
                        .try_into()
                        .ok()?;

                    if colour.iter().any(|part| !(0.0..=1.0).contains(part)) {
                        return None;
                    }

                    Node::new(Sort::Colour).saying(USUAL, colour)
                }

                Ty::Bool(1) => {
                    let [usual] = numbers_of(found(attributes, "Switch")?, 1)?
                        .try_into()
                        .ok()?;

                    Node::new(Sort::Switch).saying(USUAL, usual != 0.0)
                }

                Ty::Picture => {
                    let holds = found(attributes, "Picture")
                        .and_then(words_of)
                        .unwrap_or(HOLDS_COLOUR);

                    Node::new(Sort::Picture).saying(HOLDS, holds)
                }

                _ => return None,
            }
        };

        if let Some(hint) = hint
            && node.is != Sort::Shared
        {
            node = node.saying(HINT, hint);
        }

        if matches!(
            node.is,
            Sort::Number | Sort::Colour | Sort::Switch | Sort::Picture
        ) {
            node.says.remove(OFFERED);
        }

        Some(node)
    }

    pub fn offers_properties(&mut self, frame: &mut Frame) -> Made<Values> {
        let mut values = self.values.clone();
        let Some(properties) = self.shelf.structure("Properties") else {
            return Ok(values);
        };

        for field in &properties.fields {
            let Some(mut node) = self.property_of(field) else {
                return Err(NotUntold::HasAPropertyNoNodeSays { line: field.line }.into());
            };

            let name = node_name_of(&field.name);

            if node.is == Sort::Picture {
                let file = match self.values.get(&*field.name) {
                    Some(Value::Text(file)) => file.as_str(),
                    _ => "",
                };

                node = node.saying(FILE, file);
            }

            let is_read = Term::Picture(Rc::clone(&field.name));
            let is_picture = node.is == Sort::Picture;
            let id = self.node(frame, &name, node)?;

            let called = called(&id);

            if called != *field.name {
                if let Some(value) = values.remove(&*field.name) {
                    values.insert(called.clone(), value);
                }

                self.report
                    .renamed
                    .push((field.name.to_string(), called.clone()));
            }

            let term = if is_picture {
                is_read
            } else {
                self.first_of(id, Ty::named(&field.of))
            };

            frame.properties.insert(Rc::clone(&field.name), term);
        }

        Ok(values)
    }
}
