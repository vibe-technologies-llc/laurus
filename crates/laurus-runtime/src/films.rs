use std::{
    collections::{BTreeMap, BTreeSet, HashMap, HashSet},
    sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel},
    thread::sleep,
    time::{Duration, Instant},
};

use bevy_ecs::{
    component::Component,
    entity::Entity,
    query::Without,
    world::{World as Entities, WorldId},
};
use glam::{DVec3, Vec3};
use laurus_audio::{Bands, Desk, Ears, MOST_REFLECTIONS, Piece, Sounding, VoiceId};
use laurus_core::{Besides, Coding, Corner, Grid, span};
use laurus_interface::Language;
use laurus_platform::Size;
use laurus_render::{
    ColoursIn, Finish, Footage, Gpu, Material, MeshId, ParcelId, Placing, Projected, Shape,
    Stillness, Texels, TextureId, Textured, World,
};
use laurus_scene::{Clock, Kind, Part, Standing, is_out_of_play};
use laurus_script::{Call, Gives, Refusal, Refuses, Said, Takes, Verb, a_script_wrote};
use laurus_video::{Film, Rolling, Still};

pub use self::developing::{Developer, Developing, LeftToTheProcessor};
use self::redubbing::Redubbing;
use crate::{
    cutscenes::Over,
    error::{Error, Result},
    lips::{Voiced, is_a_voice},
    preferences::Volumes,
    regions::Afar,
    roots::Roots,
    sound::{
        CUTSCENES, GROUPS, INAUDIBLE, OnASheet, Sound,
        groups::SoundGroups,
        recorded_at,
        told::{Ended, HeardSound, Telling, WhyNot, muted},
        ways::is_well_heard,
    },
    subtitles::{HeardFrom, Speaking},
    voices::{Dubbed, HeardIn, Voices, voices_asked_for_in},
    watch::{Eye, Watcher},
};

mod developing;
mod redubbing;

const TWO_TRIANGLES: [u32; 6] = [0, 1, 2, 0, 2, 3];
const BLACK: [u8; 4] = [0, 0, 0, u8::MAX];
const ROUGHNESS_OF_A_SCREEN: f32 = 0.2;
const LONGEST_WAIT_FOR_A_FILM: Duration = Duration::from_secs(10);
const SECONDS_ROLLED_THROUGH: f64 = 1.0;
const SECONDS_BACK_THAT_ARE_NONE: f64 = 0.02;
const LOOKS_AGAIN_AFTER: Duration = Duration::from_millis(1);
const METRES_ITS_SOUND_STANDS_BEFORE_A_SHEET: f64 = 0.05;
const VIDEO: (&str, Takes) = ("video", Takes::Entity);

laurus_scene::part! {
    "video" => Video says "A film that plays over the whole screen or on a sheet where its entity stands." {
        file: String = String::new(), Kind::Text, "The film's file, a WebM, found beside the scene or among the sources.";
        plays: bool = true, Kind::Flag, "Whether it is playing.";
        paused: bool = false, Kind::Flag, "Whether it is held where it is.";
        loops: bool = false, Kind::Flag, "Whether it begins again when it ends.";
        fills_the_screen: bool = true, Kind::Flag, "Whether it is shown over the whole screen and not on a sheet in the world.";
        wide: f32 = 1.6, Kind::number(0.01, 1000.0, "m"), "How wide its sheet is, in metres.";
        nits: f32 = 200.0, Kind::number(0.0, 10_000.0, "nits"), "How bright its white is, in nits.";
        decibels: f32 = 0.0, Kind::number(-100.0, 60.0, "dB"), "How loud its sound is; 0 is as it was recorded.";
        group: String = CUTSCENES.to_owned(), Kind::Group(&GROUPS), "Which volume of the settings its sound follows, or a group of the project's own, which follows the volume of the one it is of.";
        said_by: String = String::new(), Kind::Entity, "Whose face moves its lips to its sound. Nothing leaves it to the figure it is on or hangs from, where it is one of the voices.";
    },
    shown: {
        "" [
            file,
            plays as "Playing",
            paused,
            loops,
        ]
        "Picture" [
            fills_the_screen as "Fills screen",
            wide as "Width" in 0.0 .. 20.0,
            nits as "Brightness" in 0.0 .. 1000.0,
        ]
        "Sound" [
            decibels as "Volume" in -60.0 .. 20.0,
            group,
            said_by as "Said by",
        ]
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Component)]
pub struct Playhead {
    pub seconds: f64,
    pub sought: Option<f64>,
}

