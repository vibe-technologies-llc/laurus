use std::fmt::Write as _;

use toml::{Table, Value};

use crate::{
    controls::{Acts, Controls, HELD, Reads},
    error::{Error, Result},
    listening::{DEAD_ZONE, WIDEST_DEAD_ZONE},
    made::Making,
    source::Source,
    stays::Stays,
};

const KIND_KEY: &str = "laurus";
const KIND: &str = "bindings";
const VERSION_KEY: &str = "version";
const DEAD_ZONE_KEY: &str = "dead_zone";
const PUSH: &str = "pointer";
const WHEEL: &str = "wheel";
const TURN: &str = "motion";
const ACTS: &str = "acts";
const AS_IT_IS_MADE: &str = "as-it-is-made";

pub type Step = fn(Table) -> Table;

const STEPS: &[Step] = &[];

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Wishes {
    pub(crate) for_every_game: Table,
    pub(crate) for_this_game: Table,
}

pub fn is_as_it_is_made(written: &Value) -> bool {
    written.as_str() == Some(AS_IT_IS_MADE)
}

pub fn as_it_is_made() -> Value {
    Value::String(AS_IT_IS_MADE.to_owned())
}

fn said_of<'a>(wishes: &'a Table, context: &str, action: &str) -> Option<&'a Value> {
    wishes.get(context)?.as_table()?.get(action)
}

impl Wishes {
    pub(crate) fn every_game_says(&self, context: &str, action: &str, side: &str) -> bool {
        said_of(&self.for_every_game, context, action).is_some_and(|written| {
            side.is_empty()
                || written
                    .as_table()
                    .is_some_and(|sides| sides.contains_key(side))
        })
    }

    fn dead_zone(&self) -> Result<f32> {
        self.for_this_game
            .get(DEAD_ZONE_KEY)
            .or_else(|| self.for_every_game.get(DEAD_ZONE_KEY))
            .map_or(Ok(DEAD_ZONE), dead_zone)
    }
}

fn version_after(steps: &[Step]) -> usize {
    steps.len() + 1
}

pub fn headed(kind: &str, steps: &[Step]) -> String {
    format!(
        "{KIND_KEY} = \"{kind}\"\n{VERSION_KEY} = {}\n",
        version_after(steps)
    )
}

pub fn undated(text: &str, kind: &'static str, steps: &[Step]) -> Result<Table> {
    let mut table: Table = text.parse().map_err(|source| Error::NotText {
        kind,
        source: Box::new(source),
    })?;

    if table.remove(KIND_KEY).as_ref().and_then(Value::as_str) != Some(kind) {
        return Err(Error::NotOfItsKind { kind });
    }

    let known = version_after(steps) as u32;
    let held = table
        .remove(VERSION_KEY)
        .as_ref()
        .and_then(Value::as_integer)
        .and_then(|version| u32::try_from(version).ok())
        .filter(|version| *version > 0)
        .ok_or(Error::NotOfItsKind { kind })?;

    if held > known {
        return Err(Error::FromTheFuture { kind, held, known });
    }

    Ok(steps
        .iter()
        .skip(held as usize - 1)
        .fold(table, |table, step| step(table)))
}

fn sources(written: &Value) -> Result<Option<Vec<Source>>> {
    let Some(names) = written.as_array() else {
        return Ok(None);
    };

    names
        .iter()
        .map(|name| {
            let name = name.as_str().unwrap_or_default();

            Source::named(name).ok_or_else(|| Error::NoSuchSource {
                name: name.to_owned(),
            })
        })
        .collect::<Result<_>>()
        .map(Some)
}

fn times(written: &Value, key: &str) -> Option<f32> {
    let times = written.as_table()?.get(key)?;
    let times = times
        .as_float()
        .or_else(|| times.as_integer().map(|whole| whole as f64))?;

    let times = times as f32;

    times.is_finite().then_some(times)
}

pub(crate) fn list(sources: &[Source]) -> Value {
    Value::Array(
        sources
            .iter()
            .map(|source| Value::String(source.to_string()))
            .collect(),
    )
}

impl Reads {
    pub fn said_by(written: &Value) -> Option<Self> {
        let reads = Self::of_the_kind_of(written)?;

        reads.read(&reads, written).ok().flatten()
    }

    pub fn as_said(&self) -> Value {
        let pair = |key: &str, value: Value| Value::Table(Table::from_iter([(key.into(), value)]));

        match self {
            Self::Button(sources) => list(sources),
            Self::Push { times } => pair(PUSH, f64::from(*times).into()),

            sided => Value::Table(
                sided
                    .turned_by()
                    .into_iter()
                    .chain(
                        sided
                            .sides()
                            .into_iter()
                            .map(|(side, sources)| (side.to_owned(), list(sources))),
                    )
                    .collect(),
            ),
        }
    }

