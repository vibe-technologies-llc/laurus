use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use bevy_ecs::{
    entity::Entity,
    query::Without,
    resource::Resource,
    world::{EntityRef, Mut, World},
};
use glam::DVec3;
use laurus_asset::write_whole;
use laurus_input::{Reads, Source};
use laurus_physics::Moving;
use laurus_scene::{Changes, Clock, Id, Known, Registry, Scene, Step, Whole, headed, undated};
use laurus_script::{Dice, Later, Resumes, Said, Telling, Told, scripts_keep};
use toml::{Table, Value};

use crate::{
    course::Kept,
    error::{Error, Result},
    game::{Bound, Seat},
    project::Opened,
    sound::GoesWhenHeard,
    verbs::SCRIPTED,
};

const KIND: &str = "save";
const EXTENSION: &str = "toml";
const STEPS: &[Step] = &[];
const MOST_BYTES_OF_A_SAVE: u64 = 64 << 20;
const MOST_SAVES: usize = 1000;
const DEEPEST_SAID: usize = 32;
const LONGEST_PLAYED: Duration = Duration::from_hours(24 * 365 * 100);
const LONGEST_NAME: usize = 64;
const MADE: &str = "made";
const NAMELESS: &str = "game";

const SCENE: &str = "scene";
const CHANGES: &str = "changes";
const SECONDS: &str = "seconds";
const STEPS_TAKEN: &str = "steps";
const PACE: &str = "pace";
const IS_PAUSED: &str = "is_paused";
const DICE: &str = "dice";
const WATCHES: &str = "watches";
const HOLDS_THE_POINTER: &str = "holds_the_pointer";
const KEPT: &str = "kept";
const KEPT_BEFORE: &str = "kept_before";
const SCRIPTS: &str = "scripts";
const MOVING: &str = "moving";
const LATER: &str = "later";
const ASKS: &str = "asks";

const NOTHING: &str = "nothing";
const VECTOR: &str = "vector";
const ENTITY: &str = "entity";
const TABLE: &str = "table";

#[derive(Clone, Debug, Default, Resource)]
pub struct Saves {
    folder: PathBuf,
}

pub struct Saved {
    pub scene: String,
    pub changes: Changes,
    held: Table,
}

fn plain(name: &str) -> String {
    let plain: String = name
        .chars()
        .take(LONGEST_NAME)
        .map(|letter| {
            if letter.is_alphanumeric() || " -_".contains(letter) {
                letter
            } else {
                '-'
            }
        })
        .collect();

    match plain.trim() {
        "" => NAMELESS.to_owned(),
        plain => plain.to_owned(),
    }
}

impl Saves {
    pub fn of_the_game_of(scene: &Path, project: Option<&Opened>, saves: &Path) -> Self {
        let project = project.map(|opened| opened.project.name.clone());

        let name = project.filter(|name| !name.is_empty()).or_else(|| {
            let folder = std::path::absolute(scene).ok()?;

            Some(folder.parent()?.file_name()?.to_string_lossy().into_owned())
        });

        Self {
            folder: saves.join(plain(name.as_deref().unwrap_or_default())),
        }
    }

    pub fn path(&self, slot: &Id) -> PathBuf {
        self.folder
            .join(slot.as_str().replace('/', "-"))
            .with_extension(EXTENSION)
    }

    pub fn all(&self) -> Vec<(String, Duration)> {
        let Ok(found) = fs::read_dir(&self.folder) else {
            return Vec::new();
        };
        let now = SystemTime::now();

        let mut all: Vec<_> = found
            .flatten()
            .take(MOST_SAVES)
            .filter_map(|entry| {
                let path = entry.path();
                let slot = path.file_stem()?.to_str()?;
                let written = entry.metadata().ok()?.modified().ok()?;

                (path.extension()? == EXTENSION && Id::new(slot).is_some()).then(|| {
                    (
                        slot.to_owned(),
                        now.duration_since(written).unwrap_or_default(),
                    )
                })
            })
            .collect();

        all.sort_by(|(one, one_ago), (other, other_ago)| {
            one_ago.cmp(other_ago).then_with(|| one.cmp(other))
        });
        all
    }

    pub fn forget(&self, slot: &Id) -> bool {
        fs::remove_file(self.path(slot)).is_ok()
    }
}

fn single(key: &str, value: Value) -> Value {
    Value::Table(Table::from_iter([(key.to_owned(), value)]))
}

