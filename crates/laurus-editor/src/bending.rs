use laurus_scene::{Bend, Key, Keyed, Keys, LONGEST_CUTSCENE, Onward};

use crate::timing::exact;

pub const AXES_OF_THREE: usize = 3;

const NO_CHANGE: f64 = 1e-9;
const TURNED_ALL_THE_WAY: f64 = 360.0;
const FIRST_HANDLE_AT: f64 = 0.333;
const SECOND_HANDLE_AT: f64 = 0.667;
const WRITTEN_A_VALUE: f64 = 1e4;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Handle {
    First,
    Second,
}

impl Handle {
    pub const ALL: [Self; 2] = [Self::First, Self::Second];

    pub const fn times(self) -> usize {
        match self {
            Self::First => 0,
            Self::Second => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Stretched {
    pub from: f64,
    pub to: f64,
    pub values: [f64; 2],
    pub bend: Bend,
}

impl Stretched {
    pub fn spot(&self, handle: Handle) -> [f64; 2] {
        let handles = self.bend.handles();
        let at = handle.times();
        let [low, high] = self.values;

        [
            self.from + handles[at] * (self.to - self.from),
            low + handles[at + 1] * (high - low),
        ]
    }

    pub fn is_level(&self) -> bool {
        (self.values[1] - self.values[0]).abs() < NO_CHANGE
    }

    pub fn bent_to(&self, handle: Handle, [time, value]: [f64; 2]) -> Bend {
        let mut handles = self.bend.handles();
        let at = handle.times();
        let [low, high] = self.values;

        handles[at] = (time - self.from) / (self.to - self.from);

        if !self.is_level() {
            handles[at + 1] = (value - low) / (high - low);
        }

        Bend::held(handles)
    }
}

pub fn axes_of(is: &Keyed) -> usize {
    match is {
        Keyed::Number(_) => 1,
        Keyed::Three(_) => AXES_OF_THREE,
        Keyed::Flag(_) | Keyed::Text(_) => 0,
    }
}

pub fn numbers_of(is: &Keyed) -> [f64; 3] {
    match is {
        Keyed::Number(number) => [*number; 3],
        Keyed::Three(three) => *three,
        Keyed::Flag(_) | Keyed::Text(_) => [0.0; 3],
    }
}

pub fn is_drawn(keys: &Keys) -> bool {
    keys.get(0).is_some_and(|first| axes_of(&first.is) > 0)
}

pub fn rounded(value: f64) -> f64 {
    (value * WRITTEN_A_VALUE).round() / WRITTEN_A_VALUE + 0.0
}

pub fn apart(from: f64, to: f64, turns: bool) -> f64 {
    if turns {
        (to - from + TURNED_ALL_THE_WAY / 2.0).rem_euclid(TURNED_ALL_THE_WAY)
            - TURNED_ALL_THE_WAY / 2.0
    } else {
        to - from
    }
}

pub fn stretched(keys: &Keys, stretch: usize, axis: usize, turns: bool) -> Option<Stretched> {
    let (from, to) = keys.get(stretch).zip(keys.get(stretch + 1))?;

    if from.goes == Onward::Holds || axes_of(&from.is) == 0 {
        return None;
    }

    let low = numbers_of(&from.is)[axis];
    let high = low + apart(low, numbers_of(&to.is)[axis], turns);

    Some(Stretched {
        from: from.at,
        to: to.at,
        values: [low, high],
        bend: from.goes.bent(),
    })
}

fn put_anew(keys: &mut Keys, key: usize, with: impl FnOnce(&mut Key)) -> Option<()> {
    let mut held = keys.get(key)?.clone();

    with(&mut held);
    keys.put(held).map(|_| ())
}

pub fn held_to(keys: &Keys, hold: impl Fn(Keyed) -> Keyed) -> Keys {
    let mut held = Keys::default();

    for key in keys.iter() {
        held.put(Key {
            is: hold(key.is.clone()),
            ..key.clone()
        });
    }

    held
}

pub fn bent(keys: &Keys, stretch: usize, bend: Bend) -> Option<Keys> {
    let mut keys = keys.clone();

    put_anew(&mut keys, stretch, |key| key.goes = Onward::Bends(bend))?;

    Some(keys)
}

pub fn moved(keys: &Keys, key: usize, to: f64, value: Option<(usize, f64)>) -> Option<(Keys, f64)> {
    let mut keys = keys.clone();

    let mut held = keys.take(key)?;

    let to = exact(to.clamp(0.0, LONGEST_CUTSCENE));
    let is_free = keys.iter().all(|other| other.at != to);

    if is_free {
        held.at = to;
    }

    if let Some((axis, value)) = value {
        let value = rounded(value);

        match &mut held.is {
            Keyed::Number(number) => *number = value,
            Keyed::Three(three) => *three.get_mut(axis)? = value,
            Keyed::Flag(_) | Keyed::Text(_) => {}
        }
    }

    let at = held.at;

    keys.put(held)?;

    Some((keys, at))
}

pub fn added(keys: &Keys, at: f64, numbers: [f64; 3]) -> Option<(Keys, f64)> {
    let at = exact(at.clamp(0.0, LONGEST_CUTSCENE));
    let first = keys.get(0)?;

    if keys.iter().any(|held| held.at == at) {
        return None;
    }

    let is = match first.is {
        Keyed::Number(_) => Keyed::Number(rounded(numbers[0])),
        Keyed::Three(_) => Keyed::Three(numbers.map(rounded)),
        Keyed::Flag(_) | Keyed::Text(_) => return None,
    };
    let mut keys = keys.clone();

    keys.cut_in(at, is, None)?;

    Some((keys, at))
}

fn changes_most(keys: &Keys, key: usize, turns: bool) -> usize {
    let change = |axis: usize| -> f64 {
        [key.checked_sub(1), Some(key)]
            .into_iter()
            .flatten()
            .filter_map(|from| keys.get(from).zip(keys.get(from + 1)))
            .map(|(from, to)| {
                apart(numbers_of(&from.is)[axis], numbers_of(&to.is)[axis], turns).abs()
            })
            .sum()
    };
    let axes = keys.get(key).map_or(1, |held| axes_of(&held.is));

    (0..axes)
        .max_by(|one, other| change(*one).total_cmp(&change(*other)))
        .unwrap_or_default()
}

pub fn smoothed(keys: &Keys, key: usize, turns: bool) -> Option<Keys> {
    let held = keys.get(key)?;
    let axis = changes_most(keys, key, turns);
    let before = key.checked_sub(1).and_then(|before| keys.get(before));
    let after = keys.get(key + 1);

    if axes_of(&held.is) == 0 || (before.is_none() && after.is_none()) {
        return None;
    }

    let value = numbers_of(&held.is)[axis];
    let come = before.map_or(0.0, |before| {
        apart(numbers_of(&before.is)[axis], value, turns)
    });
    let gone = after.map_or(0.0, |after| {
        apart(value, numbers_of(&after.is)[axis], turns)
    });
    let from = before.map_or(held.at, |before| before.at);
    let to = after.map_or(held.at, |after| after.at);

    let speed = (come + gone) / (to - from);

    let mut keys = keys.clone();

    if let Some(before) = before
        && before.goes != Onward::Holds
        && come.abs() > NO_CHANGE
    {
        let [x1, y1, ..] = before.goes.bent().handles();
        let lasts = held.at - before.at;
        let y2 = 1.0 - speed * lasts * (1.0 - SECOND_HANDLE_AT) / come;

        let bend = Bend::held([x1, y1, SECOND_HANDLE_AT, y2]);

        put_anew(&mut keys, key - 1, |key| key.goes = Onward::Bends(bend))?;
    }

    if let Some(after) = after
        && held.goes != Onward::Holds
        && gone.abs() > NO_CHANGE
    {
        let [.., x2, y2] = held.goes.bent().handles();
        let lasts = after.at - held.at;
        let y1 = speed * lasts * FIRST_HANDLE_AT / gone;

        let bend = Bend::held([FIRST_HANDLE_AT, y1, x2, y2]);

        put_anew(&mut keys, key, |key| key.goes = Onward::Bends(bend))?;
    }

    Some(keys)
}

#[cfg(test)]
mod tests;