    fn turned_by(&self) -> Vec<(String, Value)> {
        match self {
            Self::Wheel { times, .. } => vec![(WHEEL.to_owned(), f64::from(*times).into())],

            Self::Turn { times, acts, .. } => vec![
                (TURN.to_owned(), f64::from(*times).into()),
                (ACTS.to_owned(), acts.name().into()),
            ],

            _ => Vec::new(),
        }
    }

    fn written(&self) -> String {
        match self {
            Self::Button(sources) => list(sources).to_string(),
            Self::Push { times } => format!("{{ {PUSH} = {times:?} }}"),

            sided => {
                let sides: Vec<_> = sided
                    .turned_by()
                    .into_iter()
                    .map(|(key, value)| format!("{key} = {value}"))
                    .chain(
                        sided
                            .sides()
                            .into_iter()
                            .map(|(side, sources)| format!("{side} = {}", list(sources))),
                    )
                    .collect();

                format!("{{ {} }}", sides.join(", "))
            }
        }
    }

    pub(crate) fn of_the_kind_of(written: &Value) -> Option<Self> {
        let sides = || Vec::<Source>::new();

        if written.is_array() {
            return Some(Self::Button(sides()));
        }

        let table = written.as_table()?;
        let says = |any: &[&str]| any.iter().any(|key| table.contains_key(*key));

        if says(&[WHEEL]) {
            Some(Self::wheel(1.0))
        } else if says(&[TURN]) {
            Some(Self::turn(1.0))
        } else if says(&["less", "more"]) {
            Some(Self::between(sides(), sides()))
        } else if says(&["left", "right", "back", "forward"]) {
            Some(Self::way(sides(), sides(), sides(), sides()))
        } else if says(&[PUSH]) {
            Some(Self::Push { times: 1.0 })
        } else {
            None
        }
    }

    pub(crate) fn read(&self, made: &Self, written: &Value) -> Result<Option<Self>> {
        if is_as_it_is_made(written) {
            return Ok(Some(made.clone()));
        }

        let side = |name: &str, unsaid: &Vec<Source>| match written
            .as_table()
            .and_then(|table| table.get(name))
        {
            None => Ok(written.is_table().then(|| unsaid.clone())),

            Some(written) if is_as_it_is_made(written) => Ok(made
                .sides()
                .into_iter()
                .find(|(side, _)| *side == name)
                .map(|(_, sources)| sources.clone())),

            Some(written) => sources(written),
        };

        Ok(match self {
            Self::Button(_) => sources(written)?.map(Self::Button),
            Self::Push { .. } => times(written, PUSH).map(|times| Self::Push { times }),

            Self::Wheel {
                times: unsaid,
                less,
                more,
            } => {
                let says_something = written.as_table().is_some_and(|table| {
                    [WHEEL, "less", "more"]
                        .iter()
                        .any(|key| table.contains_key(*key))
                });
                let is_turned_by = match written.as_table().and_then(|table| table.get(WHEEL)) {
                    Some(_) => times(written, WHEEL),
                    None => says_something.then_some(*unsaid),
                };

                is_turned_by
                    .zip(side("less", less)?.zip(side("more", more)?))
                    .map(|(times, (less, more))| Self::Wheel { times, less, more })
            }

            Self::Turn {
                times: unsaid,
                acts: acted,
                held,
            } => {
                let said = |key: &str| written.as_table().and_then(|table| table.get(key));
                let says_something = [TURN, ACTS, HELD].iter().any(|key| said(key).is_some());

                let turns_by = match said(TURN) {
                    Some(_) => times(written, TURN),
                    None => says_something.then_some(*unsaid),
                };
                let acts = match said(ACTS) {
                    Some(acts) => acts.as_str().and_then(Acts::named),
                    None => Some(*acted),
                };

                turns_by
                    .zip(acts)
                    .zip(side(HELD, held)?)
                    .map(|((times, acts), held)| Self::Turn { times, acts, held })
            }

            Self::Between { less, more } => side("less", less)?
                .zip(side("more", more)?)
                .map(|(less, more)| Self::Between { less, more }),

            Self::Way {
                left,
                right,
                back,
                forward,
            } => side("left", left)?
                .zip(side("right", right)?)
                .zip(side("back", back)?.zip(side("forward", forward)?))
                .map(|((left, right), (back, forward))| Self::Way {
                    left,
                    right,
                    back,
                    forward,
                }),
        })
    }
}

