use bevy_ecs::component::Component;
use glam::{Affine3A, Vec3A};
use laurus_scene::Part;
use toml::{Table, Value};

use super::{
    inertia::{Inertia, Joint, Weight},
    lying::Rising,
    parts::Way,
    posture::MOST_BLENDED,
};

const MOST_JOINTS: usize = 4096;
const MOST_WEIGHTS: usize = 65_536;
const LONGEST_NAME: usize = 1024;
const LONGEST: f32 = 60.0;
const FARTHEST_IN_A_CLIP: f32 = 1e6;
const FASTEST: f32 = 1e4;
const FARTHEST_POINT: f32 = 1e6;
const FARTHEST_JOINT: f32 = 1e6;
const FLATTEST: f32 = 1e-3;

const PLAYED: &str = "played";
const SINCE: &str = "since";
const INERTIA: &str = "inertia";
const JOINTS: &str = "joints";
const WEIGHTS: &str = "weights";
const SWITCH: &str = "switch";
const CLIP: &str = "clip";
const STATE: &str = "state";
const SECONDS: &str = "seconds";
const PACE: &str = "pace";
const LOOPS: &str = "loops";
const SHARE: &str = "share";
const FADES_OVER: &str = "fades_over";
const POINT: &str = "point";
const CHOSEN: &str = "chosen";
const RISING: &str = "rising";
const FROM: &str = "from";
const OVER: &str = "over";

#[derive(Clone, Debug, PartialEq)]
pub(super) struct Played {
    pub clip: String,
    pub state: String,
    pub seconds: f32,
    pub pace: f32,
    pub loops: bool,
    pub share: f32,
    pub fades_over: f32,
    pub point: Option<[f32; 2]>,
    pub chosen: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Component)]
pub struct Midway {
    pub(super) played: Vec<Played>,
    pub(super) since: f32,
    pub(super) inertia: Option<Inertia>,
    pub(super) switch: Option<Way>,
    pub(super) rising: Option<Rising>,
}

fn number(number: f32) -> Value {
    Value::Float(f64::from(number))
}

fn numbers(numbers: &[f32]) -> Value {
    Value::Array(numbers.iter().copied().map(number).collect())
}

fn as_a_number(value: &Value) -> Option<f32> {
    match value {
        Value::Float(number) => Some(*number as f32),
        Value::Integer(number) => Some(*number as f32),
        _ => None,
    }
}

fn within(table: &Table, key: &str, least: f32, most: f32) -> Option<f32> {
    let number = as_a_number(table.get(key)?)?;

    (number.is_finite() && (least..=most).contains(&number)).then_some(number)
}

fn name(table: &Table, key: &str) -> Option<String> {
    let name = table.get(key)?.as_str()?;

    (name.len() <= LONGEST_NAME).then(|| name.to_owned())
}

fn finite<const COUNT: usize>(value: &Value, farthest: f32) -> Option<[f32; COUNT]> {
    let said = value.as_array()?;

    if said.len() != COUNT {
        return None;
    }

    let mut numbers = [0.0; COUNT];

    for (number, said) in numbers.iter_mut().zip(said) {
        *number = as_a_number(said)?;

        if !number.is_finite() || number.abs() > farthest {
            return None;
        }
    }

    Some(numbers)
}

impl Played {
    fn written(&self) -> Value {
        let mut table = Table::from_iter([
            (CLIP.to_owned(), Value::String(self.clip.clone())),
            (STATE.to_owned(), Value::String(self.state.clone())),
            (SECONDS.to_owned(), number(self.seconds)),
            (PACE.to_owned(), number(self.pace)),
            (LOOPS.to_owned(), Value::Boolean(self.loops)),
            (SHARE.to_owned(), number(self.share)),
            (FADES_OVER.to_owned(), number(self.fades_over)),
        ]);

        if let Some(point) = self.point {
            table.insert(POINT.to_owned(), numbers(&point));
        }

        if let Some(chosen) = &self.chosen {
            table.insert(CHOSEN.to_owned(), Value::String(chosen.clone()));
        }

        Value::Table(table)
    }

    fn read(value: &Value) -> Option<Self> {
        let table = value.as_table()?;

        let point = match table.get(POINT) {
            None => None,
            Some(point) => Some(finite(point, FARTHEST_POINT)?),
        };
        let chosen = match table.get(CHOSEN) {
            None => None,
            Some(_) => Some(name(table, CHOSEN)?),
        };

        Some(Self {
            clip: name(table, CLIP)?,
            state: name(table, STATE)?,
            seconds: within(table, SECONDS, 0.0, FARTHEST_IN_A_CLIP)?,
            pace: within(table, PACE, -FASTEST, FASTEST)?,
            loops: table.get(LOOPS)?.as_bool()?,
            share: within(table, SHARE, 0.0, 1.0)?,
            fades_over: within(table, FADES_OVER, 0.0, LONGEST)?,
            point,
            chosen,
        })
    }
}

