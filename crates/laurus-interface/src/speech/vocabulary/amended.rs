use std::{
    collections::{BTreeMap, BTreeSet},
    fmt::Write as _,
};

use laurus_scene::headed;
use toml_edit::{DocumentMut, InlineTable, Item, Key, Table, TableLike, Value};

use super::{BY, DEEPEST, Form, KIND, Phrase, STEPS, Saying, Vocabulary};
use crate::error::{Error, Result};

const OF_THE_FILE: [&str; 2] = ["laurus", "version"];
const FORMS_ON_ONE_LINE: usize = 2;

type Path = Vec<String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    Plain(String),
    Counted {
        by: Option<String>,
        forms: BTreeMap<Form, String>,
    },
}

#[derive(Default)]
struct Layout {
    keys: Vec<(String, Path)>,
    tables: BTreeMap<String, Path>,
}

fn holds_forms(table: &dyn TableLike) -> bool {
    table.iter().any(|(key, _)| Form::named(key).is_some())
        && table
            .iter()
            .all(|(key, says)| says.is_str() && (Form::named(key).is_some() || key == BY))
}

impl Layout {
    fn of(document: &DocumentMut) -> Self {
        let mut layout = Self::default();

        layout.goes_through(document.as_table(), "", &[]);

        layout
    }

    fn goes_through(&mut self, table: &dyn TableLike, above: &str, path: &[String]) {
        self.tables
            .entry(above.to_owned())
            .or_insert_with(|| path.to_vec());

        for (name, item) in table.iter() {
            if path.is_empty() && OF_THE_FILE.contains(&name) {
                continue;
            }

            let key = if above.is_empty() {
                name.to_owned()
            } else {
                format!("{above}.{name}")
            };
            let mut path = path.to_vec();

            path.push(name.to_owned());

            match item.as_table_like().filter(|table| !holds_forms(*table)) {
                Some(within) if path.len() <= DEEPEST => self.goes_through(within, &key, &path),
                Some(_) => {}
                None => self.keys.push((key, path)),
            }
        }
    }
}

fn deepest_table_for(tables: &BTreeMap<String, Path>, names: &[&str]) -> Option<(usize, Path)> {
    (0..names.len())
        .rev()
        .find_map(|deep| Some((deep, tables.get(&names[..deep].join("."))?.clone())))
}

fn read(text: &str) -> Result<DocumentMut> {
    text.parse().map_err(|source| Error::NotWrittenInto {
        source: Box::new(source),
    })
}

pub(in crate::speech) fn quoted(text: &str) -> String {
    let mut quoted = String::with_capacity(text.len() + 2);

    quoted.push('"');

    for letter in text.chars() {
        match letter {
            '\n' => quoted.push_str("\\n"),
            '\t' => quoted.push_str("\\t"),
            '\r' => quoted.push_str("\\r"),
            '"' => quoted.push_str("\\\""),
            '\\' => quoted.push_str("\\\\"),

            letter if letter.is_ascii_control() => {
                write!(quoted, "\\u{:04X}", u32::from(letter)).ok();
            }

            letter => quoted.push(letter),
        }
    }

    quoted.push('"');

    quoted
}

fn value_of(written: &str) -> Result<Value> {
    written.parse().map_err(|source| Error::NotWrittenInto {
        source: Box::new(source),
    })
}

fn text_of(text: &str) -> Result<Value> {
    value_of(&quoted(text))
}

fn value_said(said: &Said) -> Result<Value> {
    let (by, forms) = match said {
        Said::Plain(text) => return text_of(text),
        Said::Counted { by, forms } => (by, forms),
    };
    let pairs: Vec<String> = by
        .iter()
        .map(|by| format!("{BY} = {}", quoted(by)))
        .chain(
            forms
                .iter()
                .map(|(form, text)| format!("{} = {}", form.name(), quoted(text))),
        )
        .collect();

    value_of(&if pairs.len() > FORMS_ON_ONE_LINE {
        format!("{{\n    {}\n}}", pairs.join(",\n    "))
    } else {
        format!("{{ {} }}", pairs.join(", "))
    })
}

fn item_at<'a>(document: &'a mut DocumentMut, path: &[String]) -> Option<&'a mut Item> {
    path.iter().try_fold(document.as_item_mut(), |item, name| {
        item.as_table_like_mut()?.get_mut(name)
    })
}

fn is_put_in_the_place_of(item: &mut Item, mut value: Value) {
    if let Some(before) = item.as_value() {
        *value.decor_mut() = before.decor().clone();
    }

    *item = Item::Value(value);
}

fn goes_after_the_last(table: &mut InlineTable, name: &str, mut value: Value) {
    let mut key = Key::new(name);

    if let Some((before, last)) = table.iter_mut().last() {
        *key.leaf_decor_mut() = before.leaf_decor().clone();

        if let Some(after) = last.decor().suffix().cloned() {
            last.decor_mut().set_suffix("");
            value.decor_mut().set_suffix(after);
        }

        value.decor_mut().set_prefix(" ");
    }

    table.insert_formatted(&key, value);
}