fn dead_zone(written: &Value) -> Result<f32> {
    written
        .as_float()
        .or_else(|| written.as_integer().map(|whole| whole as f64))
        .map(|dead_zone| dead_zone as f32)
        .filter(|dead_zone| (0.0..=WIDEST_DEAD_ZONE).contains(dead_zone))
        .ok_or(Error::NoSuchDeadZone)
}

impl Controls {
    pub const fn dead_zone(&self) -> f32 {
        self.listening.dead_zone
    }

    pub fn has_the_dead_zone(&mut self, said: Option<f32>) {
        let wishes = &mut self.wishes.for_this_game;

        if let Some(said) = said.filter(|said| said.is_finite()) {
            let said = said.clamp(0.0, WIDEST_DEAD_ZONE);
            let in_hundredths = (f64::from(said) * 100.0).round() / 100.0;

            wishes.insert(DEAD_ZONE_KEY.to_owned(), in_hundredths.into());
        } else {
            wishes.remove(DEAD_ZONE_KEY);
        }

        self.listening.dead_zone = self.wishes.dead_zone().unwrap_or(DEAD_ZONE);
    }

    pub fn changes(&self) -> String {
        format!("{}{}", headed(KIND, STEPS), self.wishes.for_this_game)
    }

    pub fn written(&self) -> String {
        let mut text = format!(
            "{}{DEAD_ZONE_KEY} = {}\n",
            headed(KIND, STEPS),
            self.listening.dead_zone
        );

        if let Some(stays) = self.stays.written() {
            writeln!(text, "\n{stays}").ok();
        }

        for (name, context) in &self.contexts {
            writeln!(text, "\n[{name}]").ok();

            for (action, reads) in &context.actions {
                writeln!(text, "{action} = {}", reads.written()).ok();
            }
        }

        text
    }

    pub(crate) fn wished(&self, context: &str, action: &str, made: &Reads) -> Reads {
        [&self.wishes.for_every_game, &self.wishes.for_this_game]
            .into_iter()
            .filter_map(|wishes| said_of(wishes, context, action))
            .fold(made.clone(), |reads, written| {
                reads.read(made, written).ok().flatten().unwrap_or(reads)
            })
    }

    pub fn bind_as_the_game_is_made(&mut self, made: &Table, adds_to: &'static str) -> Result<()> {
        let making = Making::of(self, adds_to);
        let mut bound = Vec::new();

        for (name, written) in made {
            let actions = written.as_table().ok_or_else(|| Error::NothingToBind {
                context: name.clone(),
                action: String::new(),
            })?;

            for (action, written) in actions {
                let (context, reads) = making.read(name, action, written)?;

                bound.push((context, action.clone(), reads));
            }
        }

        for (context, action, reads) in bound {
            self.also_asks(context, action, reads);
        }

        Ok(())
    }

    pub fn bind_as_written(&mut self, text: &str) -> Result<()> {
        self.wishes_are(Wishes {
            for_this_game: undated(text, KIND, STEPS)?,
            for_every_game: self.wishes.for_every_game.clone(),
        })
    }

    pub fn bind_beneath_as_written(&mut self, text: &str) -> Result<()> {
        self.wishes_are(Wishes {
            for_every_game: undated(text, KIND, STEPS)?,
            for_this_game: self.wishes.for_this_game.clone(),
        })
    }

    pub const fn wishes(&self) -> &Wishes {
        &self.wishes
    }

    pub fn wishes_are(&mut self, wishes: Wishes) -> Result<()> {
        let dead_zone = wishes.dead_zone()?;
        let stays = Stays::wished(&wishes)?;

        for (layer, is_for_this_game) in [
            (&wishes.for_every_game, false),
            (&wishes.for_this_game, true),
        ] {
            for (context, written) in layer {
                let Some(declared) = self.defaults.get(context.as_str()) else {
                    continue;
                };

                for (action, written) in written.as_table().into_iter().flatten() {
                    let Some(made) = declared.reads(action) else {
                        continue;
                    };

                    if made.read(made, written)?.is_none() && is_for_this_game {
                        return Err(Error::BoundAsAnotherKind {
                            context: context.clone(),
                            action: action.clone(),
                        });
                    }
                }
            }
        }

        self.wishes = wishes;
        self.listening.dead_zone = dead_zone;
        self.stays = stays;

        let bound: Vec<_> = self
            .defaults
            .iter()
            .flat_map(|(context, declared)| {
                declared.actions.iter().map(|(action, made)| {
                    (*context, action.clone(), self.wished(context, action, made))
                })
            })
            .collect();

        for (context, action, reads) in bound {
            self.bind(context, &action, reads);
        }

        Ok(())
    }
}
