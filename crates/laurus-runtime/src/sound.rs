use std::{
    collections::{HashMap, HashSet},
    fs,
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    time::Duration,
};

use bevy_ecs::{component::Component, entity::Entity, world::World};
use glam::DVec3;
use laurus_audio::{Clip, Desk, Ears, Heard, MOST_VOICES, Sounding, VoiceId};
use laurus_physics::Physics;
use laurus_scene::{Clock, Kind, Standing};
use rayon::prelude::*;

use crate::{
    error::{Error, Result},
    preferences::Volumes,
    roots::Roots,
};

const MOST_BYTES_OF_A_SOUND: u64 = 256 << 20;
const INAUDIBLE: f32 = 1e-4;
const WALLS_MATTER_WITHIN: f64 = 300.0;
const SHORT_OF_THE_EARS: f64 = 0.6;
const A_WALL_IS_HEARD_OVER: f32 = 0.15;
const SPEED_IS_HEARD_OVER: f64 = 0.06;

const EFFECTS: &str = "effects";

pub const GROUPS: [&str; 4] = [EFFECTS, "music", "voices", "ambience"];

laurus_scene::part! {
    "sound" => Sound {
        file: String = String::new(), Kind::Text;
        plays: bool = true, Kind::Flag;
        loops: bool = false, Kind::Flag;
        decibels: f32 = 0.0, Kind::number(-100.0, 60.0, "dB");
        pitch: f32 = 1.0, Kind::number(0.01, 100.0, "×");
        across: f32 = 0.2, Kind::number(0.0, 1000.0, "m");
        everywhere: bool = false, Kind::Flag;
        group: String = EFFECTS.to_owned(), Kind::OneOf(&GROUPS);
    }
}

#[derive(Clone, Copy, Debug, Component)]
pub struct GoesWhenHeard;

type Read = (String, Option<Arc<Clip>>);

enum Held {
    Reading,
    Here(Arc<Clip>),
    Missing,
}

struct Playing {
    file: String,
    seconds: f64,
    was: Option<f64>,
    nears: f64,
    behind_a_wall: f32,
    voice: Option<VoiceId>,
}

struct Audible {
    of: Entity,
    clip: Arc<Clip>,
    loops: bool,
    heard: Heard,
}

pub struct Sounds {
    roots: Roots,
    clips: HashMap<String, Held>,
    says: Sender<Read>,
    said: Receiver<Read>,
    playing: HashMap<Entity, Playing>,
}

fn read(roots: &Roots, file: &str) -> Result<Clip> {
    let path = roots.found(file)?;
    let reading = |source| Error::ReadingASound {
        path: path.clone(),
        source,
    };

    let bytes = fs::metadata(&path).map_err(reading)?.len();

    if bytes > MOST_BYTES_OF_A_SOUND {
        return Err(Error::SoundTooLarge { path, bytes });
    }

    let bytes = fs::read(&path).map_err(reading)?;
    let extension = path.extension().and_then(|extension| extension.to_str());

    Clip::read(bytes, extension).map_err(|source| Error::Sound { path, source })
}

