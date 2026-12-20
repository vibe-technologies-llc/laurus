use std::{
    collections::{BTreeMap, HashSet},
    fs, io,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use bevy_ecs::{
    entity::Entity,
    query::{With, Without},
    resource::Resource,
    world::{EntityRef, Mut, World},
};
use glam::DVec3;
use laurus_asset::write_whole;
use laurus_input::{Reads, is_a_word};
use laurus_physics::Moving;
use laurus_scene::{Changes, Clock, Id, Known, Registry, Scene, Step, Whole, headed, undated};
use laurus_script::{Dice, Later, Resumes, Said, Telling, Told, scripts_keep};
use toml::{Table, Value};

use crate::{
    course::Kept,
    error::{Error, Result},
    game::{Bound, Seat},
    holdings::{Holdings, TakenBack},
    project::Opened,
    regions::{Regions, from_where_one_looks},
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
const REGIONS: &str = "regions";
const LOOKS_FROM: &str = "looks_from";
const HOLDS: &str = "holds";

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
    pub regions: BTreeMap<Id, Table>,
    held: Table,
    holds: TakenBack,
}

pub fn plain(name: &str) -> String {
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
        !self.folder.as_os_str().is_empty() && fs::remove_file(self.path(slot)).is_ok()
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

pub fn speaks_of(section: &Table, id: &Id) -> bool {
    section
        .get(CHANGES)
        .and_then(Value::as_table)
        .is_some_and(|changes| Changes::speak_of(changes, id))
}

pub fn names_what_has_none(world: &mut World, regions: &Regions) {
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

            let is_free = |id: &Id| {
                world.resource::<Known>().entity(id).is_none() && !regions.keep_one_called(id)
            };

            if id.as_ref().is_none_or(is_free) {
                break id;
            }
        };

        if let Some(id) = id {
            world.entity_mut(entity).insert(id);
        }
    }
}

fn moving_in(world: &World, among: &[Entity]) -> Table {
    among
        .iter()
        .filter_map(|entity| Some((world.get::<Id>(*entity)?, world.get::<Moving>(*entity)?)))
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

fn awaited_in(world: &World, among: &HashSet<Entity>) -> Vec<Value> {
    let now = world.resource::<Clock>().since_the_start.as_secs_f64();
    let told = world.resource::<Told>().0.iter().map(|told| (now, told));
    let later = world
        .resource::<Later>()
        .0
        .iter()
        .map(|(when, telling)| (*when, telling));

    told.chain(later)
        .filter(|(_, telling)| among.contains(&telling.to))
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

pub fn section_of(world: &mut World, began: &Scene, among: &[Entity]) -> Table {
    let changes = world.resource_scope(|world, registry: Mut<'_, Registry>| {
        let now = Scene::of_those(world, &registry, among.iter().copied());

        Changes::between(began, &now).written(&registry)
    });

    let entities: HashSet<Entity> = among.iter().copied().collect();
    let scripts: Table = scripts_keep(world)
        .into_iter()
        .filter(|(of, _)| entities.contains(of))
        .filter_map(|(of, keeps)| {
            Some((
                world.get::<Id>(of)?.to_string(),
                Value::Table(table_of(&keeps, world)),
            ))
        })
        .collect();

    Table::from_iter([
        (LATER.to_owned(), awaited_in(world, &entities).into()),
        (MOVING.to_owned(), moving_in(world, among).into()),
        (SCRIPTS.to_owned(), scripts.into()),
        (CHANGES.to_owned(), changes.into()),
    ])
}

pub fn changes_in(section: &Table, registry: &Registry) -> laurus_scene::Result<Changes> {
    match section.get(CHANGES) {
        Some(Value::Table(changes)) => Changes::read(changes.clone(), registry),
        _ => Err(laurus_scene::Error::NotOfItsKind { kind: KIND }),
    }
}

pub fn comes_back_in(world: &mut World, section: &Table) {
    let known = world.resource::<Known>();
    let entity = |id: &str| known.entity(&Id::new(id)?);
    let table = |key: &str| {
        section
            .get(key)
            .and_then(Value::as_table)
            .into_iter()
            .flatten()
    };

    let moving: Vec<(Entity, Moving)> = table(MOVING)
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
    let resumes: Vec<(Entity, Resumes)> = table(SCRIPTS)
        .filter_map(|(id, value)| {
            let keeps = said_in(value.as_table()?, known, DEEPEST_SAID);

            Some((entity(id)?, Resumes(keeps)))
        })
        .collect();
    let later: Vec<(f64, Telling)> = section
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

    world.resource_mut::<Later>().0.extend(later);
}

fn asked_in(world: &World) -> Table {
    let Some(scripted) = world.resource::<Bound>().0.context(SCRIPTED) else {
        return Table::new();
    };

    scripted
        .actions()
        .filter_map(|action| Some((action.to_owned(), scripted.reads(action)?.as_said())))
        .collect()
}

pub fn taken(
    world: &mut World,
    regions: &mut Regions,
    scene: &str,
    began: &Scene,
    kept_before: &Kept,
) -> Result<String> {
    regions.settle(world);
    names_what_has_none(world, regions);

    let (sections, inside) = regions.sections(world);
    let mut entities = world.query_filtered::<Entity, With<Id>>();

    let outside: Vec<Entity> = entities
        .iter(world)
        .filter(|entity| !inside.contains(entity))
        .collect();

    let began = began.clone().plainly(world.resource::<Registry>());
    let holds = world.resource::<Holdings>().copied(world).written()?;
    let mut table = section_of(world, &began, &outside);
    let clock = world.resource::<Clock>();
    let seat = world.resource::<Seat>();

    table.extend([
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
            table_of(&world.resource::<Kept>().0, world).into(),
        ),
        (
            KEPT_BEFORE.to_owned(),
            table_of(&kept_before.0, world).into(),
        ),
        (ASKS.to_owned(), asked_in(world).into()),
        (HOLDS.to_owned(), holds.into()),
        (
            REGIONS.to_owned(),
            sections
                .into_iter()
                .map(|(id, section)| (id.to_string(), section.into()))
                .collect::<Table>()
                .into(),
        ),
    ]);

    if let Some(watches) = seat.watches.and_then(|eyes| world.get::<Id>(eyes)) {
        table.insert(WATCHES.to_owned(), watches.as_str().into());
    }

    if let Some(from) = from_where_one_looks(world) {
        table.insert(LOOKS_FROM.to_owned(), three(from));
    }

    Ok(format!("{}\n{table}", headed(KIND, STEPS)))
}

