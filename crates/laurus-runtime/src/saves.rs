mod before;
mod called;
mod head;
mod midstride;
mod scribe;
mod taking;
#[cfg(test)]
mod tests;
mod weighed;

use std::{
    collections::BTreeMap,
    fs, io,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, SystemTime},
};

use bevy_ecs::{
    entity::Entity,
    query::Without,
    resource::Resource,
    world::{EntityRef, World},
};
use glam::DVec3;
use laurus_input::{Player, Reads, is_a_word};
use laurus_physics::{
    Driving, LiesSoft, Midstride, Moving, SleepsOn, Track, Tracks, Walking, Weighing,
};
use laurus_render::{Likeness, LikenessId};
use laurus_scene::{
    BeforeAndAfter, CalledAnew, Changes, Clock, EvenAtRest, Id, Known, Part, Place, Registry, Step,
    Tide, Whole, Written, undated,
};
use laurus_script::{Dice, Later, Resumes, Said, Telling, Waiting};
use toml::{Table, Value};

pub(crate) use self::taking::table_of;
use self::{
    before::{BEFORE, before, next},
    scribe::{Order, Scribe},
};
pub use self::{
    called::Heard,
    head::Head,
    scribe::Went,
    taking::{Taken, section_of, taken},
};
use crate::{
    breaking::AboutToBreak,
    brought::what_was_brought_is_counted_again,
    cables::SlungAs,
    cloths::{Blows, Lies},
    course::Kept,
    eased_fields::{Eases, FieldsEasing, MOST_EASING},
    error::{Error, Result},
    felt::HasFelt,
    films::Playhead,
    game::{Bound, Game, Seat, pace_within_bounds},
    holdings::{Holdings, TakenBack},
    lights::Lights,
    motion::{Hung, LandsAgain, Midway},
    panning::Panned,
    project::Opened,
    ragdolls::Lain,
    regions::{Regions, Wish},
    shelter::{Sheltered, ShelteredAlong},
    sighting::LookedThrough,
    softs::lies_soft,
    sound::{GoesWhenHeard, turns::Played},
    stories::ShownOfAStory,
    verbs::SCRIPTED,
    weather::lightning::Stormed,
};

const KIND: &str = "save";
const EXTENSION: &str = "toml";
const PICTURED_AS: &str = "png";
pub const PICTURE_OF: &str = "save:";
const STEPS: &[Step] = &[];
const MOST_BYTES_OF_A_SAVE: u64 = 64 << 20;
const MOST_SAVES: usize = 1000;
pub(crate) const DEEPEST_SAID: usize = 32;
const LONGEST_PLAYED: Duration = Duration::from_hours(24 * 365 * 100);
const LONGEST_NAME: usize = 64;
const MADE: &str = "made";
const NAMELESS: &str = "game";
const OF_EACH_GAME: &str = "games";

const SCENE: &str = "scene";
const CHANGES: &str = "changes";
const SECONDS: &str = "seconds";
const STEPS_TAKEN: &str = "steps";
const PACE: &str = "pace";
const IS_PAUSED: &str = "is_paused";
const DICE: &str = "dice";
const WAITS_GIVEN: &str = "waits_given";
const WATCHES: &str = "watches";
const LOOKS_THROUGH: &str = "looks_through";
const HOLDS_THE_POINTER: &str = "holds_the_pointer";
const KEPT: &str = "kept";
const KEPT_BEFORE: &str = "kept_before";
const SCRIPTS: &str = "scripts";
const MOVING: &str = "moving";
pub(crate) const ASLEEP: &str = "asleep";
const FELT: &str = "felt";
const WALKING: &str = "walking";
const DRIVING: &str = "driving";
const GEAR: &str = "gear";
const RPM: &str = "rpm";
const STEERED: &str = "steered";
const THROTTLE: &str = "throttle";
const STEER: &str = "steer";
const BRAKE: &str = "brake";
const HANDBRAKE: &str = "handbrake";
const MIDWAY: &str = "midway";
const LIMP: &str = "limp";
const CLOTHS: &str = "cloths";
const SOFTS: &str = "softs";
const CABLES: &str = "cables";
const SHELTERED: &str = "sheltered";
const PANS: &str = "pans";
const SWINGS: &str = "swings";
const LANDINGS: &str = "landings";
const FILMS: &str = "films";
const PLAYED: &str = "played";
const TIME_PLAYED: &str = "time_played";
const SAYS: &str = "says";
const ABOUT_TO_BREAK: &str = "about_to_break";
const WEIGHED: &str = "weighed";
const HAS_STORMED: &str = "has_stormed";
const TRACKS_IN_SNOW: &str = "tracks_in_snow";
const LATER: &str = "later";
const EASING: &str = "easing";
const ASKS: &str = "asks";
const PLAYERS: &str = "players";
const KEEPS_TO_THE_KEYBOARD: &str = "first_keeps_to_the_keyboard";
const PAD_LIGHTS: &str = "pad_lights";
const REGIONS: &str = "regions";
const ASKED_OF_REGIONS: &str = "asked_of_regions";
const LOOKS_FROM: &str = "looks_from";
const HAS_BLOWN: &str = "has_blown";
const HOLDS: &str = "holds";
const MODS: &str = "mods";
const BROUGHT_BY_MODS: &str = "brought_by_mods";
const CALLED_ANEW: &str = "called_anew";

