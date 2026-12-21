use std::collections::BTreeMap;

use toml::{Table, Value};

use super::language::Number;

#[derive(Clone, Debug, PartialEq)]
pub enum Given {
    Number(Number),
    Text(String),
}

pub type Values = BTreeMap<String, Given>;

impl Given {
    pub const fn number(is: f64) -> Self {
        Self::Number(Number { is, decimals: None })
    }

    fn read(value: Value) -> Option<Self> {
        match value {
            Value::Integer(whole) => Some(Self::number(whole as f64)),
            Value::Float(number) if number.is_finite() => Some(Self::number(number)),
            Value::String(text) => Some(Self::Text(text)),
            _ => None,
        }
    }

    fn written(&self) -> Value {
        const MOST_WHOLE: f64 = 9.0e15;

        match self {
            Self::Number(Number { is, .. }) if is.fract() == 0.0 && is.abs() < MOST_WHOLE => {
                Value::Integer(*is as i64)
            }

            Self::Number(Number { is, .. }) => Value::Float(*is),
            Self::Text(text) => Value::String(text.clone()),
        }
    }
}

pub fn values_read(text: &str) -> Option<Values> {
    let table: Table = text.parse().ok()?;

    table
        .into_iter()
        .map(|(name, value)| Some((name, Given::read(value)?)))
        .collect()
}

pub fn values_written(values: &Values) -> String {
    let table: Table = values
        .iter()
        .map(|(name, given)| (name.clone(), given.written()))
        .collect();

    table.to_string().trim_end().to_owned()
}

#[cfg(test)]
mod tests {
    use super::{Given, values_read, values_written};

    #[test]
    fn values_are_written_a_line_each_and_read_back_as_the_same() {
        let text = "coins = 3\nshare = 0.5\nwho = \"Anna, \\\"the brave\\\"\"";

        let values = values_read(text).expect("values");

        assert_eq!(values["coins"], Given::number(3.0));
        assert_eq!(values["share"], Given::number(0.5));
        assert_eq!(values["who"], Given::Text("Anna, \"the brave\"".to_owned()));
        assert_eq!(values_read(&values_written(&values)), Some(values));
        assert_eq!(values_read(""), Some([].into()));
    }

    #[test]
    fn values_that_are_neither_numbers_nor_texts_make_no_sense() {
        for text in ["coins", "coins = nan", "coins = [1]", "coins = true", "= 3"] {
            assert_eq!(values_read(text), None, "{text}");
        }
    }
}
