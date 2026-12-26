#[cfg(test)]
mod tests;

use std::{collections::BTreeMap, fmt::Write as _};

use toml::Value;

use crate::{
    error::{Error, Result},
    id::Id,
};

pub const MOST_CALLED_ANEW: usize = 1024;
pub const CALLED_ANEW: &str = "called_anew";

type Calling = [Id; 2];

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CalledAnew(Vec<Calling>);

fn calling_in(said: &Value) -> Option<Calling> {
    let [from, to] = said.as_array()?.as_slice() else {
        return None;
    };
    let id = |said: &Value| Id::new(said.as_str()?);

    let [from, to] = [id(from)?, id(to)?];

    let are_both_inside = from.is_inside() && to.is_inside();

    (from != to && !are_both_inside).then_some([from, to])
}

fn is_of(name: &Id, outer: &Id) -> bool {
    name == outer || name.is_in(outer)
}

fn goes_into_a_prefab_or_out_of_one([from, to]: &Calling) -> bool {
    from.is_inside() || to.is_inside()
}

fn share_a_name(one: &Calling, other: &Calling) -> bool {
    one.iter()
        .any(|name| other.iter().any(|by| is_of(name, by) || is_of(by, name)))
}

fn called_before(name: &Id, called: &[Calling]) -> Option<Id> {
    called
        .iter()
        .rev()
        .try_fold(name.clone(), |name, [from, to]| match name {
            name if is_of(&name, to) => name.moved(to, from),
            name if is_of(&name, from) => None,
            name => Some(name),
        })
}

fn left_of<'a>(all: &'a [Calling], taken: &[Calling]) -> Vec<&'a Calling> {
    let mut taken: Vec<&Calling> = taken.iter().collect();

    all.iter()
        .filter(|calling| {
            let at = taken.iter().position(|taken| taken == calling);

            at.map(|at| taken.remove(at)).is_none()
        })
        .collect()
}

impl CalledAnew {
    pub fn read(said: &Value) -> Result<Self> {
        let said = said
            .as_array()
            .ok_or(Error::NotCalledAnew { number: 1 })?
            .as_slice();

        if said.len() > MOST_CALLED_ANEW {
            return Err(Error::TooManyCalledAnew {
                most: MOST_CALLED_ANEW,
            });
        }

        (1..)
            .zip(said)
            .map(|(number, said)| calling_in(said).ok_or(Error::NotCalledAnew { number }))
            .collect::<Result<_>>()
            .map(Self)
    }

    pub fn written(&self) -> Value {
        let ids =
            |calling: &Calling| Value::Array(calling.iter().map(|id| id.as_str().into()).collect());

        Value::Array(self.0.iter().map(ids).collect())
    }

    pub(crate) fn write(&self, text: &mut String) {
        if self.0.is_empty() {
            return;
        }

        writeln!(text, "{CALLED_ANEW} = [").ok();

        for [from, to] in &self.0 {
            writeln!(text, "    [\"{from}\", \"{to}\"],").ok();
        }

        text.push_str("]\n");
    }

    pub const fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(crate) fn lines_not_in(&self, other: &Self) -> Vec<Calling> {
        left_of(&self.0, &other.0).into_iter().cloned().collect()
    }

    fn of_the_latest(mut all: Vec<Calling>) -> Self {
        all.drain(..all.len().saturating_sub(MOST_CALLED_ANEW));

        Self(all)
    }

    #[must_use]
    pub fn and_since(&self, called: &[Calling], was_there: impl Fn(&Id) -> bool) -> Self {
        let mut all = self.0.clone();

        for (at, calling) in called.iter().enumerate() {
            if called_before(&calling[0], &called[..at]).is_some_and(|before| was_there(&before)) {
                all.push(calling.clone());
            }
        }

        Self::of_the_latest(all)
    }

    #[must_use]
    pub fn merged(base: &Self, ours: &Self, theirs: &Self) -> Self {
        let let_go_by_ours = left_of(&base.0, &ours.0);
        let held: Vec<Calling> = ours.0.iter().chain(let_go_by_ours).cloned().collect();
        let new = left_of(&theirs.0, &held);

        Self::of_the_latest(ours.0.iter().chain(new).cloned().collect())
    }

    pub fn since(&self, known: &Self) -> Option<Self> {
        let mut is_known = vec![false; self.0.len()];
        let mut unheard_of = Vec::new();
        let mut after = 0;

        for calling in &known.0 {
            match self.0[after..].iter().position(|own| own == calling) {
                Some(further) => {
                    is_known[after + further] = true;
                    after += further + 1;
                }

                None => unheard_of.push(calling),
            }
        }

        let each = || self.0.iter().zip(&is_known).enumerate();
        let may_be_out_of_turn = |at: usize, calling: &Calling| {
            unheard_of.iter().any(|other| share_a_name(calling, other))
                || each()
                    .skip(at)
                    .any(|(_, (other, is_known))| *is_known && share_a_name(calling, other))
        };
        let new = || each().filter(|(_, (_, is_known))| !**is_known);

        new()
            .all(|(at, (calling, _))| !may_be_out_of_turn(at, calling))
            .then(|| Self(new().map(|(_, (calling, _))| calling.clone()).collect()))
    }

    pub fn holds_all_of(&self, other: &Self) -> bool {
        let mut own = self.0.iter();

        other.0.iter().all(|calling| own.any(|own| own == calling))
    }

    pub fn takes_across(&self, name: &Id) -> Option<Option<Id>> {
        let mut now = name.clone();
        let mut goes_across = false;

        for calling in &self.0 {
            let [from, to] = calling;

            if is_of(&now, from) {
                now = now.moved(from, to)?;
                goes_across |= goes_into_a_prefab_or_out_of_one(calling);
            } else if is_of(&now, to) {
                return goes_across.then_some(None);
            }
        }

        goes_across.then_some(Some(now))
    }

    pub fn becomes(&self) -> BTreeMap<Id, Option<Id>> {
        let now = |name: &Id| {
            self.0
                .iter()
                .try_fold(name, |name, [from, to]| match name {
                    name if name == from => Some(to),
                    name if name == to => None,
                    name => Some(name),
                })
                .cloned()
        };

        self.0
            .iter()
            .flatten()
            .map(|name| (name.clone(), now(name)))
            .collect()
    }
}