fn three(three: DVec3) -> Value {
    Value::Array(three.to_array().map(Value::Float).to_vec())
}

fn is_three(value: &Value) -> Option<DVec3> {
    let parts: Vec<f64> = value
        .as_array()?
        .iter()
        .map(Value::as_float)
        .collect::<Option<_>>()?;

    Some(DVec3::from(<[f64; 3]>::try_from(parts).ok()?)).filter(|three| three.is_finite())
}

fn written(said: &Said, world: &World) -> Value {
    match said {
        Said::Nothing => single(NOTHING, true.into()),
        Said::Flag(flag) => (*flag).into(),
        Said::Count(count) => (*count).into(),
        Said::Number(number) => (*number).into(),
        Said::Text(text) => text.as_str().into(),
        Said::Vector(vector) => single(VECTOR, three(*vector)),
        Said::List(list) => Value::Array(list.iter().map(|said| written(said, world)).collect()),

        Said::Entity(entity) => world.get::<Id>(*entity).map_or_else(
            || single(NOTHING, true.into()),
            |id| single(ENTITY, id.as_str().into()),
        ),

        Said::Table(table) => single(TABLE, Value::Table(table_of(table, world))),
    }
}

fn table_of(said: &BTreeMap<String, Said>, world: &World) -> Table {
    said.iter()
        .map(|(name, said)| (name.clone(), written(said, world)))
        .collect()
}

fn said(value: &Value, known: &Known, deep: usize) -> Option<Said> {
    let deeper = deep.checked_sub(1)?;

    Some(match value {
        Value::Boolean(flag) => Said::Flag(*flag),
        Value::Integer(count) => Said::Count(*count),
        Value::Float(number) if number.is_finite() => Said::Number(*number),
        Value::String(text) => Said::Text(text.clone()),

        Value::Array(list) => Said::List(
            list.iter()
                .map(|value| said(value, known, deeper))
                .collect::<Option<_>>()?,
        ),

        Value::Table(table) => match table.iter().next()? {
            (key, Value::Table(held)) if key == TABLE => Said::Table(said_in(held, known, deeper)),
            (key, held) if key == VECTOR => Said::Vector(is_three(held)?),

            (key, Value::String(id)) if key == ENTITY => known
                .entity(&Id::new(id)?)
                .map_or(Said::Nothing, Said::Entity),

            _ => Said::Nothing,
        },

        Value::Float(_) | Value::Datetime(_) => return None,
    })
}

fn said_in(table: &Table, known: &Known, deep: usize) -> BTreeMap<String, Said> {
    table
        .iter()
        .filter_map(|(name, value)| Some((name.clone(), said(value, known, deep)?)))
        .collect()
}

fn names_what_has_none(world: &mut World) {
    let mut nameless = world
        .query_filtered::<EntityRef<'_>, (Without<Id>, Without<Whole>, Without<GoesWhenHeard>)>();
    let registry = world.resource::<Registry>();

    let mut found: Vec<Entity> = nameless
        .iter(world)
        .filter(|entity| registry.parts().any(|part| part.is_in(*entity)))
        .map(|entity| entity.id())
        .collect();
    let mut number = 0_u64;

    found.sort_unstable();

    for entity in found {
        let id = loop {
            number += 1;

            let id = Id::new(&format!("{MADE}-{number}"));

            if id
                .as_ref()
                .is_none_or(|id| world.resource::<Known>().entity(id).is_none())
            {
                break id;
            }
        };

        if let Some(id) = id {
            world.entity_mut(entity).insert(id);
        }
    }
}

fn changed_since(began: &Scene, world: &mut World) -> Result<Table> {
    world
        .resource_scope(|world, registry: Mut<'_, Registry>| {
            let mut as_it_began = World::new();

            began.spawned(&mut as_it_began, &registry)?;

            let before = Scene::of(&mut as_it_began, &registry);
            let now = Scene::of(world, &registry);

            Ok(Changes::between(&before, &now).written(&registry))
        })
        .map_err(|source| Error::Spawning { source })
}

fn moving_in(world: &mut World) -> Table {
    let mut moving = world.query::<(&Id, &Moving)>();

    moving
        .iter(world)
        .filter(|(_, moving)| **moving != Moving::default())
        .map(|(id, moving)| {
            (
                id.to_string(),
                Value::Array(vec![
                    three(moving.velocity.as_dvec3()),
                    three(moving.spin.as_dvec3()),
                ]),
            )
        })
        .collect()
}

