use std::collections::BTreeMap;

use glam::DVec3;
use laurus_vk::Shared;

use crate::{
    particles::{Emitter, Row},
    shaders::{self, Splashing},
};

const CARRIED_AT_MOST: f32 = 8.0;
const FARTHEST_FROM_ITS_ANCHOR: f64 = 256.0;
const MOST_STRETCHES_AT_ONCE: u64 = 1 << 22;
const MOST_STRETCHES_OF_ONE: u64 = 2048;
const ROOM_FOR_A_STRIKE: f64 = 8.0;
const LEAST_STRIKES_TOLD: f64 = 16.0;
const MOST_STRIKES_TOLD: u32 = 1 << 13;
const NEARLY_A_STEP: f64 = 1e-6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub enum AtASurface {
    Bounces = 1,
    Slides,
    Stays,
    Goes,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Splash {
    pub drops: u32,
    pub of: Box<Emitter>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Meets {
    pub does: AtASurface,
    pub keeps_along: f32,
    pub keeps_against: f32,
    pub solid: f32,
    pub most_strikes: u32,
    pub seconds_a_step: f64,
    pub splash: Option<Splash>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Held {
    pub strikes: u32,
    each: u64,
    first_flight: u32,
    flights: u32,
    first_birth: u64,
    anchor: DVec3,
    seconds: f64,
    step: i64,
}

pub struct Meetings {
    pub table: Shared,
    pub splashed: Shared,
    pub count: u32,
    pub flights: u32,
    pub splashings: u32,
    pub drops: u32,
    pub some_lie: bool,
}

#[derive(Default)]
pub struct Timed {
    meetings: Vec<shaders::Meeting>,
    from_birth: Vec<u64>,
    splashings: Vec<Splashing>,
    held: BTreeMap<u64, Held>,
    flights: u32,
    drops: u32,
    some_lie: bool,
}

impl Splash {
    pub fn strikes_told(&self, struck_at_once: f64, before: Option<u32>) -> u32 {
        let wanted = (struck_at_once * ROOM_FOR_A_STRIKE + LEAST_STRIKES_TOLD)
            .min(f64::from(MOST_STRIKES_TOLD)) as u32;
        let wanted = wanted.next_power_of_two();

        before
            .filter(|before| *before == wanted * 2)
            .unwrap_or(wanted)
    }
}

impl Meets {
    pub fn splash(&self) -> Option<&Splash> {
        self.splash
            .as_ref()
            .filter(|splash| splash.drops > 0 && splash.of.puffs.may_ever_be_seen())
    }

    pub fn splash_lasts(&self) -> f32 {
        self.splash().map_or(0.0, |splash| splash.of.puffs.life)
    }

    pub fn reaches_farther(&self) -> f32 {
        let carried = if self.does == AtASurface::Stays {
            CARRIED_AT_MOST
        } else {
            0.0
        };

        carried + self.splash().map_or(0.0, |splash| splash.of.wanders())
    }
}

impl Held {
    fn goes_on(&self, row: &Row<'_>, seconds: f64, something_moved: bool) -> bool {
        let is_as_it_was = !something_moved && row.was == Some(row.emitter);

        seconds > self.seconds || (seconds.to_bits() == self.seconds.to_bits() && is_as_it_was)
    }
}

impl Timed {
    pub(super) fn meets(
        &mut self,
        row: &Row<'_>,
        emitter: u32,
        held: Option<&Held>,
        something_moved: bool,
        eye: DVec3,
    ) {
        let (Some(meets), Some(now), Some((centre, reach))) =
            (&row.emitter.meets, row.emitter.now(), row.emitter.ball())
        else {
            return;
        };
        let each = row.emitter.each_of_its_roots();

        let held = held
            .filter(|held| held.each == each && held.goes_on(row, now.seconds, something_moved));
        let (first, heeded) = row.emitter.heeded();

        let first_birth = first + heeded.saturating_sub(u64::from(row.puffs));
        let step = (now.seconds / meets.seconds_a_step + NEARLY_A_STEP).floor() as i64;
        let latest = now.seconds - step as f64 * meets.seconds_a_step;
        let steps_of_a_life = (f64::from(row.emitter.puffs.life) / meets.seconds_a_step).ceil();

        let anchor = held
            .map(|held| held.anchor)
            .filter(|anchor| anchor.distance(now.at) < FARTHEST_FROM_ITS_ANCHOR)
            .unwrap_or(now.at);
        let steps = held
            .map_or(0, |held| step.saturating_sub(held.step).max(0))
            .min(steps_of_a_life as i64 + 1);

        let from_birth = if held.is_some() {
            0
        } else {
            steps_of_a_life as u64
        };

        self.meetings.push(shaders::Meeting {
            emitter,
            does: meets.does as u32,
            keeps_along: meets.keeps_along.clamp(0.0, 1.0),
            keeps_against: meets.keeps_against.clamp(0.0, 1.0),
            solid: meets.solid.clamp(0.0, 1.0),
            most_strikes: meets.most_strikes,
            latest: latest.max(0.0) as f32,
            step: meets.seconds_a_step as f32,
            steps: steps as u32,
            stride: 1,
            first_flight: self.flights,
            flights: row.puffs,
            first_flight_before: held.map_or(0, |held| held.first_flight),
            flights_before: held.map_or(0, |held| held.flights),
            births_since: held.map_or(0, |held| {
                (first_birth as i64 - held.first_birth as i64)
                    .clamp(i64::from(i32::MIN) / 2, i64::from(i32::MAX) / 2) as i32
            }),
            splash_lasts: meets.splash_lasts(),
            anchor: (anchor - eye).as_vec3().to_array(),
            anchor_went: held
                .map_or(DVec3::ZERO, |held| held.anchor - anchor)
                .as_vec3()
                .to_array(),
            centre: (centre - eye).as_vec3().to_array(),
            reach,
        });
        self.from_birth.push(from_birth * u64::from(row.puffs));
        self.held.insert(
            row.emitter.whose,
            Held {
                strikes: row.strikes,
                each,
                first_flight: self.flights,
                flights: row.puffs,
                first_birth,
                anchor,
                seconds: now.seconds,
                step,
            },
        );
        self.flights += row.puffs;
        self.some_lie |= meets.does == AtASurface::Stays;
    }

    pub(super) fn splashes(&mut self, row: &Row<'_>, (emitter, meeting): (u32, u32), each: u32) {
        let Some(held) = self.held.get(&row.emitter.whose) else {
            return;
        };

        self.splashings.push(Splashing {
            emitter,
            meeting,
            first_drop: self.drops,
            strikes: row.strikes,
            each,
            first_of_them: (held.first_birth % u64::from(row.strikes)) as u32,
        });
        self.drops += row.strikes * each;
    }

    pub fn finished(mut self) -> Option<(Meetings, BTreeMap<u64, Held>)> {
        let together: u64 = self.from_birth.iter().sum();
        let shared_out = together.div_ceil(MOST_STRETCHES_AT_ONCE).max(1);

        for (meeting, from_birth) in self.meetings.iter_mut().zip(&self.from_birth) {
            let of_one = from_birth / u64::from(meeting.flights.max(1));

            if *from_birth > 0 {
                meeting.stride = shared_out.max(of_one.div_ceil(MOST_STRETCHES_OF_ONE)) as u32;
            }
        }

        let table: Vec<u8> = self
            .meetings
            .iter()
            .flat_map(shaders::Meeting::bytes)
            .collect();
        let splashed: Vec<u8> = self.splashings.iter().flat_map(Splashing::bytes).collect();

        (self.flights > 0).then(|| {
            (
                Meetings {
                    table: Shared::of(&table),
                    splashed: Shared::of(&splashed),
                    count: self.meetings.len() as u32,
                    flights: self.flights,
                    splashings: self.splashings.len() as u32,
                    drops: self.drops,
                    some_lie: self.some_lie,
                },
                self.held,
            )
        })
    }
}