const NOTHING: &str = "nothing";
const VECTOR: &str = "vector";
const ENTITY: &str = "entity";
const TABLE: &str = "table";

#[derive(Clone, Default, Resource)]
pub struct Saves {
    folder: PathBuf,
    scribe: Arc<Scribe>,
    is_only_looked_into: bool,
}

pub struct Saved {
    pub scene: String,
    pub changes: Changes,
    pub regions: BTreeMap<Id, Arc<Table>>,
    knows: Option<Heard>,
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

pub(crate) fn game_named(scene: &Path, project: Option<&Opened>) -> String {
    let project = project.map(|opened| opened.project.name.clone());

    let name = project.filter(|name| !name.is_empty()).or_else(|| {
        let folder = std::path::absolute(scene).ok()?;

        Some(folder.parent()?.file_name()?.to_string_lossy().into_owned())
    });

    plain(name.as_deref().unwrap_or_default())
}

pub(crate) fn settings_of_the_game(settings: &Path, named: &str) -> PathBuf {
    settings.join(OF_EACH_GAME).join(plain(named))
}

pub fn picture_meant(folder: &Path, file: &str) -> Option<PathBuf> {
    let slot = Id::new(file.strip_prefix(PICTURE_OF)?).filter(|slot| !slot.is_inside())?;

    (!folder.as_os_str().is_empty()).then(|| folder.join(slot.as_str()).with_extension(PICTURED_AS))
}

pub fn picture_named(slot: &Id) -> String {
    format!("{PICTURE_OF}{slot}")
}

impl Saves {
    pub fn of_the_game_of(scene: &Path, project: Option<&Opened>, saves: &Path) -> Self {
        Self {
            folder: saves.join(game_named(scene, project)),
            scribe: Arc::default(),
            is_only_looked_into: false,
        }
    }