fn awaited_in(world: &World) -> Vec<Value> {
    let now = world.resource::<Clock>().since_the_start.as_secs_f64();
    let told = world.resource::<Told>().0.iter().map(|told| (now, told));
    let later = world
        .resource::<Later>()
        .0
        .iter()
        .map(|(when, telling)| (*when, telling));

    told.chain(later)
        .filter_map(|(when, telling)| {
            Some(Value::Array(vec![
                when.into(),
                world.get::<Id>(telling.to)?.as_str().into(),
                telling.what.as_str().into(),
                written(&telling.with_it, world),
            ]))
        })
        .collect()
}

fn asked_in(world: &World) -> Table {
    let Some(scripted) = world.resource::<Bound>().0.context(SCRIPTED) else {
        return Table::new();
    };

    scripted
        .actions()
        .filter_map(|action| {
            let Reads::Button(sources) = scripted.reads(action)? else {
                return None;
            };
            let sources = sources
                .iter()
                .map(|source| source.to_string().into())
                .collect();

            Some((action.to_owned(), Value::Array(sources)))
        })
        .collect()
}

pub fn taken(world: &mut World, scene: &str, began: &Scene, kept_before: &Kept) -> Result<String> {
    names_what_has_none(world);

    let changes = changed_since(began, world)?;
    let moving = moving_in(world);
    let scripts: Table = scripts_keep(world)
        .into_iter()
        .filter_map(|(of, keeps)| {
            Some((
                world.get::<Id>(of)?.to_string(),
                Value::Table(table_of(&keeps, world)),
            ))
        })
        .collect();

    let clock = world.resource::<Clock>();
    let seat = world.resource::<Seat>();

    let mut table = Table::from_iter([
        (SCENE.to_owned(), Value::from(scene)),
        (
            SECONDS.to_owned(),
            clock.since_the_start.as_secs_f64().into(),
        ),
        (STEPS_TAKEN.to_owned(), clock.steps.cast_signed().into()),
        (PACE.to_owned(), f64::from(clock.pace).into()),
        (IS_PAUSED.to_owned(), clock.is_paused.into()),
        (
            DICE.to_owned(),
            world.resource::<Dice>().0.cast_signed().into(),
        ),
        (HOLDS_THE_POINTER.to_owned(), seat.holds_the_pointer.into()),
        (
            KEPT.to_owned(),
            Value::Table(table_of(&world.resource::<Kept>().0, world)),
        ),
        (
            KEPT_BEFORE.to_owned(),
            Value::Table(table_of(&kept_before.0, world)),
        ),
        (ASKS.to_owned(), Value::Table(asked_in(world))),
        (LATER.to_owned(), Value::Array(awaited_in(world))),
        (MOVING.to_owned(), Value::Table(moving)),
        (SCRIPTS.to_owned(), Value::Table(scripts)),
        (CHANGES.to_owned(), Value::Table(changes)),
    ]);

    if let Some(watches) = seat.watches.and_then(|eyes| world.get::<Id>(eyes)) {
        table.insert(WATCHES.to_owned(), watches.as_str().into());
    }

    Ok(format!("{}\n{table}", headed(KIND, STEPS)))
}

pub fn kept_at(path: &Path, text: &str) -> Result<()> {
    write_whole(path, &[text.as_bytes()]).map_err(|source| Error::Asset { source })
}

impl Saved {
    pub fn read(path: &Path, registry: &Registry) -> Result<Self> {
        let reading = |source| Error::ReadingASave {
            path: path.to_owned(),
            source,
        };
        let bytes = fs::metadata(path).map_err(reading)?.len();

        if bytes > MOST_BYTES_OF_A_SAVE {
            return Err(reading(io::ErrorKind::FileTooLarge.into()));
        }

        Self::understood(&fs::read_to_string(path).map_err(reading)?, registry).map_err(|source| {
            Error::Save {
                path: path.to_owned(),
                source,
            }
        })
    }

    fn understood(text: &str, registry: &Registry) -> laurus_scene::Result<Self> {
        let mut held = undated(text, KIND, STEPS)?;

        let (Some(Value::String(scene)), Some(Value::Table(changes))) =
            (held.remove(SCENE), held.remove(CHANGES))
        else {
            return Err(laurus_scene::Error::NotOfItsKind { kind: KIND });
        };

        Ok(Self {
            scene,
            changes: Changes::read(changes, registry)?,
            held,
        })
    }

