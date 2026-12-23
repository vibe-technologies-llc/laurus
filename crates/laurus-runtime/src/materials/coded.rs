use std::sync::Arc;

use laurus_asset::Role;
use laurus_color::ColoursIn;
use laurus_core::{Coding, PictureOf, Property, PropertyKind};
use laurus_render::{Loader, PictureHolds, TextureId, Value as Laid, Works};
use laurus_scene::{Value, Values};

use super::{Asked, Tails, roughness_as_held_in};
use crate::{
    finer::{self, Tail},
    pictured::Pictured,
    workshop::Worked,
};

type Hanging = Option<(TextureId, PictureHolds)>;

pub struct Coded {
    pub file: String,
    pub worked: Arc<Worked>,
    pub hung: Vec<Hanging>,
}

pub const fn role_of(of: PictureOf) -> Role {
    match of {
        PictureOf::Colour => Role::Colour,
        PictureOf::Relief => Role::Normal,
        PictureOf::Finish => Role::RoughnessAndMetalness,
        PictureOf::Data => Role::Occlusion,
    }
}

const fn held_in(of: PictureOf, (colours, coding): (ColoursIn, Coding)) -> PictureHolds {
    match of {
        PictureOf::Colour => PictureHolds::Colour(colours),
        PictureOf::Relief => PictureHolds::Relief,
        PictureOf::Finish => PictureHolds::Finish(roughness_as_held_in(coding)),
        PictureOf::Data => PictureHolds::Data,
    }
}

fn pictures(properties: &[Property]) -> impl Iterator<Item = (&str, PictureOf)> {
    properties
        .iter()
        .filter_map(|property| match property.kind {
            PropertyKind::Picture { of } => Some((property.name.as_str(), of)),
            _ => None,
        })
}

pub fn asked_by_code(properties: &[Property], values: &Values) -> Asked {
    pictures(properties)
        .map(|(name, of)| match values.get(name) {
            Some(Value::Text(file)) if !file.is_empty() => {
                Some(Pictured::alone(file, role_of(of)).owned())
            }

            _ => None,
        })
        .collect()
}

const fn is_of_its_kind(kind: &PropertyKind, value: &Value) -> bool {
    matches!(
        (kind, value),
        (PropertyKind::Number { .. }, Value::Number(_))
            | (PropertyKind::Colour { .. }, Value::Three(_))
            | (PropertyKind::Switch { .. }, Value::Flag(_))
            | (PropertyKind::Picture { .. }, Value::Text(_))
    )
}

pub fn unheeded<'a>(
    properties: &'a [Property],
    values: &'a Values,
) -> impl Iterator<Item = &'a str> {
    values
        .iter()
        .filter(|(name, value)| {
            !properties
                .iter()
                .any(|property| property.name == **name && is_of_its_kind(&property.kind, value))
        })
        .map(|(name, _)| name.as_str())
}

fn laid(
    property: &Property,
    value: Option<&Value>,
    hangs: &mut impl Iterator<Item = Hanging>,
) -> Vec<Laid> {
    let word = |number: f32| Laid::Word(number.to_bits());

    match (&property.kind, value) {
        (PropertyKind::Number { least, most, .. }, Some(Value::Number(number))) => {
            vec![word((*number as f32).clamp(*least, *most))]
        }

        (PropertyKind::Number { usual, .. }, _) => vec![word(*usual)],

        (PropertyKind::Colour { .. }, Some(Value::Three(three))) => {
            three.iter().map(|part| word(*part as f32)).collect()
        }

        (PropertyKind::Colour { usual }, _) => usual.iter().map(|part| word(*part)).collect(),

        (PropertyKind::Switch { .. }, Some(Value::Flag(is_on))) => {
            vec![Laid::Word(u32::from(*is_on))]
        }

        (PropertyKind::Switch { usual }, _) => vec![Laid::Word(u32::from(*usual))],

        (PropertyKind::Picture { .. }, _) => {
            let hangs = hangs.next().flatten();

            vec![Laid::Picture {
                texture: hangs.map(|(texture, _)| texture),
                holds: hangs.map_or(PictureHolds::Data, |(_, holds)| holds),
            }]
        }
    }
}

