use std::collections::BTreeSet;

use bevy_ecs::{component::Component, entity::Entity};
use glam::{DVec3, Vec3};
use laurus_physics::{Blow, Striker};
use laurus_scene::{Id, Known, Standing};
use toml::{Table, Value};

const SINCE: &str = "since";
const AT: &str = "at";
const IMPULSE: &str = "impulse";
const JOULES: &str = "joules";
const IS_BORNE_ALREADY: &str = "is_borne_already";
pub const STRIKERS: &str = "strikers";
pub const WHO: &str = "who";
const KILOGRAMS: &str = "kilograms";
const VELOCITY: &str = "velocity";

const FARTHEST: f64 = 1e9;
const HARDEST: f64 = 1e9;
const HEAVIEST: f64 = 1e12;
const MOST_STRIKERS: usize = 64;
const STEPS_A_STRIKER_IS_WAITED_FOR: u64 = 30;

#[derive(Clone, Debug, PartialEq)]
pub struct Felt {
    pub blow: Blow,
    pub joules: f64,
    pub is_borne_already: bool,
    pub strikers: Vec<Striker>,
}

#[derive(Clone, Debug, PartialEq, Component)]
pub struct AboutToBreak {
    pub since: u64,
    at: Vec3,
    felt: Felt,
}

impl Felt {
    pub fn hardness(&self) -> f64 {
        self.blow.impulse.length()
    }

    pub fn forgets(&mut self, broke: &BTreeSet<Entity>) {
        for gone in self
            .strikers
            .extract_if(.., |striker| broke.contains(&striker.entity))
        {
            self.joules = (self.joules - gone.joules_lost().max(0.0)).max(0.0);
        }
    }

    pub fn of_nobody(blow: Blow) -> Self {
        Self {
            blow,
            joules: f64::INFINITY,
            is_borne_already: false,
            strikers: Vec::new(),
        }
    }
}

fn three(three: DVec3) -> Value {
    Value::Array(three.to_array().map(Value::Float).to_vec())
}

fn number(value: &Value, most: f64) -> Option<f64> {
    match value {
        Value::Float(number) => Some(*number),
        Value::Integer(number) => Some(*number as f64),
        _ => None,
    }
    .filter(|number| number.abs() <= most)
}

fn is_three(value: &Value, most: f64) -> Option<DVec3> {
    let [x, y, z] = value.as_array()?.as_slice() else {
        return None;
    };

    Some(DVec3::new(
        number(x, most)?,
        number(y, most)?,
        number(z, most)?,
    ))
}

fn striker_written(striker: &Striker, names: &dyn Fn(Entity) -> Option<Id>) -> Option<Value> {
    Some(Value::Table(Table::from_iter([
        (WHO.to_owned(), names(striker.entity)?.as_str().into()),
        (KILOGRAMS.to_owned(), striker.kilograms.into()),
        (VELOCITY.to_owned(), three(striker.velocity)),
        (IMPULSE.to_owned(), three(striker.impulse)),
    ])))
}

fn striker_in(value: &Value, known: &Known) -> Option<Striker> {
    let table = value.as_table()?;

    Some(Striker {
        entity: known.entity(&Id::new(table.get(WHO)?.as_str()?)?)?,
        kilograms: number(table.get(KILOGRAMS)?, HEAVIEST).filter(|kilograms| *kilograms > 0.0)?,
        velocity: is_three(table.get(VELOCITY)?, HARDEST)?,
        impulse: is_three(table.get(IMPULSE)?, HARDEST)?,
    })
}

impl AboutToBreak {
    pub fn since(since: u64, stands: &Standing, felt: Felt) -> Self {
        let at = Standing {
            at: felt.blow.at,
            ..*stands
        };

        Self {
            since,
            at: DVec3::from(stands.place_of(&at).at).as_vec3(),
            felt,
        }
    }

    pub fn felt(&self, stands: &Standing, now: u64) -> Felt {
        let is_waited_for = now.saturating_sub(self.since) <= STEPS_A_STRIKER_IS_WAITED_FOR;

        Felt {
            blow: Blow {
                at: stands.point(self.at),
                ..self.felt.blow
            },
            strikers: if is_waited_for {
                self.felt.strikers.clone()
            } else {
                Vec::new()
            },
            ..self.felt
        }
    }

    pub fn forgets(&mut self, broke: &BTreeSet<Entity>) {
        self.felt.forgets(broke);
    }