    pub(crate) fn only_looked_into(&self) -> Self {
        Self {
            is_only_looked_into: true,
            ..self.clone()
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

        let kept_alone = |path: &Path| {
            let save = path.with_extension("");

            (path.extension()? == BEFORE && !save.exists()).then_some(save)
        };

        let mut all: Vec<_> = found
            .flatten()
            .filter_map(|entry| {
                let path = entry.path();
                let save = match kept_alone(&path) {
                    Some(save) => save,
                    None => path,
                };
                let slot = save.file_stem()?.to_str()?;

                (save.extension()? == EXTENSION && Id::new(slot).is_some())
                    .then(|| (slot.to_owned(), entry))
            })
            .take(MOST_SAVES)
            .filter_map(|(slot, entry)| {
                let written = entry.metadata().ok()?.modified().ok()?;

                Some((slot, now.duration_since(written).unwrap_or_default()))
            })
            .collect();

        all.sort_by(|(one, one_ago), (other, other_ago)| {
            one_ago.cmp(other_ago).then_with(|| one.cmp(other))
        });
        all
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }

    pub fn picture_of(&self, slot: &str) -> Option<String> {
        let named = picture_named(&Id::new(slot)?);

        picture_meant(&self.folder, &named)?
            .is_file()
            .then_some(named)
    }

    pub fn head_of(&self, slot: &Id) -> Head {
        let path = self.path(slot);
        let head = Head::read(&path);

        if head == Head::default() {
            Head::read(&before(&path))
        } else {
            head
        }
    }

    pub(crate) fn read(
        &self,
        slot: &Id,
        registry: &Registry,
        holdings: &Holdings,
    ) -> Result<Saved> {
        let path = self.path(slot);

        Saved::read(&path, registry, holdings).or_else(|newest| {
            let Ok(saved) = Saved::read(&before(&path), registry, holdings) else {
                return Err(newest);
            };

            tracing::warn!(
                error = &newest as &dyn std::error::Error,
                %slot,
                "the save does not read, and the one before it is loaded"
            );

            Ok(saved)
        })
    }

    pub fn writes(
        &self,
        slot: &Id,
        (taken, likeness): (Taken, Option<LikenessId>),
        by: Option<Entity>,
    ) {
        let path = self.path(slot);

        self.scribe.takes(Order {
            slot: slot.clone(),
            picture: path.with_extension(PICTURED_AS),
            path,
            likeness,
            by: by.into_iter().collect(),
            taken,
        });
    }

    pub fn is_shown(&self, likeness: Likeness) {
        self.scribe.is_shown(likeness);
    }

    pub fn wait_for(&self, slot: &Id) {
        self.scribe.waits_until_there(slot);
    }

    pub fn wait_for_all(&self) {
        self.scribe.waits_for_all();
    }

    pub fn tell_nobody(&self) {
        self.scribe.tells_nobody();
    }

    pub fn take_how_it_went(&self) -> Vec<Went> {
        self.scribe.take_how_it_went()
    }

    pub fn forget(&self, slot: &Id) -> bool {
        if self.folder.as_os_str().is_empty() {
            return false;
        }

        let path = self.path(slot);

        if self.is_only_looked_into {
            return path.is_file() || before(&path).is_file();
        }

        self.scribe.waits_until_done_with(slot);

        fs::remove_file(path.with_extension(PICTURED_AS)).ok();
        fs::remove_file(next(&path)).ok();

        let was_kept = fs::remove_file(before(&path)).is_ok();

        fs::remove_file(path).is_ok() || was_kept
    }
}

pub(crate) fn three(three: DVec3) -> Value {
    Value::Array(three.to_array().map(Value::Float).to_vec())
}

fn track_written(track: &Track) -> Value {
    let ends = [track.from, track.to].map(|end| end.to_array());

    ends.into_iter()
        .flatten()
        .chain([track.radius, f64::from(track.pressed)])
        .map(Value::Float)
        .collect::<Vec<_>>()
        .into()
}

fn track_in(value: &Value) -> Option<Track> {
    let numbers: Vec<f64> = value
        .as_array()?
        .iter()
        .map(Value::as_float)
        .collect::<Option<_>>()?;
    let [a, b, c, d, e, f, radius, pressed] = numbers.try_into().ok()?;

    Some(Track {
        from: DVec3::new(a, b, c),
        to: DVec3::new(d, e, f),
        radius,
        pressed: pressed as f32,
    })
}

fn stormed_in(value: &Value) -> Option<(u64, f32)> {
    let [chance, a_minute] = value.as_array()?.as_slice() else {
        return None;
    };

    Some((
        u64::try_from(chance.as_integer()?).ok()?,
        a_minute.as_float()? as f32,
    ))
}

pub(crate) fn is_three(value: &Value) -> Option<DVec3> {
    let parts: Vec<f64> = value
        .as_array()?
        .iter()
        .map(Value::as_float)
        .collect::<Option<_>>()?;

    Some(DVec3::from(<[f64; 3]>::try_from(parts).ok()?)).filter(|three| three.is_finite())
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

pub(crate) fn said_in(table: &Table, known: &Known, deep: usize) -> BTreeMap<String, Said> {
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

pub fn names_what_has_none(world: &mut World, regions: &Regions) -> Vec<Entity> {
    let mut nameless = world.query_filtered::<EntityRef<'_>, (
        Without<Id>,
        Without<Whole>,
        Without<GoesWhenHeard>,
        Without<ShownOfAStory>,
        EvenAtRest,
    )>();
    let registry = world.resource::<Registry>();

    let mut found: Vec<Entity> = nameless
        .iter(world)
        .filter(|entity| registry.parts().any(|part| part.is_in(*entity)))
        .map(|entity| entity.id())
        .collect();
    let mut number = 0_u64;

    found.sort_unstable();

    for entity in &found {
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
            world.entity_mut(*entity).insert(id);
        }
    }

    found
}

pub fn changes_in(section: &Table, registry: &Registry) -> laurus_scene::Result<Changes> {
    match section.get(CHANGES) {
        Some(Value::Table(changes)) => Changes::read(changes.clone(), registry),
        _ => Err(laurus_scene::Error::NotOfItsKind { kind: KIND }),
    }
}

pub fn with_what_was_changed(
    section: &mut Table,
    registry: &Registry,
    (id, sides): (&Id, &BeforeAndAfter),
) -> laurus_scene::Result<()> {
    let (whole, mut entities, mut gone) = changes_in(section, registry)?.into_parts();
    let sides = sides.each_ref().map(|side| {
        side.as_ref().map(|written| Written {
            parts: written.in_text(),
            grids: BTreeMap::new(),
            ..written.clone()
        })
    });

    if let [Some(before), Some(after)] = &sides {
        if let Some(now) = entities.get_mut(id) {
            now.takes_up(before, after);
        }
    } else {
        entities.remove(id);
        gone.remove(id);
    }

    let place = |side: &Option<Written>| side.as_ref()?.parts.get(Place::NAME).cloned();

    if place(&sides[0]) != place(&sides[1]) {
        if let Some(moving) = section.get_mut(MOVING).and_then(Value::as_table_mut) {
            moving.remove(id.as_str());
        }

        if let Some(asleep) = section.get_mut(ASLEEP).and_then(Value::as_array_mut) {
            asleep.retain(|slept| slept.as_str() != Some(id.as_str()));
        }
    }

    section.insert(
        CHANGES.to_owned(),
        Changes::of(whole, entities, gone).written(registry).into(),
    );

    Ok(())
}

fn driving_in(table: &Table) -> Option<Driving> {
    let number = |key: &str, least: f64, most: f64| {
        table
            .get(key)
            .and_then(|value| {
                value
                    .as_float()
                    .or(value.as_integer().map(|whole| whole as f64))
            })
            .filter(|number| number.is_finite())
            .map_or(0.0, |number| number.clamp(least, most) as f32)
    };
    let gear = table
        .get(GEAR)?
        .as_integer()
        .and_then(|gear| i32::try_from(gear).ok())?;

    let mut driving = Driving::resumed(
        gear,
        number(RPM, 0.0, f64::from(f32::MAX)),
        table
            .get(STEERED)
            .and_then(Value::as_float)
            .filter(|steered| steered.is_finite())
            .unwrap_or_default(),
    );

    driving.throttle = number(THROTTLE, -1.0, 1.0);
    driving.steer = number(STEER, -1.0, 1.0);
    driving.brake = number(BRAKE, 0.0, 1.0);
    driving.handbrake = table
        .get(HANDBRAKE)
        .and_then(Value::as_bool)
        .unwrap_or_default();

    Some(driving)
}

fn waiting_in(value: &Value, known: &Known) -> Option<Waiting> {
    let [when, to, what, with_it, rest @ ..] = value.as_array()?.as_slice() else {
        return None;
    };
    let (handle, every) = match rest {
        [] => (None, None),
        [handle] => (Some(handle.as_integer()?), None),
        [handle, every] => (
            Some(handle.as_integer()?),
            Some(
                every
                    .as_float()
                    .filter(|every| every.is_finite() && *every > 0.0)?,
            ),
        ),
        _ => return None,
    };

    Some(Waiting {
        when: when.as_float().filter(|when| when.is_finite())?,
        handle,
        every,
        telling: Telling {
            to: known.entity(&Id::new(to.as_str()?)?)?,
            what: what.as_str()?.to_owned(),
            with_it: said(with_it, known, DEEPEST_SAID)?,
        },
    })
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Resource)]
pub struct PlayedBefore(pub Duration);

pub fn time_played(world: &World) -> Duration {
    let before = world
        .get_resource::<PlayedBefore>()
        .map_or(Duration::ZERO, |before| before.0);

    before
        .saturating_add(world.resource::<Clock>().since_the_start)
        .min(LONGEST_PLAYED)
}

impl Game {
    pub(crate) fn has_the_time_played_of(&mut self, before: &Self) {
        self.world
            .insert_resource(PlayedBefore(time_played(&before.world)));
    }

