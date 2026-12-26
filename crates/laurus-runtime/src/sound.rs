use std::{
    collections::{BTreeSet, HashMap, HashSet},
    io::{self, Read, Seek, SeekFrom},
    mem::take,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::{Has, With, Without},
    world::World,
};
use glam::{DVec3, Vec3};
use laurus_asset::{SoundKept, files};
use laurus_audio::{
    Bands, Bent, Desk, Ears, Faces, Falls, Heard, MOST_REFLECTIONS, MOST_VOICES, MediaSource,
    Mirrored, Mouthing, Piece, Sounding, VoiceId,
};
use laurus_core::span;
use laurus_interface::Language;
use laurus_physics::{Hearing, Stopped};
use laurus_scene::{Clock, Id, Kind, Standing, is_out_of_play};
use rayon::prelude::*;

use crate::{
    acoustics::{
        self, Face, Medium, Reached, Room, SHORT_OF_THE_EARS, faces_around, mirrored,
        reached_and_met,
    },
    depths::Depths,
    lips::{Voiced, faces_hear, is_a_voice},
    music::MUSIC,
    preferences::Volumes,
    roots::Roots,
    sound::{
        along::{ALONGS, Stretched, lines_are_laid},
        barred::Barred,
        engine::{Engine, Revs, Working},
        groups::SoundGroups,
        led::{FadesFrom, Lengths, Level, Rang, SoundHead},
        ring::{Ringing, ringing_at},
        sides::{Flooded, SIDES, Sided, Stands},
        storm::{RAIN_MADE_HERE, Storm, Stormy, THUNDER_MADE_HERE},
        told::{Ended, HeardSound, Telling, WhyNot, muted},
        treatments::treatments_made,
        turns::Come,
        ways::{is_well_heard, ways_made},
    },
    stories::VoiceOfAStory,
    subtitles::{HeardFrom, Speaking},
    voices::{self, AlsoHeardIn, HeardIn, Spoken, Voices, voices_asked_for_in},
    watch::{Eye, Watcher},
};

pub(crate) const INAUDIBLE: f32 = 1e-4;
const WALLS_MATTER_WITHIN: f64 = 300.0;
const A_WALL_IS_HEARD_OVER: f64 = 0.15;
const SPEED_IS_HEARD_OVER: f64 = 0.06;
const A_ROOM_IS_HEARD_OVER: f64 = 0.5;
const NOTHING_HEARD_OF_IT: f32 = 1e-3;
const MOST_ECHOING: usize = 16;
const FRAMES_BETWEEN_TWO_LOOKS: u64 = 4;
const AS_FAR_AS_ONE_WALL_MOVES: f64 = 0.5;
const SECONDS_AN_ENGINE_GLIDES_OVER: f64 = 0.1;
const LIPS_GLIDE_TO_WHAT_IS_HEARD_OVER: f64 = 0.1;
const LIPS_JUMP_TO_WHAT_IS_HEARD_FROM: f64 = 0.15;
const SECONDS_BEFORE_ITS_END_THAT_ARE_ITS_END: f64 = 0.1;

pub const EFFECTS: &str = "effects";
pub const VOICES: &str = "voices";

pub const CUTSCENES: &str = "cutscenes";
pub const GROUPS: [&str; 5] = [EFFECTS, MUSIC, VOICES, "ambience", CUTSCENES];
pub const FALLS: [&str; 2] = ["naturally", "evenly"];

laurus_scene::part! {
    "sound" => Sound says "A sound that plays where its entity stands." {
        file: String = String::new(), Kind::Files, "The sound's file, found beside the scene or among the sources; of several, one a line, another is taken each time it begins, never the same twice running.";
        plays: bool = true, Kind::Flag, "Whether it is playing.";
        loops: bool = false, Kind::Flag, "Whether it begins again when it ends, with another of its files where it has several.";
        decibels: f32 = 0.0, Kind::number(-100.0, 60.0, "dB"), "How loud it is a metre away; 0 is as it was recorded.";
        carries: Option<f32> = None, Kind::number(0.01, 1e5, "m"), "How many metres away it is still heard; farther, not at all. Nothing lets it get quieter with no end.";
        falls: String = FALLS[0].to_owned(), Kind::OneOf(&FALLS), "How it gets quieter: naturally, half as loud twice as far and eased to nothing over the last fifth of how far it carries, or evenly, whole as far as it is across and straight down to nothing where it stops carrying. Evenly only where it says how far it carries.";
        passes_by: bool = true, Kind::Flag, "Whether its pitch bends as it passes the ears.";
        pitch: f32 = 1.0, Kind::number(0.01, 100.0, "×"), "How many times as fast it plays, which raises its pitch.";
        across: f32 = 0.2, Kind::number(0.0, 1000.0, "m"), "How many metres across it is, within which it is all around.";
        everywhere: bool = false, Kind::Flag, "Whether it is heard the same from anywhere, with no place of its own.";
        everywhere_in: String = SIDES[0].to_owned(), Kind::OneOf(&SIDES), "Of a sound heard everywhere, on which side of the face of any water it is: in the air it is far off to ears that are under, in the water nothing is heard of it until they are, and on either it is the same to both.";
        group: String = EFFECTS.to_owned(), Kind::Group(&GROUPS), "Which volume of the settings it follows: effects, music, voices, ambience or cutscenes, or a group of the project's own, which follows the volume of the one it is of.";
        pitch_strays: f32 = 0.0, Kind::number(0.0, 1.0, ""), "How far its pitch strays either way each time it begins, as a share of it: 0.05 is up to a twentieth higher or lower.";
        volume_strays: f32 = 0.0, Kind::number(0.0, 60.0, "dB"), "How many decibels louder or quieter it may be each time it begins.";
        turn: u32 = 0, Kind::number(0.0, 4_294_967_295.0, ""), "Which time it is that it plays, counted from 0 as it is over, where it has several files or strays; by it one of them is taken, and setting another begins it anew with that one.";
        said_by: String = String::new(), Kind::Entity, "Whose face moves its lips to it. Nothing leaves it to the figure it is on or hangs from, where it is one of the voices.";
        faded_by: f32 = 0.0, Kind::number(-200.0, 200.0, "dB"), "How many decibels a fade has made it louder or quieter than its volume says.";
        fades_over: f32 = 0.0, Kind::number(0.0, 3600.0, "s"), "How many seconds it takes to get to what it is faded by.";
        stops_faded: bool = false, Kind::Flag, "Whether it stops once it has faded.";
        at_once: u32 = 0, Kind::number(0.0, 64.0, ""), "How many sounds of its file may be heard at once, counting this one, the loudest being heard; 0 sets no bound.";
        apart: f32 = 0.0, Kind::number(0.0, 60.0, "s"), "How many seconds have to pass since its file last began for it to begin; sooner, it does not.";
        narrows_to: f32 = 360.0, Kind::number(0.0, 360.0, "°"), "How wide the cone ahead of its entity is, the way it looks, in which it is heard whole; 360 is all round.";
        behind: f32 = 18.0, Kind::number(0.0, 60.0, "dB"), "How many decibels are lost right behind it, most of them from the high notes; nothing is lost within the cone ahead.";
        along: String = ALONGS[0].to_owned(), Kind::OneOf(&ALONGS), "Where it is heard from: point, where its entity stands; box, the nearest place of a box about it; curve, the nearest place of the curve through the points right below its entity, or of the river, road, row, profile or dolly it is on or right below. Inside the box, or on the curve, it is all around.";
        size: Option<[f64; 3]> = None, Kind::Size, "How wide, high and deep the box it is heard from is, in metres, about its entity and turned with it; nothing takes the size of the block it is, and without one it is heard from where it stands.";
    },
    shown: {
        "" [
            file,
            plays as "Playing",
            loops,
            group,
            said_by as "Said by",
        ]
        "Loudness" [
            decibels as "Volume" in -60.0 .. 20.0,
            pitch in 0.0 .. 3.0,
        ]
        "Carrying" folded [
            carries as "Carries" in 0.0 .. 100.0,
            falls as "Falls",
            passes_by as "Passes by",
        ]
        "Each time" folded [
            pitch_strays as "Pitch strays" in 0.0 .. 0.5,
            volume_strays as "Volume strays" in 0.0 .. 12.0,
            turn as "Turn" in 0.0 .. 100.0,
        ]
        "Fading" folded [
            faded_by as "Faded by" in -60.0 .. 20.0,
            fades_over as "Fades over" in 0.0 .. 10.0,
            stops_faded as "Stops faded",
        ]
        "Many at once" folded [
            at_once as "At once" in 0.0 .. 16.0,
            apart as "Apart" in 0.0 .. 1.0,
        ]
        "Place" [
            everywhere as "Everywhere",
            everywhere_in as "Everywhere in",
            across as "Size" in 0.0 .. 10.0,
            along as "Heard along",
            size as "Box",
        ]
        "Facing" folded [
            narrows_to as "Narrows to" in 0.0 .. 360.0,
            behind as "Quieter behind" in 0.0 .. 40.0,
        ]
    }
}

pub mod along;
pub mod barred;
pub mod ears;
pub(crate) mod engine;
pub mod groups;
pub mod led;
pub mod ring;
pub(crate) mod sides;
pub(crate) mod storm;
pub mod told;
pub mod treatments;
pub mod turns;
pub mod ways;

const LONGEST_READING: Duration = Duration::from_secs(10);

#[derive(Clone, Copy, Debug, Component)]
pub struct GoesWhenHeard;

#[derive(Clone, Copy, Debug, Component)]
pub struct PlayedBy(pub Entity);

#[derive(Clone, Copy, Debug, PartialEq, Component)]
pub struct SentTo(pub f64);

#[derive(Clone, Copy, Debug, Component)]
pub(crate) struct TurnIsCounted;

#[derive(Clone, Copy, Debug, Component)]
pub(crate) struct IsCutShort;

struct WasRead {
    file: String,
    heard: Option<voices::Heard>,
}

enum Held {
    Reading,
    Here(Piece),
    Missing,
}

struct Arriving {
    was: Option<f64>,
    moved_from: Option<DVec3>,
    nears: f64,
    passes: Bands,
    bent: Option<Bent>,
    reached: Option<Reached>,
    stood: Option<DVec3>,
    mirrored: Mirrors,
    sided: Option<Sided>,
}

