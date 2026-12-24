use toml::Table;

use crate::{
    id::Id,
    nodes::{Misread, may_name_a_node},
};

pub const LONGEST_NAME: usize = 255;
pub const LONGEST_WORDS: usize = 4 << 10;

pub type Misspelt = (String, Misread);

pub struct Fields(Table);

impl Fields {
    pub const fn of(table: Table) -> Self {
        Self(table)
    }

    pub fn read(written: toml::Value) -> Result<Self, Misread> {
        match written {
            toml::Value::Table(table) => Ok(Self(table)),
            _ => Err(Misread::IsNoTable),
        }
    }

    pub fn take(&mut self, field: &str) -> Option<toml::Value> {
        self.0.remove(field)
    }

    fn took<T>(
        &mut self,
        field: &str,
        unsaid: T,
        read: impl FnOnce(toml::Value) -> Result<T, Misread>,
    ) -> Result<T, Misspelt> {
        self.take(field)
            .map_or(Ok(unsaid), read)
            .map_err(|why| (field.to_owned(), why))
    }

    fn text(&mut self, field: &str, longest: usize) -> Result<String, Misspelt> {
        self.took(field, String::new(), |written| match written {
            toml::Value::String(text) if text.len() <= longest => Ok(text),
            toml::Value::String(_) => Err(Misread::IsTooLong),
            _ => Err(Misread::IsOfAnotherKind),
        })
    }

    pub fn name(&mut self, field: &str) -> Result<String, Misspelt> {
        self.text(field, LONGEST_NAME)
    }

    pub fn words(&mut self, field: &str) -> Result<String, Misspelt> {
        self.text(field, LONGEST_WORDS)
    }

    pub fn id(&mut self, field: &str) -> Result<Option<Id>, Misspelt> {
        self.took(field, None, |written| {
            let text = written.as_str().ok_or(Misread::IsOfAnotherKind)?;

            named(text).map(Some)
        })
    }

    pub fn entity(&mut self, field: &str) -> Result<Option<Id>, Misspelt> {
        self.took(field, None, |written| {
            let text = written.as_str().ok_or(Misread::IsOfAnotherKind)?;

            Id::new(text).map(Some).ok_or(Misread::IsNoName)
        })
    }

    pub fn flag(&mut self, field: &str) -> Result<bool, Misspelt> {
        self.took(field, false, |written| {
            written.as_bool().ok_or(Misread::IsOfAnotherKind)
        })
    }

    pub fn number(
        &mut self,
        field: &str,
        [least, most]: [f64; 2],
    ) -> Result<Option<f64>, Misspelt> {
        self.took(field, None, |written| {
            let number = match written {
                toml::Value::Float(number) => number,
                toml::Value::Integer(number) => number as f64,
                _ => return Err(Misread::IsOfAnotherKind),
            };

            (least..=most)
                .contains(&number)
                .then_some(Some(number))
                .ok_or(Misread::IsOutOfRange)
        })
    }

    pub fn list(&mut self, field: &str, most: usize) -> Result<Vec<toml::Value>, Misspelt> {
        self.took(field, Vec::new(), |written| match written {
            toml::Value::Array(array) if array.len() <= most => Ok(array),
            toml::Value::Array(_) => Err(Misread::AreTooMany),
            _ => Err(Misread::IsOfAnotherKind),
        })
    }

    pub fn table(&mut self, field: &str, most: usize) -> Result<Table, Misspelt> {
        self.took(field, Table::new(), |written| match written {
            toml::Value::Table(table) if table.len() <= most => Ok(table),
            toml::Value::Table(_) => Err(Misread::AreTooMany),
            _ => Err(Misread::IsNoTable),
        })
    }

    pub fn say_no_more(self) -> Result<(), Misspelt> {
        match self.0.into_iter().next() {
            Some((field, _)) => Err((field, Misread::HasNoSuchField)),
            None => Ok(()),
        }
    }
}

pub fn named(text: &str) -> Result<Id, Misread> {
    may_name_a_node(text)
        .then(|| Id::new(text))
        .flatten()
        .ok_or(Misread::IsNoName)
}

pub fn text_put(table: &mut Table, field: &str, text: &str) {
    if !text.is_empty() {
        table.insert(field.to_owned(), text.into());
    }
}

pub fn id_put(table: &mut Table, field: &str, id: Option<&Id>) {
    text_put(table, field, id.map_or("", Id::as_str));
}