    pub(crate) fn has_given_the_waits_of(&mut self, before: &Self) {
        let given = before.world.resource::<Later>().given;

        self.world.resource_mut::<Later>().has_given(given);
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
    let asleep: Vec<Entity> = section
        .get(ASLEEP)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|id| entity(id.as_str()?))
        .collect();
    let walking: Vec<(Entity, Midstride)> = table(WALKING)
        .filter_map(|(id, value)| Some((entity(id)?, midstride::read(value, entity)?)))
        .collect();
    let driving: Vec<(Entity, Driving)> = table(DRIVING)
        .filter_map(|(id, value)| Some((entity(id)?, driving_in(value.as_table()?)?)))
        .collect();
    let midway: Vec<(Entity, Midway)> = table(MIDWAY)
        .filter_map(|(id, value)| {
            let midway = Midway::read(value)?;

            Some((entity(id)?, midway))
        })
        .collect();
    let lain: Vec<(Entity, Lain)> = table(LIMP)
        .filter_map(|(id, value)| Some((entity(id)?, Lain::read(value)?)))
        .collect();
    let cloths: Vec<(Entity, Lies)> = table(CLOTHS)
        .filter_map(|(id, value)| Some((entity(id)?, Lies::read(value)?)))
        .collect();
    let softs: Vec<(Entity, LiesSoft)> = table(SOFTS)
        .filter_map(|(id, value)| Some((entity(id)?, lies_soft(value)?)))
        .collect();
    let cables: Vec<(Entity, SlungAs)> = table(CABLES)
        .filter_map(|(id, value)| Some((entity(id)?, SlungAs::read(value)?)))
        .collect();
    let hung: Vec<(Entity, Hung)> = table(SWINGS)
        .filter_map(|(id, value)| Some((entity(id)?, Hung::read(value)?)))
        .collect();
    let landings: Vec<(Entity, LandsAgain)> = table(LANDINGS)
        .filter_map(|(id, value)| Some((entity(id)?, LandsAgain::read(value)?)))
        .collect();
    let sheltered: Vec<(Entity, Sheltered)> = table(SHELTERED)
        .filter_map(|(id, value)| Some((entity(id)?, Sheltered::read(value)?)))
        .collect();
    let sheltered_along: Vec<(Entity, ShelteredAlong)> = table(SHELTERED)
        .filter_map(|(id, value)| Some((entity(id)?, ShelteredAlong::read(value)?)))
        .collect();
    let panned: Vec<(Entity, Panned)> = table(PANS)
        .filter_map(|(id, value)| Some((entity(id)?, Panned::read(value)?)))
        .collect();
    let about_to_break: Vec<(Entity, AboutToBreak)> = table(ABOUT_TO_BREAK)
        .filter_map(|(id, value)| Some((entity(id)?, AboutToBreak::read(value, known)?)))
        .collect();
    let weighed: Vec<(Entity, Weighing)> = table(WEIGHED)
        .filter_map(|(id, value)| Some((entity(id)?, weighed::read(value, known)?)))
        .collect();
    let films: Vec<(Entity, Playhead)> = table(FILMS)
        .filter_map(|(id, value)| {
            let seconds = value
                .as_float()
                .filter(|seconds| (0.0..=LONGEST_PLAYED.as_secs_f64()).contains(seconds))?;

            Some((
                entity(id)?,
                Playhead {
                    seconds,
                    sought: None,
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
    let felt: Vec<(Entity, HasFelt)> = table(FELT)
        .filter_map(|(id, value)| Some((entity(id)?, HasFelt::read(value)?)))
        .collect();
    let later: Vec<Waiting> = section
        .get(LATER)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|value| waiting_in(value, known))
        .collect();

    for (entity, moving) in moving {
        world.entity_mut(entity).insert(moving);
    }

    for entity in asleep {
        world.entity_mut(entity).insert(SleepsOn);
    }

    for (entity, midstride) in walking {
        world.entity_mut(entity).insert(Walking::resumed(midstride));
    }

    for (entity, driving) in driving {
        world.entity_mut(entity).insert(driving);
    }

    for (entity, midway) in midway {
        world.entity_mut(entity).insert(midway);
    }

    for (entity, lain) in lain {
        world.entity_mut(entity).insert(lain);
    }

    for (entity, lies) in cloths {
        world.entity_mut(entity).insert(lies);
    }

    for (entity, lies) in softs {
        world.entity_mut(entity).insert(lies);
    }

    for (entity, slung) in cables {
        world.entity_mut(entity).insert(slung);
    }

    for (entity, hung) in hung {
        world.entity_mut(entity).insert(hung);
    }

    for (entity, lands) in landings {
        world.entity_mut(entity).insert(lands);
    }

    for (entity, sheltered) in sheltered {
        world.entity_mut(entity).insert(sheltered);
    }

    for (entity, along) in sheltered_along {
        world.entity_mut(entity).insert(along);
    }

    for (entity, panned) in panned {
        world.entity_mut(entity).insert(panned);
    }

    for (entity, waits) in about_to_break {
        world.entity_mut(entity).insert(waits);
    }

    for (entity, weighing) in weighed {
        world.entity_mut(entity).insert(weighing);
    }

    for (entity, playhead) in films {
        world.entity_mut(entity).insert(playhead);
    }

    for (entity, resumes) in resumes {
        world.entity_mut(entity).insert(resumes);
    }

    for (entity, felt) in felt {
        world.entity_mut(entity).insert(felt);
    }

    goes_on_easing(world, section);

    let mut waits = world.resource_mut::<Later>();

    for waiting in &later {
        waits.has_given(waiting.handle.unwrap_or_default());
    }

    waits.waiting.extend(later);
    what_was_brought_is_counted_again(world);
}

fn goes_on_easing(world: &mut World, section: &Table) {
    let known = world.resource::<Known>();
    let registry = world.resource::<Registry>();

    let easing: Vec<Eases> = section
        .get(EASING)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .take(MOST_EASING)
        .filter_map(|written| Eases::read(written, known, registry))
        .collect();

    if !easing.is_empty() {
        world
            .get_resource_or_init::<FieldsEasing>()
            .goes_on_with(easing);
    }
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

        let text = fs::read_to_string(path).map_err(reading)?;

        Self::told_in(&text, path, registry, holdings)
    }

    pub(crate) fn told_in(
        text: &str,
        path: &Path,
        registry: &Registry,
        holdings: &Holdings,
    ) -> Result<Self> {
        let not_one = |source| Error::Save {
            path: path.to_owned(),
            source,
        };

        let mut saved = Self::understood(text, registry).map_err(not_one)?;

        saved.holds = match saved.held.remove(HOLDS) {
            None => TakenBack::default(),
            Some(Value::Table(holds)) => holdings.reads(holds)?,
            Some(_) => return Err(not_one(laurus_scene::Error::NotOfItsKind { kind: KIND })),
        };

        Ok(saved)
    }

    pub(crate) fn understood(text: &str, registry: &Registry) -> laurus_scene::Result<Self> {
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

        let knows = match held.remove(CALLED_ANEW) {
            None => None,
            Some(Value::Table(knows)) => Some(
                knows
                    .into_iter()
                    .map(|(file, said)| Ok((file, CalledAnew::read(&said)?)))
                    .collect::<laurus_scene::Result<_>>()?,
            ),
            Some(_) => return Err(not_one()),
        };

        Ok(Self {
            scene,
            knows,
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
                        Arc::new(section),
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

    pub fn asked_of_regions(&self) -> BTreeMap<Id, Wish> {
        self.table(ASKED_OF_REGIONS)
            .filter_map(|(id, asked)| Some((Id::new(id)?, Wish::of_word(asked.as_str()?)?)))
            .collect()
    }

    pub fn watched(&self) -> Option<Id> {
        self.held
            .get(WATCHES)
            .and_then(Value::as_str)
            .and_then(Id::new)
    }

    pub fn looked_from(&self) -> Option<DVec3> {
        self.held.get(LOOKS_FROM).and_then(is_three)
    }

    pub fn played_before(&self) -> PlayedBefore {
        let total = self.held.get(TIME_PLAYED).and_then(head::time_in);
        let since = self.since_the_scene_began();

        PlayedBefore(total.map_or(Duration::ZERO, |total| total.saturating_sub(since)))
    }

    fn since_the_scene_began(&self) -> Duration {
        self.number(SECONDS)
            .and_then(|seconds| Duration::try_from_secs_f64(seconds).ok())
            .filter(|played| *played <= LONGEST_PLAYED)
            .unwrap_or_default()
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

        let looks_through = self
            .held
            .get(LOOKS_THROUGH)
            .and_then(Value::as_str)
            .and_then(entity);

        comes_back_in(world, &self.held);
        world.insert_resource(LookedThrough::chosen(looks_through));
        world.insert_resource(kept);
        world.insert_resource(Seat {
            watches,
            holds_the_pointer: watches.is_some() && self.flag(HOLDS_THE_POINTER),
        });
        self.sets_the_clock(world);
        self.asks_again(world);
        world.insert_resource(Lights::read(self.table(PAD_LIGHTS)));
        world
            .resource_mut::<Tracks>()
            .comes_back(self.tracks_in_snow());
        world.insert_resource(Stormed::comes_back(
            self.list(HAS_STORMED).filter_map(stormed_in),
        ));
        self.holds.comes_back_to(world);
    }

    fn tracks_in_snow(&self) -> impl Iterator<Item = Track> {
        self.list(TRACKS_IN_SNOW).filter_map(track_in)
    }

    fn list(&self, key: &str) -> impl Iterator<Item = &Value> {
        self.held
            .get(key)
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
    }

    fn sets_the_clock(&self, world: &mut World) {
        let whole = |key| self.held.get(key).and_then(Value::as_integer);
        let steps = whole(STEPS_TAKEN).and_then(|steps| u64::try_from(steps).ok());

        let has_blown = self.held.get(HAS_BLOWN).and_then(is_three);

        world.insert_resource(Tide::default());
        world.insert_resource(has_blown.map_or_else(Blows::default, Blows::gone_on_from));

        world.insert_resource(self.played_before());

        let mut clock = world.resource_mut::<Clock>();

        clock.since_the_start = self.since_the_scene_began();
        clock.steps = steps.unwrap_or_default();
        clock.pace = pace_within_bounds(self.number(PACE).unwrap_or(1.0) as f32);
        clock.is_paused = self.flag(IS_PAUSED);

        if let Some(given) = whole(WAITS_GIVEN) {
            world.resource_mut::<Later>().has_given(given);
        }

        if let Some(dice) = whole(DICE) {
            world.insert_resource(Dice(dice.cast_unsigned()));
        }

        world.insert_resource(Played::of(self.table(PLAYED).filter_map(
            |(files, turns)| {
                let turns = u32::try_from(turns.as_integer()?).ok()?;

                Some((files.clone(), turns))
            },
        )));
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

        if let Some(most) = self
            .held
            .get(PLAYERS)
            .and_then(Value::as_integer)
            .and_then(|most| Player::numbered(most.try_into().ok()?))
        {
            controls.ask_for_players(most);
        }

        controls.first_keeps_to_the_keyboard(self.flag(KEEPS_TO_THE_KEYBOARD));
    }
}
