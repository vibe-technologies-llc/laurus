use std::{collections::BTreeMap, sync::Arc};

use laurus_asset::Role;
use laurus_color::ColoursIn;
use laurus_core::{Coding, PictureOf, Property, PropertyKind};
use laurus_render::{Loader, PictureHolds, TextureId, Value as Laid, Works};
use laurus_scene::{Value, Values};

use super::{Asked, Tails, roughness_as_held_in};
use crate::{
    finer::{self, Tail},
    pictured::Pictured,
    shared_values::{SharedNow, as_shared_in},
    workshop::Worked,
};

type Hanging = Option<(TextureId, PictureHolds)>;

pub struct Coded {
    pub file: String,
    pub worked: Arc<Worked>,
    pub hung: Vec<Hanging>,
    shares: BTreeMap<String, Shares>,
}

#[derive(Default)]
pub struct Changed {
    pub words: Vec<(u32, u32)>,
    pub lights: bool,
}

struct Shares {
    called: String,
    word: u32,
    now: Option<Value>,
}

pub const fn role_of(of: PictureOf) -> Role {
    match of {
        PictureOf::Colour => Role::Colour,
        PictureOf::Relief => Role::Normal,
        PictureOf::Finish => Role::RoughnessAndMetalness,
        PictureOf::Data => Role::Occlusion,
        PictureOf::Channels => Role::Data,
    }
}

const fn held_in(of: PictureOf, (colours, coding): (ColoursIn, Coding)) -> PictureHolds {
    match of {
        PictureOf::Colour => PictureHolds::Colour(colours),
        PictureOf::Relief => PictureHolds::Relief,
        PictureOf::Finish => PictureHolds::Finish(roughness_as_held_in(coding)),
        PictureOf::Data | PictureOf::Channels => PictureHolds::Data,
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
            !properties.iter().any(|property| {
                property.name == **name
                    && property.shared.is_none()
                    && is_of_its_kind(&property.kind, value)
            })
        })
        .map(|(name, _)| name.as_str())
}

fn words_of_a_shared(value: &Value) -> Vec<u32> {
    match value {
        Value::Number(number) => vec![(*number as f32).to_bits()],
        Value::Three(three) => three.map(|part| (part as f32).to_bits()).to_vec(),
        Value::Flag(is_on) => vec![u32::from(*is_on)],
        Value::Nothing | Value::Text(_) | Value::Texts(_) => Vec::new(),
    }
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

fn laid_out(
    properties: &[Property],
    (values, shares): (&Values, &BTreeMap<String, Shares>),
    hung: &[Hanging],
) -> Vec<Laid> {
    let mut hangs = hung.iter().copied();

    let mut held_by = |property: &Property| {
        let shared = shares
            .get(&property.name)
            .and_then(|shares| shares.now.as_ref());

        match (&property.shared, shared) {
            (Some(_), Some(now)) => words_of_a_shared(now).into_iter().map(Laid::Word).collect(),
            (Some(_), None) => laid(property, None, &mut hangs),
            (None, _) => laid(property, values.get(&property.name), &mut hangs),
        }
    };

    let mut each: Vec<(u32, u32, Vec<Laid>)> = properties
        .iter()
        .map(|property| (property.word, property.kind.words(), held_by(property)))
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

fn shared_by(file: &str, properties: &[Property], now: &SharedNow) -> BTreeMap<String, Shares> {
    properties
        .iter()
        .filter_map(|property| {
            let called = as_shared_in(file, property.shared.as_deref()?).into_owned();

            Some((
                property.name.clone(),
                Shares {
                    word: property.word,
                    now: now
                        .get(&called)
                        .filter(|is| is_of_its_kind(&property.kind, is)),
                    called,
                },
            ))
        })
        .collect()
}

impl Coded {
    pub fn put_up(
        file: &str,
        worked: Arc<Worked>,
        tails: &Tails,
        now: &SharedNow,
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
            shares: shared_by(file, &worked.properties, now),
            worked,
            hung,
        })
    }

    pub fn shares_any(&self) -> bool {
        !self.shares.is_empty()
    }

    pub fn takes_up(&mut self, now: &SharedNow) -> Changed {
        let mut changed = Changed::default();

        for property in &self.worked.properties {
            let Some(shares) = self.shares.get_mut(&property.name) else {
                continue;
            };
            let Some(is) = now
                .get(&shares.called)
                .filter(|is| is_of_its_kind(&property.kind, is) && shares.now.as_ref() != Some(is))
            else {
                continue;
            };

            changed
                .words
                .extend((shares.word..).zip(words_of_a_shared(&is)));
            changed.lights |= now
                .values
                .get(&shares.called)
                .is_some_and(|shared| shared.lights);
            shares.now = Some(is);
        }

        changed
    }

    pub fn lets_go_of_what_is_not_asked(&mut self, asked: &Asked) {
        for (hangs, asked) in self.hung.iter_mut().zip(asked) {
            *hangs = hangs.filter(|_| asked.is_some());
        }
    }

    pub fn works<T>(&self, values: &Values, with: impl FnOnce(Works<'_>) -> T) -> T {
        with(Works {
            code: &self.worked.code,
            values: &laid_out(&self.worked.properties, (values, &self.shares), &self.hung),
        })
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use laurus_core::{PictureOf, Property, PropertyKind};
    use laurus_render::{PictureHolds, Value as Laid};
    use laurus_scene::{Value, Values};

    use super::{Shares, asked_by_code, laid_out, unheeded};

    fn declared() -> Vec<Property> {
        let property = |name: &str, word, kind| Property {
            name: name.to_owned(),
            hint: String::new(),
            kind,
            word,
            shared: None,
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

    #[test]
    fn a_shared_value_is_laid_as_it_is_now_past_any_range_and_a_material_sets_none_of_it() {
        let mut properties = declared();
        let said = Values::from([("wear".to_owned(), Value::Number(1.0))]);
        let shares = BTreeMap::from([(
            "wear".to_owned(),
            Shares {
                called: "rain".to_owned(),
                word: 0,
                now: Some(Value::Number(40.0)),
            },
        )]);

        properties[0].shared = Some("rain".to_owned());

        assert_eq!(
            laid_out(&properties, (&said, &shares), &[None])[0],
            number(40.0)
        );
        assert_eq!(unheeded(&properties, &said).collect::<Vec<_>>(), ["wear"]);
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
            laid_out(&declared(), (&said, &BTreeMap::new()), &[None]),
            [
                &[number(1.0)][..],
                &gap,
                &[number(0.1), number(0.2), number(0.3)],
                &[picture, Laid::Word(1)],
            ]
            .concat()
        );
        assert_eq!(
            laid_out(&declared(), (&Values::new(), &BTreeMap::new()), &[None])[4],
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