impl Playhead {
    pub fn stands_at(&self) -> f64 {
        self.sought.unwrap_or(self.seconds)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Reached {
    Picture,
    End,
    Failure,
}

#[derive(Clone, Debug, PartialEq, Eq, Component)]
struct FilmReached {
    file: String,
    reached: Reached,
}

fn reached_by(entities: &Entities, entity: Entity, video: &Video) -> Option<Reached> {
    entities
        .get::<FilmReached>(entity)
        .filter(|it| it.file == video.file)
        .map(|it| it.reached)
}

fn has_reached(entities: &mut Entities, entity: Entity, file: &str, reached: Reached) {
    if let Ok(mut entity) = entities.get_entity_mut(entity) {
        let is_known = entity
            .get::<FilmReached>()
            .is_some_and(|it| it.reached == reached && it.file == file);

        if !is_known {
            entity.insert(FilmReached {
                file: file.to_owned(),
                reached,
            });
        }
    }
}

fn has_reached_nothing(entities: &mut Entities, entity: Entity) {
    if let Ok(mut entity) = entities.get_entity_mut(entity) {
        entity.remove::<FilmReached>();
    }
}

fn state_of(entities: &Entities, entity: Entity, video: &Video) -> &'static str {
    let reached = reached_by(entities, entity, video);

    match (video.plays, reached) {
        (_, Some(Reached::Failure)) => "failed",
        (true, _) if video.file.is_empty() => "failed",
        (true, Some(Reached::Picture)) if video.paused => "paused",
        (true, Some(Reached::Picture)) => "playing",
        (true, Some(Reached::End) | None) => "opening",
        (false, Some(Reached::End)) => "over",
        (false, Some(Reached::Picture) | None) => "stopped",
    }
}

#[derive(Clone)]
struct Opened {
    film: Film,
    dubbed: Dubbed,
    left: LeftToTheProcessor,
}

enum Was {
    Opened(Option<Box<Opened>>),
    Dubbed(Dubbed),
}

enum Held {
    Opening,
    Here(Box<Opened>),
    Missing,
}

impl Held {
    fn of(opened: Option<Box<Opened>>) -> Self {
        opened.map_or(Self::Missing, Self::Here)
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Asked {
    wide: f32,
    nits: f32,
    size: [u32; 2],
}

struct Surface {
    asked: Asked,
    half: Vec3,
    mesh: MeshId,
    parcel: ParcelId,
    texture: TextureId,
    material: Material,
}

struct Playing {
    file: String,
    opened: Opened,
    rolling: Rolling<Developer>,
    seconds: f64,
    ends_at: f64,
    voice: Option<VoiceId>,
    sound_is_over: bool,
    has_shown: bool,
    is_past_its_end: bool,
}

#[derive(Clone, Copy)]
pub enum Shows<'a> {
    AsTheWorldSays,
    AtAMoment(&'a BTreeMap<Entity, f64>),
}

#[derive(Clone)]
struct Wanted {
    entity: Entity,
    video: Video,
    at: Option<DVec3>,
}

fn row_of(world: &Entities, one: &Wanted, ears: DVec3, why_not: WhyNot) -> HeardSound {
    let row = HeardSound::silent(world, one.entity, &one.video.file, why_not);

    match one.at {
        Some(at) if one.is_on_a_sheet() => row.standing(at, ears),
        _ => row,
    }
}

pub struct Films {
    voices: Voices,
    redubbing: Option<Redubbing>,
    heard_in: HeardIn,
    held: HashMap<String, Held>,
    being_dubbed: HashSet<String>,
    says: Sender<(String, Was)>,
    said: Receiver<(String, Was)>,
    of: Option<WorldId>,
    playing: BTreeMap<Entity, Playing>,
    surfaces: BTreeMap<Entity, Surface>,
    leaving: Vec<VoiceId>,
    footage: Footage,
    on_screen: Option<Entity>,
    developing: Developing,
}

const REFUSES: &[Refuses] = &[Refuses::Gone, Refuses::Without];

pub const VERBS: &[Verb] = &[
    Verb {
        name: "play_video",
        takes: &[VIDEO],
        gives: Gives::Nothing,
        refuses: REFUSES,
        says: "Plays a video from where it stands, or goes on with it where it was paused.",
        example: "let screen = make();\n\nscreen.video = #{ plays: false };\nplay_video(screen);",
        does: |world, call| {
            let entity = with_a_video(world, call)?;

            if world
                .get::<FilmReached>(entity)
                .is_some_and(|it| it.reached == Reached::End)
            {
                has_reached_nothing(world, entity);
            }

            changed(world, call, |video| {
                video.plays = true;
                video.paused = false;
            })
        },
    },
    Verb {
        name: "pause_video",
        takes: &[VIDEO],
        gives: Gives::Nothing,
        refuses: REFUSES,
        says: "Holds a video and its sound where they are.",
        example: "let screen = make();\n\nscreen.video = #{};\npause_video(screen);",
        does: |world, call| changed(world, call, |video| video.paused = true),
    },
    Verb {
        name: "stop_video",
        takes: &[VIDEO],
        gives: Gives::Nothing,
        refuses: REFUSES,
        says: "Stops a video, puts it back to its start and calls ends.",
        example: "let screen = make();\n\nscreen.video = #{};\nstop_video(screen);",
        does: |world, call| changed(world, call, |video| video.plays = false),
    },
    Verb {
        name: "seek_video",
        takes: &[VIDEO, ("seconds", Takes::Number)],
        gives: Gives::Nothing,
        refuses: REFUSES,
        says: "Sends a video to a place in seconds, its picture and its sound together.",
        example: "let screen = make();\n\nscreen.video = #{};\nseek_video(screen, 12.5);",
        does: |world, call| {
            let entity = with_a_video(world, call)?;
            let seconds = call.number(1)?;

            let mut entity = world.entity_mut(entity);

            let mut playhead = entity.get::<Playhead>().copied().unwrap_or_default();

            playhead.sought = Some(if seconds.is_finite() {
                seconds.max(0.0)
            } else {
                0.0
            });
            entity.insert(playhead);

            Ok(Said::Nothing)
        },
    },
    Verb {
        name: "video_at",
        takes: &[VIDEO],
        gives: Gives::Number,
        refuses: REFUSES,
        says: "Where a video stands in seconds, or where it was just sent.",
        example: "let screen = make();\n\nscreen.video = #{};\nprint(video_at(screen));",
        does: |world, call| {
            let entity = with_a_video(world, call)?;

            let playhead = world.get::<Playhead>(entity).copied().unwrap_or_default();

            Ok(Said::Number(playhead.stands_at()))
        },
    },
    Verb {
        name: "video_state",
        takes: &[VIDEO],
        gives: Gives::Text,
        refuses: REFUSES,
        says: "How a video is getting on: \"opening\" until its first picture has come, \"playing\", \"paused\", \"over\" once it has played to its end, \"stopped\" where it does not play and has not ended since it was last begun, or \"failed\" where its file is missing, cannot be read or cannot be decoded. A game that draws nothing, as under `laurus test`, opens no video, so one that plays stays \"opening\" there.",
        example: "let screen = make();\n\nscreen.video = #{ plays: false };\nprint(video_state(screen));",
        does: |world, call| {
            let entity = with_a_video(world, call)?;

            let state = world
                .get::<Video>(entity)
                .map_or("stopped", |video| state_of(world, entity, video));

            Ok(Said::Text(state.to_owned()))
        },
    },
];

fn with_a_video(world: &Entities, call: &Call<'_>) -> std::result::Result<Entity, Refusal> {
    let entity = call.entity(0)?;

    if world.get_entity(entity).is_err() {
        return Err(Refusal::Gone);
    }

    if world.get::<Video>(entity).is_none() {
        return Err(Refusal::Without { part: Video::NAME });
    }

    Ok(entity)
}

fn changed(
    world: &mut Entities,
    call: &Call<'_>,
    change: impl FnOnce(&mut Video),
) -> std::result::Result<Said, Refusal> {
    let entity = with_a_video(world, call)?;

    if let Some(mut video) = world.get_mut::<Video>(entity) {
        change(&mut video);
        a_script_wrote(world, entity, Video::NAME, &["plays", "paused"]);
    }

    Ok(Said::Nothing)
}

fn opened(voices: &Voices, file: &str, heard_in: HeardIn) -> Result<Opened> {
    let path = voices.roots().found(file)?;

    let film = Film::open(&path, recorded_at).map_err(|source| Error::Film {
        path: path.clone(),
        source,
    })?;
    let dubbed = voices.read_for_a_film(file, film.lasts().unwrap_or_default(), heard_in);

    Ok(Opened {
        film,
        dubbed,
        left: LeftToTheProcessor::default(),
    })
}

fn opened_or_said(voices: &Voices, file: &str, heard_in: HeardIn) -> Option<Opened> {
    opened(voices, file, heard_in)
        .inspect(|opened| tracing::info!(file, film = ?opened.film, "opened a video"))
        .inspect_err(|error| {
            tracing::error!(
                error = error as &dyn std::error::Error,
                file,
                "a video is left out"
            );
        })
        .ok()
}

fn stops(entities: &mut Entities, entity: Entity, ended: &mut Vec<Entity>) {
    if let Some(mut video) = entities.get_mut::<Video>(entity) {
        video.plays = false;
    }

    ended.push(entity);
}

fn half_of(asked: Asked) -> Vec3 {
    let [width, height] = asked.size.map(|side| side.max(1) as f32);

    Vec3::new(asked.wide, asked.wide * height / width, 0.0) * 0.5
}

fn screen_of(texture: TextureId, nits: f32) -> Material {
    Material {
        colour: Textured {
            factor: [0.0, 0.0, 0.0, 1.0],
            texture: None,
        },
        finish: Finish::MetalAndRoughness {
            metalness: 0.0,
            roughness: ROUGHNESS_OF_A_SCREEN,
            texture: None,
        },
        nits: Textured {
            factor: Vec3::splat(nits),
            texture: Some(texture),
        },
        colours_in: ColoursIn::Working,
        ..Material::default()
    }
}

fn made(asked: Asked, world: &mut World) -> laurus_render::Result<Surface> {
    let half = half_of(asked);
    let grid = Grid {
        centre: [0.0; 3],
        half: half.max_element(),
    };

    let corners: Vec<u8> = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]]
        .into_iter()
        .flat_map(|[x, y]: [f32; 2]| {
            let position = half * Vec3::new(x, y, 0.0);

            grid.packed(&Corner {
                position: position.to_array(),
                normal: Vec3::Z.to_array(),
                tangent: [1.0, 0.0, 0.0, 1.0],
                at: [(x + 1.0) * 0.5, (1.0 - y) * 0.5],
            })
        })
        .collect();
    let mut loader = world.loader();