pub fn kept_at(path: &Path, text: &str) -> Result<()> {
    write_whole(path, &[text.as_bytes()]).map_err(|source| Error::Asset { source })
}

impl Saved {
    pub fn read(path: &Path, registry: &Registry, holdings: &Holdings) -> Result<Self> {
        let reading = |source| Error::ReadingASave {
            path: path.to_owned(),
            source,
        };
        let bytes = fs::metadata(path).map_err(reading)?.len();

        if bytes > MOST_BYTES_OF_A_SAVE {
            return Err(reading(io::ErrorKind::FileTooLarge.into()));
        }

        let not_one = |source| Error::Save {
            path: path.to_owned(),
            source,
        };

        let text = fs::read_to_string(path).map_err(reading)?;
        let mut saved = Self::understood(&text, registry).map_err(not_one)?;

        saved.holds = match saved.held.remove(HOLDS) {
            None => TakenBack::default(),
            Some(Value::Table(holds)) => holdings.reads(holds)?,
            Some(_) => return Err(not_one(laurus_scene::Error::NotOfItsKind { kind: KIND })),
        };

        Ok(saved)
    }

    fn understood(text: &str, registry: &Registry) -> laurus_scene::Result<Self> {
        let mut held = undated(text, KIND, STEPS)?;

        let not_one = || laurus_scene::Error::NotOfItsKind { kind: KIND };

        let (Some(Value::String(scene)), Some(Value::Table(changes))) =
            (held.remove(SCENE), held.remove(CHANGES))
        else {
            return Err(not_one());
        };
        let regions = match held.remove(REGIONS) {
            None => Table::new(),
            Some(Value::Table(regions)) => regions,
            Some(_) => return Err(not_one()),
        };

        Ok(Self {
            scene,
            changes: Changes::read(changes, registry)?,
            regions: regions
                .into_iter()
                .map(|(id, section)| {
                    let Value::Table(section) = section else {
                        return Err(not_one());
                    };

                    changes_in(&section, registry)?;

                    Ok((
                        Id::new(&id).ok_or(laurus_scene::Error::NotAnId { text: id })?,
                        section,
                    ))
                })
                .collect::<laurus_scene::Result<_>>()?,
            held,
            holds: TakenBack::default(),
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

    pub fn looked_from(&self) -> Option<DVec3> {
        self.held.get(LOOKS_FROM).and_then(is_three)
    }

    pub fn comes_back_to(self, world: &mut World) {
        let known = world.resource::<Known>();
        let entity = |id: &str| known.entity(&Id::new(id)?);

        let kept = self.kept(KEPT, known);
        let watches = self
            .held
            .get(WATCHES)
            .and_then(Value::as_str)
            .and_then(entity);

        comes_back_in(world, &self.held);
        world.insert_resource(kept);
        world.insert_resource(Seat {
            watches,
            holds_the_pointer: watches.is_some() && self.flag(HOLDS_THE_POINTER),
        });
        self.sets_the_clock(world);
        self.asks_again(world);
        self.holds.comes_back_to(world);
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

            if is_a_word(action)
                && let Some(reads) = Reads::said_by(keys)
            {
                controls.also_asks(SCRIPTED, action.clone(), reads);
            }
        }
    }
}
