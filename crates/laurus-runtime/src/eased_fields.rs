#[cfg(test)]
mod tests;

use std::{collections::BTreeMap, mem};

use bevy_ecs::{
    entity::Entity,
    resource::Resource,
    world::{Mut, World},
};
use laurus_interface::Between as Blends;
use laurus_scene::{
    Between, Curve, EASED_IN_AND_OUT, Field, Id, Kind, Known, Part, Place, Refused, Registered,
    Registry, Value, Wrong, is_out_of_play,
};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Telling, Told, Verb};
use toml::Value as Written;

use crate::{game::STEP, net::Net};

pub const MOST_EASING: usize = 10_000;
const EASED: &str = "eased";
const OF: &str = "of";
const FIELD: &str = "field";
const BETWEEN_PART_AND_FIELD: char = '.';
const NEAR_ENOUGH_TO_BE_OVER: f64 = 1e-9;

const ENTITY: (&str, Takes) = ("entity", Takes::Entity);
const NAMED: (&str, Takes) = ("field", Takes::Text);
const TO: (&str, Takes) = ("to", Takes::Anything);
const SECONDS: (&str, Takes) = ("seconds", Takes::Number);
const CURVE: (&str, Takes) = ("curve", Takes::Text);
const REFUSED: &[Refuses] = &[
    Refuses::Gone,
    Refuses::NoSuchPart,
    Refuses::Without,
    Refuses::Part,
    Refuses::NoSuchCurve,
    Refuses::TooMany,
];

pub const VERBS: &[Verb] = &[
    Verb {
        name: "ease",
        takes: &[ENTITY, NAMED, TO, SECONDS],
        gives: Gives::Nothing,
        refuses: REFUSED,
        says: "Brings a number, a vector or a colour of a part, named as \"lamp.lumens\", to a value over so many seconds of the game, easing in and out. It goes on the game's clock, so it stands while the game is paused. Another one on the same field takes over from where it is, and what a script sets meanwhile is written over at the next step. When it is over this script's told hears \"eased\", with a table of the entity as of and the field.",
        example: "let glow = make();\n\nglow.lamp = #{ lumens: 900.0 };\nglow.ease(\"lamp.lumens\", 0.0, 2.0);",
        does: ease,
    },
    Verb {
        name: "ease",
        takes: &[ENTITY, NAMED, TO, SECONDS, CURVE],
        gives: Gives::Nothing,
        refuses: REFUSED,
        says: "The same by a curve: linear, in, out or in-out.",
        example: "me.ease(\"place.at\", vec(0, 3, 0), 1.5, \"out\");",
        does: ease,
    },
    Verb {
        name: "stop_easing",
        takes: &[ENTITY, NAMED],
        gives: Gives::Flag,
        refuses: &[Refuses::Gone, Refuses::NoSuchPart, Refuses::Part],
        says: "Stops what eases that field and leaves it where it is, and says whether anything did. Nothing hears that it is over.",
        example: "me.stop_easing(\"place.at\");",
        does: stop_easing,
    },
];

#[derive(Clone, Debug, PartialEq)]
pub struct Eases {
    pub of: Entity,
    part: &'static str,
    field: &'static str,
    from: Value,
    to: Value,
    seconds: f64,
    steps: u64,
    curve: Curve,
    pub asked: Option<Entity>,
}

#[derive(Debug, Default, Resource)]
pub struct FieldsEasing {
    going: Vec<Eases>,
    lent: Vec<Entity>,
}

impl Eases {
    fn is_on(&self, of: Entity, part: &str, field: &str) -> bool {
        self.of == of && self.part == part && self.field == field
    }

    fn passed(&self) -> f64 {
        self.steps as f64 * STEP.as_secs_f64()
    }

    fn is_over(&self) -> bool {
        self.passed() + NEAR_ENOUGH_TO_BE_OVER >= self.seconds
    }

    fn stands_at(&self) -> Value {
        if self.is_over() {
            return self.to.clone();
        }

        let share = self.curve.at(self.passed() / self.seconds);

        match (&self.from, &self.to) {
            (Value::Number(from), Value::Number(to)) => Value::Number(from.toward(*to, share)),

            (Value::Three(from), Value::Three(to)) => {
                Value::Three([0, 1, 2].map(|axis| from[axis].toward(to[axis], share)))
            }

            _ => self.to.clone(),
        }
    }

