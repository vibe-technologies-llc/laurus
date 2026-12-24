use std::{fmt, path::Path};

use laurus_core::{MOST_PROPERTIES, PictureOf, Property, PropertyKind as Kind};
use serde::Deserialize;
use serde_json::Value;

use crate::{
    error::{Error, Result},
    reflection::{Slot, Type},
};

const GIVEN_AS: &str = "laurusProperties";
const BYTES_OF_A_WORD: u32 = 4;
const PICTURE: &str = "Picture";
pub const SHARED: &str = "Shared";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unheld {
    Kind,
    Saying,
    Range,
    Sharing,
}

impl fmt::Display for Unheld {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::Kind => {
                "a property is a float, a float3 that is a colour, a bool or a Picture"
            }

            Self::Saying => {
                "what is said of it is of another kind: a float takes Number(usual, least, most), a float3 \
                 Colour(red, green, blue), a bool Switch(0 or 1) and a Picture Picture(\"colour\"), \
                 \"relief\", \"finish\", \"data\" or \"channels\""
            }

            Self::Range => "its usual value lies outside its range, or the range is none",

            Self::Sharing => {
                "a value the project shares is a float, a float3 or a bool that says Shared(\"its name\") and \
                 no usual value of its own"
            }
        })
    }
}

#[derive(Deserialize)]
struct Reflected {
    #[serde(rename = "entryPoints", default)]
    entries: Vec<Entry>,
}

#[derive(Deserialize)]
struct Entry {
    #[serde(default)]
    parameters: Vec<Given>,
}

#[derive(Deserialize)]
struct Given {
    name: String,
    #[serde(rename = "type")]
    shape: Declared,
}

#[derive(Deserialize)]
struct Declared {
    #[serde(default)]
    fields: Vec<Field>,
}

#[derive(Deserialize)]
struct Field {
    name: String,
    binding: Option<Slot>,
    #[serde(rename = "type")]
    shape: Type,
    #[serde(rename = "userAttribs", default)]
    said: Vec<Said>,
}

#[derive(Deserialize)]
struct Said {
    name: String,
    #[serde(default)]
    arguments: Vec<Value>,
}

impl Field {
    fn said(&self, name: &str) -> Option<&[Value]> {
        self.said
            .iter()
            .find(|said| said.name == name)
            .map(|said| said.arguments.as_slice())
    }

    fn numbers<const COUNT: usize>(&self, name: &str) -> Option<[f32; COUNT]> {
        let said = self.said(name)?;
        let mut numbers = [0.0; COUNT];

        if said.len() != COUNT {
            return None;
        }

        for (number, said) in numbers.iter_mut().zip(said) {
            *number = said.as_f64()? as f32;
        }

        numbers
            .iter()
            .all(|number| number.is_finite())
            .then_some(numbers)
    }

    fn is_said_only_as(&self, name: &str) -> bool {
        ["Number", "Colour", "Switch", "Picture"]
            .into_iter()
            .all(|other| other == name || self.said(other).is_none())
    }

    fn kind(&self) -> std::result::Result<Kind, Unheld> {
        let is_float = |shape: &Type| matches!(shape, Type::Scalar { scalar_type } if scalar_type == "float32");

        let (said_as, kind) = match &self.shape {
            shape if is_float(shape) => {
                let said = self.said("Number").map(|_| self.numbers("Number"));
                let [usual, least, most] = said
                    .unwrap_or(Some([0.0, 0.0, 1.0]))
                    .ok_or(Unheld::Saying)?;

                if !(Kind::Number { usual, least, most }).is_whole() {
                    return Err(Unheld::Range);
                }

                ("Number", Kind::Number { usual, least, most })
            }

            Type::Vector {
                element_count: 3,
                element_type,
            } if is_float(element_type) => {
                let said = self.said("Colour").map(|_| self.numbers("Colour"));

                (
                    "Colour",
                    Kind::Colour {
                        usual: said.unwrap_or(Some([1.0; 3])).ok_or(Unheld::Saying)?,
                    },
                )
            }

            Type::Scalar { scalar_type } if scalar_type == "bool" => {
                let said = self.said("Switch").map(|_| self.numbers::<1>("Switch"));
                let [usual] = said.unwrap_or(Some([0.0])).ok_or(Unheld::Saying)?;

                (
                    "Switch",
                    Kind::Switch {
                        usual: usual != 0.0,
                    },
                )
            }

            Type::Struct { name, .. } if name == PICTURE => {
                let of = match self.said("Picture") {
                    None => Some(PictureOf::Data),
                    Some([Value::String(name)]) => PictureOf::named(name),
                    Some(_) => None,
                };

                (
                    "Picture",
                    Kind::Picture {
                        of: of.ok_or(Unheld::Saying)?,
                    },
                )
            }

            _ => return Err(Unheld::Kind),
        };

        self.is_said_only_as(said_as)
            .then_some(kind)
            .ok_or(Unheld::Saying)
    }

    fn shared(&self, kind: &Kind) -> std::result::Result<Option<String>, Unheld> {
        let Some(said) = self.said(SHARED) else {
            return Ok(None);
        };

        let says_its_own = ["Number", "Colour", "Switch"]
            .into_iter()
            .any(|own| self.said(own).is_some());

        match (said, kind) {
            (_, Kind::Picture { .. }) => Err(Unheld::Sharing),

            ([Value::String(name)], _) if !name.is_empty() && !says_its_own => {
                Ok(Some(name.clone()))
            }

            _ => Err(Unheld::Sharing),
        }
    }

    fn hint(&self) -> String {
        match self.said("Hint") {
            Some([Value::String(hint)]) => hint.clone(),
            _ => String::new(),
        }
    }
}

pub fn properties_in(reflection: &[u8], file: &Path) -> Result<Vec<Property>> {
    let reflected: Reflected =
        serde_json::from_slice(reflection).map_err(|source| Error::Reflection {
            path: file.to_owned(),
            source: Box::new(source),
        })?;
    let fields: Vec<Field> = reflected
        .entries
        .into_iter()
        .flat_map(|entry| entry.parameters)
        .filter(|given| given.name == GIVEN_AS)
        .flat_map(|given| given.shape.fields)
        .collect();

    if fields.len() > MOST_PROPERTIES {
        return Err(Error::TooManyProperties {
            file: file.to_owned(),
            most: MOST_PROPERTIES,
        });
    }

    fields
        .iter()
        .map(|field| {
            let refused = |why| Error::PropertyNotHeld {
                file: file.to_owned(),
                name: field.name.clone(),
                why,
            };
            let offset = field.binding.as_ref().map_or(0, |slot| slot.offset);
            let kind = field.kind().map_err(refused)?;

            Ok(Property {
                name: field.name.clone(),
                hint: field.hint(),
                shared: field.shared(&kind).map_err(refused)?,
                word: offset / BYTES_OF_A_WORD,
                kind,
            })
        })
        .collect()
}
