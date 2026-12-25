use bevy_ecs::entity::Entity;
use glam::DVec3;
use laurus_physics::{Doing, Grip, Held, Midstride, OffARope, OnARope};
use laurus_scene::Id;
use toml::{Table, Value};

use super::{is_three, three};
use crate::verbs::in_words;

const DOES: &str = "does";
const GOES: &str = "goes";
const WANTED: &str = "wanted";
const HOLDS: &str = "holds";
const LET_GO_OF: &str = "let_go_of";
const DROPS: &str = "drops";
const ON_A_ROPE: &str = "on_a_rope";
const OFF_A_ROPE: &str = "off_a_rope";
const ROPE: &str = "rope";
const METRES: &str = "metres";
const CLIMBS: &str = "climbs";
const HAS_TURNED_AWAY: &str = "has_turned_away";
const HELD: &str = "held";
const ABOVE_THE_FEET: &str = "above_the_feet";
const INTO: &str = "into";
const FACING: &str = "facing";

const A_CLIMBED_SOLID: &str = "climbed";
const A_LADDER_IN_FRONT: &str = "in-front";
const AN_EDGE: &str = "edge";
const A_LEDGE: &str = "ledge";

const EVERY_DOING: [Doing; 8] = [
    Doing::OnFoot,
    Doing::InTheAir,
    Doing::Climbing,
    Doing::Swimming,
    Doing::Sliding,
    Doing::Vaulting,
    Doing::Hanging,
    Doing::RunningOnAWall,
];
const FASTEST_IN_METRES_A_SECOND: f64 = 1000.0;
const HIGHEST_LEDGE_IN_METRES: f64 = 100.0;
const LONGEST_ROPE_IN_METRES: f64 = 1e6;

fn pace_in(table: &Table, key: &str) -> Option<DVec3> {
    table
        .get(key)
        .and_then(is_three)
        .filter(|pace| pace.length() <= FASTEST_IN_METRES_A_SECOND)
}

fn grip_written(grip: &Grip) -> Table {
    let held = match grip.held {
        Held::AClimbedSolid => A_CLIMBED_SOLID,
        Held::ALadderInFront => A_LADDER_IN_FRONT,
        Held::AnEdge => AN_EDGE,
        Held::ALedge { .. } => A_LEDGE,
    };
    let mut table = Table::from_iter([
        (HELD.to_owned(), held.into()),
        (INTO.to_owned(), three(grip.into)),
        (FACING.to_owned(), three(grip.facing)),
    ]);

    if let Held::ALedge { above_the_feet } = grip.held {
        table.insert(ABOVE_THE_FEET.to_owned(), above_the_feet.into());
    }

    table
}

fn grip_read(value: &Value) -> Option<Grip> {
    let table = value.as_table()?;
    let held = match table.get(HELD)?.as_str()? {
        A_CLIMBED_SOLID => Held::AClimbedSolid,
        A_LADDER_IN_FRONT => Held::ALadderInFront,
        AN_EDGE => Held::AnEdge,
        A_LEDGE => Held::ALedge {
            above_the_feet: table
                .get(ABOVE_THE_FEET)?
                .as_float()
                .filter(|above| (0.0..=HIGHEST_LEDGE_IN_METRES).contains(above))?,
        },
        _ => return None,
    };

    Some(Grip {
        held,
        into: is_three(table.get(INTO)?)?,
        facing: is_three(table.get(FACING)?)?,
    })
}

fn way_read(table: &Table) -> Option<DVec3> {
    is_three(table.get(INTO)?)?.with_y(0.0).try_normalize()
}

fn rope_written(on: &OnARope, names: impl Fn(Entity) -> Option<Id>) -> Option<Value> {
    let table = Table::from_iter([
        (ROPE.to_owned(), names(on.rope)?.as_str().into()),
        (METRES.to_owned(), on.metres.into()),
        (CLIMBS.to_owned(), on.climbs.into()),
        (INTO.to_owned(), three(on.into)),
    ]);

    Some(table.into())
}