    pub fn written(&self, names: &dyn Fn(Entity) -> Option<Id>) -> Option<Written> {
        let asked = self.asked.and_then(names);

        Some(Written::Array(vec![
            names(self.of)?.as_str().into(),
            format!("{}{BETWEEN_PART_AND_FIELD}{}", self.part, self.field).into(),
            self.from.written()?,
            self.to.written()?,
            self.seconds.into(),
            i64::try_from(self.steps).ok()?.into(),
            self.curve.name().into(),
            asked.map_or_else(String::new, |id| id.to_string()).into(),
        ]))
    }

    pub fn read(written: &Written, known: &Known, registry: &Registry) -> Option<Self> {
        let [of, named, from, to, seconds, steps, curve, asked] = written.as_array()?.as_slice()
        else {
            return None;
        };

        let entity = |id: &Written| known.entity(&Id::new(id.as_str()?)?);
        let (part, field) = field_named(registry, named.as_str()?).ok()?;
        let value = |written: &Written| {
            Value::read(written)
                .filter(|value| can_be_eased(field, value) && field.refuses(value).is_none())
        };

        Some(Self {
            of: entity(of)?,
            part: part.name,
            field: field.name,
            from: value(from)?,
            to: value(to)?,
            seconds: seconds
                .as_float()
                .filter(|seconds| seconds.is_finite() && *seconds > 0.0)?,
            steps: u64::try_from(steps.as_integer()?).ok()?,
            curve: Curve::named(curve.as_str()?)?,
            asked: entity(asked),
        })
    }
}

impl FieldsEasing {
    pub fn all(&self) -> &[Eases] {
        &self.going
    }

    pub fn goes_on_with(&mut self, eases: impl IntoIterator<Item = Eases>) {
        for one in eases {
            self.stops(one.of, one.part, one.field);

            if self.going.len() < MOST_EASING {
                self.going.push(one);
            }
        }
    }

    fn stops(&mut self, of: Entity, part: &str, field: &str) -> bool {
        let before = self.going.len();

        self.going.retain(|one| !one.is_on(of, part, field));

        self.going.len() < before
    }
}

fn field_named(registry: &Registry, named: &str) -> Result<(Registered, &'static Field), Refusal> {
    let unknown = || Refusal::NoSuchPart {
        name: named.to_owned(),
    };

    let (part, field) = named
        .split_once(BETWEEN_PART_AND_FIELD)
        .ok_or_else(unknown)?;
    let part = registry.part(part).copied().ok_or_else(unknown)?;
    let fields: &'static [Field] = part.fields;

    let field = fields
        .iter()
        .find(|known| known.name == field)
        .ok_or_else(|| Refusal::Part {
            part: part.name,
            source: Wrong::NoSuchField {
                field: field.to_owned(),
            },
        })?;

    Ok((part, field))
}

fn can_be_eased(field: &Field, value: &Value) -> bool {
    matches!(
        (field.kind, value),
        (Kind::Number { .. }, Value::Number(_))
            | (
                Kind::Place | Kind::Turn | Kind::Size | Kind::Colour | Kind::Channels { .. },
                Value::Three(_)
            )
    )
}

fn is_joined(world: &World) -> bool {
    world.get_resource::<Net>().is_some_and(Net::is_joined)
}

fn writes(world: &mut World, part: &Registered, (of, field): (Entity, &str), to: &Value) {
    let Ok(mut there) = world.get_entity_mut(of) else {
        return;
    };

    if part.get(there.as_readonly(), field).as_ref() == Some(to) {
        return;
    }

    if let Some(Err(_)) = part.set(&mut there, field, to)
        && let Value::Number(number) = to
    {
        part.set(&mut there, field, &Value::Number(number.round()));
    }
}

fn eased_is_told(world: &mut World, eases: &Eases) {
    let Some(asked) = eases.asked else {
        return;
    };

    let with_it = BTreeMap::from([
        (OF.to_owned(), Said::Entity(eases.of)),
        (
            FIELD.to_owned(),
            Said::Text(format!(
                "{}{BETWEEN_PART_AND_FIELD}{}",
                eases.part, eases.field
            )),
        ),
    ]);

    world.resource_mut::<Told>().0.push(Telling {
        to: asked,
        what: EASED.to_owned(),
        with_it: Said::Table(with_it),
    });
}

