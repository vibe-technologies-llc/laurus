use std::collections::BTreeMap;

use laurus_core::SharedKind;
use toml::Table;

use crate::{
    error::{Error, Result},
    header::{headed, is_headed_as, undated},
    project::is_a_pack_name,
    value::{Step, Value},
};

const KIND: &str = "values";
const STEPS: &[Step] = &[];
const VALUES: &str = "values";
const IS: &str = "is";
const USUAL: &str = "usual";
const LEAST: &str = "least";
const MOST: &str = "most";
const HINT: &str = "hint";
const LIGHTS: &str = "lights";
const LONGEST_NAME: usize = 48;
pub const MOST_SHARED: usize = 256;
pub const BEFORE_A_NAME_OF_A_PACK: char = '/';

#[derive(Clone, Debug, PartialEq)]
pub enum SharedIs {
    Number {
        usual: f64,
        least: Option<f64>,
        most: Option<f64>,
    },
    Colour([f64; 3]),
    Switch(bool),
}

#[derive(Clone, Debug, PartialEq)]
pub struct SharedValue {
    pub is: SharedIs,
    pub hint: String,
    pub lights: bool,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct SharedFile {
    each: BTreeMap<String, SharedValue>,
}

pub fn may_name_a_shared_value(name: &str) -> bool {
    name.len() <= LONGEST_NAME
        && name.starts_with(|first: char| first.is_ascii_alphabetic())
        && name
            .chars()
            .all(|letter| letter.is_ascii_alphanumeric() || letter == '-' || letter == '_')
}

pub fn may_read_a_shared_value(name: &str) -> bool {
    match name.split_once(BEFORE_A_NAME_OF_A_PACK) {
        Some((pack, name)) => is_a_pack_name(pack) && may_name_a_shared_value(name),
        None => may_name_a_shared_value(name),
    }
}

fn is_colour(three: &[f64; 3]) -> bool {
    three.iter().all(|part| (0.0..=1.0).contains(part))
}

impl SharedIs {
    pub const fn beginning_as(kind: SharedKind) -> Self {
        match kind {
            SharedKind::Number => Self::Number {
                usual: 0.0,
                least: Some(0.0),
                most: Some(1.0),
            },

            SharedKind::Colour => Self::Colour([1.0; 3]),
            SharedKind::Switch => Self::Switch(false),
        }
    }

    pub const fn kind(&self) -> SharedKind {
        match self {
            Self::Number { .. } => SharedKind::Number,
            Self::Colour(_) => SharedKind::Colour,
            Self::Switch(_) => SharedKind::Switch,
        }
    }

    pub const fn usual(&self) -> Value {
        match self {
            Self::Number { usual, .. } => Value::Number(*usual),
            Self::Colour(three) => Value::Three(*three),
            Self::Switch(is_on) => Value::Flag(*is_on),
        }
    }

    pub fn held(&self, value: &Value) -> Option<Value> {
        match (self, value) {
            (Self::Number { least, most, .. }, Value::Number(number)) if number.is_finite() => {
                let number = least.map_or(*number, |least| number.max(least));

                Some(Value::Number(most.map_or(number, |most| number.min(most))))
            }

            (Self::Colour(_), Value::Three(three)) if three.iter().all(|part| part.is_finite()) => {
                Some(Value::Three(three.map(|part| part.clamp(0.0, 1.0))))
            }

            (Self::Switch(_), Value::Flag(_)) => Some(value.clone()),
            _ => None,
        }
    }

    fn is_whole(&self) -> bool {
        match self {
            Self::Number { usual, least, most } => {
                let are_finite = [Some(*usual), *least, *most]
                    .into_iter()
                    .flatten()
                    .all(f64::is_finite);
                let is_a_range = least.zip(*most).is_none_or(|(least, most)| least < most);

                are_finite && is_a_range && self.held(&self.usual()) == Some(self.usual())
            }

            Self::Colour(three) => is_colour(three),
            Self::Switch(_) => true,
        }
    }
}

impl SharedValue {
    pub const fn of(is: SharedIs) -> Self {
        Self {
            is,
            hint: String::new(),
            lights: true,
        }
    }

    fn read(name: &str, said: toml::Value) -> Result<Self> {
        let wrong = |field: &'static str| Error::SharedSaysWrong {
            name: name.to_owned(),
            field,
        };
        let toml::Value::Table(mut said) = said else {
            return Err(wrong(IS));
        };

        let kind = said
            .remove(IS)
            .and_then(|is| SharedKind::named(is.as_str()?))
            .ok_or_else(|| wrong(IS))?;
        let usual = said
            .remove(USUAL)
            .map(|usual| Value::read(&usual).ok_or_else(|| wrong(USUAL)))
            .transpose()?;

        let mut end = |field: &'static str| {
            said.remove(field)
                .map(|end| match Value::read(&end) {
                    Some(Value::Number(end)) => Ok(end),
                    _ => Err(wrong(field)),
                })
                .transpose()
        };