struct Playing {
    named: String,
    turn: u32,
    file: String,
    seconds: f64,
    gone: f64,
    goes: f64,
    heard_later_by: f64,
    rings_on: bool,
    arriving: Arriving,
    revs: Option<Revs>,
    level: Level,
    voice: Option<VoiceId>,
}

type Mirrors = [Option<Mirrored>; MOST_REFLECTIONS];

#[derive(Clone, Copy, Debug)]
struct Carried {
    reached: Reached,
    mirrored: Mirrors,
}

impl Carried {
    const OPEN: Self = Self {
        reached: Reached::OPEN,
        mirrored: [None; MOST_REFLECTIONS],
    };
}

struct Wanted {
    of: Entity,
    by: String,
    said: Sound,
    sound: Sound,
    at: DVec3,
    ahead: Vec3,
    spread: f32,
    moves_as: Option<DVec3>,
    sent: Option<f64>,
    passes: Bands,
    is_of_a_storm: bool,
    rings_on: bool,
}

#[derive(Clone, Copy)]
struct Passing {
    in_the_world: f64,
    pace: f64,
    really: f64,
    is_still: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct OnASheet {
    pub of: Entity,
    pub sound: Sound,
    pub at: DVec3,
}

fn takes_the_nearest_places(world: &mut World, ears: DVec3, wanted: &mut [Wanted]) {
    lines_are_laid(world, wanted.iter().map(|one| (one.of, &one.sound)));

    for one in wanted {
        let nearest = Stretched::of(world, one.of, &one.sound)
            .and_then(|stretched| stretched.heard_by(world, ears));

        if let Some(nearest) = nearest {
            one.moves_as = Some(one.at);
            one.at = nearest.at;
            one.spread = nearest.spread;
        }
    }
}

pub(crate) fn falls_of(sound: &Sound) -> Option<Falls> {
    let carries = sound.carries?;

    Some(if sound.falls == FALLS[1] {
        Falls::Evenly {
            across: sound.across,
            carries,
        }
    } else {
        Falls::Naturally { carries }
    })
}

fn ahead_of(standing: &Standing) -> Vec3 {
    standing.toward(Vec3::NEG_Z)
}

struct Asked<'a> {
    of: Entity,
    sound: &'a Sound,
    at: DVec3,
    past: Entity,
    stands: Stands,
    was: Option<Reached>,
}

#[derive(Default)]
struct Heeded {
    ended: Vec<(Entity, Ended)>,
    sent: Vec<Entity>,
    from_sheets: Vec<(Entity, Sounding)>,
    voiced: Vec<Voiced>,
    turned: Vec<(Entity, u32)>,
    heads: Vec<(Entity, f64, String)>,
    sought: Vec<Entity>,
    taken_up: Vec<Entity>,
}

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Cued {
    pub of: Entity,
    pub by: String,
    pub said: Sound,
    pub sound: Sound,
    pub at: DVec3,
    pub seconds: f64,
}

fn has_ended(ended: &[(Entity, Ended)], of: Entity) -> bool {
    ended.iter().any(|(one, _)| *one == of)
}

struct Told<'a> {
    world: &'a World,
    ears: DVec3,
    of: Entity,
    sound: &'a Sound,
    at: DVec3,
}

fn tells(
    telling: &mut Option<Box<Telling>>,
    Told {
        world,
        ears,
        of,
        sound,
        at,
    }: Told<'_>,
    why_not: Option<WhyNot>,
    finishes: impl FnOnce(HeardSound) -> HeardSound,
) {
    let Some(telling) = telling else {
        return;
    };

    let row = HeardSound::silent(world, of, &sound.file, WhyNot::NotPlaying);
    let row = HeardSound { why_not, ..row };
    let row = if sound.everywhere {
        row
    } else {
        row.standing(at, ears)
    };

    telling.takes(finishes(row));
}

struct Audible<'a> {
    of: Entity,
    said: &'a Sound,
    piece: Piece,
    loops: bool,
    heard: Heard,
}

fn keeps_within_their_bounds(
    telling: &mut Option<Box<Telling>>,
    loudest_first: &mut Vec<Audible<'_>>,
) {
    let mut ringing: HashMap<&str, u32> = HashMap::new();

    loudest_first.retain(|one| {
        let of_its_file = ringing.entry(&one.said.file).or_default();
        let is_let = one.said.at_once == 0 || *of_its_file < one.said.at_once;

        *of_its_file += u32::from(is_let);

        if let Some(telling) = telling.as_mut().filter(|_| !is_let) {
            let most = one.said.at_once;

            telling.shuts_off(one.of, WhyNot::AtOnce { most });
        }

        is_let
    });
}

pub struct Sounds {
    voices: Voices,
    pieces: HashMap<String, Held>,
    spoken: HashMap<String, Arc<Spoken>>,
    begins_after: HashMap<String, f64>,
    heard_in: HeardIn,
    also: AlsoHeardIn,
    in_step: HashSet<String>,
    going_over: HashSet<String>,
    mouthings: HashMap<String, Arc<Mouthing>>,
    mouthings_of_films: HashMap<String, (Piece, Arc<Mouthing>)>,
    voiced_by_films: Vec<Voiced>,
    says: Sender<WasRead>,
    said: Receiver<WasRead>,
    playing: HashMap<Entity, Playing>,
    at_rest: HashSet<Entity>,
    from_sheets: HashMap<Entity, Arriving>,
    barred: Barred,
    room: Option<Room>,
    depths: Depths,
    flooded: Flooded,
    ringing: Ringing,
    has_a_sink: bool,
    has_treated: bool,
    thunders: HashMap<Entity, u64>,
    turn: u64,
    eye: Eye,
    written_again: Receiver<String>,
    rang: Rang,
    lengths_are_stale: bool,
    telling: Option<Box<Telling>>,
}

pub(crate) struct Recorded {
    file: files::Opened,
    begins_at: u64,
}

impl Read for Recorded {
    fn read(&mut self, into: &mut [u8]) -> io::Result<usize> {
        self.file.read(into)
    }
}

impl Seek for Recorded {
    fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
        let to = match to {
            SeekFrom::Start(at) => SeekFrom::Start(at.saturating_add(self.begins_at)),
            to => to,
        };
        let at = self.file.seek(to)?;

        if at < self.begins_at {
            self.file.seek(SeekFrom::Start(self.begins_at))?;

            return Err(io::ErrorKind::InvalidInput.into());
        }

        Ok(at - self.begins_at)
    }
}

impl MediaSource for Recorded {
    fn is_seekable(&self) -> bool {
        true
    }

    fn byte_len(&self) -> Option<u64> {
        self.file.length().ok()?.checked_sub(self.begins_at)
    }
}

pub(crate) fn recorded_at(path: &Path) -> io::Result<Box<dyn MediaSource>> {
    let SoundKept {
        file, begins_at, ..
    } = SoundKept::at(path)?;

    Ok(Box::new(Recorded { file, begins_at }))
}

fn read_or_said(
    voices: &Voices,
    file: &str,
    (heard_in, goes_in_step): (HeardIn, bool),
) -> Option<voices::Heard> {
    match voices.read(file, heard_in, goes_in_step) {
        Ok(heard) => {
            tracing::info!(file, piece = ?heard.piece, "read a sound");

            Some(heard)
        }

        Err(error) => {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                file,
                "a sound is left out"
            );

            None
        }
    }
}

pub(crate) fn whose_turn(world: &World, of: Entity, sound: &Sound) -> String {
    world
        .get::<Id>(of)
        .filter(|_| world.get::<GoesWhenHeard>(of).is_none())
        .map_or_else(|| sound.file.clone(), ToString::to_string)
}

fn settles(world: &mut World, heeded: Heeded) {
    let Heeded {
        ended,
        sent,
        turned,
        heads,
        sought,
        taken_up,
        ..
    } = heeded;

    for (of, seconds, file) in heads {
        stands_in_the_world(world, of, seconds, file);
    }

    for of in sought {
        if let Some(mut head) = world.get_mut::<SoundHead>(of) {
            head.sought = None;
        }
    }

    for of in taken_up {
        world.entity_mut(of).remove::<(FadesFrom, Ended)>();
    }

    for of in sent {
        world.entity_mut(of).remove::<SentTo>();
    }

    for (of, turn) in turned {
        if world
            .get::<Sound>(of)
            .is_some_and(|sound| sound.turn != turn)
            && let Some(mut sound) = world.get_mut::<Sound>(of)
        {
            sound.turn = turn;
        }
    }

    for (of, why) in ended {
        if world.get::<GoesWhenHeard>(of).is_some() {
            world.despawn(of);
        } else {
            world.entity_mut(of).remove::<(SoundHead, FadesFrom)>();
            world.entity_mut(of).insert(why);

            if let Some(mut sound) = world.get_mut::<Sound>(of)
                && sound.plays
            {
                sound.plays = false;
                sound.is_over_for_this_turn();

                if sound.stops_faded {
                    sound.forgets_its_fading();
                }
            }
        }
    }
}

fn stands_in_the_world(world: &mut World, of: Entity, seconds: f64, file: String) {
    if let Some(mut head) = world.get_mut::<SoundHead>(of) {
        head.seconds = seconds;
        head.file = file;
    } else if let Ok(mut entity) = world.get_entity_mut(of) {
        entity.insert(SoundHead {
            seconds,
            sought: None,
            file,
        });
    }
}

fn held(piece: Option<Piece>) -> Held {
    piece.map_or(Held::Missing, Held::Here)
}

fn share(passed: f64, over: f64) -> f64 {
    1.0 - (-passed / over).exp()
}

fn toward(was: Bands, is: Bands, by: f32) -> Bands {
    was.plus(is.plus(was.scaled(-1.0)).scaled(by))
}

fn is_told_by_the_walls(sound: &Sound, at: DVec3, ears: &Ears) -> bool {
    let away = at.distance(ears.at);

    !sound.everywhere
        && away < WALLS_MATTER_WITHIN
        && falls_of(sound).is_none_or(|falls| falls.kept_at(away as f32) > 0.0)
}