fn ease(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let of = call.entity(0)?;
    let (part, field) = field_named(world.resource::<Registry>(), call.text(1)?)?;
    let there = world.get_entity(of).map_err(|_| Refusal::Gone)?;

    if !part.is_in(there) {
        return Err(Refusal::Without { part: part.name });
    }

    let of_another_kind = || Refusal::Part {
        part: part.name,
        source: Wrong::Field {
            field: field.name,
            refused: Refused::OfAnotherKind,
        },
    };
    let from = part
        .get(there, field.name)
        .filter(|held| can_be_eased(field, held))
        .ok_or_else(of_another_kind)?;
    let to = call
        .said(2)
        .value()
        .filter(|to| can_be_eased(field, to))
        .ok_or_else(of_another_kind)?;

    if let Some(refused) = field.refuses(&to) {
        return Err(Refusal::Part {
            part: part.name,
            source: Wrong::Field {
                field: field.name,
                refused,
            },
        });
    }

    let seconds = call.number(3)?.max(0.0);
    let name = if call.count() > 4 {
        call.text(4)?
    } else {
        EASED_IN_AND_OUT
    };
    let curve = Curve::named(name).ok_or_else(|| Refusal::NoSuchCurve {
        name: name.to_owned(),
    })?;

    let eases = Eases {
        of,
        part: part.name,
        field: field.name,
        from,
        to,
        seconds,
        steps: 0,
        curve,
        asked: Some(call.me),
    };
    let mut easing = world.get_resource_or_init::<FieldsEasing>();

    easing.stops(of, part.name, field.name);

    if eases.is_over() {
        if !is_joined(world) {
            writes(world, &part, (of, field.name), &eases.to);
        }

        eased_is_told(world, &eases);
    } else if easing.going.len() >= MOST_EASING {
        return Err(Refusal::TooMany {
            what: "fields are easing",
            most: MOST_EASING,
        });
    } else {
        easing.going.push(eases);
    }

    Ok(Said::Nothing)
}

fn stop_easing(world: &mut World, call: &Call<'_>) -> Result<Said, Refusal> {
    let of = call.entity(0)?;
    let (part, field) = field_named(world.resource::<Registry>(), call.text(1)?)?;

    world.get_entity(of).map_err(|_| Refusal::Gone)?;

    Ok(Said::Flag(
        world
            .get_resource_or_init::<FieldsEasing>()
            .stops(of, part.name, field.name),
    ))
}

fn what_was_lent_is_taken_back(world: &mut World, easing: &mut FieldsEasing) {
    let going = &easing.going;

    easing.lent.retain(|of| {
        let is_still_eased = going
            .iter()
            .any(|one| one.of == *of && one.part == Place::NAME);

        if !is_still_eased && let Ok(mut there) = world.get_entity_mut(*of) {
            there.remove::<Between>();
        }

        is_still_eased
    });
}

fn is_lent_a_way_between(world: &mut World, easing: &mut FieldsEasing, of: Entity) {
    if world.get::<Between>(of).is_none()
        && let Some(before) = world.get::<Place>(of).cloned()
    {
        world.entity_mut(of).insert(Between { before });
        easing.lent.push(of);
    }
}

pub fn fields_ease(world: &mut World) {
    if !world.contains_resource::<FieldsEasing>() {
        return;
    }

    let is_led_by_the_host = is_joined(world);

    world.resource_scope(|world, mut easing: Mut<'_, FieldsEasing>| {
        what_was_lent_is_taken_back(world, &mut easing);

        for mut one in mem::take(&mut easing.going) {
            let Some(part) = world.resource::<Registry>().part(one.part).copied() else {
                continue;
            };

            if !world
                .get_entity(one.of)
                .is_ok_and(|there| part.is_in(there))
            {
                continue;
            }

            if is_out_of_play(world, one.of) {
                easing.going.push(one);

                continue;
            }

            one.steps = one.steps.saturating_add(1);

            if !is_led_by_the_host {
                if one.part == Place::NAME {
                    is_lent_a_way_between(world, &mut easing, one.of);
                }

                writes(world, &part, (one.of, one.field), &one.stands_at());
            }

            if one.is_over() {
                eased_is_told(world, &one);
            } else {
                easing.going.push(one);
            }
        }
    });
}