pub fn laid_out(properties: &[Property], values: &Values, hung: &[Hanging]) -> Vec<Laid> {
    let mut hangs = hung.iter().copied();

    let mut each: Vec<(u32, u32, Vec<Laid>)> = properties
        .iter()
        .map(|property| {
            (
                property.word,
                property.kind.words(),
                laid(property, values.get(&property.name), &mut hangs),
            )
        })
        .collect();

    each.sort_by_key(|(word, ..)| *word);

    let mut words = 0;
    let mut laid = Vec::new();

    for (word, takes, values) in each {
        laid.extend((words..word).map(|_| Laid::Word(0)));
        laid.extend(values);
        words = word.max(words) + takes;
    }

    laid
}

impl Coded {
    pub fn put_up(
        file: &str,
        worked: Arc<Worked>,
        tails: &Tails,
        loader: &mut Loader,
    ) -> laurus_render::Result<Self> {
        let hung = pictures(&worked.properties)
            .zip(&tails.0)
            .map(|((_, of), tail)| {
                let texture = finer::put_up(loader, tail)?.first().copied();

                Ok(texture.zip(tail.as_ref()).map(|(texture, tail)| {
                    (texture, held_in(of, (Tail::colours(tail), tail.coding())))
                }))
            })
            .collect::<laurus_render::Result<_>>()?;

        Ok(Self {
            file: file.to_owned(),
            worked,
            hung,
        })
    }

    pub fn lets_go_of_what_is_not_asked(&mut self, asked: &Asked) {
        for (hangs, asked) in self.hung.iter_mut().zip(asked) {
            *hangs = hangs.filter(|_| asked.is_some());
        }
    }

    pub fn works<T>(&self, values: &Values, with: impl FnOnce(Works<'_>) -> T) -> T {
        with(Works {
            code: &self.worked.code,
            values: &laid_out(&self.worked.properties, values, &self.hung),
        })
    }
}

#[cfg(test)]
mod tests {
    use laurus_core::{PictureOf, Property, PropertyKind};
    use laurus_render::{PictureHolds, Value as Laid};
    use laurus_scene::{Value, Values};

    use super::{asked_by_code, laid_out, unheeded};

    fn declared() -> Vec<Property> {
        let property = |name: &str, word, kind| Property {
            name: name.to_owned(),
            hint: String::new(),
            kind,
            word,
        };

        vec![
            property(
                "wear",
                0,
                PropertyKind::Number {
                    usual: 0.5,
                    least: 0.0,
                    most: 1.0,
                },
            ),
            property("paint", 4, PropertyKind::Colour { usual: [0.25; 3] }),
            property(
                "grain",
                7,
                PropertyKind::Picture {
                    of: PictureOf::Data,
                },
            ),
            property("isWet", 9, PropertyKind::Switch { usual: true }),
        ]
    }

    fn number(value: f32) -> Laid {
        Laid::Word(value.to_bits())
    }

    #[test]
    fn values_are_laid_where_the_code_reads_them_and_the_usual_ones_where_none_is_said() {
        let said = Values::from([
            ("wear".to_owned(), Value::Number(7.0)),
            ("paint".to_owned(), Value::Three([0.1, 0.2, 0.3])),
            ("isWet".to_owned(), Value::Number(0.0)),
        ]);
        let picture = Laid::Picture {
            texture: None,
            holds: PictureHolds::Data,
        };
        let gap = [Laid::Word(0); 3];

        assert_eq!(
            laid_out(&declared(), &said, &[None]),
            [
                &[number(1.0)][..],
                &gap,
                &[number(0.1), number(0.2), number(0.3)],
                &[picture, Laid::Word(1)],
            ]
            .concat()
        );
        assert_eq!(
            laid_out(&declared(), &Values::new(), &[None])[4],
            number(0.25)
        );
    }

    #[test]
    fn a_value_no_property_takes_is_told_and_a_picture_is_asked_for_by_what_it_holds() {
        let said = Values::from([
            ("gone".to_owned(), Value::Flag(true)),
            ("grain".to_owned(), Value::Text("grain.png".to_owned())),
            ("isWet".to_owned(), Value::Number(0.0)),
        ]);
        let declared = declared();

        let asked = asked_by_code(&declared, &said);

        assert_eq!(
            unheeded(&declared, &said).collect::<Vec<_>>(),
            ["gone", "isWet"]
        );
        assert_eq!(asked.len(), 1);
        assert!(
            asked[0]
                .as_ref()
                .is_some_and(|picture| picture.file == "grain.png")
        );
    }
}