fn is_added(item: &mut Item, name: &str, value: Value) -> Option<()> {
    if let Some(table) = item.as_inline_table_mut() {
        goes_after_the_last(table, name, value);
    } else {
        item.as_table_like_mut()?.insert(name, Item::Value(value));
    }

    Some(())
}

fn table_within<'a>(
    item: &'a mut Item,
    name: &str,
    holds_tables_alone: bool,
) -> Option<&'a mut Item> {
    let is_headed = item.as_table().is_some_and(|table| !table.is_dotted());
    let is_inline = item.is_inline_table();
    let table = item.as_table_like_mut()?;

    if table.contains_key(name) {
        return None;
    }

    let within = if is_inline {
        let mut within = InlineTable::new();

        within.set_dotted(true);

        Item::Value(Value::InlineTable(within))
    } else {
        let mut within = Table::new();

        within.set_implicit(is_headed && holds_tables_alone);
        within.set_dotted(!is_headed);

        Item::Table(within)
    };

    table.insert(name, within);
    table.get_mut(name)
}

fn is_put_anew(
    document: &mut DocumentMut,
    tables: &mut BTreeMap<String, Path>,
    key: &str,
    said: &Said,
) -> Result<Option<()>> {
    let value = value_said(said)?;
    let names: Vec<&str> = key.split('.').collect();

    let put = || {
        let (deep, mut path) = deepest_table_for(tables, &names)?;
        let (last, between) = names[deep..].split_last()?;
        let mut into = item_at(document, &path)?;

        for (at, name) in between.iter().enumerate() {
            into = table_within(into, name, at + 1 < between.len())?;
            path.push((*name).to_owned());
            tables.insert(names[..=deep + at].join("."), path.clone());
        }

        if into.as_table_like()?.contains_key(last) {
            return None;
        }

        is_added(into, last, value)
    };

    Ok(put())
}

fn is_put(document: &mut DocumentMut, path: &[String], said: &Said) -> Result<Option<()>> {
    let Some(item) = item_at(document, path) else {
        return Ok(None);
    };

    if !item.is_table_like() {
        is_put_in_the_place_of(item, value_said(said)?);

        return Ok(Some(()));
    }

    let Said::Counted { forms, .. } = said else {
        return Ok(None);
    };

    for (form, text) in forms {
        let value = text_of(text)?;

        let there = item
            .as_table_like_mut()
            .and_then(|table| table.get_mut(form.name()));

        match there {
            Some(there) => is_put_in_the_place_of(there, value),

            None => {
                is_added(item, form.name(), value);
            }
        }
    }

    Ok(Some(()))
}

impl Vocabulary {
    pub fn begun() -> String {
        headed(KIND, STEPS)
    }

    pub fn keys_as_they_lie(text: &str) -> Result<Vec<String>> {
        let layout = Layout::of(&read(text)?);

        Ok(layout.keys.into_iter().map(|(key, _)| key).collect())
    }

    pub fn amended(
        text: &str,
        changes: &BTreeMap<String, Said>,
        order: &[String],
    ) -> Result<String> {
        let ends_as_windows_does =
            text.contains("\r\n") && text.matches('\n').count() == text.matches("\r\n").count();

        let mut document = read(text)?;
        let mut expected = Self::read(text)?;

        let Layout { keys, mut tables } = Layout::of(&document);
        let there: BTreeMap<String, Path> = keys.into_iter().collect();
        let ordered: BTreeSet<&String> = order.iter().collect();
        let in_order = order
            .iter()
            .filter_map(|key| changes.get_key_value(key))
            .chain(changes.iter().filter(|(key, _)| !ordered.contains(key)));

        for (key, said) in in_order {
            match there.get(key) {
                Some(path) => is_put(&mut document, path, said)?,
                None => is_put_anew(&mut document, &mut tables, key, said)?,
            }
            .ok_or_else(|| Error::NoRoomFor { key: key.clone() })?;

            expected.comes_to_say(key, said);
        }

        let written = document.to_string();
        let written = if ends_as_windows_does {
            written.replace("\r\n", "\n").replace('\n', "\r\n")
        } else {
            written
        };

        let says = Self::read(&written)?.says;

        match expected
            .says
            .iter()
            .find(|(key, saying)| says.get(*key) != Some(saying))
        {
            Some((key, _)) => Err(Error::NoRoomFor { key: key.clone() }),
            None => Ok(written),
        }
    }

    fn comes_to_say(&mut self, key: &str, said: &Said) {
        let phrase = |text: &str| Phrase::read(text).0;

        match (said, self.says.get_mut(key)) {
            (Said::Plain(text), _) => {
                self.says
                    .insert(key.to_owned(), Saying::Plain(phrase(text)));
            }

            (Said::Counted { forms: more, .. }, Some(Saying::Counted { forms, .. })) => {
                forms.extend(more.iter().map(|(form, text)| (*form, phrase(text))));
            }

            (Said::Counted { by, forms }, _) => {
                self.says.insert(
                    key.to_owned(),
                    Saying::Counted {
                        by: by.clone(),
                        forms: forms
                            .iter()
                            .map(|(form, text)| (*form, phrase(text)))
                            .collect(),
                    },
                );
            }
        }
    }
}

#[cfg(test)]
mod tests;