fn stands(sound: &Sound) -> Stands {
    if sound.everywhere {
        Stands::of_all_around(&sound.everywhere_in)
    } else {
        Stands::WhereItIs
    }
}

fn loudest_first(
    asked: &[(Asked<'_>, Option<Sided>)],
    ears: &Ears,
    (volumes, groups, flooded): (&Volumes, &SoundGroups, &Flooded),
) -> HashMap<Entity, usize> {
    let mut told: Vec<(f64, Entity)> = asked
        .iter()
        .filter(|(one, _)| is_told_by_the_walls(one.sound, one.at, ears))
        .map(|(one, sided)| {
            let away = one.at.distance(ears.at).max(f64::from(one.sound.across));
            let share = volumes.share(groups.of_the_five(&one.sound.group));

            let turned_to = f64::from(share) / away.max(f64::EPSILON);
            let lost = sided.map_or(0.0, |sided| flooded.parts(sided).decibels_lost());

            let loud = f64::from(one.sound.decibels - lost) + 20.0 * turned_to.log10();

            (loud, one.of)
        })
        .collect();

    told.sort_by(|(one, of), (other, by)| other.total_cmp(one).then(of.cmp(by)));
    told.into_iter()
        .enumerate()
        .map(|(rank, (_, of))| (of, rank))
        .collect()
}

fn carried(
    medium: Medium,
    hearing: &Hearing<'_>,
    from: DVec3,
    ears: DVec3,
    around_the_ears: Option<&[Option<Face>; MOST_REFLECTIONS]>,
) -> (Carried, Vec<Stopped>) {
    let (reached, met) = reached_and_met(medium, hearing, from, ears);

    let carried = Carried {
        reached,
        mirrored: around_the_ears.map_or([None; MOST_REFLECTIONS], |faces| {
            mirrored(medium, hearing, from, ears, faces)
        }),
    };

    (carried, met)
}

fn is_looked_at_again(of: Entity, rank: usize, turn: u64) -> bool {
    let is_its_turn = (u64::from(of.index_u32()) + turn).is_multiple_of(FRAMES_BETWEEN_TWO_LOOKS);

    rank < MOST_VOICES || is_its_turn
}

fn goes_toward(
    was: Option<Mirrored>,
    is: Option<Mirrored>,
    moved: f64,
    by: f32,
) -> Option<Mirrored> {
    let is_the_same_wall =
        |was: &Mirrored, is: &Mirrored| was.at.distance(is.at) <= moved + AS_FAR_AS_ONE_WALL_MOVES;

    match (was, is) {
        (Some(was), Some(is)) if is_the_same_wall(&was, &is) => Some(Mirrored {
            kept: toward(was.kept, is.kept, by),
            ..is
        }),

        (Some(was), _) => Some(Mirrored {
            kept: toward(was.kept, Bands::SHUT, by),
            ..was
        })
        .filter(|mirrored| mirrored.kept.loudness() > NOTHING_HEARD_OF_IT),

        (None, is) => is.map(|is| Mirrored {
            kept: toward(Bands::SHUT, is.kept, by),
            ..is
        }),
    }
}

impl Default for Arriving {
    fn default() -> Self {
        Self {
            was: None,
            moved_from: None,
            nears: 0.0,
            passes: Bands::OPEN,
            bent: None,
            reached: None,
            stood: None,
            mirrored: [None; MOST_REFLECTIONS],
            sided: None,
        }
    }
}

impl Arriving {
    fn follows(&mut self, Carried { reached, mirrored }: Carried, at: DVec3, passed: f64) {
        self.reached = Some(reached);

        let Some(stood) = self.stood.replace(at) else {
            self.passes = reached.passes;
            self.bent = reached.bent;
            self.mirrored = mirrored;

            return;
        };
        let by = share(passed, A_WALL_IS_HEARD_OVER) as f32;
        let moved = stood.distance(at);

        for (was, is) in self.mirrored.iter_mut().zip(mirrored) {
            *was = goes_toward(*was, is, moved, by);
        }

        self.passes = toward(self.passes, reached.passes, by);
        self.bent = match (self.bent, reached.bent) {
            (Some(was), Some(is)) => Some(Bent {
                kept: toward(was.kept, is.kept, by),
                ..is
            }),
            (None, Some(is)) => Some(Bent {
                kept: toward(Bands::SHUT, is.kept, by),
                ..is
            }),
            (Some(was), None) => Some(Bent {
                kept: toward(was.kept, Bands::SHUT, by),
                ..was
            })
            .filter(|bent| bent.kept.loudness() > NOTHING_HEARD_OF_IT),
            (None, None) => None,
        };
    }

    fn closes_in(
        &mut self,
        (at, moves_as): (DVec3, Option<DVec3>),
        ears: &Ears,
        passed: f64,
    ) -> f64 {
        let Some(moves_as) = moves_as else {
            let distance = at.distance(ears.at);

            self.moved_from = None;

            return self
                .was
                .replace(distance)
                .map_or(0.0, |was| (was - distance) / passed);
        };
        let toward_the_ears = (ears.at - at).normalize_or_zero();

        self.was = None;

        self.moved_from
            .replace(moves_as)
            .map_or(0.0, |from| (moves_as - from).dot(toward_the_ears) / passed)
    }

    fn sounding(
        &mut self,
        sound: &Sound,
        (at, ahead, spread, moves_as): (DVec3, Vec3, f32, Option<DVec3>),
        ears: &Ears,
        (carried, room): (Carried, Option<Room>),
        (sided, flooded): (Option<Sided>, &Flooded),
        passed: f64,
    ) -> Sounding {
        if passed > 0.0 {
            let nears = self.closes_in((at, moves_as), ears, passed);

            self.nears += (nears - self.nears) * share(passed, SPEED_IS_HEARD_OVER);
        }

        self.follows(carried, at, passed);
        self.sided = match (self.sided, sided) {
            (Some(was), Some(is)) => Some(was.glides_toward(is, passed)),
            (_, sided) => sided,
        };

        let reaches_the_room = self
            .bent
            .map_or(0.0, |bent| bent.kept.loudness())
            .max(self.passes.loudness());
        let sent = if sound.everywhere {
            0.0
        } else {
            room.map_or(0.0, |room| room.sent) * reaches_the_room
        };

        Sounding {
            at,
            decibels: sound.decibels,
            pitch: sound.pitch,
            across: sound.across,
            is_everywhere: sound.everywhere,
            comes_nearer: if sound.passes_by { self.nears } else { 0.0 },
            passes: self.passes,
            bent: self.bent,
            sent,
            mirrored: self.mirrored,
            parted: self.sided.map(|sided| flooded.parts(sided)),
            faces: Faces::of(ahead, sound.narrows_to, sound.behind),
            spread,
            falls: falls_of(sound),
        }
    }
}

impl Playing {
    fn of(wanted: &Wanted) -> Self {
        Self {
            named: wanted.said.file.clone(),
            turn: wanted.said.turn,
            file: wanted.sound.file.clone(),
            seconds: 0.0,
            gone: 0.0,
            goes: 0.0,
            heard_later_by: 0.0,
            rings_on: wanted.rings_on,
            arriving: Arriving::default(),
            revs: None,
            level: Level::begun(&wanted.sound, None),
            voice: None,
        }
    }

    fn begun(world: &World, wanted: &Wanted) -> Self {
        let fades_from = world.get::<FadesFrom>(wanted.of).copied();

        Self {
            level: Level::begun(&wanted.sound, fades_from),
            ..Self::of(wanted)
        }
    }

    fn takes_what_is_asked(
        &mut self,
        world: &World,
        of: Entity,
        sound: &Sound,
        lasts: f64,
    ) -> bool {
        self.level.follows(sound);

        let Some(sought) = world.get::<SoundHead>(of).and_then(|head| head.sought) else {
            return false;
        };

        self.seconds = if sound.loops {
            sought % lasts
        } else {
            sought.min(lasts)
        };
        self.gone = self.seconds;
        self.heard_later_by = 0.0;

        true
    }

    fn sent_to(wanted: &Wanted, seconds: f64) -> Self {
        Self {
            seconds,
            gone: seconds,
            ..Self::of(wanted)
        }
    }

    fn goes_by(&mut self, seconds: f64) {
        self.seconds += seconds;
        self.gone += seconds;
    }

    fn goes_on_as(&self, wanted: &Wanted) -> bool {
        self.is_of(&wanted.said) && self.rings_on == wanted.rings_on
    }

    fn is_heard_in_another_language(&mut self, times_as_long: f64) {
        self.seconds *= times_as_long;
        self.heard_later_by = 0.0;
    }

    fn is_of(&self, sound: &Sound) -> bool {
        self.named == sound.file && self.turn == sound.turn
    }

    fn follows_what_is_heard(&mut self, heard_at: Option<f64>, wraps_at: Option<f64>, passed: f64) {
        let later_by = heard_at.map_or(0.0, |heard_at| heard_at - self.seconds);
        let later_by = wraps_at.map_or(later_by, |lasts| {
            later_by - (later_by / lasts).round() * lasts
        });
        let is_off_by = later_by - self.heard_later_by;

        self.heard_later_by += if is_off_by.abs() > LIPS_JUMP_TO_WHAT_IS_HEARD_FROM {
            is_off_by
        } else {
            is_off_by * share(passed, LIPS_GLIDE_TO_WHAT_IS_HEARD_OVER)
        };
    }

    fn revs_toward(&mut self, sound: &Sound, wanted: Revs, passed: f64) -> Sound {
        let revs = self.revs.map_or(wanted, |was| {
            was.toward(wanted, share(passed, SECONDS_AN_ENGINE_GLIDES_OVER) as f32)
        });

        self.revs = Some(revs);

        Sound {
            pitch: sound.pitch * revs.pitch,
            decibels: sound.decibels - revs.quieter_by,
            ..sound.clone()
        }
    }
}

impl Sounds {
    fn every_mouthing(&self) -> impl Iterator<Item = &Arc<Mouthing>> {
        let of_films = self
            .mouthings_of_films
            .values()
            .map(|(_, mouthing)| mouthing);

        self.mouthings.values().chain(of_films)
    }

    pub fn bytes(&self) -> u64 {
        let of_mouths: usize = self.every_mouthing().map(|mouthing| mouthing.bytes()).sum();
        let of_pieces: usize = self
            .pieces
            .values()
            .map(|held| match held {
                Held::Here(piece) => piece.bytes(),
                Held::Reading | Held::Missing => 0,
            })
            .sum();

        (of_pieces + of_mouths) as u64
    }

    pub fn within(roots: Roots, watcher: &Watcher) -> Self {
        let (says, said) = channel();
        let (eye, written_again) = watcher.eye();

        Self {
            voices: Voices::within(roots, eye.clone()),
            pieces: HashMap::new(),
            spoken: HashMap::new(),
            begins_after: HashMap::new(),
            heard_in: HeardIn::default(),
            also: AlsoHeardIn::default(),
            in_step: HashSet::new(),
            going_over: HashSet::new(),
            mouthings: HashMap::new(),
            mouthings_of_films: HashMap::new(),
            voiced_by_films: Vec::new(),
            says,
            said,
            playing: HashMap::new(),
            at_rest: HashSet::new(),
            from_sheets: HashMap::new(),
            barred: Barred::default(),
            room: None,
            depths: Depths::default(),
            flooded: Flooded::default(),
            ringing: Ringing::default(),
            has_a_sink: false,
            has_treated: false,
            thunders: HashMap::new(),
            turn: 0,
            eye,
            written_again,
            rang: Rang::default(),
            lengths_are_stale: false,
            telling: None,
        }
    }

    pub fn kept_in(self, library: PathBuf) -> Self {
        Self {
            voices: self.voices.kept_in(library),
            ..self
        }
    }

    pub(crate) fn begins_after(&self, file: &str) -> f64 {
        self.begins_after.get(file).copied().unwrap_or_default()
    }

    pub fn bring(&mut self, files: &HashSet<String>) {
        for file in files {
            self.eye.on(file);
        }

        let (voices, heard_in) = (&self.voices, self.heard_in);

        let read: Vec<WasRead> = files
            .par_iter()
            .map_init(
                || span("read sounds"),
                |_, file| WasRead {
                    file: file.clone(),
                    heard: read_or_said(voices, file, (heard_in, false)),
                },
            )
            .collect();

        for WasRead { file, heard } in read {
            self.holds(file, heard);
        }
    }

    fn holds(&mut self, file: String, heard: Option<voices::Heard>) {
        let begins_after = heard.as_ref().map_or(0.0, |heard| heard.begins_after);
        let (piece, spoken) = heard.map_or((None, None), |heard| (Some(heard.piece), heard.spoken));

        if begins_after > 0.0 {
            self.begins_after.insert(file.clone(), begins_after);
        } else {
            self.begins_after.remove(&file);
        }

        match spoken {
            Some(spoken) => self.spoken.insert(file.clone(), spoken),
            None => self.spoken.remove(&file),
        };

        self.mouthings.remove(&file);
        self.pieces.insert(file, held(piece));
        self.lengths_are_stale = true;
    }

    fn tells_how_long_they_last(&mut self, world: &mut World) {
        if !self.lengths_are_stale && world.contains_resource::<Lengths>() {
            return;
        }

        let lengths = self
            .pieces
            .keys()
            .filter_map(|file| Some((file.clone(), self.lasts_of(file)?)))
            .collect();

        world.insert_resource(Lengths(lengths));
        self.lengths_are_stale = false;
    }

    pub fn is_heard_in(&mut self, heard_in: HeardIn) {
        if heard_in == self.heard_in {
            return;
        }

        self.heard_in = heard_in;

        let heard_otherwise: Vec<String> = self
            .spoken
            .iter()
            .filter(|(_, spoken)| !spoken.is_as_asked(heard_in))
            .map(|(file, _)| file.clone())
            .collect();

        for file in heard_otherwise {
            self.goes_over_to_what_is_asked(file);
        }
    }

    fn follows_the_languages(&mut self, world: &World) {
        let also = world.get_resource::<AlsoHeardIn>();

        if also != Some(&self.also) {
            self.also = also.cloned().unwrap_or_default();
            self.lengths_are_stale = true;
        }

        self.is_heard_in(voices_asked_for_in(world));
    }

    pub fn languages(&self) -> BTreeSet<Language> {
        self.spoken
            .values()
            .flat_map(|spoken| spoken.languages())
            .collect()
    }

    pub(crate) fn heard_in_of(&self, file: &str) -> Option<Language> {
        self.spoken.get(file)?.heard_in
    }

    pub(crate) fn spoken(&self, file: &str) -> Option<&Arc<Spoken>> {
        self.spoken.get(file)
    }

    fn piece(&mut self, file: &str) -> Option<Piece> {
        let made_here: Option<fn() -> Option<Piece>> = match file {
            "" => Some(engine::hum),
            RAIN_MADE_HERE => Some(storm::rain),
            THUNDER_MADE_HERE => Some(storm::thunder),
            _ => None,
        };

        if let Some(made) = made_here
            && !self.pieces.contains_key(file)
        {
            self.pieces.insert(file.to_owned(), held(made()));
        }

        match self.pieces.get(file) {
            Some(Held::Here(piece)) => Some(piece.clone()),
            Some(Held::Reading | Held::Missing) => None,

            None => {
                self.pieces.insert(file.to_owned(), Held::Reading);
                self.eye.on(file);
                self.sends_for(file.to_owned());

                None
            }
        }
    }

    fn mouthing_of_a_film(&mut self, file: &str, sound: &Piece) -> Arc<Mouthing> {
        if let Some((heard, mouthing)) = self.mouthings_of_films.get(file)
            && heard.is_the_very(sound)
        {
            return Arc::clone(mouthing);
        }

        let mouthing = Arc::new(Mouthing::of(sound));

        self.mouthings_of_films
            .insert(file.to_owned(), (sound.clone(), Arc::clone(&mouthing)));

        mouthing
    }

    fn mouthing(&mut self, voiced: &Voiced) -> Option<Arc<Mouthing>> {
        let mouthing = if let Some(sound) = &voiced.of_a_film {
            self.mouthing_of_a_film(&voiced.file, sound)
        } else {
            let Some(Held::Here(piece)) = self.pieces.get(&voiced.file) else {
                return None;
            };

            Arc::clone(
                self.mouthings
                    .entry(voiced.file.clone())
                    .or_insert_with(|| Arc::new(Mouthing::of(piece))),
            )
        };

        while let Some(section) = mouthing.asks_for(voiced.seconds) {
            let mouthing = Arc::clone(&mouthing);

            rayon::spawn(move || {
                let _works_out = span("tell lips from a voice");

                mouthing.works_out(section);
            });
        }

        Some(mouthing)
    }

    pub(crate) fn is_also_voiced_by(&mut self, films: Vec<Voiced>) {
        self.voiced_by_films = films;
    }

    pub(crate) fn moves_the_lips_of_who_says(
        &mut self,
        world: &mut World,
        voiced: &[Voiced],
        passed: f64,
    ) {
        faces_hear(world, voiced, passed, |voiced| self.mouthing(voiced));
    }

    fn sends_for(&self, file: String) {
        let (voices, says) = (self.voices.clone(), self.says.clone());
        let asked = (self.heard_in, self.in_step.contains(&file));

        rayon::spawn(move || {
            let _reads = span("read a sound");
            let heard = read_or_said(&voices, &file, asked);

            says.send(WasRead { file, heard }).ok();
        });
    }

    fn goes_over_to_what_is_asked(&mut self, file: String) {
        if self.going_over.insert(file.clone()) {
            self.sends_for(file);
        }
    }

    pub fn read_again_what_was_written_again(&mut self) {
        let written_again: HashSet<String> = self.written_again.try_iter().collect();

        for written in &written_again {
            if let Some(folder) = self.voices.forgets_what_lies_in(written) {
                self.looks_again_beside_what_lies_in(&folder);
            }

            let is_beside: Vec<String> = self
                .spoken
                .iter()
                .filter(|(_, spoken)| spoken.files().any(|file| file == written))
                .map(|(file, _)| file.clone())
                .collect();

            for file in is_beside {
                self.sends_for(file);
            }

            if self.pieces.contains_key(written) {
                self.sends_for(written.clone());
            }
        }
    }

    fn looks_again_beside_what_lies_in(&self, folder: &str) {
        for file in self
            .pieces
            .keys()
            .filter(|file| voices::folder_of(file) == folder)
        {
            let there = self.voices.beside(file);
            let is_as_it_was = match self.spoken.get(file) {
                Some(spoken) => spoken.files().eq(there.values().map(String::as_str)),
                None => there.is_empty(),
            };

            if !is_as_it_was {
                self.sends_for(file.clone());
            }
        }
    }

    pub(crate) fn lasts_of(&self, file: &str) -> Option<f64> {
        let Held::Here(piece) = self.pieces.get(file)? else {
            return None;
        };

        Some(match self.spoken.get(file) {
            Some(spoken) if !self.also.others.is_empty() => {
                spoken.lasts_for_all(self.heard_in, &self.also)
            }

            _ => piece.lasts().as_secs_f64(),
        })
    }

    pub(crate) fn came(&mut self, file: &str) -> Option<Option<Piece>> {
        if !self.in_step.contains(file) {
            self.in_step.insert(file.to_owned());
        }

        if self
            .spoken
            .get(file)
            .is_some_and(|spoken| !spoken.is_in_step())
        {
            self.goes_over_to_what_is_asked(file.to_owned());

            return None;
        }

        let piece = self.piece(file);

        match self.pieces.get(file) {
            Some(Held::Reading) | None => None,
            Some(Held::Here(_) | Held::Missing) => Some(piece),
        }
    }

    pub(crate) fn asks_for(&mut self, file: &str) {
        let _will_be_read = self.piece(file);
    }

    pub(crate) fn asks_for_every_file_of(&mut self, sound: &Sound) {
        for file in sound.files().each() {
            self.asks_for(file);
        }
    }

    fn come_to(&mut self, by: &str, sound: &Sound, seconds: f64) -> Come {
        let files = sound.files();
        let as_it_is_named = |file: &str| Come {
            sound: sound.as_heard(by, file),
            turn: sound.turn,
            seconds,
        };

        if !files.is_several() {
            return as_it_is_named(&sound.file);
        }

        self.asks_for_every_file_of(sound);

        let is_being_read = files
            .each()
            .find(|file| matches!(self.pieces.get(*file), Some(Held::Reading)));

        if let Some(file) = is_being_read {
            return as_it_is_named(file);
        }

        sound
            .come_to(by, seconds, |file| self.lasts_of(file))
            .unwrap_or_else(|| as_it_is_named(files.each().next().unwrap_or_default()))
    }

    fn as_it_is_heard(&mut self, of: Entity, by: &str, sound: &Sound) -> Sound {
        match self.playing.get(&of) {
            Some(playing) if playing.is_of(sound) => sound.as_heard(by, &playing.file),
            _ => self.come_to(by, sound, 0.0).sound,
        }
    }

    pub(crate) fn cued(
        &mut self,
        (of, by): (Entity, String),
        said: &Sound,
        at: DVec3,
        seconds: f64,
    ) -> Cued {
        let Come {
            sound,
            turn,
            seconds,
        } = self.come_to(&by, said, seconds);

        Cued {
            of,
            by,
            said: Sound {
                turn,
                ..said.clone()
            },
            sound,
            at,
            seconds,
        }
    }

    pub(crate) fn wait_for_what_is_being_read(&mut self) {
        let is_reading = |held: &Held| matches!(held, Held::Reading);

        while self.pieces.values().any(is_reading) || !self.going_over.is_empty() {
            let Ok(read) = self.said.recv_timeout(LONGEST_READING) else {
                break;
            };

            self.takes([read], None);
        }

        self.every_mouthing()
            .for_each(|mouthing| mouthing.waits_for_what_was_asked());
    }

    pub(crate) fn takes_what_was_read(&mut self, desk: Option<&mut Desk>) {
        let read: Vec<WasRead> = self.said.try_iter().collect();

        self.takes(read, desk);
    }

    fn takes(&mut self, read: impl IntoIterator<Item = WasRead>, mut desk: Option<&mut Desk>) {
        for WasRead { file, heard } in read {
            self.going_over.remove(&file);

            let before = match self.pieces.get(&file) {
                Some(Held::Here(piece)) => Some(piece.lasts().as_secs_f64()),
                Some(Held::Reading | Held::Missing) | None => None,
            };
            let goes_on_as_it_was = heard.is_none() && before.is_some();

            if goes_on_as_it_was {
                continue;
            }

            let spoken = heard.as_ref().and_then(|heard| heard.spoken.as_deref());
            let is_no_longer_asked_for =
                spoken.is_some_and(|spoken| !spoken.is_as_asked(self.heard_in));

            if is_no_longer_asked_for {
                self.goes_over_to_what_is_asked(file);

                continue;
            }

            let heard_in = spoken.and_then(|spoken| spoken.heard_in);
            let was_heard_in = self.spoken.get(&file).and_then(|spoken| spoken.heard_in);

            let times_as_long = heard
                .as_ref()
                .zip(before)
                .filter(|_| heard_in != was_heard_in)
                .map(|(heard, before)| heard.piece.lasts().as_secs_f64() / before);

            let of_the_file = self
                .playing
                .values_mut()
                .filter(|playing| playing.file == file);

            for playing in of_the_file {
                if let Some(times_as_long) = times_as_long {
                    playing.is_heard_in_another_language(times_as_long);
                }

                if let Some(voice) = playing.voice.take()
                    && let Some(desk) = &mut desk
                {
                    desk.leave(voice);
                }
            }

            self.holds(file, heard);
        }
    }

    pub(crate) fn decibels_lost_to_captions(&self, of: Entity) -> f32 {
        let sided = self
            .playing
            .get(&of)
            .map(|playing| &playing.arriving)
            .or_else(|| self.from_sheets.get(&of))
            .and_then(|arriving| arriving.sided);

        sided
            .filter(|_| self.has_a_sink)
            .map_or(0.0, |sided| self.flooded.decibels_lost_to_captions(sided))
    }

    pub(crate) fn speaking(&self, world: &World) -> Vec<Speaking> {
        self.playing
            .iter()
            .filter_map(|(of, playing)| {
                let sound = world.get::<Sound>(*of)?;
                let at = world.get::<Standing>(*of)?.at;

                if world.get::<VoiceOfAStory>(*of).is_some() {
                    return None;
                }

                let is_heard = sound.plays || playing.rings_on;

                if !is_heard || sound.file != playing.named || sound.file.is_empty() {
                    return None;
                }

                let heard = if sound.everywhere {
                    HeardFrom::Everywhere
                } else {
                    let by = whose_turn(world, *of, sound);

                    let heard_from = playing
                        .arriving
                        .stood
                        .filter(|_| Stretched::of(world, *of, sound).is_some());

                    HeardFrom::At {
                        at: heard_from.unwrap_or(at),
                        decibels: sound.as_heard(&by, &playing.file).decibels + sound.faded_by
                            - self.decibels_lost_to_captions(*of),
                        falls: falls_of(sound),
                    }
                };

                Some(Speaking {
                    file: playing.file.clone(),
                    seconds: playing.seconds,
                    heard,
                    heard_in: self.heard_in_of(&playing.file),
                    spoken: self.spoken.get(&playing.file).cloned(),
                    begins_after: self.begins_after(&playing.file),
                })
            })
            .collect()
    }

    pub(crate) fn lets_its_voices_go(&mut self, desk: Option<&mut Desk>) {
        self.has_treated = false;

        let voices: Vec<_> = self
            .playing
            .values_mut()
            .filter_map(|playing| playing.voice.take())
            .collect();

        if let Some(desk) = desk {
            for voice in voices {
                desk.leave(voice);
            }
        }
    }

    pub(crate) fn is_told_of(&mut self, is_told: bool) {
        if !is_told {
            self.telling = None;
        } else if self.telling.is_none() {
            self.telling = Some(Box::default());
        }
    }

    pub(crate) fn telling_mut(&mut self) -> Option<&mut Telling> {
        self.telling.as_deref_mut()
    }

    pub fn told(&self) -> &[HeardSound] {
        self.telling.as_deref().map_or(&[], Telling::rows)
    }

    fn finds_what_goes_on_once_woken(&mut self, world: &World) {
        let goes_on_once_woken = |of: Entity, playing: &Playing| {
            is_out_of_play(world, of)
                && world
                    .get::<Sound>(of)
                    .is_some_and(|sound| sound.plays && playing.is_of(sound))
        };

        self.at_rest = self
            .playing
            .iter()
            .filter(|(of, playing)| goes_on_once_woken(**of, playing))
            .map(|(of, _)| *of)
            .collect();
    }

    pub fn fall_silent(&mut self, desk: Option<&mut Desk>) {
        if let Some(telling) = &mut self.telling {
            telling.begins();
        }

        self.from_sheets.clear();
        self.flooded = Flooded::default();
        self.has_treated = false;

        let voices = self
            .playing
            .drain()
            .filter_map(|(_, playing)| playing.voice);

        if let Some(desk) = desk {
            voices.for_each(|voice| {
                desk.leave(voice);
            });
            desk.lets_ringing_rest(true);
        }
    }

    pub fn hear(
        &mut self,
        world: &mut World,
        mut desk: Option<&mut Desk>,
        (ears, volume): (&Ears, f32),
        on_sheets: &[OnASheet],
        really_passed: Duration,
    ) -> Vec<(Entity, Sounding)> {
        self.has_a_sink = desk.is_some();
        self.follows_the_languages(world);
        self.takes_what_was_read(desk.as_deref_mut());
        self.finds_what_goes_on_once_woken(world);

        if let Some(desk) = &mut desk {
            desk.tidy();
        }

        self.barred.follows(world);

        let clock = *world.resource::<Clock>();
        let mut wanted = self.wanted(world);

        takes_the_nearest_places(world, ears.at, &mut wanted);
        wanted.extend(self.of_storms(world, ears));
        self.those_that_stopped_are_over(world, &wanted);

        self.tells_what_groups_do(world, desk.as_deref_mut(), volume);

        let passing = Passing {
            in_the_world: clock.passed.as_secs_f64(),
            pace: f64::from(clock.goes_at()),
            really: really_passed.as_secs_f64(),
            is_still: clock.is_paused,
        };

        self.takes_in_where_the_ears_are(world, ears, passing.in_the_world);
        self.tells_how_long_they_last(world);
        self.rang.goes_by(passing.in_the_world, passing.really);

        if let Some(telling) = &mut self.telling {
            telling.begins();
        }

        let mut heeded = self.heeds(world, desk, (ears, volume), (&wanted, on_sheets), passing);

        let from_sheets = take(&mut heeded.from_sheets);

        if let Some(telling) = &mut self.telling {
            telling.takes_what_does_not_sound(world, ears.at);
            telling.ends();
        }

        heeded.voiced.append(&mut self.voiced_by_films);
        self.moves_the_lips_of_who_says(world, &heeded.voiced, passing.in_the_world);
        settles(world, heeded);

        from_sheets
    }

    fn tells_what_groups_do(&mut self, world: &mut World, desk: Option<&mut Desk>, volume: f32) {
        if let Some(desk) = desk {
            desk.give_way(&ways_made(world));
            desk.treat(&treatments_made(world, volume), !self.has_treated);
            self.has_treated = true;
        }
    }

    fn takes_in_where_the_ears_are(&mut self, world: &mut World, ears: &Ears, passed: f64) {
        self.ringing = ringing_at(world, ears.at);
        self.depths = Depths::of(world);

        let are_under = self.depths.face_over(world, ears.at).is_some();

        self.flooded.follows(are_under, passed);
    }

    fn wanted(&mut self, world: &mut World) -> Vec<Wanted> {
        let mut sounding =
            world.query_filtered::<(Entity, &Sound, &Standing, Has<Engine>, Option<&SentTo>), Without<Storm>>();

        let sounding: Vec<(Entity, Sound, Standing, Option<f64>)> = sounding
            .iter(world)
            .filter(|(_, sound, _, is_an_engine, _)| {
                sound.plays && (*is_an_engine || !sound.file.is_empty())
            })
            .map(|(of, sound, standing, _, sent)| {
                let sent = sent.map(|SentTo(seconds)| *seconds);

                (of, sound.clone(), *standing, sent)
            })
            .collect();

        let rings_on = self.those_that_ring_on(world);

        sounding
            .into_iter()
            .map(|(of, said, standing, sent)| {
                let (at, ahead) = (standing.at, ahead_of(&standing));
                let by = whose_turn(world, of, &said);

                let Some(seconds) = sent else {
                    return Wanted {
                        sound: self.as_it_is_heard(of, &by, &said),
                        of,
                        by,
                        said,
                        at,
                        ahead,
                        spread: 0.0,
                        moves_as: None,
                        sent,
                        passes: Bands::OPEN,
                        is_of_a_storm: false,
                        rings_on: false,
                    };
                };
                let cued = self.cued((of, by), &said, at, seconds);

                Wanted {
                    of,
                    by: cued.by,
                    said: cued.said,
                    sent: Some(cued.seconds * f64::from(cued.sound.pitch)),
                    sound: cued.sound,
                    at,
                    ahead,
                    spread: 0.0,
                    moves_as: None,
                    passes: Bands::OPEN,
                    is_of_a_storm: false,
                    rings_on: false,
                }
            })
            .chain(rings_on)
            .collect()
    }

    fn those_that_ring_on(&self, world: &World) -> Vec<Wanted> {
        self.playing
            .iter()
            .filter_map(|(of, playing)| {
                let named = self.spoken.get(&playing.file)?.lasts_as_named();
                let sound = world.get::<Sound>(*of)?;

                let would_have_been_over =
                    playing.gone >= named - SECONDS_BEFORE_ITS_END_THAT_ARE_ITS_END;
                let goes_on_for_longer = self.lasts_of(&playing.file)? > named;
                let has_only_stopped = !sound.plays && !sound.loops && sound.file == playing.named;

                if is_out_of_play(world, *of)
                    || !would_have_been_over
                    || !goes_on_for_longer
                    || !has_only_stopped
                    || world.get::<IsCutShort>(*of).is_some()
                {
                    return None;
                }

                let said = Sound {
                    turn: playing.turn,
                    plays: true,
                    ..sound.clone()
                };
                let by = whose_turn(world, *of, &said);

                let standing = world.get::<Standing>(*of)?;

                Some(Wanted {
                    of: *of,
                    sound: said.as_heard(&by, &playing.file),
                    by,
                    said,
                    at: standing.at,
                    ahead: ahead_of(standing),
                    spread: 0.0,
                    moves_as: None,
                    sent: None,
                    passes: Bands::OPEN,
                    is_of_a_storm: false,
                    rings_on: true,
                })
            })
            .collect()
    }

    pub(crate) fn counts(&mut self, world: &mut World, passed: Duration) {
        self.follows_the_languages(world);
        self.finds_what_goes_on_once_woken(world);

        let clock = *world.resource::<Clock>();
        let wanted = self.wanted(world);

        self.those_that_stopped_are_over(world, &wanted);
        self.tells_how_long_they_last(world);
        self.rang
            .goes_by(clock.passed.as_secs_f64(), passed.as_secs_f64());

        let mut heeded = Heeded::default();

        for one in &wanted {
            if world.get::<Engine>(one.of).is_some() {
                continue;
            }

            let Some(lasts) = self.lasts_of(&one.sound.file) else {
                self.asks_for(&one.sound.file);

                continue;
            };

            let is_new = !self.playing.contains_key(&one.of);

            if is_new && one.sent.is_none() && !self.rang.lets_ring(&one.said) {
                let apart = one.said.apart;

                heeded.ended.push((one.of, Ended::TooSoon { apart }));

                continue;
            }

            let begins = || Playing::sent_to(one, one.sent.unwrap_or_default());
            let playing = self.playing.entry(one.of).or_insert_with(|| Playing {
                level: Playing::begun(world, one).level,
                ..begins()
            });

            if one.rings_on {
                playing.rings_on = true;
            }

            if one.sent.is_some() || !playing.goes_on_as(one) {
                *playing = Playing {
                    level: playing.level,
                    ..begins()
                };
            }

            if playing.takes_what_is_asked(world, one.of, &one.sound, lasts) {
                heeded.sought.push(one.of);
            }

            heeded.taken_up.push(one.of);

            if one.sent.is_some() {
                heeded.sent.push(one.of);
                heeded.turned.push((one.of, one.said.turn));
            }

            let pitch = f64::from(one.sound.pitch);
            let went = match (clock.is_paused, one.sound.everywhere) {
                (true, _) => 0.0,
                (false, true) => passed.as_secs_f64(),
                (false, false) => clock.passed.as_secs_f64(),
            };

            playing.goes_by(went * pitch);
            playing.level.goes_by(went);
            heeded
                .heads
                .push((one.of, playing.seconds, playing.file.clone()));

            if one.sound.stops_faded && playing.level.is_done() {
                heeded.ended.push((one.of, Ended::FadedOut));

                continue;
            }

            let over_by = (playing.seconds - lasts) / pitch;

            if over_by < 0.0 {
                continue;
            }

            if one.sound.loops {
                playing.seconds %= lasts;
            } else if one.said.loops
                && let Some((next, _)) = self.comes_round(one, over_by)
            {
                heeded.turned.push((one.of, next.turn));
            } else {
                heeded.ended.push((one.of, Ended::RanOut));
            }
        }

        let goes_on: HashSet<Entity> = wanted.iter().map(|one| one.of).collect();

        self.playing.retain(|of, _| {
            self.at_rest.contains(of) || goes_on.contains(of) && !has_ended(&heeded.ended, *of)
        });

        settles(world, heeded);
    }

    fn those_that_stopped_are_over(&self, world: &mut World, wanted: &[Wanted]) {
        let is_wanted: HashSet<Entity> = wanted
            .iter()
            .filter(|wanted| !wanted.rings_on)
            .map(|wanted| wanted.of)
            .collect();
        let mut counted = world.query_filtered::<Entity, With<TurnIsCounted>>();

        let counted: HashSet<Entity> = counted.iter(world).collect();

        for (of, playing) in &self.playing {
            if !is_wanted.contains(of)
                && !counted.contains(of)
                && let Some(sound) = world.get::<Sound>(*of)
                && !sound.plays
                && sound.is_told_apart()
                && playing.is_of(sound)
                && let Some(mut sound) = world.get_mut::<Sound>(*of)
            {
                sound.is_over_for_this_turn();
            }
        }

        for of in counted {
            world.entity_mut(of).remove::<TurnIsCounted>();
        }

        let stopped_fading: Vec<Entity> = world
            .query::<(Entity, &Sound)>()
            .iter(world)
            .filter(|(_, sound)| !sound.plays && sound.stops_faded)
            .map(|(of, _)| of)
            .collect();

        for of in stopped_fading {
            if let Some(mut sound) = world.get_mut::<Sound>(of) {
                sound.forgets_its_fading();
            }
        }

        let mut cut_short = world.query_filtered::<Entity, With<IsCutShort>>();

        let cut_short: Vec<Entity> = cut_short.iter(world).collect();

        for of in cut_short {
            world.entity_mut(of).remove::<IsCutShort>();
        }
    }

    fn of_storms(&mut self, world: &mut World, ears: &Ears) -> Vec<Wanted> {
        let storms: Vec<(Entity, Sound, Storm)> = world
            .query::<(Entity, &Sound, &Storm)>()
            .iter(world)
            .filter(|(_, sound, _)| sound.plays)
            .map(|(of, sound, storm)| (of, sound.clone(), storm.clone()))
            .collect();
        let open = self.room.map_or(1.0, |room| room.open);

        self.thunders
            .retain(|of, _| storms.iter().any(|(storm, ..)| storm == of));

        storms
            .into_iter()
            .filter_map(|(of, sound, storm)| {
                let stormy = storm.heard(world, &sound, (ears.at, open));
                let is_heard = stormy.as_ref().and_then(|stormy| stormy.thunder);
                let before = match is_heard {
                    Some(thunder) => self.thunders.insert(of, thunder.chance),
                    None => self.thunders.remove(&of),
                };

                let strikes = is_heard.filter(|thunder| before != Some(thunder.chance));
                let has_rolled_out = before.is_some() && (is_heard.is_none() || strikes.is_some());

                if has_rolled_out && let Some(mut sound) = world.get_mut::<Sound>(of) {
                    sound.is_over_for_this_turn();
                }

                let Stormy {
                    sound: said,
                    at,
                    passes,
                    ..
                } = stormy?;
                let turn = world.get::<Sound>(of)?.turn;

                let said = Sound { turn, ..said };
                let by = whose_turn(world, of, &said);

                Some(Wanted {
                    sound: self.as_it_is_heard(of, &by, &said),
                    of,
                    by,
                    said,
                    at,
                    ahead: Vec3::ZERO,
                    spread: 0.0,
                    moves_as: None,
                    sent: strikes.map(|thunder| thunder.since),
                    passes,
                    is_of_a_storm: true,
                    rings_on: false,
                })
            })
            .collect()
    }

    pub(crate) fn hears_what_is_cued(
        &mut self,
        world: &mut World,
        mut desk: Option<&mut Desk>,
        (ears, volume): (&Ears, f32),
        (cued, strays): (&[Cued], f64),
        passed: Duration,
    ) -> bool {
        self.follows_the_languages(world);
        self.takes_what_was_read(desk.as_deref_mut());

        if let Some(desk) = &mut desk {
            desk.tidy();
        }

        if cued.is_empty() && self.playing.is_empty() {
            self.has_treated = false;

            if let Some(desk) = &mut desk {
                desk.lets_ringing_rest(true);
            }

            return false;
        }

        self.barred.follows(world);

        let mut wanted: Vec<Wanted> = cued
            .iter()
            .filter_map(|cued| {
                let lasts = self.piece(&cued.sound.file)?.lasts().as_secs_f64();
                let heard = cued.seconds * f64::from(cued.sound.pitch);

                let seconds = if cued.sound.loops {
                    heard.rem_euclid(lasts)
                } else {
                    heard
                };

                let has_strayed = self.playing.get(&cued.of).is_none_or(|playing| {
                    playing.file != cued.sound.file || (playing.seconds - seconds).abs() > strays
                });

                (seconds < lasts).then(|| Wanted {
                    of: cued.of,
                    by: cued.by.clone(),
                    said: cued.said.clone(),
                    sound: cued.sound.clone(),
                    at: cued.at,
                    ahead: world.get::<Standing>(cued.of).map_or(Vec3::ZERO, ahead_of),
                    spread: 0.0,
                    moves_as: None,
                    sent: has_strayed.then_some(seconds),
                    passes: Bands::OPEN,
                    is_of_a_storm: false,
                    rings_on: false,
                })
            })
            .collect();

        takes_the_nearest_places(world, ears.at, &mut wanted);
        self.tells_what_groups_do(world, desk.as_deref_mut(), volume);

        let passed = passed.as_secs_f64();
        let passing = Passing {
            in_the_world: passed,
            pace: 1.0,
            really: passed,
            is_still: false,
        };

        self.takes_in_where_the_ears_are(world, ears, passed);

        let heeded = self.heeds(world, desk, (ears, volume), (&wanted, &[]), passing);

        !heeded.sent.is_empty()
    }

    pub(crate) fn lends(&mut self, file: &str, piece: &Piece) {
        let is_lent_already = matches!(
            self.pieces.get(file),
            Some(Held::Here(held)) if held.is_the_very(piece)
        );

        if !is_lent_already {
            self.mouthings.remove(file);
            self.pieces
                .insert(file.to_owned(), Held::Here(piece.clone()));
            self.lengths_are_stale = true;
        }
    }

    #[cfg(test)]
    pub(crate) fn playing_of(&self, of: Entity) -> Option<String> {
        self.playing.get(&of).map(|playing| playing.file.clone())
    }

    pub(crate) fn sounding(&self) -> impl Iterator<Item = Entity> {
        self.playing.keys().copied()
    }

    fn heeds(
        &mut self,
        world: &World,
        mut desk: Option<&mut Desk>,
        (ears, volume): (&Ears, f32),
        (wanted, on_sheets): (&[Wanted], &[OnASheet]),
        passing: Passing,
    ) -> Heeded {
        let works: Vec<Option<Working>> = wanted
            .iter()
            .map(|wanted| engine::working(world, wanted.of))
            .collect();
        let volumes = *world.resource::<Volumes>();
        let groups = world.resource::<SoundGroups>().clone();

        let of_the_wanted = wanted.iter().zip(&works).map(|(wanted, working)| Asked {
            of: wanted.of,
            sound: &wanted.sound,
            at: wanted.at,
            past: working.map_or(wanted.of, |working| working.of),
            stands: match (wanted.is_of_a_storm, wanted.sound.everywhere) {
                (true, true) => Stands::OnTheFace,
                (true, false) => Stands::InTheAir,
                (false, _) => stands(&wanted.sound),
            },
            was: self
                .playing
                .get(&wanted.of)
                .and_then(|playing| playing.arriving.reached),
        });
        let of_the_sheets = on_sheets.iter().map(|sheet| Asked {
            of: sheet.of,
            sound: &sheet.sound,
            at: sheet.at,
            past: sheet.of,
            stands: stands(&sheet.sound),
            was: self
                .from_sheets
                .get(&sheet.of)
                .and_then(|arriving| arriving.reached),
        });

        let (depths, flooded) = (&self.depths, self.flooded);
        let sided_as = |asked: &Asked<'_>| {
            Sided::of(
                world,
                depths,
                (asked.of, asked.stands),
                (asked.at, asked.sound.across),
            )
        };

        let asked: Vec<(Asked<'_>, Option<Sided>)> = of_the_wanted
            .chain(of_the_sheets)
            .map(|asked| (sided_as(&asked), asked))
            .map(|(sided, asked)| (asked, sided))
            .collect();
        let mut sided: Vec<Option<Sided>> = asked.iter().map(|(_, sided)| *sided).collect();
        let ranks = loudest_first(&asked, ears, (&volumes, &groups, &flooded));
        let around_the_ears = self.barred.heard(world, None, |hearing| {
            faces_around(hearing, ears.at, SHORT_OF_THE_EARS)
        });
        let (barred, turn) = (&self.barred, self.turn);
        let is_told = self.telling.is_some();

        let found: Vec<(Carried, Option<Vec<Stopped>>)> = asked
            .par_iter()
            .map_init(
                || span("carry sounds"),
                |_, (asked, sided)| {
                    let Some(rank) = ranks.get(&asked.of).copied() else {
                        return (Carried::OPEN, is_told.then(Vec::new));
                    };

                    if let Some(reached) = asked.was
                        && !is_looked_at_again(asked.of, rank, turn)
                    {
                        let carried = Carried {
                            reached,
                            ..Carried::OPEN
                        };

                        return (carried, None);
                    }

                    let around_the_ears = (rank < MOST_ECHOING).then_some(&around_the_ears);

                    let (carried, met) = barred.heard(world, Some(asked.past), |hearing| {
                        let medium = flooded.medium_between(*sided);

                        carried(medium, hearing, asked.at, ears.at, around_the_ears)
                    });

                    (carried, is_told.then_some(met))
                },
            )
            .collect();

        if let Some(telling) = &mut self.telling {
            for ((asked, _), (_, met)) in asked.iter().zip(&found) {
                if let Some(met) = met {
                    telling.meets(world, asked.of, met);
                }
            }
        }

        let mut carried: Vec<Carried> = found.into_iter().map(|(carried, _)| carried).collect();

        let carried_from_sheets = carried.split_off(wanted.len());
        let sided_from_sheets = sided.split_off(wanted.len());

        self.hears_the_room(world, ears, desk.as_deref_mut(), passing.in_the_world);

        let room = self.room;
        let mut audible = Vec::new();
        let mut heeded = Heeded {
            from_sheets: self.arrives_from_sheets(
                (on_sheets, carried_from_sheets, sided_from_sheets),
                ears,
                passing.in_the_world,
            ),
            ..Heeded::default()
        };

        let come = wanted.iter().zip(carried).zip(sided);

        for (((one, carried), sided), working) in come.zip(&works) {
            let Wanted {
                of,
                said,
                sound,
                at,
                sent,
                passes,
                is_of_a_storm,
                ..
            } = one;
            let piece = self.piece(&sound.file);
            let is_missing = matches!(self.pieces.get(&sound.file), Some(Held::Missing));

            if is_missing {
                heeded.ended.push((*of, Ended::Missing));
            }

            let Some(piece) = piece else {
                let why_not = if is_missing {
                    WhyNot::Ended(Ended::Missing)
                } else {
                    WhyNot::BeingRead
                };

                tells(
                    &mut self.telling,
                    Told {
                        world,
                        ears: ears.at,
                        of: *of,
                        sound,
                        at: *at,
                    },
                    Some(why_not),
                    |row| row,
                );

                continue;
            };
            let (passed, pace) = if sound.everywhere {
                (passing.really, 1.0)
            } else {
                (passing.in_the_world, passing.pace)
            };

            if one.rings_on
                && let Some(playing) = self.playing.get_mut(of)
            {
                playing.rings_on = true;
            }

            let mut level = None;

            if self
                .playing
                .get(of)
                .is_some_and(|playing| !playing.goes_on_as(one))
                && let Some(was) = self.playing.remove(of)
            {
                level = Some(was.level);

                if let Some(voice) = was.voice
                    && let Some(desk) = &mut desk
                {
                    desk.leave(voice);
                }
            }

            if let Some(seconds) = *sent {
                let was = self.playing.insert(*of, Playing::sent_to(one, seconds));

                heeded.sent.push(*of);
                heeded.turned.push((*of, said.turn));

                if let Some(was) = was {
                    level = Some(was.level);

                    if let Some(voice) = was.voice
                        && let Some(desk) = &mut desk
                    {
                        desk.leave(voice);
                    }
                }
            }

            if !self.playing.contains_key(of) {
                if !self.rang.lets_ring(said) {
                    let ended = Ended::TooSoon { apart: said.apart };

                    heeded.ended.push((*of, ended));
                    tells(
                        &mut self.telling,
                        Told {
                            world,
                            ears: ears.at,
                            of: *of,
                            sound,
                            at: *at,
                        },
                        Some(WhyNot::Ended(ended)),
                        |row| row,
                    );

                    continue;
                }

                self.playing.insert(*of, Playing::begun(world, one));
            }

            if let Some((playing, level)) = self.playing.get_mut(of).zip(level) {
                playing.level = level;
            }

            let lasts = piece.lasts().as_secs_f64();
            let is_over_at = if sound.loops {
                lasts
            } else {
                self.lasts_of(&sound.file).unwrap_or(lasts)
            };

            let Some(playing) = self.playing.get_mut(of) else {
                continue;
            };

            if playing.takes_what_is_asked(world, *of, sound, lasts) {
                heeded.sought.push(*of);

                if let Some(voice) = playing.voice.take()
                    && let Some(desk) = &mut desk
                {
                    desk.leave(voice);
                }
            }

            heeded.taken_up.push(*of);

            let revved = working.map(|working| playing.revs_toward(sound, working.wanted, passed));
            let sound = revved.as_ref().unwrap_or(sound);

            let arrives = playing.arriving.sounding(
                sound,
                (*at, one.ahead, one.spread, one.moves_as),
                ears,
                (carried, room),
                (sided, &flooded),
                passed,
            );
            let heard_as = groups.of_the_five(&sound.group);
            let share_of_it = volumes.share(heard_as) * volume * volume;
            let sounding = Sounding {
                passes: if stands(sound) == Stands::InTheWater {
                    arrives.passes.times(*passes).scaled(flooded.share())
                } else {
                    arrives.passes.times(*passes)
                },
                ..arrives
            };
            let group = groups.mixed_as(&sound.group);

            let level_now = playing.level.now();
            let hears = |sounding: &Sounding| {
                let near_by = ears.hear(sounding);
                let is_well_heard = is_well_heard(near_by.loudness() * level_now, share_of_it);

                near_by
                    .paced(pace)
                    .quieted(share_of_it)
                    .of_group(group, is_well_heard)
            };
            let heard = hears(&sounding);

            let told = || Told {
                world,
                ears: ears.at,
                of: *of,
                sound,
                at: *at,
            };
            let round = heard
                .losses()
                .comes_round
                .then(|| sounding.bent.map(|bent| bent.round))
                .flatten();

            if passing.is_still || pace <= 0.0 {
                let why_not = if passing.is_still {
                    WhyNot::WorldPaused
                } else {
                    WhyNot::TimeStopped
                };

                tells(&mut self.telling, told(), Some(why_not), |row| HeardSound {
                    round,
                    ..row.heard(&heard)
                });
                playing.goes = 0.0;
                heeded
                    .heads
                    .push((*of, playing.seconds, playing.file.clone()));

                continue;
            }

            playing.goes = if passing.pace > 0.0 {
                heard.pace() / passing.pace
            } else {
                0.0
            };
            playing.goes_by(passed * heard.pace() / pace);
            playing.level.goes_by(passed);
            heeded
                .heads
                .push((*of, playing.seconds, playing.file.clone()));

            if sound.stops_faded && playing.level.is_done() {
                heeded.ended.push((*of, Ended::FadedOut));
                tells(
                    &mut self.telling,
                    told(),
                    Some(WhyNot::Ended(Ended::FadedOut)),
                    |row| row,
                );

                continue;
            }

            let fade = playing.level.told(pace);
            let over_by = (playing.seconds - is_over_at) / f64::from(sound.pitch);
            let is_through = over_by >= 0.0;

            if sound.loops {
                playing.seconds %= lasts;
            }

            let level_left = playing.level.now();
            let next = (said.loops && !sound.loops && is_through)
                .then(|| self.comes_round(one, over_by))
                .flatten();

            if is_through && !sound.loops && !is_of_a_storm && next.is_none() {
                heeded.ended.push((*of, Ended::RanOut));
            }

            let is_only_under_water = stands(sound) == Stands::InTheWater && flooded.share() <= 0.0;

            let one_audible = match next {
                Some((next, piece)) => {
                    heeded.turned.push((*of, next.turn));

                    Audible {
                        of: *of,
                        said,
                        piece,
                        loops: false,
                        heard: hears(&Sounding {
                            pitch: sounding.pitch * next.sound.pitch / one.sound.pitch,
                            decibels: sounding.decibels + next.sound.decibels - one.sound.decibels,
                            ..sounding
                        })
                        .faded(fade),
                    }
                }

                None => Audible {
                    of: *of,
                    said,
                    piece,
                    loops: sound.loops,
                    heard: heard.faded(fade),
                },
            };

            let why_not = (one_audible.heard.loudness() <= INAUDIBLE).then(|| {
                if let Some(muted) = muted(volumes, heard_as, volume) {
                    WhyNot::Muted(muted)
                } else if is_only_under_water {
                    WhyNot::OnlyUnderWater
                } else if level_left <= 0.0 && sound.faded_by < 0.0 {
                    WhyNot::FadedOut
                } else {
                    WhyNot::TooQuiet
                }
            });

            tells(&mut self.telling, told(), why_not, |row| HeardSound {
                round,
                ..row.heard(&one_audible.heard)
            });
            audible.push(one_audible);
        }

        audible.retain(|one| one.heard.loudness() > INAUDIBLE);
        audible.sort_by(|one, other| {
            other
                .heard
                .loudness()
                .total_cmp(&one.heard.loudness())
                .then(one.of.cmp(&other.of))
        });
        keeps_within_their_bounds(&mut self.telling, &mut audible);

        if let Some(telling) = &mut self.telling {
            for one in audible.iter().skip(MOST_VOICES) {
                telling.shuts_off(one.of, WhyNot::LouderTookTheVoices);
            }
        }

        audible.truncate(MOST_VOICES);

        let has_a_desk = desk.is_some();

        self.gives_voices(desk.as_deref_mut(), &audible, wanted, &heeded.ended);
        self.tells_what_got_no_voice(&audible, &heeded.ended, has_a_desk);
        heeded.voiced = self.voiced((wanted, &groups), desk.as_deref(), passing.really);

        heeded
    }

    fn comes_round(&mut self, one: &Wanted, over_by: f64) -> Option<(Come, Piece)> {
        let next = Sound {
            turn: one.said.turn.wrapping_add(1),
            ..one.said.clone()
        };

        let come = next.come_to(&one.by, over_by, |file| self.lasts_of(file))?;
        let piece = self.piece(&come.sound.file)?;
        let playing = self.playing.get_mut(&one.of)?;

        playing.turn = come.turn;
        playing.file.clone_from(&come.sound.file);
        playing.seconds = come.seconds * f64::from(come.sound.pitch);
        playing.gone = playing.seconds;
        playing.heard_later_by = 0.0;
        playing.voice = None;

        Some((come, piece))
    }

    fn voiced(
        &mut self,
        (wanted, groups): (&[Wanted], &SoundGroups),
        desk: Option<&Desk>,
        passed: f64,
    ) -> Vec<Voiced> {
        wanted
            .iter()
            .filter(|wanted| {
                let sound = &wanted.sound;

                is_a_voice(groups.of_the_five(&sound.group), &sound.said_by)
                    && !sound.file.is_empty()
            })
            .filter_map(|wanted| {
                let playing = self.playing.get_mut(&wanted.of)?;
                let heard_at = playing
                    .voice
                    .zip(desk)
                    .and_then(|(voice, desk)| desk.heard_at(voice));
                let wraps_at = match self.pieces.get(&playing.file) {
                    Some(Held::Here(piece)) if wanted.sound.loops => {
                        Some(piece.lasts().as_secs_f64())
                    }

                    _ => None,
                };

                playing.follows_what_is_heard(heard_at, wraps_at, passed);

                Some(Voiced {
                    by: wanted.of,
                    file: playing.file.clone(),
                    seconds: playing.seconds + playing.heard_later_by,
                    goes: playing.goes,
                    of_a_film: None,
                })
            })
            .collect()
    }

    fn arrives_from_sheets(
        &mut self,
        (on_sheets, carried, sided): (&[OnASheet], Vec<Carried>, Vec<Option<Sided>>),
        ears: &Ears,
        passed: f64,
    ) -> Vec<(Entity, Sounding)> {
        let room = self.room;
        let flooded = self.flooded;

        self.from_sheets
            .retain(|of, _| on_sheets.iter().any(|sheet| sheet.of == *of));

        on_sheets
            .iter()
            .zip(carried)
            .zip(sided)
            .map(|((sheet, carried), sided)| {
                let arriving = self.from_sheets.entry(sheet.of).or_default();
                let sounding = arriving.sounding(
                    &sheet.sound,
                    (sheet.at, Vec3::ZERO, 0.0, None),
                    ears,
                    (carried, room),
                    (sided, &flooded),
                    passed,
                );

                (
                    sheet.of,
                    Sounding {
                        comes_nearer: 0.0,
                        ..sounding
                    },
                )
            })
            .collect()
    }

    fn hears_the_room(&mut self, world: &World, ears: &Ears, desk: Option<&mut Desk>, passed: f64) {
        let is = self.barred.heard(world, None, |hearing| {
            acoustics::room(self.flooded.medium(), hearing, ears.at, self.turn)
        });
        let is = self.ringing.of(is);

        self.turn += 1;

        let room = match self.room {
            None => is,

            Some(was) => {
                let by = share(passed, A_ROOM_IS_HEARD_OVER) as f32;

                Room {
                    rings_for: toward(was.rings_for, is.rings_for, by),
                    sent: was.sent + (is.sent - was.sent) * by,
                    open: was.open + (is.open - was.open) * by,
                }
            }
        };

        self.room = Some(room);

        if let Some(desk) = desk {
            desk.rings_for(room.rings_for);
        }
    }

    fn tells_what_got_no_voice(
        &mut self,
        audible: &[Audible<'_>],
        ended: &[(Entity, Ended)],
        has_a_desk: bool,
    ) {
        let Some(telling) = &mut self.telling else {
            return;
        };

        for &(of, why) in ended {
            let is_heard_one_last_time = self
                .playing
                .get(&of)
                .is_some_and(|playing| playing.voice.is_some());

            if !is_heard_one_last_time {
                telling.shuts_off(of, WhyNot::Ended(why));
            }
        }

        for one in audible {
            let Some(playing) = self.playing.get(&one.of) else {
                continue;
            };

            if !one.loops && playing.seconds >= one.piece.lasts().as_secs_f64() {
                telling.shuts_off(one.of, WhyNot::Ended(Ended::RanOut));
            } else if has_a_desk && playing.voice.is_none() {
                telling.shuts_off(one.of, WhyNot::NoVoiceFree);
            }
        }
    }

    fn gives_voices(
        &mut self,
        desk: Option<&mut Desk>,
        audible: &[Audible<'_>],
        wanted: &[Wanted],
        ended: &[(Entity, Ended)],
    ) {
        let is_wanted: HashSet<Entity> = wanted.iter().map(|wanted| wanted.of).collect();
        let is_audible: HashSet<Entity> = audible.iter().map(|one| one.of).collect();

        if let Some(desk) = desk {
            for (of, playing) in &mut self.playing {
                if let Some(voice) = playing.voice
                    && !is_audible.contains(of)
                    && !has_ended(ended, *of)
                    && desk.leave(voice)
                {
                    playing.voice = None;
                }
            }

            for one in audible {
                let Some(playing) = self.playing.get_mut(&one.of) else {
                    continue;
                };

                match playing.voice {
                    Some(voice) => desk.hear(voice, one.heard),
                    None if has_ended(ended, one.of) => {}
                    None if !one.loops && playing.seconds >= one.piece.lasts().as_secs_f64() => {}

                    None => {
                        playing.voice =
                            desk.begin(&one.piece, playing.seconds, one.loops, one.heard);
                    }
                }
            }
        }

        self.playing.retain(|of, playing| {
            let goes_on = is_wanted.contains(of) && !has_ended(ended, *of);

            goes_on
                || self.at_rest.contains(of)
                || playing.voice.is_some() && !has_ended(ended, *of)
        });
    }
}

#[cfg(test)]
mod tests;