    let texture = loader.texture(&Texels {
        coding: Coding::FourBytes,
        size: Size {
            width: 1,
            height: 1,
        },
        levels: &[BLACK.to_vec()],
    })?;
    let material = screen_of(texture, asked.nits);
    let dressed = loader.material(&material)?;
    let mesh = loader.mesh(&Shape {
        grid,
        corners: &corners,
        indices: &TWO_TRIANGLES,
        material: dressed,
        holds: &[],
        besides: Besides::NOTHING,
        morphs: &[],
    })?;
    let parcel = world.take_in(loader.parcel()?)?;

    Ok(Surface {
        asked,
        half,
        mesh,
        parcel,
        texture,
        material,
    })
}

pub fn sounds_from(standing: &Standing) -> DVec3 {
    let facing = standing.turned.as_dmat3().z_axis.normalize_or_zero();

    standing.at + facing * METRES_ITS_SOUND_STANDS_BEFORE_A_SHEET
}

pub fn sound_of(video: &Video) -> Sound {
    Sound {
        file: video.file.clone(),
        plays: true,
        loops: video.loops,
        decibels: video.decibels,
        across: video.wide * 0.5,
        everywhere: video.fills_the_screen,
        group: video.group.clone(),
        said_by: video.said_by.clone(),
        ..Sound::default()
    }
}

pub(crate) fn said_in_a_film(
    (by, groups): (Entity, &SoundGroups),
    video: &Video,
    (file, sound): (&str, &Piece),
    (seconds, clock): (f64, &Clock),
) -> Option<Voiced> {
    if !is_a_voice(groups.of_the_five(video), &video.said_by) {
        return None;
    }

    let is_held = video.paused || !video.fills_the_screen && clock.is_paused;
    let pace = f64::from(clock.goes_at());

    Some(Voiced {
        by,
        file: file.to_owned(),
        seconds,
        goes: if is_held || pace <= 0.0 {
            0.0
        } else {
            pace.recip()
        },
        of_a_film: Some(sound.clone()),
    })
}

fn heard_everywhere(wanted: &Wanted, ears: &Ears) -> Sounding {
    Sounding {
        at: ears.at,
        decibels: wanted.video.decibels,
        pitch: 1.0,
        across: wanted.video.wide * 0.5,
        is_everywhere: true,
        comes_nearer: 0.0,
        passes: Bands::OPEN,
        bent: None,
        sent: 0.0,
        mirrored: [None; MOST_REFLECTIONS],
        parted: None,
        faces: None,
        spread: 0.0,
        falls: None,
    }
}

impl Wanted {
    fn is_on_a_sheet(&self) -> bool {
        !self.video.fills_the_screen && self.at.is_some()
    }
}

impl Playing {
    fn rolled(file: &str, opened: Opened, from: f64, developing: &Developing) -> Result<Self> {
        let developer = developing.developer_of(&opened.film, &opened.left);

        let rolling = opened
            .film
            .rolls_on(developer, from)
            .map_err(|source| Error::Film {
                path: opened.film.path().to_owned(),
                source,
            })?;

        Ok(Self {
            file: file.to_owned(),
            ends_at: opened.film.lasts().unwrap_or(0.0),
            opened,
            rolling,
            seconds: from,
            voice: None,
            sound_is_over: false,
            has_shown: false,
            is_past_its_end: false,
        })
    }

