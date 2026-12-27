mod patches;
mod roofs;
mod tracks;

use glam::{DVec2, DVec3, Vec2, Vec3};
use laurus_vk::{Shared, Switches};

pub use self::{patches::Patch, tracks::Track};
pub(crate) use self::{
    patches::Patches,
    roofs::{Lookout, Roofed, Roofer, Roofs},
    tracks::Tracked,
};
use crate::{
    error::Result,
    eye::{Basis, Readied},
    shaders::{self, Curtain, Emitted},
    uncommonly::KNOWS_NOTHING_UNCOMMON,
};

pub(crate) const KNOWS_NO_WEATHER: Switches = Switches::on(1);
const PUDDLES_COVER_WHERE_NO_WEATHER_SAYS: f32 = 0.5;
const METRES_OF_A_ROUND_OF_PUDDLES: f64 = 256.0;
const SECONDS_OF_A_ROUND: f64 = 64.0;
const NO_PICTURE: u32 = u32::MAX;
const DROPS: u32 = 0;
const FLAKES: u32 = 1;
const SPLASHES: u32 = 2;
const SECONDS_OF_A_SPLASH: f64 = 0.2;
const SHARE_SEEN_AHEAD: f32 = 0.35;
const SHARE_OF_THE_WIND_A_DROP_TAKES: f64 = 0.85;
const SECONDS_A_DROP_STREAKS_OVER: f32 = 0.02;
const SECONDS_A_FLAKE_STREAKS_OVER: f32 = 0.004;
const HEAVIER_SOONER_THAN_MORE: f32 = 0.7;
const FARTHEST_MOVED_AND_STILL_TOLD: f64 = 4.0;
pub(crate) const RAIN: u64 = u64::MAX - 1;
pub(crate) const SNOW: u64 = u64::MAX - 2;

pub(crate) struct Weathered<T> {
    within: T,
    without: T,
}

impl<T> Weathered<T> {
    pub fn made(make: impl Fn(Switches) -> Result<T>) -> Result<Self> {
        Ok(Self {
            within: make(Switches::NONE)?,
            without: make(KNOWS_NO_WEATHER.and(KNOWS_NOTHING_UNCOMMON))?,
        })
    }

