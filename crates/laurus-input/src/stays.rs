use std::collections::{BTreeMap, BTreeSet};

use toml::{Table, Value};

use crate::{
    Binding, Controls, Word,
    error::{Error, Result},
    written::Wishes,
};

pub const PRESS_ONCE: &str = "press-once";

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Stays(BTreeMap<String, BTreeSet<String>>);

fn named(action: &str, side: &str) -> String {
    format!("{action} {side}").trim_end().to_owned()
}

fn said_in(wishes: &Table) -> Result<Stays> {
    let Some(written) = wishes.get(PRESS_ONCE) else {
        return Ok(Stays::default());
    };
    let nonsense = |context: &str| Error::NoListOfActions {
        context: context.to_owned(),
    };

    written
        .as_table()
        .ok_or_else(|| nonsense(PRESS_ONCE))?
        .iter()
        .map(|(context, actions)| {
            let actions = actions
                .as_array()
                .ok_or_else(|| nonsense(context))?
                .iter()
                .map(|action| {
                    action
                        .as_str()
                        .map(str::to_owned)
                        .ok_or_else(|| nonsense(context))
                })
                .collect::<Result<_>>()?;

            Ok((context.clone(), actions))
        })
        .collect::<Result<_>>()
        .map(Stays)
}

impl Stays {
    pub fn wished(wishes: &Wishes) -> Result<Self> {
        let mut stays = said_in(&wishes.for_every_game)?;

        stays.0.extend(said_in(&wishes.for_this_game)?.0);

        Ok(stays)
    }

    pub fn asks_it_of(&self, context: &str, action: &Word, side: &str) -> bool {
        self.0
            .get(context)
            .is_some_and(|actions| actions.contains(&named(action, side)))
    }

    fn table(&self) -> Table {
        self.0
            .iter()
            .map(|(context, actions)| {
                let actions = actions.iter().cloned().map(Value::String).collect();

                (context.clone(), Value::Array(actions))
            })
            .collect()
    }

    pub fn written(&self) -> Option<String> {
        (!self.0.is_empty()).then(|| {
            Table::from_iter([(PRESS_ONCE.to_owned(), Value::Table(self.table()))]).to_string()
        })
    }
}

impl Controls {
    pub fn is_pressed_once(&mut self, binding: &Binding, stays: bool) {
        let name = named(&binding.action, binding.side);
        let of_the_context = self.stays.0.entry(binding.context.to_owned()).or_default();

        if stays {
            of_the_context.insert(name);
        } else {
            of_the_context.remove(&name);
        }

        self.keep_what_is_pressed_once();
    }

    pub fn is_pressed_once_as_every_game_says(&mut self, binding: &Binding) {
        let every_game_does = said_in(&self.wishes.for_every_game)
            .is_ok_and(|stays| stays.asks_it_of(binding.context, &binding.action, binding.side));

        self.is_pressed_once(binding, every_game_does);
    }

    fn keep_what_is_pressed_once(&mut self) {
        let every_game = said_in(&self.wishes.for_every_game).unwrap_or_default();

        self.stays
            .0
            .retain(|context, actions| !actions.is_empty() || every_game.0.contains_key(context));

        let mut said = self.stays.table();

        said.retain(|context, _| self.stays.0.get(context) != every_game.0.get(context));

        if said.is_empty() {
            self.wishes.for_this_game.remove(PRESS_ONCE);
        } else {
            self.wishes
                .for_this_game
                .insert(PRESS_ONCE.to_owned(), Value::Table(said));
        }
    }
}

#[cfg(test)]
mod tests;
