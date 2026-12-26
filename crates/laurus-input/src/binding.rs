use std::collections::{BTreeMap, BTreeSet};

use laurus_platform::Event;
use toml::{Table, Value};

use crate::{Context, Controls, Source, Word, listening::Listening, written::as_it_is_made};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub context: &'static str,
    pub action: Word,
    pub side: &'static str,
    pub sources: Vec<Source>,
    pub stays: bool,
    pub conflicts: Vec<Source>,
}

pub(crate) fn shared(sources: &[Source], is_shared: impl Fn(Source) -> bool) -> Vec<Source> {
    sources
        .iter()
        .copied()
        .filter(|source| is_shared(*source))
        .collect()
}

pub(crate) fn used_twice(context: &Context) -> BTreeSet<Source> {
    let mut used = BTreeMap::<Source, usize>::new();

    for source in context.sources() {
        *used.entry(source).or_default() += 1;
    }

    used.into_iter()
        .filter(|(_, times)| *times > 1)
        .map(|(source, _)| source)
        .collect()
}

impl Binding {
    pub fn is_of_the_same(&self, other: &Self) -> bool {
        (self.context, &self.action, self.side) == (other.context, &other.action, other.side)
    }

    pub fn is_shared_with<'a>(
        &'a self,
        source: Source,
        among: &'a [Self],
        stand_together: impl Fn(&str, &str) -> bool,
    ) -> impl Iterator<Item = &'a Self> {
        among.iter().filter(move |other| {
            other.sources.contains(&source)
                && !other.is_of_the_same(self)
                && (other.context == self.context || stand_together(other.context, self.context))
        })
    }

    pub fn label(&self) -> String {
        format!("{} {}", self.action, self.side)
            .trim_end()
            .replace('-', " ")
    }
}

impl Source {
    pub fn label(self) -> String {
        if let Self::Together { held, struck } = self {
            return [held, struck]
                .map(|single| Self::from(single).label())
                .join(" + ");
        }

        let written = self.to_string();

        if let Some(letter) = written
            .strip_prefix("Key")
            .or_else(|| written.strip_prefix("Digit"))
            && letter.len() == 1
        {
            return letter.to_owned();
        }

        let mut name = String::new();

        for letter in written.chars() {
            if letter.is_ascii_uppercase() && !name.is_empty() {
                name.push(' ');
            }

            name.push(letter);
        }

        name
    }

    pub fn struck(event: &Event) -> Option<Self> {
        if matches!(event, Event::PenMoved { .. }) {
            return None;
        }

        let news = Listening::default().to(event);

        news.struck.first().copied().or_else(|| {
            news.leans
                .into_iter()
                .filter(|(_, by)| *by > 0.6)
                .max_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(source, _)| source)
        })
    }
}

impl Controls {
    pub fn moves_the_pointer_by(&mut self, [across, up]: [f32; 2], inverted: bool) {
        if across.is_finite() && up.is_finite() {
            self.pointer = Some([across, if inverted { -up } else { up }]);
        }
    }

    pub fn bindings(&self) -> Vec<Binding> {
        let mut bindings = Vec::new();

        for (&context, actions) in &self.contexts {
            let conflicts = used_twice(actions);

            for (action, reads) in &actions.actions {
                for (side, sources) in reads.sides() {
                    bindings.push(Binding {
                        context,
                        action: action.clone(),
                        side,
                        sources: sources.clone(),
                        stays: self.stays.asks_it_of(context, action, side),
                        conflicts: shared(sources, |source| conflicts.contains(&source)),
                    });
                }
            }
        }

        bindings
    }

    pub fn rebind(&mut self, binding: &Binding, sources: Option<&[Source]>) -> bool {
        let Binding {
            context,
            action,
            side,
            ..
        } = binding;

        let Some(made) = self
            .defaults
            .get(context)
            .and_then(|actions| actions.reads(action))
        else {
            return false;
        };

        if !made.sides().iter().any(|(name, _)| name == side) {
            return false;
        }

        let made = made.clone();
        let wishes = &self.wishes.for_this_game;

        if wishes.get(*context).is_some_and(|value| !value.is_table()) {
            return false;
        }

        let written = match sources {
            Some(sources) => Some(Value::Array(
                sources
                    .iter()
                    .map(|source| Value::String(source.to_string()))
                    .collect(),
            )),

            None => self
                .wishes
                .every_game_says(context, action, side)
                .then(as_it_is_made),
        };

        let written = if side.is_empty() {
            written
        } else {
            let mut sides = wishes
                .get(*context)
                .and_then(Value::as_table)
                .and_then(|actions| actions.get(action.as_ref()))
                .and_then(Value::as_table)
                .cloned()
                .unwrap_or_default();

            replace(&mut sides, side, written);

            (!sides.is_empty()).then_some(Value::Table(sides))
        };

        let wishes = &mut self.wishes.for_this_game;

        if let Some(actions) = wishes
            .entry(*context)
            .or_insert_with(|| Value::Table(Table::new()))
            .as_table_mut()
        {
            replace(actions, action, written);

            if actions.is_empty() {
                wishes.remove(*context);
            }
        }

        let reads = self.wished(context, action, &made);

        self.bind(context, action, reads)
    }
}

fn replace(table: &mut Table, name: &str, value: Option<Value>) {
    if let Some(value) = value {
        table.insert(name.to_owned(), value);
    } else {
        table.remove(name);
    }
}