    pub const fn by(&self, readied: &Readied) -> &T {
        if readied.lookout.is_some() || readied.shows.is_anything() {
            &self.within
        } else {
            &self.without
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Flash {
    pub at: DVec3,
    pub nits: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weather {
    pub rain: f32,
    pub snow: f32,
    pub wet: f32,
    pub pools: f32,
    pub puddles: f32,
    pub lies: f32,
    pub seconds: f64,
    pub blown: DVec2,
    pub wind: Vec2,
    pub flash: Option<Flash>,
}

#[derive(Clone, Copy)]
struct Kind {
    kind: u32,
    metres: f64,
    most: u32,
    half: f32,
    metres_a_second: f64,
    opacity: f32,
    sways: f32,
}

const fn drops(metres: f64, most: u32, half: f32, metres_a_second: f64) -> Kind {
    Kind {
        kind: DROPS,
        metres,
        most,
        half,
        metres_a_second,
        opacity: 0.4,
        sways: 0.0,
    }
}

const fn flakes(metres: f64, most: u32, half: f32, metres_a_second: f64) -> Kind {
    Kind {
        kind: FLAKES,
        metres,
        most,
        half,
        metres_a_second,
        opacity: 0.9,
        sways: 0.12,
    }
}

const RAINS: [Kind; 5] = [
    drops(9.0, 5000, 0.0008, 8.6),
    drops(13.0, 4000, 0.001, 7.4),
    drops(32.0, 6000, 0.0018, 8.2),
    drops(80.0, 5000, 0.004, 7.8),
    Kind {
        kind: SPLASHES,
        metres: 16.0,
        most: 3000,
        half: 0.006,
        metres_a_second: 0.0,
        opacity: 0.4,
        sways: 0.0,
    },
];
const SNOWS: [Kind; 4] = [
    flakes(7.0, 4000, 0.0022, 1.1),
    flakes(11.0, 4000, 0.0028, 0.9),
    flakes(26.0, 7000, 0.004, 1.2),
    flakes(60.0, 6000, 0.008, 1.0),
];

impl Kind {
    fn count(&self, share: f32) -> u32 {
        (self.most as f32 * share.clamp(0.0, 1.0).powf(HEAVIER_SOONER_THAN_MORE)).ceil() as u32
    }

    fn fell(&self, weather: &Weather) -> DVec3 {
        let share = match self.kind {
            DROPS => SHARE_OF_THE_WIND_A_DROP_TAKES,
            FLAKES => 1.0,
            _ => 0.0,
        };
        let blown = weather.blown * share;

        DVec3::new(blown.x, -self.metres_a_second * weather.seconds, blown.y)
    }

    fn streak(&self, weather: &Weather) -> Vec3 {
        let (share, seconds) = match self.kind {
            DROPS => (
                SHARE_OF_THE_WIND_A_DROP_TAKES as f32,
                SECONDS_A_DROP_STREAKS_OVER,
            ),
            FLAKES => (1.0, SECONDS_A_FLAKE_STREAKS_OVER),
            _ => (0.0, 0.0),
        };
        let wind = weather.wind * share;

        Vec3::new(wind.x, -(self.metres_a_second as f32), wind.y) * seconds
    }

    fn curtain(
        &self,
        (weather, before): (&Weather, &Weather),
        (eye, forward): (DVec3, Vec3),
        (first_puff, puffs): (u32, u32),
        (emitter, seed): (u32, u32),
    ) -> Curtain {
        let from = (self.fell(weather) - eye) / self.metres;
        let (periods, down) = if self.kind == SPLASHES {
            let rounds = weather.seconds / SECONDS_OF_A_SPLASH;

            (rounds.floor(), rounds.fract())
        } else {
            (from.y.floor(), from.y - from.y.floor())
        };

        let moved = self.fell(weather) - self.fell(before);
        let since = weather.seconds - before.seconds;
        let is_told = moved.length() < FARTHEST_MOVED_AND_STILL_TOLD;

        Curtain {
            from: [
                (from.x - from.x.floor()) as f32,
                down as f32,
                (from.z - from.z.floor()) as f32,
            ],
            metres: self.metres as f32,
            ahead: (forward * (self.metres as f32 * SHARE_SEEN_AHEAD)).to_array(),
            periods: periods.rem_euclid(f64::from(1 << 24)) as i32,
            moved: if is_told { moved.as_vec3() } else { Vec3::ZERO }.to_array(),
            half: self.half,
            streak: self.streak(weather).to_array(),
            opacity: self.opacity,
            first_puff,
            puffs,
            emitter,
            kind: self.kind,
            seconds: weather.seconds.rem_euclid(SECONDS_OF_A_ROUND) as f32,
            since: if is_told { since as f32 } else { 0.0 },
            sways: self.sways,
            seed,
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub(crate) struct Sown {
    pub emitters: u32,
    pub puffs: u32,
    pub room: u32,
}

pub(crate) struct Fallen {
    pub curtains: Shared,
    pub count: u32,
    pub first_puff: u32,
    pub puffs: u32,
    pub emitted: Vec<Emitted>,
}

impl Weather {
    pub(crate) fn unsaid() -> Self {
        Self {
            puddles: PUDDLES_COVER_WHERE_NO_WEATHER_SAYS,
            ..Self::default()
        }
    }

    pub fn is_none(&self) -> bool {
        [self.rain, self.snow, self.wet, self.pools, self.lies]
            .iter()
            .all(|share| *share <= 0.0)
    }

    pub fn falls(&self) -> bool {
        self.rain > 0.0 || self.snow > 0.0
    }

    pub(crate) fn kept_still(self) -> Self {
        if self.falls() {
            self
        } else {
            Self {
                seconds: 0.0,
                blown: DVec2::ZERO,
                wind: Vec2::ZERO,
                flash: None,
                ..self
            }
        }
    }

    pub(crate) fn lies_as(&self, before: &Self) -> bool {
        (self.wet, self.pools, self.puddles, self.lies)
            == (before.wet, before.pools, before.puddles, before.lies)
    }

    pub(crate) fn whose(&self) -> impl Iterator<Item = u64> + use<> {
        [(self.rain, RAIN), (self.snow, SNOW)]
            .into_iter()
            .filter(|(share, _)| *share > 0.0)
            .map(|(_, whose)| whose)
    }

    pub(crate) fn written(
        &self,
        eye: DVec3,
        things: u32,
        tracked: Option<&Tracked>,
        patches: &Patches,
    ) -> shaders::Weather {
        let [near, far] = roofs::eye_over(eye);

        shaders::Weather {
            eye_near: near,
            eye_far: far,
            eye_among_puddles: eye
                .rem_euclid(DVec3::splat(METRES_OF_A_ROUND_OF_PUDDLES))
                .as_vec3()
                .to_array(),
            above: eye.y as f32,
            rain: self.rain,
            wet: self.wet,
            pools: self.pools,
            puddles: self.puddles,
            lies: self.lies,
            seconds: self.seconds.rem_euclid(SECONDS_OF_A_ROUND) as f32,
            things,
            there: 1,
            flash: self.flash.map_or(0.0, |flash| flash.nits),
            to_the_flash: self
                .flash
                .map_or([0.0; 3], |flash| (flash.at - eye).as_vec3().to_array()),
            eye_among_tracks: tracked.map_or([0.0; 3], |tracked| tracked.eye_among(eye)),
            tracks: tracked.map_or(0, |tracked| tracked.count),
            patches: patches.count,
            patch: patches.written,
        }
    }

    pub(crate) fn fallen(
        &self,
        before: Option<&Self>,
        (eye, basis): (DVec3, &Basis),
        sown: Sown,
        slot_of: impl Fn(u64) -> (u32, bool),
    ) -> Option<Fallen> {
        let before = before.filter(|before| before.falls()).unwrap_or(self);
        let fallings = [(RAIN, self.rain, &RAINS[..]), (SNOW, self.snow, &SNOWS[..])];

        let mut curtains = Vec::new();
        let mut emitted = Vec::new();
        let mut puffs = 0;
        let mut seed = 0;

        for (whose, share, kinds) in fallings {
            seed += kinds.len() as u32;

            if share <= 0.0 {
                continue;
            }

            let emitter = sown.emitters + emitted.len() as u32;
            let first_puff = sown.puffs + puffs;

            for (kind, seed) in kinds.iter().zip(seed..) {
                let count = kind.count(share).min(sown.room - puffs);

                if count > 0 {
                    curtains.push(kind.curtain(
                        (self, before),
                        (eye, basis.forward),
                        (sown.puffs + puffs, count),
                        (emitter, seed),
                    ));
                    puffs += count;
                }
            }

            let (slot, remembers) = slot_of(whose);

            emitted.push(Emitted {
                first_puff,
                puffs: sown.puffs + puffs - first_puff,
                seed: whose as u32,
                life: 1.0,
                material: NO_PICTURE,
                pages: [1, 1],
                slot,
                remembers: remembers.into(),
                ..Emitted::ZEROED
            });
        }

        (puffs > 0).then(|| Fallen {
            curtains: Shared::of(
                &curtains
                    .iter()
                    .flat_map(Curtain::bytes)
                    .collect::<Vec<u8>>(),
            ),
            count: curtains.len() as u32,
            first_puff: sown.puffs,
            puffs,
            emitted,
        })
    }
}