fn inertia_written(inertia: &Inertia) -> Value {
    let joints = inertia
        .joints()
        .map(|joint| numbers(joint.as_ref().map_or(&[][..], |joint| &joint[..])))
        .collect();

    let weights: Vec<Value> = inertia
        .weights()
        .map(|weight| numbers(weight.as_ref().map_or(&[][..], |weight| &weight[..])))
        .collect();

    let mut table = Table::from_iter([
        (SINCE.to_owned(), number(inertia.since())),
        (JOINTS.to_owned(), Value::Array(joints)),
    ]);

    if !weights.is_empty() {
        table.insert(WEIGHTS.to_owned(), Value::Array(weights));
    }

    Value::Table(table)
}

fn each_read<const COUNT: usize>(said: &[Value], most: usize) -> Option<Vec<Option<[f32; COUNT]>>> {
    if said.len() > most {
        return None;
    }

    said.iter()
        .map(|one| match one.as_array() {
            Some(said) if said.is_empty() => Some(None),
            _ => finite::<COUNT>(one, f32::MAX).map(Some),
        })
        .collect()
}

fn inertia_read(value: &Value) -> Option<Inertia> {
    let table = value.as_table()?;
    let joints: Vec<Option<Joint>> = each_read(table.get(JOINTS)?.as_array()?, MOST_JOINTS)?;
    let weights: Vec<Option<Weight>> = match table.get(WEIGHTS) {
        None => Vec::new(),
        Some(weights) => each_read(weights.as_array()?, MOST_WEIGHTS)?,
    };

    Inertia::again(within(table, SINCE, 0.0, LONGEST)?, joints, weights)
}

fn stand_read(value: &Value) -> Option<Affine3A> {
    let stand = Affine3A::from_cols_array(&finite::<12>(value, FARTHEST_JOINT)?);

    let [x, y, z] = [stand.x_axis, stand.y_axis, stand.z_axis].map(Vec3A::normalize_or_zero);

    let is_flat = x.cross(y).dot(z).abs() < FLATTEST;

    (!is_flat).then_some(stand)
}

fn rising_written(rising: &Rising) -> Value {
    let from = rising
        .from
        .iter()
        .map(|stand| numbers(&stand.to_cols_array()))
        .collect();

    Value::Table(Table::from_iter([
        (FROM.to_owned(), Value::Array(from)),
        (SECONDS.to_owned(), number(rising.seconds)),
        (OVER.to_owned(), number(rising.over)),
    ]))
}

fn rising_read(value: &Value) -> Option<Rising> {
    let table = value.as_table()?;
    let from = table.get(FROM)?.as_array()?;

    if from.is_empty() || from.len() > MOST_JOINTS {
        return None;
    }

    let over = within(table, OVER, f32::MIN_POSITIVE, LONGEST)?;

    Some(Rising {
        from: from.iter().map(stand_read).collect::<Option<_>>()?,
        seconds: within(table, SECONDS, 0.0, over)?,
        over,
    })
}

impl Midway {
    pub fn written(&self) -> Value {
        let mut table = Table::from_iter([
            (
                PLAYED.to_owned(),
                Value::Array(self.played.iter().map(Played::written).collect()),
            ),
            (SINCE.to_owned(), number(self.since)),
        ]);

        if let Some(inertia) = &self.inertia {
            table.insert(INERTIA.to_owned(), inertia_written(inertia));
        }

        if let Some(switch) = &self.switch {
            table.insert(SWITCH.to_owned(), Value::Table(switch.written()));
        }

        if let Some(rising) = &self.rising {
            table.insert(RISING.to_owned(), rising_written(rising));
        }

        Value::Table(table)
    }

    pub fn read(value: &Value) -> Option<Self> {
        let table = value.as_table()?;
        let played = table.get(PLAYED)?.as_array()?;
        let rising = table.get(RISING).and_then(rising_read);

        if (played.is_empty() && rising.is_none()) || played.len() > MOST_BLENDED {
            return None;
        }

        let inertia = match table.get(INERTIA) {
            None => None,
            Some(inertia) => inertia_read(inertia),
        };
        let switch = match table.get(SWITCH) {
            None => None,
            Some(switch) => Some(Way::read(switch.as_table()?).ok()?),
        };

        Some(Self {
            played: played.iter().map(Played::read).collect::<Option<_>>()?,
            since: within(table, SINCE, 0.0, f32::MAX)?,
            inertia,
            switch,
            rising,
        })
    }
}

#[cfg(test)]
mod tests;