fn rope_read(value: &Value, known: impl Fn(&str) -> Option<Entity>) -> Option<OnARope> {
    let table = value.as_table()?;
    let number = |key: &str| table.get(key)?.as_float();

    Some(OnARope {
        rope: known(table.get(ROPE)?.as_str()?)?,
        metres: number(METRES).filter(|metres| (0.0..=LONGEST_ROPE_IN_METRES).contains(metres))?,
        climbs: number(CLIMBS).filter(|climbs| climbs.abs() <= FASTEST_IN_METRES_A_SECOND)?,
        into: way_read(table)?,
    })
}

fn left_rope_written(off: &OffARope, names: impl Fn(Entity) -> Option<Id>) -> Option<Value> {
    let table = Table::from_iter([
        (ROPE.to_owned(), names(off.rope)?.as_str().into()),
        (INTO.to_owned(), three(off.into)),
        (HAS_TURNED_AWAY.to_owned(), off.has_turned_away.into()),
    ]);

    Some(table.into())
}

fn left_rope_read(value: &Value, known: impl Fn(&str) -> Option<Entity>) -> Option<OffARope> {
    let table = value.as_table()?;

    Some(OffARope {
        rope: known(table.get(ROPE)?.as_str()?)?,
        into: way_read(table)?,
        has_turned_away: table.get(HAS_TURNED_AWAY)?.as_bool()?,
    })
}

pub fn written(midstride: &Midstride, names: impl Fn(Entity) -> Option<Id>) -> Value {
    let holds = midstride
        .holds
        .as_ref()
        .map(|grip| (HOLDS, grip_written(grip).into()));
    let let_go_of = midstride.let_go_of.map(|into| (LET_GO_OF, three(into)));

    let drops = midstride.drops.then_some((DROPS, true.into()));
    let on_a_rope = midstride
        .rope
        .and_then(|on| Some((ON_A_ROPE, rope_written(&on, &names)?)));
    let off_a_rope = midstride
        .off_a_rope
        .and_then(|off| Some((OFF_A_ROPE, left_rope_written(&off, &names)?)));

    let table: Table = [
        (DOES, in_words(midstride.does).into()),
        (GOES, three(midstride.goes)),
        (WANTED, three(midstride.wanted.as_dvec3())),
    ]
    .into_iter()
    .chain(holds)
    .chain(let_go_of)
    .chain(drops)
    .chain(on_a_rope)
    .chain(off_a_rope)
    .map(|(key, value)| (key.to_owned(), value))
    .collect();

    table.into()
}