        let is = match (kind, usual) {
            (SharedKind::Number, usual) => {
                let [least, most] = [end(LEAST)?, end(MOST)?];

                let usual = match usual {
                    Some(Value::Number(usual)) => usual,
                    Some(_) => return Err(wrong(USUAL)),
                    None => least.unwrap_or_default(),
                };

                SharedIs::Number { usual, least, most }
            }

            (SharedKind::Colour, Some(Value::Three(three))) => SharedIs::Colour(three),
            (SharedKind::Switch, Some(Value::Flag(is_on))) => SharedIs::Switch(is_on),
            (kind, None) => SharedIs::beginning_as(kind),
            (_, Some(_)) => return Err(wrong(USUAL)),
        };

        let hint = match said.remove(HINT) {
            None => String::new(),
            Some(toml::Value::String(hint)) => hint,
            Some(_) => return Err(wrong(HINT)),
        };
        let lights = match said.remove(LIGHTS) {
            None => true,
            Some(toml::Value::Boolean(lights)) => lights,
            Some(_) => return Err(wrong(LIGHTS)),
        };

        if let Some((field, _)) = said.into_iter().next() {
            return Err(Error::SharedSaysMore {
                name: name.to_owned(),
                field,
            });
        }

        if !is.is_whole() {
            return Err(wrong(USUAL));
        }

        Ok(Self { is, hint, lights })
    }

    fn table(&self) -> Table {
        let mut said = Table::from_iter([
            (IS.to_owned(), self.is.kind().name().into()),
            (USUAL.to_owned(), self.is.usual().said()),
        ]);

        if let SharedIs::Number { least, most, .. } = &self.is {
            for (field, end) in [(LEAST, least), (MOST, most)] {
                if let Some(end) = end {
                    said.insert(field.to_owned(), (*end).into());
                }
            }
        }

        if !self.hint.is_empty() {
            said.insert(HINT.to_owned(), self.hint.clone().into());
        }

        if !self.lights {
            said.insert(LIGHTS.to_owned(), false.into());
        }

        said
    }
}

impl SharedFile {
    pub fn is_one(beginning: &str) -> bool {
        is_headed_as(beginning, KIND)
    }

    pub fn read(text: &str) -> Result<Self> {
        let mut table = undated(text, KIND, STEPS)?;

        let said = match table.remove(VALUES) {
            None => Table::new(),
            Some(toml::Value::Table(said)) => said,

            Some(_) => {
                return Err(Error::SaysWrong {
                    kind: KIND,
                    key: VALUES,
                });
            }
        };

        if let Some((key, _)) = table.into_iter().next() {
            return Err(Error::SharedNotUnderValues { key });
        }

        if said.len() > MOST_SHARED {
            return Err(Error::TooManyShared { most: MOST_SHARED });
        }

        let each = said
            .into_iter()
            .map(|(name, said)| {
                if !may_name_a_shared_value(&name) {
                    return Err(Error::NamesNoSharedValue { name });
                }

                let value = SharedValue::read(&name, said)?;

                Ok((name, value))
            })
            .collect::<Result<_>>()?;

        Ok(Self { each })
    }

    pub fn written(&self) -> String {
        let head = headed(KIND, STEPS);

        if self.each.is_empty() {
            return head;
        }

        let each: Table = self
            .each
            .iter()
            .map(|(name, value)| (name.clone(), value.table().into()))
            .collect();

        format!(
            "{head}\n{}",
            Table::from_iter([(VALUES.to_owned(), each.into())])
        )
    }

    pub fn values(&self) -> impl Iterator<Item = (&str, &SharedValue)> {
        self.each.iter().map(|(name, value)| (name.as_str(), value))
    }

    pub fn is_empty(&self) -> bool {
        self.each.is_empty()
    }

    pub fn get(&self, name: &str) -> Option<&SharedValue> {
        self.each.get(name)
    }

    pub fn set(&mut self, name: &str, value: SharedValue) -> Result<()> {
        if !may_name_a_shared_value(name) {
            return Err(Error::NamesNoSharedValue {
                name: name.to_owned(),
            });
        }

        if !value.is.is_whole() {
            return Err(Error::SharedSaysWrong {
                name: name.to_owned(),
                field: USUAL,
            });
        }

        if !self.each.contains_key(name) && self.each.len() == MOST_SHARED {
            return Err(Error::TooManyShared { most: MOST_SHARED });
        }

        self.each.insert(name.to_owned(), value);

        Ok(())
    }

    pub fn takes_out(&mut self, name: &str) -> Option<SharedValue> {
        self.each.remove(name)
    }

    pub fn calls_anew(&mut self, name: &str, anew: &str) -> Result<()> {
        let refused = || Error::NamesNoSharedValue {
            name: anew.to_owned(),
        };

        if self.each.contains_key(anew) || !may_name_a_shared_value(anew) {
            return Err(refused());
        }

        let value = self.each.remove(name).ok_or_else(refused)?;

        self.each.insert(anew.to_owned(), value);

        Ok(())
    }

    pub fn a_free_name(&self) -> String {
        const BEGINS_AS: &str = "value";

        (1..)
            .map(|number| match number {
                1 => BEGINS_AS.to_owned(),
                number => format!("{BEGINS_AS}-{number}"),
            })
            .find(|name| !self.each.contains_key(name))
            .unwrap_or_default()
    }

