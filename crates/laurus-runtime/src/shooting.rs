mod reel;
#[cfg(test)]
mod tests;
mod wave;

use std::{
    path::{Path, PathBuf},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::Duration,
};

use bevy_ecs::entity::Entity;
use laurus_audio::{Desk, Taping, desk_and_mixer};
use laurus_platform::Size;
use laurus_render::{
    Area, Cover, Effort, Gpu, Outlines, Overlay, Shot, Strip, Studio, Until, View,
};
use laurus_scene::{Id, Lighting, Name};
use laurus_video::Rate;

pub use self::reel::Onto;
use self::reel::{Developed, Reel};
use crate::{
    capture::{HDR, SDR},
    course::{Makes, Wish},
    cuts::Cuts,
    cutscenes::Cutscene,
    error::{Error, Result},
    game::{Bound, STEP},
    interface::Pointing,
    rehearsal::{
        scratch::Scratch,
        tape::{Held, Tape, Winding},
    },
    speech::SpokenIn,
    stage::{Folders, Stage},
};

const AHEAD_OF_A_STEP: Duration = Duration::from_millis(1);
const FRAMES_A_SECOND: u64 = 48_000;
const NANOSECONDS_A_SECOND: u64 = 1_000_000_000;
const TURNS_UNTIL_A_WORLD_GOES_ON: usize = 100;
const SAVES: &str = "saves";
const SETTINGS: &str = "settings";

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Subject {
    Cutscene(Option<String>),
    Tape(PathBuf),
}

