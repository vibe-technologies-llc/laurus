use laurus_core::{MOST_PROPERTIES, PictureOf, Property, PropertyKind};

use crate::{
    error::Result,
    packed::{Reader, Writer},
    stored::Kind,
};

const MOST_BYTES_OF_A_SAYING: usize = 4 << 10;
const MOST_WORDS_OF_CODE: usize = 4 << 20;
const MOST_WORDS_OF_VALUES: u32 = 144;
const NUMBER: u8 = 0;
const COLOUR: u8 = 1;
const SWITCH: u8 = 2;
const PICTURE: u8 = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct SurfaceWorked {
    pub vocabulary: [u8; 32],
    pub compiler: String,
    pub properties: Vec<Property>,
    pub words: Vec<u32>,
}

fn says(reader: &mut Reader<'_>) -> Result<String> {
    let said = reader.bytes()?;

    str::from_utf8(said)
        .ok()
        .filter(|said| said.len() <= MOST_BYTES_OF_A_SAYING)
        .map(str::to_owned)
        .ok_or_else(|| reader.unreadable())
}

fn packs(writer: &mut Writer, property: &Property) {
    writer.bytes(property.name.as_bytes());
    writer.bytes(property.hint.as_bytes());
    writer.number(property.word);

    match property.kind {
        PropertyKind::Number { usual, least, most } => {
            writer.byte(NUMBER);
            writer.floats(&[usual, least, most]);
        }

        PropertyKind::Colour { usual } => {
            writer.byte(COLOUR);
            writer.floats(&usual);
        }

        PropertyKind::Switch { usual } => {
            writer.byte(SWITCH);
            writer.byte(u8::from(usual));
        }

        PropertyKind::Picture { of } => {
            writer.byte(PICTURE);
            writer.bytes(of.name().as_bytes());
        }
    }
}

fn unpacks(reader: &mut Reader<'_>) -> Result<Property> {
    let name = says(reader)?;
    let hint = says(reader)?;
    let word = reader.number()?;

    let kind = match reader.byte()? {
        NUMBER => {
            let [usual, least, most] = reader.floats()?;

            PropertyKind::Number { usual, least, most }
        }

        COLOUR => PropertyKind::Colour {
            usual: reader.floats()?,
        },

        SWITCH => PropertyKind::Switch {
            usual: match reader.byte()? {
                0 => false,
                1 => true,
                _ => return Err(reader.unreadable()),
            },
        },

        PICTURE => PropertyKind::Picture {
            of: PictureOf::named(&says(reader)?).ok_or_else(|| reader.unreadable())?,
        },

        _ => return Err(reader.unreadable()),
    };

    let ends_within = word
        .checked_add(kind.words())
        .is_some_and(|end| end <= MOST_WORDS_OF_VALUES);

    if name.is_empty() || !kind.is_whole() || !ends_within {
        return Err(reader.unreadable());
    }

    Ok(Property {
        name,
        hint,
        kind,
        word,
        shared: None,
    })
}

pub fn with_nothing_shared(mut bytes: Vec<u8>) -> Result<Vec<u8>> {
    const NO_PROPERTY_IS_SHARED: u32 = 0;

    bytes.extend_from_slice(&NO_PROPERTY_IS_SHARED.to_le_bytes());

    Ok(bytes)
}

fn shares(property: &Property) -> Option<(&str, &str)> {
    Some((&property.name, property.shared.as_deref()?))
}

fn unpacks_what_is_shared(reader: &mut Reader<'_>) -> Result<(String, String)> {
    Ok((says(reader)?, says(reader)?))
}

impl SurfaceWorked {
    pub fn packed(&self) -> Vec<u8> {
        let mut writer = Writer::default();

        writer.fixed(&self.vocabulary);
        writer.bytes(self.compiler.as_bytes());
        writer.each(&self.properties, packs);
        writer.numbers(&self.words);

        let shared: Vec<(&str, &str)> = self.properties.iter().filter_map(shares).collect();

        writer.each(&shared, |writer, (property, value)| {
            writer.bytes(property.as_bytes());
            writer.bytes(value.as_bytes());
        });

        writer.done()
    }

    pub fn unpacked(bytes: &[u8]) -> Result<Self> {
        let mut reader = Reader::new(Kind::Worked, bytes);

        let mut worked = Self {
            vocabulary: reader.array()?,
            compiler: says(&mut reader)?,
            properties: reader.each(unpacks)?,
            words: reader.numbers()?,
        };

        for (name, value) in reader.each(unpacks_what_is_shared)? {
            let property = worked
                .properties
                .iter_mut()
                .find(|property| property.name == name)
                .filter(|property| !matches!(property.kind, PropertyKind::Picture { .. }));
            let Some(property) = property.filter(|_| !value.is_empty()) else {
                return Err(reader.unreadable());
            };

            property.shared = Some(value);
        }

        reader.end()?;

        if worked.properties.len() > MOST_PROPERTIES || worked.words.len() > MOST_WORDS_OF_CODE {
            return Err(reader.unreadable());
        }

        Ok(worked)
    }
}

#[cfg(test)]
pub mod tests {
    use laurus_core::{PictureOf, Property, PropertyKind};

    use super::{SurfaceWorked, with_nothing_shared};

    pub fn one_of_each() -> SurfaceWorked {
        let property = |name: &str, word, kind| Property {
            name: name.to_owned(),
            hint: format!("what {name} is for"),
            kind,
            word,
            shared: None,
        };

        SurfaceWorked {
            vocabulary: [7; 32],
            compiler: "2026.18.2".to_owned(),
            properties: vec![
                property(
                    "wear",
                    0,
                    PropertyKind::Number {
                        usual: 0.5,
                        least: 0.0,
                        most: 1.0,
                    },
                ),
                property("paint", 1, PropertyKind::Colour { usual: [0.2; 3] }),
                Property {
                    shared: Some("rains".to_owned()),
                    ..property("isWet", 4, PropertyKind::Switch { usual: true })
                },
                property(
                    "relief",
                    5,
                    PropertyKind::Picture {
                        of: PictureOf::Relief,
                    },
                ),
            ],
            words: vec![0x0723_0203, 0x0001_0600, 0, 9, 0],
        }
    }

    #[test]
    fn a_surface_worked_out_is_read_as_it_was_written() {
        let worked = one_of_each();

        assert_eq!(
            SurfaceWorked::unpacked(&worked.packed()).expect("what was packed"),
            worked
        );
    }

    #[test]
    fn a_surface_stored_before_values_were_shared_is_stepped_up_and_shares_none() {
        let mut older = one_of_each();

        older.properties[2].shared = None;

        let today = older.packed();
        let before = today[..today.len() - size_of::<u32>()].to_vec();

        assert!(SurfaceWorked::unpacked(&before).is_err());

        let stepped = with_nothing_shared(before).expect("a step");

        assert_eq!(
            SurfaceWorked::unpacked(&stepped).expect("what was packed"),
            older
        );
    }

    #[test]
    fn a_property_that_ranges_over_nothing_or_reaches_past_every_row_is_refused() {
        let with = |changes: fn(&mut Property)| {
            let mut worked = one_of_each();

            changes(&mut worked.properties[0]);
            SurfaceWorked::unpacked(&worked.packed())
        };

        let refused = [
            with(|property| property.word = 144),
            with(|property| property.name.clear()),
            with(|property| {
                property.kind = PropertyKind::Number {
                    usual: 0.5,
                    least: 1.0,
                    most: 0.0,
                };
            }),
        ];

        assert!(refused.iter().all(Result::is_err));
    }
}
