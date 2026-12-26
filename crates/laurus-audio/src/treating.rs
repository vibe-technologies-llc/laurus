use std::{array::from_fn, f32::consts::PI, f64::consts::TAU};

use crate::{
    RATE,
    giving_way::{Group, MOST_GROUPS},
    mixer::{Block, FADES_OVER},
    speakers::{MOST_SPEAKERS, Speakers},
    strand::{LEAST_FADE_A_FRAME, toward},
};

const MOST_TREATED: usize = MOST_GROUPS + 1;
const ALL_OF_THEM: usize = MOST_GROUPS;
const LOWEST: f32 = 20.0;
const HIGHEST: f32 = 20_000.0;
const HARDEST_DRIVEN: f32 = 40.0;
const QUIETEST: f32 = -60.0;
const LOUDEST: f32 = 24.0;
const AS_LOUD_AS_BEFORE_AT: f32 = 0.25;
const RINGS_NO_MORE_AT: f32 = -100.0;
pub const LOUDEST_RINGING: f32 = -30.0;
const DECIBELS_OF_TEN_TIMES: f32 = 20.0;
const FRAMES_A_SECOND: f32 = RATE as f32;
const DAMPED_THE_MORE: f32 = 1.847_759;
const DAMPED_THE_LESS: f32 = 0.765_366_9;
const KEEPS_NUMBERS_NORMAL: f32 = 1e-18;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Treated {
    Group(Group),
    All,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Treatment {
    pub share: f32,
    pub over: f32,
    pub keeps_from: f32,
    pub keeps_to: f32,
    pub driven: f32,
    pub louder: f32,
    pub rings_at: f32,
    pub rings: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Treatments {
    of: [Option<Treatment>; MOST_TREATED],
    pub(crate) ringing_rests: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Eased {
    share: f32,
    keeps_from: f32,
    keeps_to: f32,
    driven: f32,
    louder: f32,
}

#[derive(Clone, Copy, Debug, Default)]
struct Easing {
    wanted: Option<Eased>,
    now: Eased,
    over: f32,
    comes_at_once: bool,
}

#[derive(Clone, Copy, Debug, Default)]
struct Ringing {
    turned: f64,
    hertz: f32,
    wanted_hertz: f32,
    loud: f32,
    wanted: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Worked {
    share: f32,
    from: f32,
    to: f32,
    bends: f32,
    loud: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Turning {
    straight: f32,
    crossed: f32,
    twice: f32,
    damped: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Sections {
    share: f32,
    bends: f32,
    loud: f32,
    below: [Turning; 2],
    above: [Turning; 2],
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Course {
    Steady(Sections),
    Goes { from: Worked, a_frame: Worked },
}

#[derive(Clone, Copy)]
struct Held<const LANES: usize> {
    once: [f32; LANES],
    twice: [f32; LANES],
}

pub struct Line<const LANES: usize> {
    now: Eased,
    has_begun: bool,
    below: [Held<LANES>; 2],
    above: [Held<LANES>; 2],
}

pub struct Treating {
    easing: [Easing; MOST_TREATED],
    ringing: [Ringing; MOST_TREATED],
    ringing_rests: bool,
    awake: f32,
    all: Line<MOST_SPEAKERS>,
}

fn of_decibels(decibels: f32) -> f32 {
    10.0_f32.powf(decibels / DECIBELS_OF_TEN_TIMES)
}

fn turning_at(share_of_the_octaves: f32) -> f32 {
    let hertz = LOWEST * (HIGHEST / LOWEST).powf(share_of_the_octaves);

    (PI * hertz / FRAMES_A_SECOND).tan()
}

impl Treated {
    const fn number(self) -> usize {
        match self {
            Self::Group(group) => group.number(),
            Self::All => ALL_OF_THEM,
        }
    }
}

impl Treatment {
    fn is_finite(&self) -> bool {
        [
            self.share,
            self.over,
            self.keeps_from,
            self.keeps_to,
            self.driven,
            self.louder,
            self.rings_at,
            self.rings,
        ]
        .into_iter()
        .all(f32::is_finite)
    }

    fn rings(&self) -> f32 {
        if self.rings <= RINGS_NO_MORE_AT {
            0.0
        } else {
            of_decibels(self.rings.min(LOUDEST_RINGING)) * self.share.clamp(0.0, 1.0)
        }
    }
}

impl Treatments {
    pub fn with_ringing_at_rest(ringing_rests: bool) -> Self {
        Self {
            ringing_rests,
            ..Self::default()
        }
    }

    pub fn treats(&mut self, whom: Treated, treatment: Treatment) {
        let held = &mut self.of[whom.number()];

        if treatment.is_finite() && held.is_none_or(|held| treatment.share > held.share) {
            *held = Some(treatment);
        }
    }

    pub fn takes_after(&mut self, group: Group, another: Group) {
        self.of[group.number()] = self.of[another.number()].map(|treatment| Treatment {
            rings: RINGS_NO_MORE_AT,
            ..treatment
        });
    }

    pub(crate) const fn of(&self, number: usize) -> Option<Treatment> {
        self.of[number]
    }

    pub(crate) const fn takes(&mut self, number: usize, treatment: Option<Treatment>) {
        self.of[number] = treatment;
    }

    pub(crate) const fn every() -> std::ops::Range<usize> {
        0..MOST_TREATED
    }
}

impl From<Treatment> for Eased {
    fn from(treatment: Treatment) -> Self {
        let along =
            |hertz: f32| (hertz.clamp(LOWEST, HIGHEST) / LOWEST).ln() / (HIGHEST / LOWEST).ln();

        Self {
            share: treatment.share.clamp(0.0, 1.0),
            keeps_from: along(treatment.keeps_from),
            keeps_to: along(treatment.keeps_to.max(treatment.keeps_from)),
            driven: (treatment.driven / HARDEST_DRIVEN).clamp(0.0, 1.0),
            louder: ((treatment.louder - QUIETEST) / (LOUDEST - QUIETEST)).clamp(0.0, 1.0),
        }
    }
}

impl Eased {
    pub const NONE: Self = Self {
        share: 0.0,
        keeps_from: 0.0,
        keeps_to: 0.0,
        driven: 0.0,
        louder: 0.0,
    };

    fn heard_by(self, share: f32) -> Self {
        Self { share, ..self }
    }

    fn goes_toward(self, wanted: Self, by: f32) -> Self {
        if wanted.share <= 0.0 {
            return self.heard_by(toward(self.share, 0.0, by));
        }

        let was = if self.share <= 0.0 {
            wanted.heard_by(0.0)
        } else {
            self
        };

        Self {
            share: toward(was.share, wanted.share, by),
            keeps_from: toward(was.keeps_from, wanted.keeps_from, by),
            keeps_to: toward(was.keeps_to, wanted.keeps_to, by),
            driven: toward(was.driven, wanted.driven, by),
            louder: toward(was.louder, wanted.louder, by),
        }
    }

    fn worked(self) -> Worked {
        let bends = of_decibels(self.driven * HARDEST_DRIVEN) - 1.0;
        let loud = of_decibels(QUIETEST + self.louder * (LOUDEST - QUIETEST));

        Worked {
            share: self.share,
            from: turning_at(self.keeps_from),
            to: turning_at(self.keeps_to),
            bends,
            loud: loud * (1.0 + (bends * AS_LOUD_AS_BEFORE_AT).powi(2)).sqrt(),
        }
    }
}

impl Easing {
    fn follows(&mut self, treatment: Option<Treatment>, at_once: bool) {
        self.comes_at_once = at_once;

        if let Some(treatment) = treatment {
            self.over = treatment.over;
        }

        self.wanted = treatment.map(Eased::from);
    }

    fn seconds(&self) -> f32 {
        if self.comes_at_once {
            FADES_OVER
        } else {
            self.over.max(FADES_OVER)
        }
    }

    fn goes_on(&mut self) {
        let by = Block::FRAMES as f32 / FRAMES_A_SECOND / self.seconds();

        self.now = self.now.goes_toward(self.wanted.unwrap_or(Eased::NONE), by);
    }
}

impl Ringing {
    const SILENT: Self = Self {
        turned: 0.0,
        hertz: 0.0,
        wanted_hertz: 0.0,
        loud: 0.0,
        wanted: 0.0,
    };

    fn follows(&mut self, treatment: Option<Treatment>) {
        self.wanted = treatment.map_or(0.0, |treatment| treatment.rings());

        if let Some(treatment) = treatment.filter(|_| self.wanted > 0.0) {
            self.wanted_hertz = treatment.rings_at.clamp(LOWEST, HIGHEST);
        }
    }

    fn is_silent(&self) -> bool {
        self.loud <= 0.0 && self.wanted <= 0.0
    }

    fn sounds(&mut self, (share, by): (f32, f32), into: &mut [f32; Block::FRAMES]) {
        if self.is_silent() {
            return;
        }

        if self.loud <= 0.0 {
            self.hertz = self.wanted_hertz;
        }

        let hertz_a_frame = (self.wanted_hertz - self.hertz) / Block::FRAMES as f32;
        let loudest = of_decibels(LOUDEST_RINGING);

        for sample in into {
            self.hertz += hertz_a_frame;
            self.loud = toward(self.loud, self.wanted * share, by * loudest);
            self.turned = (self.turned + f64::from(self.hertz) / f64::from(RATE)).fract();
            *sample += (self.turned * TAU).sin() as f32 * self.loud;
        }
    }
}

impl Turning {
    fn of(turns: f32, damped: f32) -> Self {
        let straight = 1.0 / (1.0 + turns * (turns + damped));
        let crossed = turns * straight;

        Self {
            straight,
            crossed,
            twice: turns * crossed,
            damped,
        }
    }

    fn both(turns: f32) -> [Self; 2] {
        [DAMPED_THE_MORE, DAMPED_THE_LESS].map(|damped| Self::of(turns, damped))
    }
}

impl Worked {
    fn sections(self) -> Sections {
        Sections {
            share: self.share,
            bends: self.bends,
            loud: self.loud,
            below: Turning::both(self.from),
            above: Turning::both(self.to),
        }
    }

    fn between(self, other: Self, of: impl Fn(f32, f32) -> f32) -> Self {
        Self {
            share: of(self.share, other.share),
            from: of(self.from, other.from),
            to: of(self.to, other.to),
            bends: of(self.bends, other.bends),
            loud: of(self.loud, other.loud),
        }
    }
}

impl<const LANES: usize> Held<LANES> {
    const NOTHING: Self = Self {
        once: [0.0; LANES],
        twice: [0.0; LANES],
    };

    #[inline]
    fn pass(&mut self, turning: &Turning, now: [f32; LANES]) -> [[f32; LANES]; 2] {
        let leans: [f32; LANES] = from_fn(|lane| now[lane] - self.twice[lane]);
        let band: [f32; LANES] =
            from_fn(|lane| turning.straight * self.once[lane] + turning.crossed * leans[lane]);
        let low: [f32; LANES] = from_fn(|lane| {
            self.twice[lane] + turning.crossed * self.once[lane] + turning.twice * leans[lane]
        });

        self.once = from_fn(|lane| 2.0 * band[lane] - self.once[lane]);
        self.twice = from_fn(|lane| 2.0 * low[lane] - self.twice[lane]);

        [
            low,
            from_fn(|lane| now[lane] - turning.damped * band[lane] - low[lane]),
        ]
    }
}

impl<const LANES: usize> Line<LANES> {
    pub const NEW: Self = Self {
        now: Eased::NONE,
        has_begun: false,
        below: [Held::NOTHING; 2],
        above: [Held::NOTHING; 2],
    };

    pub const fn forgets(&mut self) {
        *self = Self::NEW;
    }

    pub fn follows(&mut self, wanted: &Eased, frames: usize) -> Option<Course> {
        if !self.has_begun {
            self.now = *wanted;
            self.has_begun = true;
        }

        if self.now.share <= 0.0 && wanted.share <= 0.0 {
            return None;
        }

        if self.now.share <= 0.0 {
            self.now = wanted.heard_by(0.0);
            self.below = [Held::NOTHING; 2];
            self.above = [Held::NOTHING; 2];
        }

        let was = self.now;

        self.now = was.goes_toward(*wanted, LEAST_FADE_A_FRAME * frames as f32);

        let from = was.worked();

        Some(if self.now == was {
            Course::Steady(from.sections())
        } else {
            Course::Goes {
                from,
                a_frame: from.between(self.now.worked(), |from, to| (to - from) / frames as f32),
            }
        })
    }

    #[inline]
    pub fn pass(&mut self, course: &Course, frame: usize, now: [f32; LANES]) -> [f32; LANES] {
        match course {
            Course::Steady(sections) => self.through(sections, now),

            Course::Goes { from, a_frame } => {
                let sections = from
                    .between(*a_frame, |from, a_frame| {
                        from + a_frame * (frame + 1) as f32
                    })
                    .sections();

                self.through(&sections, now)
            }
        }
    }

    #[inline]
    fn through(&mut self, sections: &Sections, now: [f32; LANES]) -> [f32; LANES] {
        let Sections {
            share,
            bends,
            loud,
            below,
            above,
        } = sections;

        let entering = now.map(|sample| sample + KEEPS_NUMBERS_NORMAL);
        let [_, once] = self.below[0].pass(&below[0], entering);
        let [_, risen] = self.below[1].pass(&below[1], once);
        let [banded, _] = self.above[0].pass(&above[0], risen);

        let bent = if *bends > 0.0 {
            banded.map(|sample| sample * loud / (1.0 + (bends * sample).powi(2)).sqrt())
        } else {
            banded.map(|sample| sample * loud)
        };
        let [heard, _] = self.above[1].pass(&above[1], bent);

        from_fn(|lane| now[lane] + (heard[lane] - now[lane]) * share)
    }
}

impl Treating {
    pub const fn new() -> Self {
        Self {
            easing: [Easing {
                wanted: None,
                now: Eased::NONE,
                over: 0.0,
                comes_at_once: false,
            }; MOST_TREATED],
            ringing: [Ringing::SILENT; MOST_TREATED],
            ringing_rests: false,
            awake: 1.0,
            all: Line::NEW,
        }
    }

    pub fn follows(&mut self, number: usize, treatment: Option<Treatment>, at_once: bool) {
        self.easing[number].follows(treatment, at_once);
        self.ringing[number].follows(treatment);

        if at_once && self.awake <= 0.0 {
            self.ringing[number].loud = 0.0;
        }
    }

    pub const fn ringing_rests(&mut self, rests: bool) {
        self.ringing_rests = rests;
    }

    pub fn goes_on(&mut self) {
        self.easing.iter_mut().for_each(Easing::goes_on);
    }

    pub const fn of_group(&self, group: Option<Group>) -> &Eased {
        match group {
            Some(group) => &self.easing[group.number()].now,
            None => &Eased::NONE,
        }
    }

    pub fn treats_all(&mut self, speakers: &Speakers, into: &mut Block) {
        let wanted = self.easing[ALL_OF_THEM].now;

        if let Some(course) = self.all.follows(&wanted, Block::FRAMES) {
            for (frame, heard) in into.frames.iter_mut().enumerate() {
                *heard = self.all.pass(&course, frame, *heard);
            }
        }

        self.rings(speakers, into);
    }

    fn rings(&mut self, speakers: &Speakers, into: &mut Block) {
        let is_at_rest = self.ringing_rests && self.awake <= 0.0;

        if is_at_rest || self.ringing.iter().all(Ringing::is_silent) {
            return;
        }

        let together: f32 = self.ringing.iter().map(|ringing| ringing.wanted).sum();
        let share = (of_decibels(LOUDEST_RINGING) / together.max(f32::MIN_POSITIVE)).min(1.0);
        let [gains, _] = speakers.plain(1);
        let mut rung = [0.0; Block::FRAMES];

        for (ringing, easing) in self.ringing.iter_mut().zip(&self.easing) {
            let a_frame = 1.0 / (easing.seconds() * FRAMES_A_SECOND);

            ringing.sounds((share, a_frame), &mut rung);
        }

        let awake = if self.ringing_rests { 0.0 } else { 1.0 };

        for (frame, rung) in into.frames.iter_mut().zip(rung) {
            self.awake = toward(self.awake, awake, LEAST_FADE_A_FRAME);

            for (heard, gain) in frame.iter_mut().zip(gains) {
                *heard += rung * gain * self.awake;
            }
        }
    }
}

#[cfg(test)]
mod tests;