#[derive(Clone, Debug, PartialEq)]
pub struct Shooting {
    pub subject: Subject,
    pub rate: Rate,
    pub size: Size,
    pub frames: u32,
    pub grain: Option<f32>,
    pub hdr: bool,
    pub after: Duration,
    pub lasts: Option<Duration>,
    pub lighting: Option<Lighting>,
    pub into: PathBuf,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Reached {
    pub pictures: u64,
    pub of: u64,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct FilmShot {
    pub pictures: u64,
    pub seconds: f64,
    pub frames: u64,
    pub grainiest: Option<f32>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Wrapped {
    Made(FilmShot),
    Stopped,
}

enum Led {
    ByItself(Entity),
    ByATape { winding: Winding, held: Held },
}

struct Heard {
    desk: Desk,
    taping: Taping,
}

struct Set<'a> {
    asked: &'a Shooting,
    stage: Stage,
    studio: Studio,
    strip: Strip,
    cuts: Cuts,
    heard: Heard,
    led: Led,
    otherwise: View,
    elapsed: Duration,
    is_left: bool,
    stops: Arc<AtomicBool>,
}

fn time_of(picture: u64, rate: Rate) -> Duration {
    let nanoseconds = u128::from(picture) * u128::from(NANOSECONDS_A_SECOND);

    Duration::from_nanos((nanoseconds / u128::from(rate.a_second())) as u64)
}

fn frames_heard_by(time: Duration) -> u64 {
    let nanoseconds = u128::from(NANOSECONDS_A_SECOND);

    ((time.as_nanos() * u128::from(FRAMES_A_SECOND) + nanoseconds / 2) / nanoseconds) as u64
}

fn pictures_within(lasts: Duration, rate: Rate) -> u64 {
    let least_of_a_picture = STEP / 2;
    let nanoseconds = u128::from(NANOSECONDS_A_SECOND);

    (lasts.saturating_sub(least_of_a_picture).as_nanos() * u128::from(rate.a_second()))
        .div_ceil(nanoseconds) as u64
}

fn cutscene_named(stage: &mut Stage, name: Option<&str>) -> Result<Entity> {
    let world = &mut stage.game.world;
    let mut all = world.query::<(Entity, &Id, Option<&Name>, &Cutscene)>();

    let mut all: Vec<_> = all.iter(world).collect();

    all.sort_by_key(|(_, id, _, cutscene)| (!cutscene.plays, *id));

    let is_meant = |id: &Id, called: Option<&Name>| {
        name.is_none_or(|name| {
            id.to_string() == name || called.is_some_and(|called| called.0 == name)
        })
    };

    all.into_iter()
        .find(|(_, id, called, _)| is_meant(id, *called))
        .map(|(cutscene, ..)| cutscene)
        .ok_or_else(|| {
            name.map_or(Error::NoCutscene, |name| Error::NoSuchCutscene {
                name: name.to_owned(),
            })
        })
}

impl Led {
    fn by(asked: &Subject, stage: &mut Stage) -> Result<(Self, Duration)> {
        match asked {
            Subject::Cutscene(name) => {
                let cutscene = cutscene_named(stage, name.as_deref())?;
                let world = &mut stage.game.world;
                let mut all = world.query::<(Entity, &mut Cutscene)>();
                let mut lasts = Duration::ZERO;

                for (entity, mut one) in all.iter_mut(world) {
                    one.plays = entity == cutscene;

                    if one.plays {
                        one.seconds = 0.0;
                        lasts = Duration::try_from_secs_f64(one.lasts).unwrap_or_default();
                    }
                }

                Ok((Self::ByItself(cutscene), lasts))
            }

            Subject::Tape(tape) => {
                let winding = Winding::of(Tape::read(tape)?, Duration::ZERO);
                let lasts = winding.end();
                let held = Held::default();

                Ok((Self::ByATape { winding, held }, lasts))
            }
        }
    }

    fn ahead(&self) -> Duration {
        match self {
            Self::ByItself(_) => STEP + AHEAD_OF_A_STEP,
            Self::ByATape { .. } => AHEAD_OF_A_STEP,
        }
    }

    fn next_moment(&self) -> Option<Duration> {
        match self {
            Self::ByItself(_) => None,
            Self::ByATape { winding, .. } => Some(winding.next_moment()),
        }
    }

    fn asks_what_is_due_by(&mut self, now: Duration, stage: &mut Stage) {
        if let Self::ByATape { winding, held } = self {
            let mut bound = stage.game.world.resource_mut::<Bound>();

            winding.asks_what_is_due_by(now, held, &mut bound.0);
        }
    }

    fn is_over(&self, stage: &Stage) -> bool {
        match self {
            Self::ByItself(cutscene) => stage
                .game
                .world
                .get::<Cutscene>(*cutscene)
                .is_none_or(|cutscene| !cutscene.plays),

            Self::ByATape { .. } => false,
        }
    }
}

impl<'a> Set<'a> {
    fn laid(
        gpu: &Gpu,
        mut stage: Stage,
        asked: &'a Shooting,
        stops: &Arc<AtomicBool>,
    ) -> Result<(Self, u64)> {
        stage.lit_by(asked.lighting);
        stage.game.world.resource_mut::<Pointing>().screen = [asked.size.width, asked.size.height];

        let (led, lasts) = Led::by(&asked.subject, &mut stage)?;
        let (desk, mixer) = desk_and_mixer();
        let otherwise = stage.view(None)?;

        let mut set = Self {
            asked,
            studio: Studio::new(gpu).map_err(|source| Error::Render { source })?,
            strip: Strip::new().stopped_by(Arc::clone(stops)),
            cuts: Cuts::default(),
            heard: Heard {
                desk,
                taping: Taping::of(mixer),
            },
            led,
            otherwise,
            elapsed: Duration::ZERO,
            is_left: false,
            stops: Arc::clone(stops),
            stage,
        };

        set.waits_until_the_world_goes_on();
        set.goes_on_for(set.led.ahead())?;
        set.led.asks_what_is_due_by(Duration::ZERO, &mut set.stage);

        Ok((set, pictures_within(lasts, asked.rate)))
    }

    fn waits_until_the_world_goes_on(&mut self) {
        for _ in 0..TURNS_UNTIL_A_WORLD_GOES_ON {
            self.stage.looks_from(self.otherwise.position);
            self.stage.advance(Duration::ZERO);
            self.stage.wait_for_what_is_coming();

            if !self.stage.waits_for_its_regions() {
                return;
            }
        }
    }

    fn goes_on_for(&mut self, passed: Duration) -> Result<()> {
        let looks = self.stage.looks_or(self.otherwise);

        self.stage.looks_from(looks.steady.position);
        self.stage.advance(passed);
        self.grants_what_is_wished()?;
        self.stage.asks_for_all_that_may_sound();
        self.stage.wait_for_what_is_coming();

        let looks = self.stage.looks_or(self.otherwise);

        if self.cuts.is_one_to(looks.looking, passed) {
            self.strip.cuts();
        }

        self.stage.is_seen_by(&looks.view, self.asked.size);
        self.stage
            .hear(Some(&mut self.heard.desk), &looks.steady, passed);

        Ok(())
    }

    fn grants_what_is_wished(&mut self) -> Result<()> {
        for wish in self.stage.take_wishes() {
            match wish {
                Wish::Save { slot, by, says } => {
                    self.stage.save_saying(&slot, Some(by), says.as_ref())?;
                    self.stage.wait_for_its_saves()?;
                }

                Wish::GoTo { .. }
                | Wish::StartOver
                | Wish::BeginAnew
                | Wish::Load { .. }
                | Wish::LoadAllTheSame { .. }
                | Wish::Leave => {
                    self.is_left = true;
                }

                Wish::MakeReady { scene } => self.stage.makes_ready(&scene),

                Wish::FillTheScreen { .. }
                | Wish::LetSceneGo
                | Wish::OpenSettings
                | Wish::Host(_)
                | Wish::Join(_)
                | Wish::GoOnAlone => {}
            }
        }

        Ok(())
    }

    fn is_over(&self) -> bool {
        self.is_left || self.led.is_over(&self.stage)
    }

    fn goes_on_until(&mut self, until: Duration) -> Result<Vec<f32>> {
        let mut heard = Vec::new();

        while self.elapsed < until {
            let next = self
                .led
                .next_moment()
                .filter(|moment| *moment > self.elapsed)
                .map_or(until, |moment| moment.min(until));

            heard.extend(self.heard.taping.until(frames_heard_by(next)));
            self.goes_on_for(next - self.elapsed)?;
            self.elapsed = next;
            self.led.asks_what_is_due_by(next, &mut self.stage);
        }

        Ok(heard)
    }

    fn drawn(&mut self, until: Until) -> Result<Drawn> {
        let render = |source| Error::Render { source };
        let size = self.asked.size;
        let whole = Area::whole(size);
        let pixels = if self.asked.hdr { &HDR } else { &SDR };
        let view = self.stage.looks_or(self.otherwise).view;

        self.stage.lays_its_whole_interface(whole, &view)?;

        if let Some(footage) = self.stage.footage_on_screen() {
            let overlays: Vec<Overlay<'_>> = self.stage.overlays().collect();
            let cover = Cover {
                world_in: whole,
                overlays: &overlays,
                outlines: Outlines::default(),
                helped: None,
                glances: &[],
            };

            let developed = self
                .studio
                .screens_under(footage, size, pixels, Some(&cover))
                .map_err(render)?;

            return Ok(Drawn {
                developed,
                frames: 1,
                grain: None,
            });
        }

        self.stage
            .brings_what_is_wanted(&mut self.studio, (&[view], size))?;

        let overlays: Vec<Overlay<'_>> = self.stage.overlays().collect();
        let glances = self.stage.glances(Duration::MAX);

        let cover = Cover {
            world_in: whole,
            overlays: &overlays,
            outlines: self.stage.outlines(),
            helped: None,
            glances: &glances,
        };
        let shot = Shot {
            scene: self.stage.scene_seen_from(view.position),
            view,
            effort: Effort {
                lit: self.stage.lit(),
                ..Effort::REFERENCE
            },
            size,
            since_the_last: time_of(1, self.asked.rate),
            reveals: None,
        };

        let filmed = self
            .studio
            .filmed_onto(
                &self.stage.world,
                &mut self.strip,
                &shot,
                until,
                (pixels, Some((&cover, size))),
            )
            .map_err(render)?;

        Ok(Drawn {
            developed: filmed.developed,
            frames: u64::from(filmed.spent.frames),
            grain: filmed.spent.grain,
        })
    }

    fn plays_out(
        &mut self,
        (first, end): (u64, u64),
        reel: &mut Reel,
        tells: &mut dyn FnMut(Reached),
    ) -> Result<FilmShot> {
        let of = end - first;
        let mut taken = FilmShot::default();

        for number in 0..end {
            if self.stops.load(Ordering::Relaxed) {
                return Err(Error::FilmStopped);
            }

            if self.is_over() {
                break;
            }

            let is_kept = number >= first;
            let is_the_one_before = number + 1 == first;

            let drawn = if is_kept {
                Some(self.drawn(Until {
                    frames: self.asked.frames,
                    grain: self.asked.grain,
                })?)
            } else {
                if is_the_one_before {
                    self.drawn(Until::after(1))?;
                }

                None
            };

            let heard = self.goes_on_until(time_of(number + 1, self.asked.rate))?;

            if let Some(drawn) = drawn {
                taken.takes(&drawn);
                reel.takes(Developed {
                    pixels: drawn.developed,
                    heard,
                })?;

                tells(Reached {
                    pictures: taken.pictures,
                    of,
                });
            }
        }

        taken.seconds = taken.pictures as f64 / f64::from(self.asked.rate.a_second());

        Ok(taken)
    }
}

struct Drawn {
    developed: Vec<[f32; 4]>,
    frames: u64,
    grain: Option<f32>,
}

impl FilmShot {
    fn takes(&mut self, drawn: &Drawn) {
        self.pictures += 1;
        self.frames += drawn.frames;
        self.grainiest = match (self.grainiest, drawn.grain) {
            (Some(most), Some(grain)) => Some(most.max(grain)),
            (most, grain) => most.or(grain),
        };
    }
}

fn first_and_end(asked: &Shooting, pictures: u64) -> Result<(u64, u64)> {
    let first = pictures_within(asked.after, asked.rate);

    if first >= pictures {
        return Err(Error::NothingLeftToFilm {
            after: asked.after,
            lasts: time_of(pictures, asked.rate),
        });
    }

    let end = asked.lasts.map_or(pictures, |lasts| {
        pictures.min(first + pictures_within(lasts, asked.rate).max(1))
    });

    Ok((first, end))
}

fn filmed(
    (gpu, scene): (&Gpu, &Path),
    asked: &Shooting,
    (folders, makes): (&Folders, &Makes),
    stops: &Arc<AtomicBool>,
    tells: &mut dyn FnMut(Reached),
) -> Result<FilmShot> {
    let onto = Onto::of(&asked.into)?;
    let scratch = Scratch::made()?;
    let folders = Folders {
        settings: scratch.path(SETTINGS),
        saves: scratch.path(SAVES),
        ..folders.clone()
    };
    let mut reel = Reel::begins(onto, asked)?;

    let mut game = makes.another()?;

    game.world
        .get_resource_or_insert_with(|| SpokenIn::WhatItIsMadeIn);

    let stage = Stage::open(gpu, scene, &folders, game)?;
    let (mut set, pictures) = Set::laid(gpu, stage, asked, stops)?;

    let taken = set.plays_out(first_and_end(asked, pictures)?, &mut reel, tells)?;

    reel.ends()?;

    Ok(taken)
}

pub fn shoots_a_film(
    seen: (&Gpu, &Path),
    asked: &Shooting,
    with: (&Folders, &Makes),
    stops: &Arc<AtomicBool>,
    tells: &mut dyn FnMut(Reached),
) -> Result<Wrapped> {
    match filmed(seen, asked, with, stops, tells) {
        Ok(taken) => Ok(Wrapped::Made(taken)),
        Err(_) if stops.load(Ordering::Relaxed) => Ok(Wrapped::Stopped),
        Err(error) => Err(error),
    }
}