    fn rolls_again_from(
        &mut self,
        from: f64,
        developing: &Developing,
        leaving: &mut Vec<VoiceId>,
    ) -> Result<()> {
        let again = Self::rolled(&self.file, self.opened.clone(), from, developing)?;

        leaving.extend(self.voice.take());
        *self = again;

        Ok(())
    }

    const fn is_heard(&self) -> bool {
        self.opened.dubbed.sound.is_some() && self.has_shown && !self.sound_is_over
    }

    fn is_heard_as(&mut self, dubbed: &Dubbed, leaving: &mut Vec<VoiceId>) {
        self.opened.dubbed = dubbed.clone();
        self.sound_is_over = false;
        leaving.extend(self.voice.take());
    }

    fn has_ended(&mut self) -> bool {
        self.rolling.has_ended() && self.seconds >= self.ends_at
    }

    fn ends_at_the_latest(&mut self, still: &Still<Projected>) {
        self.ends_at = self.ends_at.max(still.seconds + still.lasts);
        self.has_shown = true;
    }
}

impl Films {
    pub fn within(roots: Roots, gpu: &Gpu) -> Self {
        let (says, said) = channel();

        Self {
            voices: Voices::within(roots, Eye::default()),
            redubbing: None,
            heard_in: HeardIn::default(),
            held: HashMap::new(),
            being_dubbed: HashSet::new(),
            says,
            said,
            of: None,
            playing: BTreeMap::new(),
            surfaces: BTreeMap::new(),
            leaving: Vec::new(),
            footage: Footage::default(),
            on_screen: None,
            developing: Developing::on(gpu),
        }
    }

    pub(crate) fn watched_by(mut self, watcher: &Watcher) -> Self {
        let (eye, redubbing) = Redubbing::watched_by(watcher);

        self.voices = Voices::within(self.voices.roots().clone(), eye);
        self.redubbing = Some(redubbing);
        self
    }

    pub const fn on_screen(&self) -> Option<&Footage> {
        match self.on_screen {
            Some(_) => Some(&self.footage),
            None => None,
        }
    }

    pub(crate) fn speaking(
        &self,
        entities: &Entities,
        decibels_lost: impl Fn(Entity) -> f32,
    ) -> Vec<Speaking> {
        self.playing
            .iter()
            .filter(|(_, playing)| playing.has_shown)
            .filter_map(|(entity, playing)| {
                let video = entities.get::<Video>(*entity)?;
                let at = entities
                    .get::<Standing>(*entity)
                    .map(|standing| standing.at);

                let heard = match at {
                    Some(at) if !video.fills_the_screen => HeardFrom::At {
                        at,
                        decibels: video.decibels - decibels_lost(*entity),
                        falls: None,
                    },
                    _ => HeardFrom::Everywhere,
                };

                Some(Speaking {
                    file: playing.file.clone(),
                    seconds: playing.seconds,
                    heard,
                    heard_in: self.heard_in_of(&playing.file),
                    spoken: None,
                    begins_after: 0.0,
                })
            })
            .collect()
    }