    pub fn written(&self, names: &dyn Fn(Entity) -> Option<Id>) -> Value {
        let strikers: Vec<Value> = self
            .felt
            .strikers
            .iter()
            .filter_map(|striker| striker_written(striker, names))
            .collect();
        let joules = self.felt.joules;

        let written = [
            (SINCE, self.since.cast_signed().into()),
            (AT, three(self.at.as_dvec3())),
            (IMPULSE, three(self.felt.blow.impulse)),
            (IS_BORNE_ALREADY, self.felt.is_borne_already.into()),
            (STRIKERS, strikers.into()),
        ];

        Value::Table(
            written
                .into_iter()
                .chain(joules.is_finite().then(|| (JOULES, joules.into())))
                .map(|(key, value)| (key.to_owned(), value))
                .collect(),
        )
    }

    pub fn read(value: &Value, known: &Known) -> Option<Self> {
        let table = value.as_table()?;

        let strikers = table.get(STRIKERS)?.as_array()?;
        let joules = table.get(JOULES).map_or(Some(f64::INFINITY), |joules| {
            number(joules, f64::MAX).filter(|joules| *joules >= 0.0)
        })?;

        if strikers.len() > MOST_STRIKERS {
            return None;
        }

        Some(Self {
            since: u64::try_from(table.get(SINCE)?.as_integer()?).ok()?,
            at: is_three(table.get(AT)?, FARTHEST)?.as_vec3(),
            felt: Felt {
                blow: Blow {
                    at: DVec3::ZERO,
                    impulse: is_three(table.get(IMPULSE)?, HARDEST)?,
                },
                joules,
                is_borne_already: table.get(IS_BORNE_ALREADY)?.as_bool()?,
                strikers: strikers
                    .iter()
                    .filter_map(|striker| striker_in(striker, known))
                    .collect(),
            },
        })
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::entity::Entity;
    use glam::DVec3;
    use laurus_physics::{Blow, Striker};
    use laurus_scene::{Id, Known, Standing};
    use toml::Table;

    use super::{AboutToBreak, Felt, STEPS_A_STRIKER_IS_WAITED_FOR};

    const WAITS: &str = "since = 4
at = [0, 1, 0]
impulse = [0, 0, -900]
is_borne_already = true";

    fn read(text: &str) -> Option<AboutToBreak> {
        let table: Table = text.parse().expect("toml");

        AboutToBreak::read(&table.into(), &Known::default())
    }

    #[test]
    fn who_struck_what_waits_long_is_forgotten_and_the_blow_is_not() {
        let stands = Standing {
            at: DVec3::new(4.0, 0.0, -2.0),
            ..Standing::default()
        };
        let felt = Felt {
            is_borne_already: true,
            strikers: vec![Striker {
                entity: Entity::from_bits(1),
                kilograms: 10.0,
                velocity: DVec3::ZERO,
                impulse: DVec3::Z * 90.0,
            }],
            ..Felt::of_nobody(Blow {
                at: DVec3::new(4.0, 1.0, -2.0),
                impulse: DVec3::Z * 90.0,
            })
        };

        let waits = AboutToBreak::since(7, &stands, felt.clone());
        let late = waits.felt(&stands, 8 + STEPS_A_STRIKER_IS_WAITED_FOR);

        assert_eq!(waits.felt(&stands, 9), felt);
        assert_eq!(late.blow, felt.blow);
        assert!(late.strikers.is_empty());
    }

    #[test]
    fn a_blow_kept_broken_is_not_read_and_one_by_who_is_gone_is() {
        let by_who_is_gone = format!(
            "{WAITS}\nstrikers = [{{ who = \"ball\", kilograms = 1, velocity = [0, 0, 0], impulse = [0, 0, 1] }}]"
        );

        assert!(Id::new("ball").is_some());
        assert_eq!(
            read(&by_who_is_gone),
            read(&format!("{WAITS}\nstrikers = []"))
        );
        assert!(read(&by_who_is_gone).is_some());

        for broken in [
            WAITS.to_owned(),
            format!("{WAITS}\nstrikers = []\njoules = -1.0"),
            format!("{WAITS}\nstrikers = []\njoules = nan"),
            format!("{WAITS}\nstrikers = []").replace("since = 4", "since = -4"),
            format!("{WAITS}\nstrikers = []").replace("-900", "-1e300"),
            format!("{WAITS}\nstrikers = []").replace("[0, 1, 0]", "[0, 1]"),
        ] {
            assert_eq!(read(&broken), None, "{broken}");
        }
    }
}
