use std::collections::BTreeMap;

use laurus_platform::Event;
use toml::{Table, Value};

use crate::{Controls, Source, Word, listening::Listening};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Binding {
    pub context: &'static str,
    pub action: Word,
    pub side: &'static str,
    pub sources: Vec<Source>,
    pub conflicts: Vec<Source>,
}

impl Binding {
    pub fn label(&self) -> String {
        format!("{} {}", self.action, self.side)
            .trim_end()
            .replace('-', " ")
    }
}

impl Source {
    pub fn label(self) -> String {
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
    pub fn moves_the_pointer_by(&mut self, times: f32, inverted: bool) {
        if times.is_finite() {
            self.pointer = Some([times, if inverted { -times } else { times }]);
        }
    }

    pub fn bindings(&self) -> Vec<Binding> {
        let mut bindings = Vec::new();

        for (&context, actions) in &self.contexts {
            let from = bindings.len();
            let mut used = BTreeMap::<Source, usize>::new();

            for (action, reads) in &actions.actions {
                for (side, sources) in reads.sides() {
                    for source in sources {
                        *used.entry(*source).or_default() += 1;
                    }

                    bindings.push(Binding {
                        context,
                        action: action.clone(),
                        side,
                        sources: sources.clone(),
                        conflicts: Vec::new(),
                    });
                }
            }

            for binding in &mut bindings[from..] {
                binding.conflicts = binding
                    .sources
                    .iter()
                    .copied()
                    .filter(|source| used[source] > 1)
                    .collect();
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

        let Some(default) = self
            .defaults
            .get(context)
            .and_then(|actions| actions.reads(action))
        else {
            return false;
        };

        if !default.sides().iter().any(|(name, _)| name == side) {
            return false;
        }

        let name = action.to_string();
        let written = sources.map(|sources| {
            Value::Array(
                sources
                    .iter()
                    .map(|source| Value::String(source.to_string()))
                    .collect(),
            )
        });

        let written = if side.is_empty() {
            written
        } else {
            let mut sides = self
                .wishes
                .get(*context)
                .and_then(Value::as_table)
                .and_then(|actions| actions.get(&name))
                .and_then(Value::as_table)
                .cloned()
                .unwrap_or_default();

            replace(&mut sides, side, written);

            (!sides.is_empty()).then_some(Value::Table(sides))
        };

        let reads = match &written {
            Some(written) => {
                let Ok(Some(reads)) = default.read(written) else {
                    return false;
                };

                reads
            }

            None => default.clone(),
        };

        if self
            .wishes
            .get(*context)
            .is_some_and(|value| !value.is_table())
            || !self.bind(context, action, reads)
        {
            return false;
        }

        let Some(actions) = self
            .wishes
            .entry(*context)
            .or_insert_with(|| Value::Table(Table::new()))
            .as_table_mut()
        else {
            return false;
        };

        replace(actions, &name, written);

        if actions.is_empty() {
            self.wishes.remove(*context);
        }

        true
    }
}

fn replace(table: &mut Table, name: &str, value: Option<Value>) {
    if let Some(value) = value {
        table.insert(name.to_owned(), value);
    } else {
        table.remove(name);
    }
}
