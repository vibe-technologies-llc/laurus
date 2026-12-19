use std::fmt::Write as _;

use toml::{Table, Value};

use crate::{
    controls::{Controls, Reads},
    error::{Error, Result},
    input::is_a_word,
    listening::{DEAD_ZONE, WIDEST_DEAD_ZONE},
    source::Source,
};

const KIND_KEY: &str = "laurus";
const KIND: &str = "bindings";
const VERSION_KEY: &str = "version";
const DEAD_ZONE_KEY: &str = "dead_zone";
const PUSH: &str = "pointer";
const WHEEL: &str = "wheel";

type Step = fn(Table) -> Table;

const STEPS: &[Step] = &[];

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

impl Reads {
    fn written(&self) -> String {
        let list = |sources: &[Source]| {
            Value::Array(
                sources
                    .iter()
                    .map(|source| Value::String(source.to_string()))
                    .collect(),
            )
        };

        match self {
            Self::Button(sources) => list(sources).to_string(),
            Self::Push { times } => format!("{{ {PUSH} = {times:?} }}"),
            Self::Wheel { times } => format!("{{ {WHEEL} = {times:?} }}"),

            sided => {
                let sides: Vec<_> = sided
                    .sides()
                    .into_iter()
                    .map(|(side, sources)| format!("{side} = {}", list(sources)))
                    .collect();

                format!("{{ {} }}", sides.join(", "))
            }
        }
    }

    fn of_the_kind_of(written: &Value) -> Option<Self> {
        let sides = || Vec::<Source>::new();

        if written.is_array() {
            return Some(Self::Button(sides()));
        }

        let table = written.as_table()?;
        let says = |any: &[&str]| any.iter().any(|key| table.contains_key(*key));

        if says(&["less", "more"]) {
            Some(Self::between(sides(), sides()))
        } else if says(&["left", "right", "back", "forward"]) {
            Some(Self::way(sides(), sides(), sides(), sides()))
        } else if says(&[PUSH]) {
            Some(Self::Push { times: 1.0 })
        } else if says(&[WHEEL]) {
            Some(Self::Wheel { times: 1.0 })
        } else {
            None
        }
    }

    pub(crate) fn read(&self, written: &Value) -> Result<Option<Self>> {
        let side = |name: &str, unsaid: &Vec<Source>| match written
            .as_table()
            .and_then(|table| table.get(name))
        {
            None => Ok(written.is_table().then(|| unsaid.clone())),
            Some(written) => sources(written),
        };

        Ok(match self {
            Self::Button(_) => sources(written)?.map(Self::Button),
            Self::Push { .. } => times(written, PUSH).map(|times| Self::Push { times }),
            Self::Wheel { .. } => times(written, WHEEL).map(|times| Self::Wheel { times }),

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

fn brought_up_to_date(mut table: Table) -> Result<Table> {
    if table.remove(KIND_KEY).as_ref().and_then(Value::as_str) != Some(KIND) {
        return Err(Error::NotBindings);
    }

    let known = STEPS.len() as u32 + 1;
    let held = table
        .remove(VERSION_KEY)
        .as_ref()
        .and_then(Value::as_integer)
        .and_then(|version| u32::try_from(version).ok())
        .filter(|version| *version > 0)
        .ok_or(Error::NotBindings)?;

    if held > known {
        return Err(Error::FromTheFuture { held, known });
    }

    Ok(STEPS
        .iter()
        .skip(held as usize - 1)
        .fold(table, |table, step| step(table)))
}

impl Controls {
    pub fn changes(&self) -> String {
        let mut table = self.wishes.clone();

        table.insert(DEAD_ZONE_KEY.into(), Value::from(self.listening.dead_zone));

        format!(
            "{KIND_KEY} = \"{KIND}\"\n{VERSION_KEY} = {}\n{table}",
            STEPS.len() + 1
        )
    }

    pub fn written(&self) -> String {
        let mut text = format!(
            "{KIND_KEY} = \"{KIND}\"\n{VERSION_KEY} = {}\n{DEAD_ZONE_KEY} = {}\n",
            STEPS.len() + 1,
            self.listening.dead_zone
        );

        for (name, context) in &self.contexts {
            writeln!(text, "\n[{name}]").ok();

            for (action, reads) in &context.actions {
                writeln!(text, "{action} = {}", reads.written()).ok();
            }
        }

        text
    }

    pub(crate) fn wished(&self, context: &str, action: &str, unsaid: &Reads) -> Option<Reads> {
        let written = self.wishes.get(context)?.as_table()?.get(action)?;

        unsaid.read(written).ok().flatten()
    }

    pub fn bind_as_the_game_is_made(&mut self, made: &Table, adds_to: &'static str) -> Result<()> {
        let mut bound = Vec::new();

        for (name, written) in made {
            let nothing = |action: &str| Error::NothingToBind {
                context: name.clone(),
                action: action.to_owned(),
            };
            let (name, context) = self
                .contexts
                .get_key_value(name.as_str())
                .ok_or_else(|| nothing(""))?;

            for (action, written) in written.as_table().ok_or_else(|| nothing(""))? {
                let reads = match context.reads(action) {
                    Some(reads) => Some(reads.clone()),
                    None if *name == adds_to && is_a_word(action) => Reads::of_the_kind_of(written),
                    None => None,
                };
                let reads = reads
                    .ok_or_else(|| nothing(action))?
                    .read(written)?
                    .ok_or_else(|| nothing(action))?;

                bound.push((*name, action.clone(), reads));
            }
        }

        for (context, action, reads) in bound {
            self.also_asks(context, action, reads);
        }

        Ok(())
    }

    pub fn bind_as_written(&mut self, text: &str) -> Result<()> {
        let table: Table = text.parse().map_err(|source| Error::NotText {
            source: Box::new(source),
        })?;

        let mut wishes = brought_up_to_date(table)?;

        let dead_zone = wishes
            .remove(DEAD_ZONE_KEY)
            .map_or(Ok(DEAD_ZONE), |written| dead_zone(&written))?;
        let mut bound = Vec::new();

        for (name, written) in &wishes {
            let Some((name, context)) = self.contexts.get_key_value(name.as_str()) else {
                continue;
            };

            for (action, written) in written.as_table().into_iter().flatten() {
                let Some(reads) = context.reads(action) else {
                    continue;
                };
                let reads = reads
                    .read(written)?
                    .ok_or_else(|| Error::BoundAsAnotherKind {
                        context: (*name).to_owned(),
                        action: action.clone(),
                    })?;

                bound.push((*name, action.clone(), reads));
            }
        }

        for (context, action, reads) in bound {
            self.bind(context, &action, reads);
        }

        self.wishes = wishes;
        self.listening.dead_zone = dead_zone;

        Ok(())
    }
}