    pub(crate) fn says(&self, entities: &Entities, desk: Option<&Desk>) -> Vec<Voiced> {
        let clock = entities
            .get_resource::<Clock>()
            .copied()
            .unwrap_or_default();

        let groups = entities
            .get_resource::<SoundGroups>()
            .cloned()
            .unwrap_or_default();

        self.playing
            .iter()
            .filter(|(_, playing)| {
                playing.has_shown && !playing.sound_is_over && !playing.is_past_its_end
            })
            .filter_map(|(entity, playing)| {
                let video = entities.get::<Video>(*entity)?;
                let sound = playing.opened.dubbed.sound.as_ref()?;
                let heard_at = playing
                    .voice
                    .zip(desk)
                    .and_then(|(voice, desk)| desk.heard_at(voice));

                said_in_a_film(
                    (*entity, &groups),
                    video,
                    (&playing.file, sound),
                    (heard_at.unwrap_or(playing.seconds), &clock),
                )
            })
            .collect()
    }

    pub fn reach_of(&self, entity: Entity) -> Option<[Vec3; 2]> {
        let half = self.surfaces.get(&entity)?.half;

        Some([-half, half])
    }

    pub fn stood(&self, entity: Entity, standing: &Standing) -> Option<Placing> {
        let surface = self.surfaces.get(&entity)?;

        Some(Placing {
            whose: u64::from(entity.index_u32()) << 32,
            mesh: surface.mesh,
            turned: standing.turned,
            at: standing.at,
            pose: None,
            stillness: Stillness::Moves,
        })
    }

    fn takes_what_was_opened(&mut self) {
        while let Ok((file, was)) = self.said.try_recv() {
            self.takes(file, was);
        }
    }

    fn takes(&mut self, file: String, was: Was) {
        match was {
            Was::Opened(opened) => {
                self.held.insert(file, Held::of(opened));
            }

            Was::Dubbed(dubbed) => self.takes_what_was_dubbed(&file, &dubbed),
        }
    }

    fn takes_what_was_dubbed(&mut self, file: &str, dubbed: &Dubbed) {
        self.being_dubbed.remove(file);

        if let Some(Held::Here(opened)) = self.held.get_mut(file) {
            opened.dubbed = dubbed.clone();
        }

        for playing in self.playing.values_mut().filter(|one| one.file == file) {
            playing.is_heard_as(dubbed, &mut self.leaving);
        }
    }

    pub fn is_heard_in(&mut self, heard_in: HeardIn) {
        self.heard_in = heard_in;

        let heard_otherwise: Vec<(String, f64)> = self
            .held
            .iter()
            .filter(|(file, _)| !self.being_dubbed.contains(*file))
            .filter_map(|(file, held)| {
                let Held::Here(opened) = held else {
                    return None;
                };
                let is_as_asked = opened.dubbed.spoken.as_ref()?.is_as_asked(heard_in);

                (!is_as_asked).then(|| (file.clone(), opened.film.lasts().unwrap_or_default()))
            })
            .collect();

        for (file, lasts) in heard_otherwise {
            self.dubs_again(file, lasts);
        }
    }

    fn dubs_again(&mut self, file: String, lasts: f64) {
        let (voices, says) = (self.voices.clone(), self.says.clone());
        let heard_in = self.heard_in;

        self.being_dubbed.insert(file.clone());
        rayon::spawn(move || {
            let _reads = span("read the voices of a video");
            let dubbed = voices.read_for_a_film(&file, lasts, heard_in);

            says.send((file, Was::Dubbed(dubbed))).ok();
        });
    }

    fn dubs_again_what_has_other_voices(&mut self) {
        let Some(redubbing) = &mut self.redubbing else {
            return;
        };

        let held: Vec<(&str, Option<&Dubbed>)> = self
            .held
            .iter()
            .filter_map(|(file, held)| {
                let dubbed = match held {
                    Held::Here(opened) if !self.being_dubbed.contains(file) => Some(&opened.dubbed),
                    Held::Here(_) | Held::Opening => None,
                    Held::Missing => return None,
                };

                Some((file.as_str(), dubbed))
            })
            .collect();
        let due: Vec<(String, f64)> = redubbing
            .due(&self.voices, &held)
            .into_iter()
            .filter_map(|file| {
                let Held::Here(opened) = self.held.get(file)? else {
                    return None;
                };

                Some((file.to_owned(), opened.film.lasts().unwrap_or_default()))
            })
            .collect();

        for (file, lasts) in due {
            self.dubs_again(file, lasts);
        }
    }

    pub fn languages(&self) -> BTreeSet<Language> {
        self.held
            .values()
            .filter_map(|held| match held {
                Held::Here(opened) => opened.dubbed.spoken.as_ref(),
                Held::Opening | Held::Missing => None,
            })
            .flat_map(|spoken| spoken.languages())
            .collect()
    }

    pub(crate) fn heard_in_of(&self, file: &str) -> Option<Language> {
        match self.held.get(file)? {
            Held::Here(opened) => opened.dubbed.spoken.as_ref()?.heard_in,
            Held::Opening | Held::Missing => None,
        }
    }