    fn number(&self, key: &str) -> Option<f64> {
        self.held
            .get(key)?
            .as_float()
            .filter(|number| number.is_finite())
    }

    fn flag(&self, key: &str) -> bool {
        self.held
            .get(key)
            .and_then(Value::as_bool)
            .unwrap_or_default()
    }

    fn table(&self, key: &str) -> impl Iterator<Item = (&String, &Value)> {
        self.held
            .get(key)
            .and_then(Value::as_table)
            .into_iter()
            .flatten()
    }

    fn kept(&self, key: &str, known: &Known) -> Kept {
        Kept(
            self.held
                .get(key)
                .and_then(Value::as_table)
                .map(|table| said_in(table, known, DEEPEST_SAID))
                .unwrap_or_default(),
        )
    }

    pub fn kept_before(&self) -> Kept {
        self.kept(KEPT_BEFORE, &Known::default())
    }

    pub fn comes_back_to(&self, world: &mut World) {
        let known = world.resource::<Known>();
        let entity = |id: &str| known.entity(&Id::new(id)?);

        let kept = self.kept(KEPT, known);
        let watches = self
            .held
            .get(WATCHES)
            .and_then(Value::as_str)
            .and_then(entity);
        let moving: Vec<(Entity, Moving)> = self
            .table(MOVING)
            .filter_map(|(id, value)| {
                let [velocity, spin] = value.as_array()?.as_slice() else {
                    return None;
                };
                let three = |value| is_three(value).map(|three: DVec3| three.as_vec3());

                Some((
                    entity(id)?,
                    Moving {
                        velocity: three(velocity).filter(|three| three.is_finite())?,
                        spin: three(spin).filter(|three| three.is_finite())?,
                    },
                ))
            })
            .collect();
        let resumes: Vec<(Entity, Resumes)> = self
            .table(SCRIPTS)
            .filter_map(|(id, value)| {
                let keeps = said_in(value.as_table()?, known, DEEPEST_SAID);

                Some((entity(id)?, Resumes(keeps)))
            })
            .collect();
        let later: Vec<(f64, Telling)> = self
            .held
            .get(LATER)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|value| {
                let [when, to, what, with_it] = value.as_array()?.as_slice() else {
                    return None;
                };

                Some((
                    when.as_float().filter(|when| when.is_finite())?,
                    Telling {
                        to: entity(to.as_str()?)?,
                        what: what.as_str()?.to_owned(),
                        with_it: said(with_it, known, DEEPEST_SAID)?,
                    },
                ))
            })
            .collect();

        for (entity, moving) in moving {
            world.entity_mut(entity).insert(moving);
        }

        for (entity, resumes) in resumes {
            world.entity_mut(entity).insert(resumes);
        }

        world.insert_resource(kept);
        world.insert_resource(Later(later));
        world.insert_resource(Seat {
            watches,
            holds_the_pointer: watches.is_some() && self.flag(HOLDS_THE_POINTER),
        });
        self.sets_the_clock(world);
        self.asks_again(world);
    }

    fn sets_the_clock(&self, world: &mut World) {
        let whole = |key| self.held.get(key).and_then(Value::as_integer);
        let steps = whole(STEPS_TAKEN).and_then(|steps| u64::try_from(steps).ok());

        let mut clock = world.resource_mut::<Clock>();

        clock.since_the_start = self
            .number(SECONDS)
            .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
            .filter(|played| *played <= LONGEST_PLAYED)
            .unwrap_or_default();
        clock.steps = steps.unwrap_or_default();
        clock.pace = self.number(PACE).unwrap_or(1.0) as f32;
        clock.is_paused = self.flag(IS_PAUSED);

        if let Some(dice) = whole(DICE) {
            world.insert_resource(Dice(dice.cast_unsigned()));
        }
    }

    fn asks_again(&self, world: &mut World) {
        let controls = &mut world.resource_mut::<Bound>().0;

        for (action, keys) in self.table(ASKS) {
            if controls
                .context(SCRIPTED)
                .is_some_and(|scripted| scripted.reads(action).is_some())
            {
                continue;
            }

            let sources: Vec<Source> = keys
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(Value::as_str)
                .filter_map(Source::named)
                .collect();

            controls.also_asks(SCRIPTED, action.clone(), Reads::Button(sources));
        }
    }
}
