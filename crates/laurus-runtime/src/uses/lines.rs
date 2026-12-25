use std::{iter, ops::Range};

use toml::{
    Spanned,
    de::{DeTable, DeValue},
};

const LONG_QUOTES: [&str; 2] = ["\"\"\"", "'''"];
const ENTITIES: &str = "entities";
const BEFORE_ITS_FILE: char = ':';

pub struct Lines<'a> {
    source: &'a str,
    begins: Vec<usize>,
    table: Option<DeTable<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Piece<'a> {
    pub entity: Option<&'a str>,
    pub part: Option<&'a str>,
    pub text: &'a str,
    pub line: usize,
}

type Each<'t, 'e> = &'e mut dyn FnMut(&[&'t str], &'t str, Range<usize>);

fn walk<'t>(value: &'t Spanned<DeValue<'_>>, path: &mut Vec<&'t str>, each: Each<'t, '_>) {
    match value.get_ref() {
        DeValue::String(text) => each(path, text, value.span()),

        DeValue::Array(array) => {
            for value in array.iter() {
                walk(value, path, each);
            }
        }

        DeValue::Table(table) => walk_a_table(table, path, each),
        _ => {}
    }
}

fn walk_a_table<'t>(table: &'t DeTable<'_>, path: &mut Vec<&'t str>, each: Each<'t, '_>) {
    for (key, value) in table {
        path.push(key.get_ref());
        walk(value, path, each);
        path.pop();
    }
}

pub fn pieces_of(text: &str) -> impl Iterator<Item = (usize, &str)> {
    text.lines().enumerate().flat_map(|(down, line)| {
        let line = line.trim();
        let after_a_slot = line
            .rsplit_once(BEFORE_ITS_FILE)
            .map(|(_, file)| file.trim());
        let quoted = line
            .split(['"', '\''])
            .skip(1)
            .step_by(2)
            .filter(move |quoted| *quoted != line);

        [Some(line), after_a_slot]
            .into_iter()
            .flatten()
            .chain(quoted)
            .filter(|piece| !piece.is_empty())
            .map(move |piece| (down, piece))
    })
}

pub fn path_in_a_scene<'a>(entity: Option<&'a str>, within: &[&'a str]) -> Vec<&'a str> {
    entity
        .into_iter()
        .flat_map(|entity| [ENTITIES, entity])
        .chain(within.iter().copied())
        .collect()
}

impl<'a> Lines<'a> {
    pub fn of(source: &'a str) -> Self {
        let begins = iter::once(0)
            .chain(source.match_indices('\n').map(|(at, _)| at + 1))
            .collect();

        Self {
            source,
            begins,
            table: DeTable::parse(source).ok().map(Spanned::into_inner),
        }
    }

    pub fn at(&self, offset: usize) -> usize {
        self.begins.partition_point(|begins| *begins <= offset)
    }

    fn of_a_text(&self, span: &Range<usize>, down: usize) -> usize {
        let raw = self.source.get(span.clone()).unwrap_or_default();
        let begins_below = LONG_QUOTES
            .iter()
            .filter_map(|quotes| raw.strip_prefix(quotes))
            .any(|held| held.starts_with(['\n', '\r']));

        self.at(span.start) + usize::from(begins_below) + down
    }

    fn beneath(&self, path: &[&str]) -> Option<&Spanned<DeValue<'a>>> {
        let (name, within) = path.split_first()?;
        let value = self.table.as_ref()?.get(*name)?;

        within
            .iter()
            .try_fold(value, |value, name| value.get_ref().as_table()?.get(*name))
    }

    pub fn naming(&self, path: &[&str], file: &str) -> Option<usize> {
        let mut found = None;

        let mut looks = |_: &[&str], text: &str, span: Range<usize>| {
            if found.is_none() {
                found = pieces_of(text)
                    .find(|(_, piece)| *piece == file)
                    .map(|(down, _)| self.of_a_text(&span, down));
            }
        };

        if path.is_empty() {
            self.each(&mut looks);
        } else if let Some(value) = self.beneath(path) {
            walk(value, &mut Vec::new(), &mut looks);
        }

        found
    }

    pub fn of_a_key(&self, path: &[&str]) -> Option<usize> {
        let mut table = self.table.as_ref()?;
        let mut found = None;

        for name in path {
            let Some((key, value)) = table.get_key_value(*name) else {
                break;
            };

            found = Some(self.at(key.span().start));

            match value.get_ref() {
                DeValue::Table(within) => table = within,
                _ => break,
            }
        }

        found
    }

    pub fn of_one_of(&self, list: &str, at: usize) -> Option<usize> {
        let one = self
            .table
            .as_ref()?
            .get(list)?
            .get_ref()
            .as_array()?
            .get(at)?;

        Some(self.at(one.span().start))
    }

    pub fn of_an_entity(&self, entity: Option<&str>, within: &[&str]) -> Option<usize> {
        self.of_a_key(&path_in_a_scene(entity, within))
    }

    fn each<'t>(&'t self, each: Each<'t, '_>) {
        if let Some(table) = &self.table {
            walk_a_table(table, &mut Vec::new(), each);
        }
    }

    pub fn pieces(&self, are_looked_at: impl Fn(&str) -> bool) -> Vec<Piece<'_>> {
        let mut pieces = Vec::new();

        self.each(&mut |path, text, span| {
            let (entity, part) = match path {
                [ENTITIES, entity, rest @ ..] => (Some(*entity), rest.first().copied()),
                _ => (None, path.first().copied()),
            };

            pieces.extend(
                pieces_of(text)
                    .filter(|(_, piece)| are_looked_at(piece))
                    .map(|(down, text)| Piece {
                        entity,
                        part,
                        text,
                        line: self.of_a_text(&span, down),
                    }),
            );
        });

        pieces
    }
}