    fn opened(&mut self, file: &str) -> Option<Opened> {
        match self.held.get(file) {
            Some(Held::Here(opened)) => Some(Opened::clone(opened)),
            Some(Held::Opening | Held::Missing) => None,

            None => {
                let (voices, says, file) =
                    (self.voices.clone(), self.says.clone(), file.to_owned());
                let heard_in = self.heard_in;

                self.held.insert(file.clone(), Held::Opening);
                rayon::spawn(move || {
                    let _opens = span("open a video");
                    let opened = opened_or_said(&voices, &file, heard_in);

                    says.send((file, Was::Opened(opened.map(Box::new)))).ok();
                });

                None
            }
        }
    }

    fn forgets_another_world(&mut self, entities: &Entities, world: &mut World) {
        let of = entities.id();

        if self.of.is_some_and(|was| was != of) {
            self.leaving
                .extend(self.playing.values_mut().filter_map(|one| one.voice.take()));
            self.playing.clear();

            for (_, surface) in std::mem::take(&mut self.surfaces) {
                world.let_go(surface.parcel);
            }
        }

        self.of = Some(of);
    }

    fn wanted(entities: &mut Entities) -> Vec<Wanted> {
        let mut videos =
            entities.query_filtered::<(Entity, &Video, Option<&Standing>), Without<Afar>>();

        videos
            .iter(entities)
            .map(|(entity, video, standing)| Wanted {
                entity,
                video: video.clone(),
                at: standing.map(sounds_from),
            })
            .collect()
    }

    pub fn follow(
        &mut self,
        entities: &mut Entities,
        world: &mut World,
        passed: Duration,
        shows: Shows<'_>,
    ) {
        self.forgets_another_world(entities, world);
        self.takes_what_was_opened();
        self.is_heard_in(voices_asked_for_in(entities));
        self.dubs_again_what_has_other_voices();

        let mut wanted = Self::wanted(entities);

        if let Shows::AtAMoment(cued) = shows {
            for one in &mut wanted {
                one.video.plays = cued.contains_key(&one.entity);
            }
        }

        let clock = entities
            .get_resource::<Clock>()
            .copied()
            .unwrap_or_default();
        let mut ended = Vec::new();

        let is_wanted = |entity: Entity, playing: &Playing| {
            wanted.iter().any(|one| {
                one.entity == entity && one.video.plays && one.video.file == playing.file
            })
        };

        let gone: Vec<Entity> = self
            .playing
            .iter()
            .filter(|(entity, playing)| !is_wanted(**entity, playing))
            .map(|(entity, _)| *entity)
            .collect();

        for entity in gone {
            if let Some(mut playing) = self.playing.remove(&entity) {
                self.leaving.extend(playing.voice.take());
            }

            match shows {
                Shows::AsTheWorldSays if is_out_of_play(entities, entity) => {
                    has_reached_nothing(entities, entity);
                }

                Shows::AsTheWorldSays => {
                    has_reached_nothing(entities, entity);
                    ended.push(entity);
                }

                Shows::AtAMoment(_) => self.darkens(entity, world),
            }
        }

        for one in wanted.iter().filter(|one| one.video.plays) {
            match shows {
                Shows::AsTheWorldSays => {
                    self.follows_one(entities, one, (passed, &clock), &mut ended);
                }

                Shows::AtAMoment(cued) => {
                    if let Some(seconds) = cued.get(&one.entity) {
                        self.stands_one_at(one, *seconds);
                    }
                }
            }
        }

        self.follows_the_surfaces(&wanted, world);
        self.shows(entities, world);

        if let Shows::AsTheWorldSays = shows {
            for (entity, playing) in &self.playing {
                if playing.has_shown {
                    has_reached(entities, *entity, &playing.file, Reached::Picture);
                }
            }
        }

        for entity in ended {
            self.ends(entities, entity);
        }
    }

    fn darkens(&mut self, entity: Entity, world: &mut World) {
        if let Some(surface) = self.surfaces.remove(&entity) {
            world.let_go(surface.parcel);
        }
    }

    fn stands_one_at(&mut self, one: &Wanted, seconds: f64) {
        let Some(opened) = self.opened(&one.video.file) else {
            return;
        };
        let lasts = opened.film.lasts().filter(|lasts| *lasts > 0.0);

        let seconds = match lasts {
            Some(lasts) if one.video.loops => seconds.rem_euclid(lasts),
            _ => seconds,
        };
        let is_past_its_end = lasts.is_some_and(|lasts| seconds >= lasts);

        let rolled = match self.playing.get_mut(&one.entity) {
            None if is_past_its_end => return,

            None => {
                Playing::rolled(&one.video.file, opened, seconds, &self.developing).map(|playing| {
                    self.playing.insert(one.entity, playing);
                })
            }

            Some(playing) => {
                playing.is_past_its_end = is_past_its_end;

                let still_seeks = !playing.has_shown && !playing.rolling.has_ended();

                if still_seeks || is_past_its_end {
                    return;
                }

                let gone = seconds - playing.seconds;

                if (-SECONDS_BACK_THAT_ARE_NONE..=SECONDS_ROLLED_THROUGH).contains(&gone) {
                    playing.seconds = seconds.max(playing.seconds);
                    Ok(())
                } else {
                    playing.rolls_again_from(seconds, &self.developing, &mut self.leaving)
                }
            }
        };

        if let Err(error) = rolled {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "a video of a cutscene is not shown at its moment"
            );
        }
    }

    pub(crate) fn lasts_of(&self, file: &str) -> Option<f64> {
        match self.held.get(file)? {
            Held::Here(opened) => opened.film.lasts(),
            Held::Opening | Held::Missing => None,
        }
    }