pub fn read(value: &Value, known: impl Fn(&str) -> Option<Entity>) -> Option<Midstride> {
    let table = value.as_table()?;
    let does = table.get(DOES)?.as_str()?;

    Some(Midstride {
        does: EVERY_DOING
            .into_iter()
            .find(|doing| in_words(*doing) == does)?,
        goes: pace_in(table, GOES)?,
        wanted: pace_in(table, WANTED)?.as_vec3(),
        holds: table.get(HOLDS).and_then(grip_read),
        rope: table
            .get(ON_A_ROPE)
            .and_then(|value| rope_read(value, &known)),
        off_a_rope: table
            .get(OFF_A_ROPE)
            .and_then(|value| left_rope_read(value, &known)),
        let_go_of: table.get(LET_GO_OF).and_then(is_three),
        drops: table
            .get(DROPS)
            .and_then(Value::as_bool)
            .unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use glam::Vec3;

    use super::*;

    fn hanging() -> Midstride {
        Midstride {
            does: Doing::Hanging,
            goes: DVec3::new(0.25, -1.5, 0.0),
            wanted: Vec3::new(1.5, 0.0, -0.5),
            holds: Some(Grip {
                held: Held::ALedge {
                    above_the_feet: 1.75,
                },
                into: DVec3::X,
                facing: DVec3::NEG_X,
            }),
            rope: Some(OnARope {
                rope: Entity::from_raw_u32(7).expect("an entity"),
                metres: 3.25,
                climbs: -0.5,
                into: DVec3::X,
            }),
            off_a_rope: Some(OffARope {
                rope: Entity::from_raw_u32(9).expect("an entity"),
                into: DVec3::Z,
                has_turned_away: true,
            }),
            let_go_of: Some(DVec3::Z),
            drops: true,
        }
    }

    fn names(entity: Entity) -> Option<Id> {
        Id::new(&format!("rope-{}", entity.index_u32()))
    }

    fn known(id: &str) -> Option<Entity> {
        Entity::from_raw_u32(id.strip_prefix("rope-")?.parse().ok()?)
    }

    fn broken(key: &str, value: Value) -> Value {
        let mut table = written(&hanging(), names);

        table
            .as_table_mut()
            .expect("a table")
            .insert(key.to_owned(), value);
        table
    }

    #[test]
    fn how_a_walker_goes_is_read_as_it_was_written_whatever_it_does_and_holds() {
        for does in EVERY_DOING {
            for held in [
                Held::AClimbedSolid,
                Held::ALadderInFront,
                Held::AnEdge,
                Held::ALedge {
                    above_the_feet: 1.75,
                },
            ] {
                let grip = Grip {
                    held,
                    ..hanging().holds.expect("a grip")
                };
                let midstride = Midstride {
                    does,
                    holds: Some(grip),
                    ..hanging()
                };

                assert_eq!(read(&written(&midstride, names), known), Some(midstride));
            }
        }
    }

    #[test]
    fn a_pace_that_is_no_number_or_past_all_bounds_is_not_taken() {
        let three = |x: f64| Value::Array(vec![x.into(), 0.0.into(), 0.0.into()]);

        for (key, value) in [
            (GOES, three(f64::NAN)),
            (GOES, three(1e300)),
            (GOES, "fast".into()),
            (WANTED, three(f64::INFINITY)),
            (WANTED, three(-1e9)),
            (DOES, "flying".into()),
        ] {
            let broken = broken(key, value);

            assert_eq!(read(&broken, known), None, "{broken}");
        }
    }

    #[test]
    fn a_hold_that_makes_no_sense_is_let_go_of_and_the_rest_is_kept() {
        let good = grip_written(&hanging().holds.expect("a grip"));

        for (key, value) in [
            (HELD, Value::from("rope")),
            (ABOVE_THE_FEET, f64::NAN.into()),
            (ABOVE_THE_FEET, (-2.0).into()),
            (INTO, "wall".into()),
        ] {
            let mut grip = good.clone();

            grip.insert(key.to_owned(), value);

            let read = read(&broken(HOLDS, grip.into()), known).expect("the rest");

            assert_eq!(read.holds, None);
            assert_eq!(read.goes, hanging().goes);
        }
    }

    #[test]
    fn a_rope_that_makes_no_sense_or_is_not_there_is_let_go_of_and_an_older_save_holds_none() {
        let on = hanging().rope.expect("a rope");
        let good = rope_written(&on, names).expect("it has a name");

        for (key, value) in [
            (ROPE, Value::from("elsewhere")),
            (METRES, f64::NAN.into()),
            (METRES, (-1.0).into()),
            (CLIMBS, 1e9.into()),
            (INTO, three(DVec3::Y)),
        ] {
            let mut rope = good.as_table().expect("a table").clone();

            rope.insert(key.to_owned(), value);

            let read = read(&broken(ON_A_ROPE, rope.into()), known).expect("the rest");

            assert_eq!(read.rope, None, "{key}");
            assert_eq!(read.off_a_rope, hanging().off_a_rope);
        }

        let mut older = written(&hanging(), names);

        let table = older.as_table_mut().expect("a table");

        table.remove(ON_A_ROPE);
        table.remove(OFF_A_ROPE);

        let read = read(&older, known).expect("an older save");

        assert_eq!((read.rope, read.off_a_rope), (None, None));
        assert_eq!(read.holds, hanging().holds);
    }
}
