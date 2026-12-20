use std::collections::{BTreeMap, btree_map::Entry};

use bevy_ecs::{resource::Resource, world::World};
use laurus_scene::{Step, Wrong};
use toml::{Table, Value};

use crate::error::{Error, Result};

const VERSION: &str = "version";
const HELD: &str = "held";
const DEEPEST: usize = 32;

pub trait Holding: Resource + Clone {
    const NAME: &'static str;
    const STEPS: &'static [Step] = &[];

    fn handed_over(&self) -> Table;
    fn taken_back(held: &Table) -> std::result::Result<Self, Wrong>;
}

type HandsOver = Box<dyn FnOnce() -> Table + Send>;
pub type GivesBack = Box<dyn FnOnce(&mut World) + Send>;

#[derive(Clone, Copy)]
struct Holder {
    name: &'static str,
    steps: &'static [Step],
    copied: fn(&World) -> Option<HandsOver>,
    taken_back: fn(&Table) -> std::result::Result<GivesBack, Wrong>,
}

#[derive(Clone, Default, Resource)]
pub struct Holdings {
    holders: BTreeMap<&'static str, Holder>,
    held_by_nobody: Table,
}

pub struct Copied {
    of: Vec<(Holder, HandsOver)>,
    held_by_nobody: Table,
}

#[derive(Default)]
pub struct TakenBack {
    gives_back: Vec<GivesBack>,
    held_by_nobody: Table,
}

impl Holder {
    fn of<T: Holding>() -> Self {
        Self {
            name: T::NAME,
            steps: T::STEPS,

            copied: |world| {
                let held = world.get_resource::<T>()?.clone();

                Some(Box::new(move || held.handed_over()))
            },

            taken_back: |held| {
                let held = T::taken_back(held)?;

                Ok(Box::new(move |world| world.insert_resource(held)))
            },
        }
    }

    fn version(&self) -> u32 {
        u32::try_from(self.steps.len())
            .unwrap_or(u32::MAX)
            .saturating_add(1)
    }

    fn sound(&self, held: Table) -> Result<Table> {
        is_sound(held.values(), DEEPEST)
            .then_some(held)
            .ok_or(Error::HeldUnsoundly { name: self.name })
    }

    fn written(&self, held: Table) -> Result<Table> {
        Ok(Table::from_iter([
            (VERSION.to_owned(), self.version().into()),
            (HELD.to_owned(), self.sound(held)?.into()),
        ]))
    }

    fn reads(&self, written: Value) -> Result<GivesBack> {
        let not_one = || Error::HeldAsNothingKnown { name: self.name };

        let Value::Table(mut written) = written else {
            return Err(not_one());
        };
        let (Some(version), Some(Value::Table(table))) = (
            written
                .get(VERSION)
                .and_then(Value::as_integer)
                .and_then(|version| u32::try_from(version).ok())
                .filter(|version| *version > 0),
            written.remove(HELD),
        ) else {
            return Err(not_one());
        };

        if version > self.version() {
            return Err(Error::HeldFromTheFuture {
                name: self.name,
                held: version,
                known: self.version(),
            });
        }

        let table = self
            .steps
            .iter()
            .skip(version as usize - 1)
            .fold(self.sound(table)?, |table, step| step(table));

        (self.taken_back)(&table).map_err(|source| Error::NotTakenBack {
            name: self.name,
            source,
        })
    }
}

fn is_sound<'a>(values: impl IntoIterator<Item = &'a Value>, deep: usize) -> bool {
    let Some(deeper) = deep.checked_sub(1) else {
        return false;
    };

    values.into_iter().all(|value| match value {
        Value::Float(number) => number.is_finite(),
        Value::Array(list) => is_sound(list, deeper),
        Value::Table(table) => is_sound(table.values(), deeper),
        Value::String(_) | Value::Integer(_) | Value::Boolean(_) | Value::Datetime(_) => true,
    })
}

impl Holdings {
    pub fn register<T: Holding>(&mut self) -> Result<()> {
        match self.holders.entry(T::NAME) {
            Entry::Occupied(_) => Err(Error::HeldTwice { name: T::NAME }),

            Entry::Vacant(vacant) => {
                vacant.insert(Holder::of::<T>());

                Ok(())
            }
        }
    }

    pub fn copied(&self, world: &World) -> Copied {
        Copied {
            of: self
                .holders
                .values()
                .filter_map(|holder| Some((*holder, (holder.copied)(world)?)))
                .collect(),
            held_by_nobody: self.held_by_nobody.clone(),
        }
    }

    pub fn reads(&self, written: Table) -> Result<TakenBack> {
        let mut taken_back = TakenBack::default();

        for (name, written) in written {
            match self.holders.get(name.as_str()) {
                Some(holder) => taken_back.gives_back.push(holder.reads(written)?),

                None => {
                    tracing::warn!(
                        name,
                        "nobody here knows what a save holds; it is kept as it is"
                    );
                    taken_back.held_by_nobody.insert(name, written);
                }
            }
        }

        Ok(taken_back)
    }
}