    pub(crate) fn sound_of(&self, file: &str) -> Option<&Piece> {
        match self.held.get(file)? {
            Held::Here(opened) => opened.dubbed.sound.as_ref(),
            Held::Opening | Held::Missing => None,
        }
    }

    fn follows_one(
        &mut self,
        entities: &mut Entities,
        one: &Wanted,
        (passed, clock): (Duration, &Clock),
        ended: &mut Vec<Entity>,
    ) {
        if one.video.file.is_empty() {
            return;
        }

        let mut playhead = entities
            .get::<Playhead>(one.entity)
            .copied()
            .unwrap_or_default();

        if !self.playing.contains_key(&one.entity) {
            has_reached_nothing(entities, one.entity);

            let Some(opened) = self.opened(&one.video.file) else {
                if matches!(self.held.get(&one.video.file), Some(Held::Missing)) {
                    has_reached(entities, one.entity, &one.video.file, Reached::Failure);
                    stops(entities, one.entity, ended);
                }

                return;
            };
            let from = playhead.sought.take().unwrap_or(playhead.seconds);

            match Playing::rolled(&one.video.file, opened, from, &self.developing) {
                Ok(playing) => {
                    self.playing.insert(one.entity, playing);
                }

                Err(error) => {
                    tracing::error!(
                        error = &error as &dyn std::error::Error,
                        "a video cannot be rolled"
                    );
                    has_reached(entities, one.entity, &one.video.file, Reached::Failure);
                    stops(entities, one.entity, ended);

                    return;
                }
            }
        }

        let Some(playing) = self.playing.get_mut(&one.entity) else {
            return;
        };

        if let Some(sought) = playhead.sought.take()
            && let Err(error) =
                playing.rolls_again_from(sought, &self.developing, &mut self.leaving)
        {
            tracing::error!(
                error = &error as &dyn std::error::Error,
                "a video cannot be sought"
            );
        }

        let is_held = one.video.paused || !one.video.fills_the_screen && clock.is_paused;
        let is_only_waited_for = passed.is_zero();

        if is_held {
            self.leaving.extend(playing.voice.take());
        } else if playing.has_shown || !playing.rolling.waits_for_its_first() {
            playing.seconds += if one.video.fills_the_screen || is_only_waited_for {
                passed.as_secs_f64()
            } else {
                clock.passed.as_secs_f64()
            };
        }

        if playing.has_ended() {
            let failure = playing.rolling.take_failure();
            let breaks_off = failure.is_some();

            if let Some(error) = failure {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "a video breaks off"
                );
            }

            if one.video.loops && playing.has_shown {
                if let Err(error) =
                    playing.rolls_again_from(0.0, &self.developing, &mut self.leaving)
                {
                    tracing::error!(
                        error = &error as &dyn std::error::Error,
                        "a video cannot begin again"
                    );
                }
            } else {
                self.leaving.extend(playing.voice.take());
                self.playing.remove(&one.entity);

                let reached = if breaks_off || one.video.loops {
                    Reached::Failure
                } else {
                    Reached::End
                };

                has_reached(entities, one.entity, &one.video.file, reached);
                stops(entities, one.entity, ended);

                return;
            }
        }