fn read_or_said(roots: &Roots, file: &str) -> Option<Arc<Clip>> {
    match read(roots, file) {
        Ok(clip) => {
            tracing::info!(file, ?clip, "read a sound");

            Some(Arc::new(clip))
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

fn held(clip: Option<Arc<Clip>>) -> Held {
    clip.map_or(Held::Missing, Held::Here)
}

fn share(passed: f64, over: f64) -> f64 {
    1.0 - (-passed / over).exp()
}

impl Playing {
    fn of(file: &str) -> Self {
        Self {
            file: file.to_owned(),
            seconds: 0.0,
            was: None,
            nears: 0.0,
            behind_a_wall: 0.0,
            voice: None,
        }
    }

    fn sounding(
        &mut self,
        of: Entity,
        sound: &Sound,
        at: DVec3,
        ears: &Ears,
        physics: &Physics,
        passed: f64,
    ) -> Sounding {
        let distance = at.distance(ears.at);
        let is_new = self.was.is_none();

        if passed > 0.0 {
            let nears = self.was.map_or(0.0, |was| (was - distance) / passed);

            self.nears += (nears - self.nears) * share(passed, SPEED_IS_HEARD_OVER);
            self.was = Some(distance);
        }

        let reaches = distance - SHORT_OF_THE_EARS;
        let is_walled = !sound.everywhere
            && reaches > 0.0
            && distance < WALLS_MATTER_WITHIN
            && physics
                .ray(at, (ears.at - at).as_vec3(), reaches, Some(of))
                .is_some();
        let walled = f32::from(u8::from(is_walled));

        if is_new {
            self.behind_a_wall = walled;
        } else {
            self.behind_a_wall += (walled - self.behind_a_wall)
                * share(passed, f64::from(A_WALL_IS_HEARD_OVER)) as f32;
        }

        Sounding {
            at,
            decibels: sound.decibels,
            pitch: sound.pitch,
            across: sound.across,
            is_everywhere: sound.everywhere,
            comes_nearer: self.nears,
            behind_a_wall: self.behind_a_wall,
        }
    }
}

impl Sounds {
    pub fn within(roots: Roots) -> Self {
        let (says, said) = channel();

        Self {
            roots,
            clips: HashMap::new(),
            says,
            said,
            playing: HashMap::new(),
        }
    }

    pub fn bring(&mut self, files: &HashSet<String>) {
        let read: Vec<Read> = files
            .par_iter()
            .map(|file| (file.clone(), read_or_said(&self.roots, file)))
            .collect();

        self.clips
            .extend(read.into_iter().map(|(file, clip)| (file, held(clip))));
    }

    fn clip(&mut self, file: &str) -> Option<Arc<Clip>> {
        match self.clips.get(file) {
            Some(Held::Here(clip)) => Some(clip.clone()),
            Some(Held::Reading | Held::Missing) => None,

            None => {
                let (file, roots, says) = (file.to_owned(), self.roots.clone(), self.says.clone());

                self.clips.insert(file.clone(), Held::Reading);
                rayon::spawn(move || {
                    let clip = read_or_said(&roots, &file);

                    says.send((file, clip)).ok();
                });

                None
            }
        }
    }

    pub fn fall_silent(&mut self, desk: Option<&mut Desk>) {
        let voices = self
            .playing
            .drain()
            .filter_map(|(_, playing)| playing.voice);

        if let Some(desk) = desk {
            voices.for_each(|voice| {
                desk.leave(voice);
            });
        }
    }

    pub fn hear(
        &mut self,
        world: &mut World,
        mut desk: Option<&mut Desk>,
        ears: Ears,
        really_passed: Duration,
    ) {
        while let Ok((file, clip)) = self.said.try_recv() {
            self.clips.insert(file, held(clip));
        }

        if let Some(desk) = &mut desk {
            desk.tidy();
        }

        let clock = *world.resource::<Clock>();
        let is_still = clock.is_paused || clock.pace <= 0.0;

        let mut sounding = world.query::<(Entity, &Sound, &Standing)>();

        let wanted: Vec<(Entity, Sound, DVec3)> = sounding
            .iter(world)
            .filter(|(_, sound, _)| sound.plays && !sound.file.is_empty())
            .map(|(of, sound, standing)| (of, sound.clone(), standing.at))
            .collect();
        let physics = world.resource::<Physics>();
        let volumes = *world.resource::<Volumes>();
        let mut audible = Vec::new();
        let mut ended = Vec::new();

        for (of, sound, at) in &wanted {
            let clip = self.clip(&sound.file);
            let is_missing = matches!(self.clips.get(&sound.file), Some(Held::Missing));

            if is_missing {
                ended.push(*of);
            }

            let Some(clip) = clip else {
                continue;
            };
            let (passed, pace) = if sound.everywhere {
                (really_passed.as_secs_f64(), 1.0)
            } else {
                (clock.passed.as_secs_f64(), f64::from(clock.pace))
            };

            if self
                .playing
                .get(of)
                .is_some_and(|playing| playing.file != sound.file)
                && let Some(voice) = self.playing.remove(of).and_then(|playing| playing.voice)
                && let Some(desk) = &mut desk
            {
                desk.leave(voice);
            }

            let playing = self
                .playing
                .entry(*of)
                .or_insert_with(|| Playing::of(&sound.file));
            let heard = ears
                .hear(&playing.sounding(*of, sound, *at, &ears, physics, passed))
                .paced(pace)
                .quieted(volumes.share(&sound.group));

            audible.push(Audible {
                of: *of,
                clip: clip.clone(),
                loops: sound.loops,
                heard,
            });

            if is_still {
                continue;
            }

            let lasts = clip.lasts().as_secs_f64();

            playing.seconds += passed * heard.pace() / pace;

            if sound.loops {
                playing.seconds %= lasts;
            } else if playing.seconds >= lasts {
                ended.push(*of);
            }
        }

        audible.retain(|one| !is_still && one.heard.loudness() > INAUDIBLE);
        audible.sort_by(|one, other| {
            other
                .heard
                .loudness()
                .total_cmp(&one.heard.loudness())
                .then(one.of.cmp(&other.of))
        });
        audible.truncate(MOST_VOICES);
        self.gives_voices(desk, &audible, &wanted, &ended);

        for of in ended {
            if world.get::<GoesWhenHeard>(of).is_some() {
                world.despawn(of);
            } else if let Some(mut sound) = world.get_mut::<Sound>(of) {
                sound.plays = false;
            }
        }
    }

    fn gives_voices(
        &mut self,
        desk: Option<&mut Desk>,
        audible: &[Audible],
        wanted: &[(Entity, Sound, DVec3)],
        ended: &[Entity],
    ) {
        let is_wanted: HashSet<Entity> = wanted.iter().map(|(of, ..)| *of).collect();
        let is_audible: HashSet<Entity> = audible.iter().map(|one| one.of).collect();

        if let Some(desk) = desk {
            for (of, playing) in &mut self.playing {
                if let Some(voice) = playing.voice
                    && !is_audible.contains(of)
                    && !ended.contains(of)
                    && desk.leave(voice)
                {
                    playing.voice = None;
                }
            }

            for one in audible {
                let Some(playing) = self.playing.get_mut(&one.of) else {
                    continue;
                };

                match playing.voice.filter(|voice| desk.is_heard(*voice)) {
                    Some(voice) => desk.hear(voice, one.heard),
                    None if ended.contains(&one.of) => {}

                    None => {
                        let from = playing.seconds * f64::from(one.clip.rate());

                        playing.voice = desk.begin(&one.clip, from, one.loops, one.heard);
                    }
                }
            }
        }

        self.playing.retain(|of, playing| {
            let goes_on = is_wanted.contains(of) && !ended.contains(of);

            goes_on || playing.voice.is_some() && !ended.contains(of)
        });
    }
}

#[cfg(test)]
mod tests;