    #[must_use]
    pub fn taking_what_changed(&self, before: &Self, theirs: &Self) -> Self {
        let mut taken = self.clone();

        for name in before.each.keys().chain(theirs.each.keys()) {
            let said = theirs.each.get(name);

            if said == before.each.get(name) {
                continue;
            }

            match said {
                Some(value) => taken.each.insert(name.clone(), value.clone()),
                None => taken.each.remove(name),
            };
        }

        taken
    }
}

#[cfg(test)]
pub mod tests {
    use super::{SharedFile, SharedIs, SharedKind, SharedValue};
    use crate::{error::Error, value::Value};

    pub const WEATHERED: &str = r#"laurus = "values"
version = 1

[values.isNight]
is = "switch"
usual = true

[values.rain]
hint = "How hard it rains"
is = "number"
least = 0.0
lights = false
most = 1.0
usual = 0.25

[values.team]
is = "colour"
usual = [0.8, 0.1, 0.05]

[values.wide]
is = "number"
usual = -3.0
"#;

    #[test]
    fn a_file_of_values_is_written_as_it_was_read_and_one_that_holds_none_says_nothing_more() {
        let read = SharedFile::read(WEATHERED).expect("values");
        let empty = SharedFile::default();

        assert_eq!(read.written(), WEATHERED);
        assert_eq!(read.values().count(), 4);
        assert!(!read.get("rain").expect("rain").lights);
        assert!(read.get("team").expect("a colour").lights);
        assert_eq!(empty.written(), "laurus = \"values\"\nversion = 1\n");
        assert_eq!(SharedFile::read(&empty.written()).expect("values"), empty);
        assert!(SharedFile::is_one(WEATHERED));
    }

    #[test]
    fn a_value_of_no_kind_past_its_range_or_called_as_none_may_be_is_refused() {
        let read =
            |says: &str| SharedFile::read(&format!("laurus = \"values\"\nversion = 1\n{says}"));

        for (wrong, field) in [
            ("[values.rain]\nusual = 1", "is"),
            ("[values.rain]\nis = \"picture\"", "is"),
            ("[values.rain]\nis = \"number\"\nusual = true", "usual"),
            (
                "[values.rain]\nis = \"number\"\nusual = 2\nmost = 1",
                "usual",
            ),
            (
                "[values.rain]\nis = \"number\"\nleast = 1\nmost = 1",
                "usual",
            ),
            ("[values.rain]\nis = \"number\"\nusual = nan", "usual"),
            ("[values.rain]\nis = \"number\"\nleast = \"none\"", "least"),
            ("[values.team]\nis = \"colour\"\nusual = [2, 0, 0]", "usual"),
            ("[values.team]\nis = \"colour\"\nlights = 1", "lights"),
        ] {
            assert!(
                matches!(read(wrong), Err(Error::SharedSaysWrong { field: of, .. }) if of == field),
                "{wrong}"
            );
        }

        assert!(matches!(
            read("[values.\"1st\"]\nis = \"switch\""),
            Err(Error::NamesNoSharedValue { .. })
        ));
        assert!(matches!(
            read("[values.team]\nis = \"colour\"\nmost = 1"),
            Err(Error::SharedSaysMore { field, .. }) if field == "most"
        ));
        assert!(matches!(
            read("rain = 1"),
            Err(Error::SharedNotUnderValues { key }) if key == "rain"
        ));
        assert!(matches!(read("values = 3"), Err(Error::SaysWrong { .. })));
    }

    #[test]
    fn what_a_value_is_set_to_is_held_within_its_range_and_is_of_its_kind() {
        let read = SharedFile::read(WEATHERED).expect("values");
        let held = |name: &str, value| read.get(name).expect("a value").is.held(&value);

        assert_eq!(held("rain", Value::Number(7.0)), Some(Value::Number(1.0)));
        assert_eq!(held("wide", Value::Number(7e5)), Some(Value::Number(7e5)));
        assert_eq!(held("rain", Value::Number(f64::NAN)), None);
        assert_eq!(held("rain", Value::Flag(true)), None);
        assert_eq!(
            held("team", Value::Three([2.0, 0.5, -1.0])),
            Some(Value::Three([1.0, 0.5, 0.0]))
        );
    }

    #[test]
    fn a_value_changed_elsewhere_is_taken_beside_one_changed_here() {
        let before = SharedFile::read(WEATHERED).expect("values");
        let mut mine = before.clone();
        let mut theirs = before.clone();

        mine.set("wide", SharedValue::of(SharedIs::Switch(true)))
            .expect("a value");
        theirs.takes_out("team");
        theirs.calls_anew("rain", "pours").expect("a name");

        let taken = mine.taking_what_changed(&before, &theirs);

        assert_eq!(
            taken.get("wide").map(|value| value.is.kind()),
            Some(SharedKind::Switch)
        );
        assert_eq!(taken.get("team"), None);
        assert_eq!(taken.get("rain"), None);
        assert_eq!(taken.get("pours"), before.get("rain"));
        assert!(mine.calls_anew("rain", "team").is_err());
    }
}