        playhead.seconds = playing.seconds;
        entities.entity_mut(one.entity).insert(playhead);
    }

    fn follows_the_surfaces(&mut self, wanted: &[Wanted], world: &mut World) {
        let asked: BTreeMap<Entity, Asked> = wanted
            .iter()
            .filter(|one| one.is_on_a_sheet())
            .map(|one| {
                let size = match self.held.get(&one.video.file) {
                    Some(Held::Here(opened)) => opened.film.size(),
                    _ => [1, 1],
                };

                (
                    one.entity,
                    Asked {
                        wide: one.video.wide,
                        nits: one.video.nits,
                        size,
                    },
                )
            })
            .collect();

        for (_, gone) in self.surfaces.extract_if(.., |entity, surface| {
            asked.get(entity) != Some(&surface.asked)
        }) {
            world.let_go(gone.parcel);
        }

        for (entity, asked) in asked {
            if self.surfaces.contains_key(&entity) {
                continue;
            }

            match made(asked, world) {
                Ok(surface) => {
                    self.surfaces.insert(entity, surface);

                    if let Some(playing) = self.playing.get_mut(&entity) {
                        playing.has_shown = false;
                    }
                }

                Err(error) => tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "a screen in the world is left out"
                ),
            }
        }
    }

    fn shows(&mut self, entities: &Entities, world: &mut World) {
        let fills_the_screen = |entity: Entity| {
            entities
                .get::<Video>(entity)
                .is_some_and(|video| video.fills_the_screen)
        };

        let on_screen = self
            .playing
            .iter()
            .filter(|(_, playing)| !playing.is_past_its_end)
            .map(|(entity, _)| *entity)
            .find(|entity| fills_the_screen(*entity));

        if on_screen != self.on_screen {
            self.footage.let_go();
            self.on_screen = on_screen;
        }

        for (entity, playing) in &mut self.playing {
            let Some(still) = playing.rolling.at(playing.seconds) else {
                continue;
            };

            playing.ends_at_the_latest(&still);

            let put = if Some(*entity) == on_screen {
                self.footage.put(still.texels);

                Ok(())
            } else if let Some(surface) = self.surfaces.get(entity) {
                world.repaint(
                    surface.parcel,
                    (surface.texture, still.texels),
                    &[surface.material],
                )
            } else {
                Ok(())
            };

            if let Err(error) = put {
                tracing::error!(
                    error = &error as &dyn std::error::Error,
                    "a picture of a video is not shown"
                );
            }
        }
    }

    fn ends(&self, entities: &mut Entities, entity: Entity) {
        if entities.get_entity(entity).is_err() {
            return;
        }

        if let Some(mut playhead) = entities.get_mut::<Playhead>(entity) {
            *playhead = Playhead::default();
        }

        entities.get_resource_or_init::<Over>().hears_of(entity);
    }

    pub fn on_sheets(&self, entities: &mut Entities) -> Vec<OnASheet> {
        let is_still = entities
            .get_resource::<Clock>()
            .is_some_and(|clock| clock.is_paused);

        if is_still {
            return Vec::new();
        }

        Self::wanted(entities)
            .into_iter()
            .filter(|one| {
                let is_heard = self.playing.get(&one.entity).is_some_and(Playing::is_heard);

                is_heard && !one.video.paused && one.is_on_a_sheet()
            })
            .filter_map(|one| {
                Some(OnASheet {
                    of: one.entity,
                    sound: sound_of(&one.video),
                    at: one.at?,
                })
            })
            .collect()
    }

    pub fn hear(
        &mut self,
        entities: &mut Entities,
        mut desk: Option<&mut Desk>,
        (ears, volume): (&Ears, f32),
        from_sheets: &[(Entity, Sounding)],
        mut telling: Option<&mut Telling>,
    ) {
        match &mut desk {
            Some(desk) => {
                for voice in self.leaving.drain(..) {
                    desk.leave(voice);
                }
            }

            None => {
                self.leaving.clear();

                if telling.is_none() {
                    return;
                }
            }
        }

        let volumes = entities
            .get_resource::<Volumes>()
            .copied()
            .unwrap_or_default();
        let groups = entities
            .get_resource::<SoundGroups>()
            .cloned()
            .unwrap_or_default();
        let wanted = Self::wanted(entities);

        for one in &wanted {
            let Some(playing) = self.playing.get_mut(&one.entity) else {
                continue;
            };

            if one.video.paused || !playing.is_heard() {
                if let Some(telling) = telling.as_deref_mut()
                    && playing.opened.dubbed.sound.is_some()
                {
                    let why_not = if one.video.paused {
                        WhyNot::VideoPaused
                    } else if playing.sound_is_over {
                        WhyNot::Ended(Ended::RanOut)
                    } else {
                        WhyNot::BeingRead
                    };

                    telling.takes(row_of(entities, one, ears.at, why_not));
                }

                continue;
            }

            let from_its_sheet = from_sheets
                .iter()
                .find(|(of, _)| *of == one.entity)
                .map(|(_, sounding)| *sounding);

            let sounding = match from_its_sheet {
                Some(sounding) => sounding,
                None if one.is_on_a_sheet() => continue,
                None => heard_everywhere(one, ears),
            };
            let Some(sound) = &playing.opened.dubbed.sound else {
                continue;
            };

            let heard_as = groups.of_the_five(&one.video);
            let share_of_it = volumes.share(heard_as) * volume * volume;
            let near_by = ears.hear(&sounding);

            let heard = near_by.quieted(share_of_it).of_group(
                groups.mixed_as(&one.video),
                is_well_heard(near_by.loudness(), share_of_it),
            );

            if let Some(telling) = telling.as_deref_mut() {
                let why_not = (heard.loudness() <= INAUDIBLE).then(|| {
                    muted(volumes, heard_as, volume).map_or(WhyNot::TooQuiet, WhyNot::Muted)
                });
                let row = row_of(entities, one, ears.at, WhyNot::NotPlaying);

                telling.takes(HeardSound {
                    why_not,
                    ..row.heard(&heard)
                });
            }

            let Some(desk) = desk.as_deref_mut() else {
                continue;
            };

            match playing.voice {
                None => playing.voice = desk.begin(sound, playing.seconds, false, heard),

                Some(voice) if desk.is_heard(voice) => {
                    desk.hear(voice, heard);

                    if let Some(at) = desk.heard_at(voice) {
                        playing.seconds = at;
                    }
                }

                Some(_) => {
                    playing.voice = None;
                    playing.sound_is_over = true;
                }
            }
        }
    }

    pub fn fall_silent(&mut self, desk: Option<&mut Desk>) {
        self.leaving
            .extend(self.playing.values_mut().filter_map(|one| one.voice.take()));

        if let Some(desk) = desk {
            for voice in self.leaving.drain(..) {
                desk.leave(voice);
            }
        }
    }

    pub fn follow_until_all_is_here(
        &mut self,
        entities: &mut Entities,
        world: &mut World,
        shows: Shows<'_>,
    ) {
        let began = Instant::now();

        while began.elapsed() < LONGEST_WAIT_FOR_A_FILM {
            self.follow(entities, world, Duration::ZERO, shows);

            let is_opening = !self.being_dubbed.is_empty()
                || self.held.values().any(|held| matches!(held, Held::Opening));
            let is_rolling_up = self
                .playing
                .values_mut()
                .any(|playing| playing.rolling.waits_for_what_comes_next());

            if !is_opening && !is_rolling_up {
                return;
            }

            match self.said.recv_timeout(LOOKS_AGAIN_AFTER) {
                Ok((file, was)) => self.takes(file, was),

                Err(RecvTimeoutError::Timeout | RecvTimeoutError::Disconnected) => {
                    sleep(LOOKS_AGAIN_AFTER);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