impl Copied {
    pub fn written(self) -> Result<Table> {
        let mut written = self.held_by_nobody;

        for (holder, hands_over) in self.of {
            written.insert(holder.name.to_owned(), holder.written(hands_over())?.into());
        }

        Ok(written)
    }
}

impl TakenBack {
    pub fn comes_back_to(self, world: &mut World) {
        for gives_back in self.gives_back {
            gives_back(world);
        }

        world.resource_mut::<Holdings>().held_by_nobody = self.held_by_nobody;
    }
}

#[cfg(test)]
mod tests {
    use bevy_ecs::{resource::Resource, world::World};
    use laurus_scene::{Refused, Step, Wrong};
    use toml::{Table, Value};

    use super::{Holding, Holdings};
    use crate::error::{Error, Result};

    const COINS: &str = "coins";
    const GOLD: &str = "gold";

    #[derive(Clone, Debug, PartialEq, Resource)]
    struct Purse(f64);

    impl Holding for Purse {
        const NAME: &'static str = "purse";
        const STEPS: &'static [Step] = &[|mut table| {
            if let Some(gold) = table.remove(GOLD) {
                table.insert(COINS.to_owned(), gold);
            }

            table
        }];

        fn handed_over(&self) -> Table {
            Table::from_iter([(COINS.to_owned(), self.0.into())])
        }

        fn taken_back(held: &Table) -> std::result::Result<Self, Wrong> {
            held.get(COINS)
                .and_then(Value::as_float)
                .filter(|coins| *coins >= 0.0)
                .map(Self)
                .ok_or(Wrong::Field {
                    field: COINS,
                    refused: Refused::OutOfRange,
                })
        }
    }

    fn with_a_purse(coins: f64) -> World {
        let mut world = World::new();
        let mut holdings = Holdings::default();

        holdings.register::<Purse>().expect("the first purse");
        world.insert_resource(holdings);
        world.insert_resource(Purse(coins));

        world
    }

    fn handed_over(world: &World) -> Result<Table> {
        world.resource::<Holdings>().copied(world).written()
    }

    fn takes_back(world: &mut World, written: &str) -> Result<()> {
        let written = written.parse().expect("a table");
        let taken_back = world.resource::<Holdings>().reads(written)?;

        taken_back.comes_back_to(world);

        Ok(())
    }

    #[test]
    fn what_is_handed_over_is_taken_back_and_what_nobody_knows_is_handed_on() {
        let mut richer = with_a_purse(7.5);
        let mut poorer = with_a_purse(0.0);

        takes_back(&mut richer, "[maps]\nversion = 3\nheld = [1, 2]").expect("maps");
        takes_back(&mut richer, "[maps]\nversion = 4").expect("other maps");

        let written = handed_over(&richer).expect("a table").to_string();

        takes_back(&mut poorer, &written).expect("a purse");

        assert_eq!(*poorer.resource::<Purse>(), Purse(7.5));
        assert_eq!(
            handed_over(&poorer).expect("a table")["maps"]["version"],
            Value::Integer(4)
        );
    }

    #[test]
    fn what_was_held_by_an_older_plugin_goes_through_every_step_since() {
        let mut world = with_a_purse(0.0);

        takes_back(&mut world, "purse = { version = 1, held = { gold = 2.0 } }").expect("a purse");

        assert_eq!(*world.resource::<Purse>(), Purse(2.0));
    }

    #[test]
    fn what_cannot_be_held_is_refused_and_what_is_held_stays() {
        let mut world = with_a_purse(1.0);

        for (written, is_it) in [
            (
                "purse = { version = 2, held = { coins = -1.0 } }",
                (|error| matches!(error, Error::NotTakenBack { .. })) as fn(&Error) -> bool,
            ),
            (
                "purse = { version = 2, held = { coins = 1.0, more = [inf] } }",
                |error| matches!(error, Error::HeldUnsoundly { .. }),
            ),
            ("purse = { version = 3, held = { coins = 1.0 } }", |error| {
                matches!(
                    error,
                    Error::HeldFromTheFuture {
                        held: 3,
                        known: 2,
                        ..
                    }
                )
            }),
            ("purse = { version = 0, held = {} }", |error| {
                matches!(error, Error::HeldAsNothingKnown { .. })
            }),
            ("purse = 4", |error| {
                matches!(error, Error::HeldAsNothingKnown { .. })
            }),
        ] {
            let refused = takes_back(&mut world, written).expect_err(written);

            assert!(is_it(&refused), "{refused:?}");
            assert_eq!(*world.resource::<Purse>(), Purse(1.0));
        }

        assert!(matches!(
            handed_over(&with_a_purse(f64::NAN)),
            Err(Error::HeldUnsoundly { name: "purse" })
        ));
    }
}
