mod coursing;
mod meeting;

use std::{collections::BTreeMap, f32::consts::SQRT_2, iter, mem};

use glam::{DVec3, Quat, Vec3};
use laurus_platform::Size;
use laurus_vk::{Clip, Compute, Flat, Format, Graph, Kept, Over, Picture, Raster, Records, Shared};

pub use crate::particles::{
    coursing::{Course, DEEPEST_CHAIN, GIVEN_BY_STEPS, LetGo, LetsGo},
    meeting::{AtASurface, Meets, Splash},
};
use crate::{
    culling::{SLOTS_OF_A_GROUP, over_groups, room_for},
    error::Result,
    eye::{Basis, NEAREST, Readied},
    gpu::Gpu,
    ground::Look,
    heavens::knows_the_heavens,
    lasting::Given,
    painter::{Surfaces, shows_the_world, shows_the_world_and_its_decals},
    particles::{
        coursing::{Coursed, Coursing, NO_COURSE},
        meeting::{Held, Meetings, Timed},
    },
    probes::{Atlases, knows_the_probes},
    reconstructor::Guide,
    shaders::{
        self, Basking, Bathed, Bathing, Dashing, Effecting, Emitted, Falling, Flight, Flying,
        Mingling, Moment, Puff, Ranking, Stepping, Wafting, basked, bathed, effected, fallen,
        flown, mingled, puffed, ranked, splashed, wafted,
    },
    shone::{Lamplit, Shiner, may_be_seen},
    uncommonly::{Entries, Walked},
    weather::{Fallen, Sown, Weather},
    world::World,
};

pub const MOST_PARTICLES: u32 = 1 << 16;
pub const MOST_EMITTERS: usize = 256;
pub const MOST_KNOTS: usize = 128;
const MOMENTS: usize = 3;
const FALLS_A_SECOND_SQUARED: f32 = 9.81;
const LEAST_DRAG_THE_WIND_NEEDS: f32 = 1e-2;
const SWIRLS_ARE_AS_FAR_APART_AS_THEY_REACH_TIMES: f32 = 4.0;
const KNOTS_OF_A_SWIRL: f64 = 64.0;
const MOST_A_SWIRL_CARRIES: f32 = 1.75;
const NO_PICTURE: u32 = u32::MAX;
const CORNERS_OF_A_PUFF: u32 = 6;
const TERMS_KEPT_OF_AN_EMITTER: u64 = 10;
const BYTES_OF_A_TERM: u64 = 16;
const BYTES_OF_A_PLACE_IN_LINE: u64 = 4;
const A_BLOCK_IN_LINE: u32 = 2048;
const THREADS_IN_LINE: u32 = 128;
const PUSHED_OFF_BY_HALVES: f32 = 2.0;
const NOTHING_HELD: [u8; 16] = [0; 16];
const PUFFS_LAID: [Format; 2] = [Format::FourHalves; 2];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
enum Turn {
    WholeBlocks,
    Folded,
    Spread,
    WithinBlocks,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Begins {
    AtAPoint,
    InABall(Vec3),
    InABox(Vec3),
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Aged {
    pub half: f32,
    pub colour: Vec3,
    pub opacity: f32,
    pub nits: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Pages {
    pub look: Look,
    pub across: u32,
    pub down: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Puffs {
    pub life: f32,
    pub varies: f32,
    pub begins: Begins,
    pub speed: f32,
    pub spread: f32,
    pub weight: f32,
    pub drag: f32,
    pub swirls: f32,
    pub spin: f32,
    pub streaks: f32,
    pub ripe: f32,
    pub aged: [Aged; MOMENTS],
    pub ragged: f32,
    pub pages: Option<Pages>,
    pub carried: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Knot {
    pub seconds: f64,
    pub births: f64,
    pub at: DVec3,
    pub turned: Quat,
    pub blown: DVec3,
    pub lagging: DVec3,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Emitter {
    pub whose: u64,
    pub number: u32,
    pub puffs: Puffs,
    pub trail: Vec<Knot>,
    pub meets: Option<Meets>,
    pub course: Option<Course>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct ParticlesDrawn {
    pub emitters: u32,
    pub particles: u32,
    pub left_out: u32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Reaches {
    centre: DVec3,
    radius: f32,
}

#[derive(Default)]
pub(crate) struct Berth {
    slots: BTreeMap<u64, u32>,
    gathered: Kept,
    flights: Kept,
    flights_held: u32,
    held: BTreeMap<u64, Held>,
    leaves_some_out: bool,
    heeds_less_than_asked: bool,
}

struct Row<'a> {
    emitter: &'a Emitter,
    was: Option<&'a Emitter>,
    puffs: u32,
    strikes: u32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct Taken {
    puffs: u32,
    strikes: u32,
}

#[derive(Default)]
struct Rows {
    emitted: Vec<u8>,
    knots: Vec<u8>,
    emitters: u32,
    knots_so_far: u32,
    puffs: u32,
    coursing: Coursing,
}

pub(crate) struct Wafted {
    emitted: Shared,
    knots: Shared,
    slots: BTreeMap<u64, u32>,
    emitters: u32,
    puffs: u32,
    flying_freely: Wafting,
    coursed: Option<Coursed>,
    meetings: Option<Meetings>,
    held: BTreeMap<u64, Held>,
    fallen: Option<Fallen>,
    asks_in_vain: bool,
}

pub(crate) struct Seen<'a> {
    pub basis: &'a Basis,
    pub eye: DVec3,
    pub exposure: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct Lately<'a> {
    pub emitters: &'a [Emitter],
    pub something_moved: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct Bath<'g> {
    pub lamplit: &'g Lamplit,
    pub lamps: Option<Records>,
    pub sky: Option<Records>,
    pub cells: Option<Records>,
    pub probes: Option<Atlases>,
}

#[derive(Clone, Copy)]
pub(crate) struct Laid {
    over: Picture,
    moved: Picture,
}

pub(crate) struct Mingled {
    pub light: Picture,
    pub given: Given,
}

pub(crate) struct Particles {
    wafted: Compute,
    effected: Compute,
    fallen: Compute,
    flown: Compute,
    flown_by_steps: Compute,
    splashed: Compute,
    splashed_by_steps: Compute,
    basked: Walked<Compute>,
    bathed: Compute,
    bathed_where_some_lie: Compute,
    bathed_in_falling_weather: Compute,
    ranked: Compute,
    puffed: Raster,
    puffed_where_some_lie: Raster,
    mingled: Compute,
}

fn gone_by(drag: f32, age: f32) -> [f32; 2] {
    let folds = drag * age;

    if folds < 1e-2 {
        [
            age * (1.0 - folds * 0.5),
            age * age * (0.5 - folds * (1.0 / 6.0)),
        ]
    } else {
        let gone = (1.0 - (-folds).exp()) / drag;

        [gone, (age - gone) / drag]
    }
}

impl Begins {
    const fn half(self) -> Vec3 {
        match self {
            Self::AtAPoint => Vec3::ZERO,
            Self::InABall(half) | Self::InABox(half) => half,
        }
    }
}

impl Puffs {
    fn largest_half(&self) -> f32 {
        self.aged.iter().map(|aged| aged.half).fold(0.0, f32::max)
    }

    fn may_ever_be_seen(&self) -> bool {
        self.life > 0.0
            && self.largest_half() > 0.0
            && self.aged.iter().any(|aged| aged.opacity > 0.0)
    }

    fn falls(&self) -> Vec3 {
        Vec3::NEG_Y * (self.weight * FALLS_A_SECOND_SQUARED)
    }

    fn is_blown(&self) -> bool {
        self.drag > LEAST_DRAG_THE_WIND_NEEDS
    }

    fn wanders(&self, trail: &[Knot]) -> f32 {
        let [gone, fallen] = gone_by(self.drag, self.life);
        let blown: f64 = if self.is_blown() {
            trail
                .windows(2)
                .map(|two| (two[1].blown - two[0].blown).length())
                .sum()
        } else {
            0.0
        };

        self.begins.half().length()
            + self.speed.abs() * gone
            + self.falls().length() * fallen
            + blown as f32
            + self.swirls * MOST_A_SWIRL_CARRIES
            + self.largest_half() * SQRT_2
            + (self.speed.abs() + self.falls().length() * self.life) * self.streaks
    }

    fn swirls_a_metre(&self) -> f32 {
        1.0 / (self.swirls * SWIRLS_ARE_AS_FAR_APART_AS_THEY_REACH_TIMES).max(1e-3)
    }
}

impl Emitter {
    fn now(&self) -> Option<&Knot> {
        self.trail.last()
    }

    fn births_at(&self, seconds: f64) -> f64 {
        let past = self.trail.partition_point(|knot| knot.seconds <= seconds);

        match (past.checked_sub(1), self.trail.get(past)) {
            (Some(before), Some(after)) => {
                let before = &self.trail[before];
                let share = (seconds - before.seconds) / (after.seconds - before.seconds);

                before.births + (after.births - before.births) * share
            }

            (Some(last), None) => self.trail[last].births,
            (None, Some(first)) => first.births,
            (None, None) => 0.0,
        }
    }

    fn born_between(&self, [least, most]: [f32; 2]) -> (u64, u64) {
        let Some(now) = self.now() else {
            return (0, 0);
        };
        let first = self.births_at(now.seconds - f64::from(most)).max(0.0) as u64;

        let births = if least > 0.0 {
            self.births_at(now.seconds - f64::from(least))
        } else {
            now.births
        };

        (first, (births.max(0.0) as u64).saturating_sub(first))
    }

    fn chain(&self) -> impl Iterator<Item = &Self> {
        iter::successors(Some(self), |emitter| {
            emitter.let_go().map(|let_go| &*let_go.by)
        })
    }

    fn let_go(&self) -> Option<&LetGo> {
        self.course
            .as_ref()
            .and_then(|course| course.let_go.as_ref())
    }

    fn root(&self) -> &Self {
        self.chain().last().unwrap_or(self)
    }

    fn is_carried(&self) -> bool {
        self.meets.is_none() && self.root().puffs.carried
    }

    fn asks_in_vain_to_be_carried(&self) -> bool {
        self.meets.is_some() && self.root().puffs.carried
    }

    fn lasts(&self) -> f32 {
        self.puffs.life + self.meets.as_ref().map_or(0.0, Meets::splash_lasts)
    }

    fn each_of_its_roots(&self) -> u64 {
        self.chain()
            .filter_map(|emitter| Some(u64::from(emitter.let_go()?.each(emitter.lasts()))))
            .fold(1, u64::saturating_mul)
    }

    fn roots_heeded_for(&self, seconds: f32) -> (u64, u64) {
        if !self.puffs.may_ever_be_seen() {
            return (0, 0);
        }

        let [least, most] = self
            .chain()
            .filter_map(Self::let_go)
            .fold([0.0, seconds], |[least, most], let_go| {
                [least + let_go.soonest(), most + let_go.latest()]
            });

        self.root().born_between([least, most])
    }

    fn heeded(&self) -> (u64, u64) {
        self.heeded_for(self.lasts())
    }

    fn heeded_for(&self, seconds: f32) -> (u64, u64) {
        let (first, roots) = self.roots_heeded_for(seconds);
        let each = self.each_of_its_roots();

        (first.wrapping_mul(each), roots.saturating_mul(each))
    }

    pub fn count(&self) -> u32 {
        self.heeded_for(self.puffs.life).1.min(u64::from(u32::MAX)) as u32
    }

    fn splash(&self) -> Option<&Splash> {
        self.meets.as_ref().and_then(Meets::splash)
    }

    fn most_born_within(&self, seconds: f64) -> f64 {
        self.trail
            .iter()
            .map(|knot| self.births_at(knot.seconds + seconds) - knot.births)
            .fold(0.0, f64::max)
    }

    fn takes(&self, room: u32, strikes_before: Option<u32>) -> Taken {
        let each = self.each_of_its_roots().max(1);
        let puffs = (self.heeded().1.min(u64::from(room)) / each * each) as u32;

        let strikes = self.splash().map_or(0, |splash| {
            let struck_at_once = self
                .root()
                .most_born_within(f64::from(splash.of.puffs.life))
                * each as f64;

            splash
                .strikes_told(struck_at_once, strikes_before)
                .min(puffs)
                .min((room - puffs) / splash.drops)
        });

        Taken { puffs, strikes }
    }

    fn reaches(&self) -> Option<Reaches> {
        let now = self.now()?;
        let puffs = &self.puffs;

        let is_carried = self.is_carried();

        if self.meets.is_some() || self.course.is_some() {
            let trail = if is_carried {
                std::slice::from_ref(now)
            } else {
                self.root().trail.as_slice()
            };
            let [least, most] = trail.iter().fold([now.at; 2], |[least, most], knot| {
                [least.min(knot.at), most.max(knot.at)]
            });

            let centre = (least + most) * 0.5;

            return Some(Reaches {
                centre,
                radius: (most - centre).length() as f32
                    + self.chain().map(Self::wanders).sum::<f32>()
                    + self.meets.as_ref().map_or(0.0, |meets| {
                        puffs.largest_half() * PUSHED_OFF_BY_HALVES + meets.reaches_farther()
                    }),
            });
        }

        let [gone, fallen] = gone_by(puffs.drag, puffs.life);

        let falls = puffs.falls().as_dvec3() * f64::from(fallen);

        let mut born = [now.at; 2];
        let mut carried = [falls.min(DVec3::ZERO), falls.max(DVec3::ZERO)];
        let mut fastest_air = 0.0_f64;

        if puffs.is_blown() {
            let blown = self.trail.iter().map(|knot| now.blown - knot.blown);
            let [least, most] = blown.fold([DVec3::ZERO; 2], |[least, most], blown| {
                [least.min(blown), most.max(blown)]
            });

            carried = [carried[0] + least, carried[1] + most];
            fastest_air = now.lagging.length() * f64::from(puffs.drag);
        }

        if !is_carried {
            for knot in &self.trail {
                born = [born[0].min(knot.at), born[1].max(knot.at)];
            }
        }

        let [least, most] = [born[0] + carried[0], born[1] + carried[1]];
        let streaked = (puffs.speed.abs() + fastest_air as f32) * puffs.streaks
            + puffs.falls().length() * puffs.streaks * puffs.life;
        let aside = puffs.begins.half().length()
            + puffs.speed.abs() * gone
            + puffs.swirls * MOST_A_SWIRL_CARRIES
            + puffs.largest_half() * SQRT_2;

        let centre = (least + most) * 0.5;

        Some(Reaches {
            centre,
            radius: (most - centre).length() as f32 + aside + streaked,
        })
    }

    fn wanders(&self) -> f32 {
        let aside = self
            .course
            .as_ref()
            .map_or(0.0, |course| course.at.length());

        self.puffs.wanders(&self.trail) + aside
    }

    pub fn ball(&self) -> Option<(DVec3, f32)> {
        self.reaches()
            .map(|reaches| (reaches.centre, reaches.radius))
    }

    fn before(&self, before: Option<&Self>) -> Option<Knot> {
        let now = self.now()?;

        before
            .and_then(Self::now)
            .filter(|before| {
                before.seconds <= now.seconds
                    && now.seconds - before.seconds < f64::from(self.puffs.life)
            })
            .or(Some(now))
            .copied()
    }

    fn emitted(
        &self,
        (first_puff, puffs): (u32, u32),
        first_knot: u32,
        (before, is_carried): (Option<&Self>, bool),
        (first, each): (u64, u64),
        seen: &Seen<'_>,
    ) -> Option<(Emitted, Vec<u8>)> {
        let Seen { eye, exposure, .. } = *seen;
        let now = self.now()?;
        let before = self.before(before)?;

        let written: Vec<u8> = self
            .trail
            .iter()
            .map(|knot| {
                if is_carried {
                    Knot {
                        at: now.at,
                        turned: now.turned,
                        ..*knot
                    }
                } else {
                    *knot
                }
            })
            .flat_map(|knot| written(&knot, now, eye, first).bytes())
            .collect();
        let swirls_a_metre = self.puffs.swirls_a_metre();
        let swirled = |seconds: f64| {
            (seconds / f64::from(self.puffs.life)).rem_euclid(KNOTS_OF_A_SWIRL) as f32
        };
        let (material, pages) = self
            .puffs
            .pages
            .map_or((NO_PICTURE, [1, 1]), |Pages { look, across, down }| {
                (look.0, [across.max(1), down.max(1)])
            });

        let moments = self.puffs.aged.map(|aged| Moment {
            colour: aged.colour.to_array(),
            half: aged.half,
            glow: (aged.colour * aged.nits * exposure).to_array(),
            opacity: aged.opacity.clamp(0.0, 1.0),
        });

        let emitted = Emitted {
            first_puff,
            puffs,
            first_knot,
            knots: self.trail.len() as u32,
            first_birth: first.wrapping_mul(each) as u32,
            seed: self.number,
            life: self.puffs.life,
            varies: self.puffs.varies.clamp(0.0, 0.99),
            half: self.puffs.begins.half().to_array(),
            is_a_box: matches!(self.puffs.begins, Begins::InABox(_)).into(),
            falls: self.puffs.falls().to_array(),
            drag: self.puffs.drag.max(0.0),
            speed: self.puffs.speed,
            cosine_of_the_spread: self.puffs.spread.cos(),
            swirls: self.puffs.swirls.max(0.0),
            swirls_per_metre: swirls_a_metre,
            swirls_from: (eye * f64::from(swirls_a_metre))
                .rem_euclid(DVec3::splat(KNOTS_OF_A_SWIRL))
                .as_vec3()
                .to_array(),
            swirled: swirled(now.seconds),
            swirled_before: swirled(before.seconds),
            spin: self.puffs.spin,
            streaks: self.puffs.streaks.max(0.0),
            ripe: self.puffs.ripe.clamp(0.0, 1.0),
            moments,
            blown_since: (now.blown - before.blown).as_vec3().to_array(),
            since: (now.seconds - before.seconds) as f32,
            lagging_now: now.lagging.as_vec3().to_array(),
            ragged: self.puffs.ragged.max(0.0),
            lagging_before: before.lagging.as_vec3().to_array(),
            material,
            pages,
            slot: 0,
            remembers: 0,
            course: NO_COURSE,
            carried: is_carried.into(),
            stood: (now.at - eye).as_vec3().to_array(),
            stood_before: (before.at - eye).as_vec3().to_array(),
            turned: now.turned.to_array(),
            turned_before: before.turned.to_array(),
        };

        Some((emitted, written))
    }
}

fn written(knot: &Knot, now: &Knot, eye: DVec3, first: u64) -> shaders::Knot {
    shaders::Knot {
        at: (knot.at - eye).as_vec3().to_array(),
        ago: (now.seconds - knot.seconds) as f32,
        turned: knot.turned.to_array(),
        blown: (now.blown - knot.blown).as_vec3().to_array(),
        births: (knot.births - first as f64) as f32,
        lagging: knot.lagging.as_vec3().to_array(),
    }
}

pub(crate) fn those_shown(
    emitters: &[Emitter],
    rows_taken: usize,
    seen: &Seen<'_>,
) -> (Vec<Emitter>, ParticlesDrawn) {
    let mut near: Vec<(f32, &Emitter, u32)> = emitters
        .iter()
        .filter_map(|emitter| {
            let count = Some(emitter.count()).filter(|count| *count > 0)?;
            let (centre, radius) = emitter.ball()?;
            let from_the_eye = (centre - seen.eye).as_vec3();

            may_be_seen(from_the_eye, radius, seen.basis)
                .then(|| ((from_the_eye.length() - radius).max(0.0), emitter, count))
        })
        .collect();

    near.sort_by(|one, other| {
        one.0
            .total_cmp(&other.0)
            .then(one.1.whose.cmp(&other.1.whose))
    });

    let alive: u64 = near.iter().map(|(_, _, count)| u64::from(*count)).sum();
    let mut room = MOST_PARTICLES;
    let mut rows = MOST_EMITTERS - rows_taken;
    let mut told = ParticlesDrawn::default();
    let mut shown = Vec::new();

    for (_, emitter, count) in near {
        let taken = emitter.takes(room, None);
        let wanted_rows = 1 + usize::from(taken.strikes > 0);

        if taken.puffs == 0 || wanted_rows > rows {
            break;
        }

        room -= taken.in_all(emitter);
        rows -= wanted_rows;
        told.particles += count.min(taken.puffs);
        shown.push(emitter.clone());
    }

    told.emitters = shown.len() as u32;
    told.left_out = alive
        .saturating_sub(u64::from(told.particles))
        .min(u64::from(u32::MAX)) as u32;

    (shown, told)
}

impl Taken {
    fn in_all(self, emitter: &Emitter) -> u32 {
        self.puffs + self.strikes * emitter.splash().map_or(0, |splash| splash.drops)
    }
}

impl Rows {
    fn takes(
        &mut self,
        emitter: &Emitter,
        (was, is_carried): (Option<&Emitter>, bool),
        puffs: u32,
        (slot, remembers): (u32, bool),
        seen: &Seen<'_>,
    ) -> Option<()> {
        let first_puff = self.puffs;
        let each = emitter.each_of_its_roots().max(1);
        let (first, roots) = emitter.roots_heeded_for(emitter.lasts());

        let first = first + roots.saturating_sub(u64::from(puffs) / each);
        let mut one = self.tells(
            emitter,
            (was, is_carried),
            (first_puff, puffs),
            (first, each),
            seen,
        )?;

        one.slot = slot;
        one.remembers = remembers.into();
        self.courses_of(emitter, &mut one, first, seen)?;
        self.emitted.extend(one.bytes());
        self.emitters += 1;
        self.puffs += puffs;

        Some(())
    }

    fn tells(
        &mut self,
        emitter: &Emitter,
        (was, is_carried): (Option<&Emitter>, bool),
        puffs: (u32, u32),
        births: (u64, u64),
        seen: &Seen<'_>,
    ) -> Option<Emitted> {
        let (one, trail) =
            emitter.emitted(puffs, self.knots_so_far, (was, is_carried), births, seen)?;

        self.knots.extend(trail);
        self.knots_so_far += emitter.trail.len() as u32;

        Some(one)
    }

    fn courses_of(
        &mut self,
        emitter: &Emitter,
        one: &mut Emitted,
        first: u64,
        seen: &Seen<'_>,
    ) -> Option<()> {
        let mut emitted = *one;

        for (deep, of) in emitter.chain().take(DEEPEST_CHAIN).enumerate() {
            let Some(course) = &of.course else {
                break;
            };

            if deep > 0 {
                let is_carried = one.carried != 0;

                emitted = self.tells(of, (None, is_carried), (0, 0), (first, 1), seen)?;
            }

            let has_a_parent = course.let_go.is_some() && deep + 1 < DEEPEST_CHAIN;
            let number =
                self.coursing
                    .takes((course, of.lasts()), emitted, seen.exposure, has_a_parent);

            if deep == 0 {
                one.course = number;
            }
        }

        Some(())
    }

    fn falls(&mut self, fallen: &Fallen) {
        self.emitted
            .extend(fallen.emitted.iter().flat_map(Emitted::bytes));
        self.emitters += fallen.emitted.len() as u32;
        self.puffs += fallen.puffs;

        if self.knots.is_empty() {
            self.knots.extend(shaders::Knot::ZEROED.bytes());
        }
    }
}

impl Berth {
    fn slots_for(&self, shown: &[Emitter], falls: impl Iterator<Item = u64>) -> BTreeMap<u64, u32> {
        let wanted: Vec<u64> = shown
            .iter()
            .flat_map(|emitter| {
                let splash = emitter.splash().map(|splash| splash.of.whose);

                [Some(emitter.whose), splash].into_iter().flatten()
            })
            .chain(falls)
            .collect();
        let mut slots: BTreeMap<u64, u32> = wanted
            .iter()
            .filter_map(|whose| Some((*whose, *self.slots.get(whose)?)))
            .collect();

        let taken: Vec<u32> = slots.values().copied().collect();
        let mut free = (0..MOST_EMITTERS as u32).filter(|slot| !taken.contains(slot));

        for whose in wanted {
            if !slots.contains_key(&whose)
                && let Some(slot) = free.next()
            {
                slots.insert(whose, slot);
            }
        }

        slots
    }

    pub(crate) fn wafts(
        &self,
        shown: &[Emitter],
        lately: Lately<'_>,
        weather: Option<(&Weather, Option<&Weather>)>,
        seen: &Seen<'_>,
    ) -> Option<Wafted> {
        let slots = self.slots_for(
            shown,
            weather.iter().flat_map(|(weather, _)| weather.whose()),
        );
        let mut room = MOST_PARTICLES;

        let rows: Vec<Row<'_>> = shown
            .iter()
            .filter_map(|emitter| {
                let held = self.held.get(&emitter.whose);
                let taken = emitter.takes(room, held.map(|held| held.strikes));

                room -= taken.in_all(emitter);

                (taken.puffs > 0).then(|| Row {
                    emitter,
                    was: lately
                        .emitters
                        .iter()
                        .find(|was| was.whose == emitter.whose),
                    puffs: taken.puffs,
                    strikes: taken.strikes,
                })
            })
            .collect();

        let mut written = Rows::default();
        let slot_of = |whose: u64| {
            (
                slots.get(&whose).copied().unwrap_or_default(),
                self.slots.contains_key(&whose),
            )
        };

        let [mut plain, mut by_steps] = [(0, 0); 2];

        for (counted, are_by_steps) in [(&mut plain, false), (&mut by_steps, true)] {
            let flying_freely = rows.iter().filter(|row| {
                row.emitter.meets.is_none() && row.emitter.course.is_some() == are_by_steps
            });

            for row in flying_freely {
                written.takes(
                    row.emitter,
                    (row.was, row.emitter.is_carried()),
                    row.puffs,
                    slot_of(row.emitter.whose),
                    seen,
                );
            }

            *counted = (written.emitters, written.puffs);
        }

        let flying_freely = Wafting {
            emitters: plain.0,
            puffs: plain.1,
            line: 0,
            nearest: NEAREST,
        };
        let effecting = Effecting {
            first_emitter: plain.0,
            emitters: by_steps.0 - plain.0,
            first_puff: plain.1,
            puffs: by_steps.1 - plain.1,
            nearest: NEAREST,
        };

        let mut meetings = Timed::default();

        for row in rows.iter().filter(|row| row.emitter.meets.is_some()) {
            let number = written.emitters;

            if written
                .takes(
                    row.emitter,
                    (row.was, false),
                    row.puffs,
                    slot_of(row.emitter.whose),
                    seen,
                )
                .is_some()
            {
                meetings.meets(
                    row,
                    number,
                    self.held.get(&row.emitter.whose),
                    lately.something_moved,
                    seen.eye,
                );
            }
        }

        for (meeting, row) in (0..).zip(rows.iter().filter(|row| row.emitter.meets.is_some())) {
            let Some(splash) = row.emitter.splash().filter(|_| row.strikes > 0) else {
                continue;
            };
            let was = row.was.and_then(Emitter::splash).map(|was| &*was.of);
            let drops = row.strikes * splash.drops;
            let number = written.emitters;

            if written
                .takes(
                    &splash.of,
                    (was, false),
                    drops,
                    slot_of(splash.of.whose),
                    seen,
                )
                .is_some()
            {
                meetings.splashes(row, (number, meeting), splash.drops);
            }
        }

        let meetings = meetings.finished();
        let held = meetings
            .as_ref()
            .map(|(_, held)| held.clone())
            .unwrap_or_default();

        let fallen = weather.and_then(|(weather, before)| {
            weather.fallen(
                before,
                (seen.eye, seen.basis),
                Sown {
                    emitters: written.emitters,
                    puffs: written.puffs,
                    room: MOST_PARTICLES - written.puffs,
                },
                slot_of,
            )
        });

        if let Some(fallen) = &fallen {
            written.falls(fallen);
        }

        let coursed = mem::take(&mut written.coursing).finished(effecting);

        let asks_in_vain = rows
            .iter()
            .any(|row| row.emitter.asks_in_vain_to_be_carried());

        (written.puffs > 0).then(|| Wafted {
            asks_in_vain,
            coursed,
            emitted: Shared::of(&written.emitted),
            knots: Shared::of(&written.knots),
            slots,
            emitters: written.emitters,
            puffs: written.puffs,
            flying_freely,
            meetings: meetings.map(|(meetings, _)| meetings),
            held,
            fallen,
        })
    }

    pub(crate) fn saw(&mut self, wafted: Option<Wafted>, told: ParticlesDrawn) {
        let leaves_some_out = told.left_out > 0;

        if leaves_some_out && !self.leaves_some_out {
            tracing::warn!(
                drawn = told.particles,
                left_out = told.left_out,
                "more particles are in view than are drawn in a frame, and those farthest are left out"
            );
        }

        self.leaves_some_out = leaves_some_out;

        let asks_in_vain = wafted.as_ref().is_some_and(|wafted| wafted.asks_in_vain);

        if asks_in_vain && !self.heeds_less_than_asked {
            tracing::warn!(
                "particles that meet what is around them are not carried by their emitter"
            );
        }

        self.heeds_less_than_asked |= asks_in_vain;

        let (slots, held, flights) = wafted
            .map(|wafted| {
                (
                    wafted.slots,
                    wafted.held,
                    wafted.meetings.map_or(0, |meetings| meetings.flights),
                )
            })
            .unwrap_or_default();

        self.slots = slots;
        self.held = held;
        self.flights_held = flights;

        if flights == 0 {
            self.flights.forget();
        }
    }
}

impl Wafted {
    fn some_lie(&self) -> bool {
        self.meetings
            .as_ref()
            .is_some_and(|meetings| meetings.some_lie)
    }

    const fn in_line(&self) -> u32 {
        if self.puffs < A_BLOCK_IN_LINE {
            A_BLOCK_IN_LINE
        } else {
            self.puffs.next_power_of_two()
        }
    }
}

#[derive(Clone, Copy)]
struct Adrift {
    puffs: Records,
    line: Records,
}

impl Particles {
    pub(crate) fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            wafted: Compute::new(device, &wafted::PROGRAM, &wafted::COMPUTE_MAIN)?,
            effected: Compute::new(device, &effected::PROGRAM, &effected::COMPUTE_MAIN)?,
            fallen: Compute::new(device, &fallen::PROGRAM, &fallen::COMPUTE_MAIN)?,
            flown: Compute::new(device, &flown::PROGRAM, &flown::COMPUTE_MAIN)?,
            flown_by_steps: Compute::new(device, &flown::PROGRAM, &flown::STEPPED_MAIN)?,
            splashed: Compute::new(device, &splashed::PROGRAM, &splashed::COMPUTE_MAIN)?,
            splashed_by_steps: Compute::new(device, &splashed::PROGRAM, &splashed::STEPPED_MAIN)?,
            basked: Walked::made(
                &Entries {
                    where_light_seeps: &basked::SEEPING_MAIN,
                    where_none_does: &basked::COMPUTE_MAIN,
                },
                |entry, switches| {
                    Ok(Compute::switched(
                        device,
                        &basked::PROGRAM,
                        entry,
                        switches,
                    )?)
                },
            )?,
            bathed: Compute::new(device, &bathed::PROGRAM, &bathed::COMPUTE_MAIN)?,
            bathed_where_some_lie: Compute::new(device, &bathed::PROGRAM, &bathed::LYING_MAIN)?,
            bathed_in_falling_weather: Compute::new(
                device,
                &bathed::PROGRAM,
                &bathed::FALLING_MAIN,
            )?,
            ranked: Compute::new(device, &ranked::PROGRAM, &ranked::COMPUTE_MAIN)?,
            puffed: Raster::laying_over(
                device,
                &puffed::PROGRAM,
                [&puffed::VERTEX_MAIN, &puffed::FRAGMENT_MAIN],
                &PUFFS_LAID,
            )?,
            puffed_where_some_lie: Raster::laying_over(
                device,
                &puffed::PROGRAM,
                [&puffed::LYING_VERTEX_MAIN, &puffed::LYING_FRAGMENT_MAIN],
                &PUFFS_LAID,
            )?,
            mingled: Compute::new(device, &mingled::PROGRAM, &mingled::COMPUTE_MAIN)?,
        })
    }

    fn wafted<'a>(&'a self, graph: &mut Graph<'a>, readied: &Readied, wafted: &Wafted) -> Adrift {
        let count = wafted.in_line();
        let wafting = Wafting {
            line: count,
            ..wafted.flying_freely
        };
        let puffs = room_for(graph, wafted.puffs, size_of::<Puff>() as u64);
        let line = graph.records(u64::from(count) * BYTES_OF_A_PLACE_IN_LINE);

        let mut pass = graph.compute(
            &self.wafted,
            over_groups(count.div_ceil(SLOTS_OF_A_GROUP)),
            &wafting.bytes(),
        );

        pass.shares(wafted::bound::FRAME, &readied.frame)
            .shares(wafted::bound::EMITTERS, &wafted.emitted)
            .shares(wafted::bound::KNOTS, &wafted.knots);

        Adrift {
            puffs: pass.writes_records(wafted::bound::PUFFS, puffs),
            line: pass.writes_records(wafted::bound::LINE, line),
        }
    }

    fn effected<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        readied: &Readied,
        (wafted, adrift): (&Wafted, Adrift),
    ) -> Adrift {
        let Some(coursed) = wafted
            .coursed
            .as_ref()
            .filter(|coursed| coursed.flying_freely.puffs > 0)
        else {
            return adrift;
        };
        let mut pass = graph.compute(
            &self.effected,
            over_groups(coursed.flying_freely.puffs.div_ceil(SLOTS_OF_A_GROUP)),
            &coursed.flying_freely.bytes(),
        );

        pass.shares(effected::bound::FRAME, &readied.frame)
            .shares(effected::bound::EMITTERS, &wafted.emitted)
            .shares(effected::bound::KNOTS, &wafted.knots)
            .shares(effected::bound::COURSES, &coursed.courses)
            .shares(effected::bound::STEPS, &coursed.steps)
            .shares(effected::bound::HELD, &coursed.held);

        Adrift {
            puffs: pass.writes_upon_records(effected::bound::PUFFS, adrift.puffs),
            line: pass.writes_upon_records(effected::bound::LINE, adrift.line),
        }
    }

    fn fallen<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        readied: &Readied,
        (wafted, adrift): (&Wafted, Adrift),
    ) -> Adrift {
        let roofed = readied.roofed.get();
        let Some((fallen, roofed)) = wafted.fallen.as_ref().zip(roofed) else {
            return adrift;
        };
        let falling = Falling {
            first_puff: fallen.first_puff,
            puffs: fallen.puffs,
            curtains: fallen.count,
            nearest: NEAREST,
        };

        let mut pass = graph.compute(
            &self.fallen,
            over_groups(fallen.puffs.div_ceil(SLOTS_OF_A_GROUP)),
            &falling.bytes(),
        );

        pass.shares(fallen::bound::FRAME, &readied.frame)
            .shares(fallen::bound::CURTAINS, &fallen.curtains)
            .reads_records(fallen::bound::ROOFS, roofed.heights);

        Adrift {
            puffs: pass.writes_upon_records(fallen::bound::PUFFS, adrift.puffs),
            line: pass.writes_upon_records(fallen::bound::LINE, adrift.line),
        }
    }

    fn flown<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (world, berth): (&'a World, &'a Berth),
        readied: &Readied,
        given: &Given,
        (wafted, adrift): (&Wafted, Adrift),
    ) -> Adrift {
        let Some(meetings) = &wafted.meetings else {
            return adrift;
        };
        let bytes_of_one = size_of::<Flight>() as u64;
        let before = (berth.flights_held > 0)
            .then(|| {
                let bytes = u64::from(berth.flights_held.next_power_of_two()) * bytes_of_one;

                graph.records_left_in(&berth.flights, bytes)
            })
            .flatten();

        let flying = Flying {
            meetings: meetings.count,
            flights: meetings.flights,
            nearest: NEAREST,
            remembers: before.is_some().into(),
        };
        let room = room_for(graph, meetings.flights, bytes_of_one);
        let mut pass = graph.compute(
            match (world.holes(), &wafted.coursed) {
                (Some(holes), Some(_)) => &holes.flown_by_steps,
                (Some(holes), None) => &holes.flown,
                (None, Some(_)) => &self.flown_by_steps,
                (None, None) => &self.flown,
            },
            over_groups(meetings.flights.div_ceil(SLOTS_OF_A_GROUP)),
            &flying.bytes(),
        );

        shows_the_world(&mut pass, world, readied);
        pass.traces(flown::bound::TRACED, given.structure)
            .shares(flown::bound::EMITTERS, &wafted.emitted)
            .shares(flown::bound::KNOTS, &wafted.knots)
            .shares(flown::bound::MEETINGS, &meetings.table);

        match &wafted.coursed {
            Some(coursed) => pass
                .shares(flown::bound::COURSES, &coursed.courses)
                .shares(flown::bound::STEPS, &coursed.steps)
                .shares(flown::bound::HELD, &coursed.held),
            None => pass
                .is_given(flown::bound::COURSES, &shaders::Course::ZEROED.bytes())
                .is_given(flown::bound::STEPS, &Stepping::ZEROED.bytes())
                .is_given(flown::bound::HELD, &NOTHING_HELD),
        };

        match before {
            Some(before) => pass.reads_records(flown::bound::FLIGHTS_BEFORE, before),
            None => pass.is_given(flown::bound::FLIGHTS_BEFORE, &Flight::ZEROED.bytes()),
        };

        let flights = pass.writes_records(flown::bound::FLIGHTS, room);
        let mut flown = Adrift {
            puffs: pass.writes_upon_records(flown::bound::PUFFS, adrift.puffs),
            line: pass.writes_upon_records(flown::bound::LINE, adrift.line),
        };

        graph.keep_records(flights, &berth.flights);

        if meetings.splashings > 0 {
            let dashing = Dashing {
                splashings: meetings.splashings,
                drops: meetings.drops,
                nearest: NEAREST,
            };
            let mut pass = graph.compute(
                if wafted.coursed.is_some() {
                    &self.splashed_by_steps
                } else {
                    &self.splashed
                },
                over_groups(meetings.drops.div_ceil(SLOTS_OF_A_GROUP)),
                &dashing.bytes(),
            );

            pass.shares(splashed::bound::FRAME, &readied.frame)
                .shares(splashed::bound::EMITTERS, &wafted.emitted)
                .shares(splashed::bound::KNOTS, &wafted.knots)
                .shares(splashed::bound::MEETINGS, &meetings.table)
                .shares(splashed::bound::SPLASHINGS, &meetings.splashed)
                .reads_records(splashed::bound::FLIGHTS, flights);

            match &wafted.coursed {
                Some(coursed) => pass
                    .shares(splashed::bound::COURSES, &coursed.courses)
                    .shares(splashed::bound::STEPS, &coursed.steps)
                    .shares(splashed::bound::HELD, &coursed.held),
                None => pass
                    .is_given(splashed::bound::COURSES, &shaders::Course::ZEROED.bytes())
                    .is_given(splashed::bound::STEPS, &Stepping::ZEROED.bytes())
                    .is_given(splashed::bound::HELD, &NOTHING_HELD),
            };

            flown = Adrift {
                puffs: pass.writes_upon_records(splashed::bound::PUFFS, flown.puffs),
                line: pass.writes_upon_records(splashed::bound::LINE, flown.line),
            };
        }

        flown
    }

    fn basked<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (world, berth): (&'a World, &'a Berth),
        readied: &Readied,
        given: &Given,
        (wafted, adrift): (&Wafted, Adrift),
    ) -> Records {
        let bytes = MOST_EMITTERS as u64 * TERMS_KEPT_OF_AN_EMITTER * BYTES_OF_A_TERM;
        let had = graph.records_staying_in(&berth.gathered, bytes);
        let basking = Basking {
            emitters: wafted.emitters,
            remembers: had.is_some().into(),
        };
        let is_fresh = had.is_none();

        let room = had.unwrap_or_else(|| graph.records(bytes));
        let [uncounted, untold] = [(); 2].map(|()| graph.records(BYTES_OF_A_PLACE_IN_LINE));
        let mut pass = graph.compute(
            world
                .joint()
                .map_or_else(|| self.basked.by(readied), |joint| &joint.basked),
            over_groups(wafted.emitters),
            &basking.bytes(),
        );

        shows_the_world_and_its_decals(&mut pass, world, readied);
        pass.traces(basked::bound::TRACED, given.structure)
            .shares(basked::bound::LIGHTS, &readied.lights)
            .shares(basked::bound::BOUGHS, &readied.boughs)
            .shares(basked::bound::LAMPS, &readied.lamps)
            .reads(
                basked::bound::METERED,
                given.metered.unwrap_or(given.charts.sky),
            )
            .shares(basked::bound::EMITTERS, &wafted.emitted)
            .reads_records(basked::bound::PUFFS, adrift.puffs)
            .reads_records(basked::bound::LINE, adrift.line);
        knows_the_heavens(&mut pass, &given.charts);
        pass.writes_records(basked::bound::RAY_COUNTS, uncounted);
        pass.writes_records(basked::bound::WANTED, untold);

        let gathered = if is_fresh {
            pass.writes_records(basked::bound::GATHERED, room)
        } else {
            pass.writes_upon_records(basked::bound::GATHERED, room)
        };

        graph.keep_records(gathered, &berth.gathered);

        gathered
    }

    fn ranked<'a>(&'a self, graph: &mut Graph<'a>, count: u32, line: Records) -> Records {
        let over = Size {
            width: count / A_BLOCK_IN_LINE * THREADS_IN_LINE,
            height: 1,
        };
        let mut turns = vec![(Turn::WholeBlocks, A_BLOCK_IN_LINE)];
        let mut whole = A_BLOCK_IN_LINE * 2;

        while whole <= count {
            let mut span = whole / 2;

            turns.push((Turn::Folded, whole));

            while span > A_BLOCK_IN_LINE {
                turns.push((Turn::Spread, span));
                span /= 2;
            }

            turns.push((Turn::WithinBlocks, span));
            whole *= 2;
        }

        turns.into_iter().fold(line, |line, (turn, span)| {
            let ranking = Ranking {
                span,
                turn: turn as u32,
            };
            let mut pass = graph.compute(&self.ranked, over, &ranking.bytes());

            pass.writes_upon_records(ranked::bound::LINE, line)
        })
    }

    fn bathed<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
        given: &Given,
        (wafted, adrift): (&Wafted, Adrift),
        (bath, around, cells): (&Bath<'_>, Records, Records),
    ) -> Records {
        let bathing = Bathing {
            celling: bath.lamplit.celling,
            puffs: wafted.puffs,
            is_gathered: bath.sky.is_none().into(),
            falling_from: wafted
                .fallen
                .as_ref()
                .map_or(wafted.puffs, |fallen| fallen.first_puff),
        };
        let blank = room_for(graph, wafted.puffs, size_of::<Bathed>() as u64);
        let (bathed, where_some_lie, in_falling_weather) = world.holes().map_or(
            (
                &self.bathed,
                &self.bathed_where_some_lie,
                &self.bathed_in_falling_weather,
            ),
            |holes| {
                (
                    &holes.bathed,
                    &holes.bathed_where_some_lie,
                    &holes.bathed_in_falling_weather,
                )
            },
        );

        let mut pass = graph.compute(
            if wafted.fallen.is_some() {
                in_falling_weather
            } else if wafted.some_lie() {
                where_some_lie
            } else {
                bathed
            },
            over_groups(wafted.puffs.div_ceil(SLOTS_OF_A_GROUP)),
            &bathing.bytes(),
        );

        shows_the_world_and_its_decals(&mut pass, world, readied);
        pass.traces(bathed::bound::TRACED, given.structure)
            .shares(bathed::bound::GLEAMS, &bath.lamplit.gleams)
            .reads_records(bathed::bound::CELLS, cells)
            .reads_records(bathed::bound::HARMONICS, around)
            .shares(bathed::bound::EMITTERS, &wafted.emitted)
            .reads_records(bathed::bound::PUFFS, adrift.puffs)
            .reads_records(bathed::bound::LINE, adrift.line);
        bath.lamplit.lights(&mut pass, bath.lamps);
        knows_the_heavens(&mut pass, &given.charts);
        knows_the_probes(
            &mut pass,
            readied.probed.as_ref().zip(bath.probes),
            given.charts.sky,
        );

        pass.writes_records(bathed::bound::BATHED, blank)
    }

    pub(crate) fn laid<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (world, berth, shiner): (&'a World, &'a Berth, &'a Shiner),
        readied: &Readied,
        given: &Given,
        bath: &Bath<'_>,
    ) -> Option<Laid> {
        let wafted = readied.wafted.as_ref()?;
        let adrift = self.wafted(graph, readied, wafted);

        let adrift = self.effected(graph, readied, (wafted, adrift));
        let adrift = self.fallen(graph, readied, (wafted, adrift));
        let adrift = self.flown(graph, (world, berth), readied, given, (wafted, adrift));
        let cells = bath
            .cells
            .unwrap_or_else(|| shiner.celled(graph, readied, bath.lamplit));

        let around = bath.sky.unwrap_or_else(|| {
            self.basked(graph, (world, berth), readied, given, (wafted, adrift))
        });
        let lit = self.bathed(
            graph,
            world,
            readied,
            given,
            (wafted, adrift),
            (bath, around, cells),
        );
        let line = self.ranked(graph, wafted.in_line(), adrift.line);
        let [over, moved] = PUFFS_LAID.map(|format| graph.picture(readied.size, format));
        let draw = Flat {
            corners: wafted.puffs * CORNERS_OF_A_PUFF,
            number: 0,
            within: Clip {
                at: [0, 0],
                size: readied.size,
            },
        };
        let mut pass = graph.raster_flat(
            if wafted.some_lie() {
                &self.puffed_where_some_lie
            } else {
                &self.puffed
            },
            vec![draw],
            &[],
        );

        pass.shares(puffed::bound::FRAME, &readied.frame)
            .reads_ledger(puffed::bound::MATERIALS, &world.table)
            .reads(puffed::bound::AWAY, given.surfaces.away)
            .reads(
                puffed::bound::METERED,
                given.metered.unwrap_or(given.charts.sky),
            )
            .shares(puffed::bound::EMITTERS, &wafted.emitted)
            .reads_records(puffed::bound::PUFFS, adrift.puffs)
            .reads_records(puffed::bound::LINE, line)
            .reads_records(puffed::bound::BATHED, lit);

        Some(Laid {
            over: pass.draws_onto(over, Over::Nothing),
            moved: pass.draws_onto(moved, Over::Nothing),
        })
    }

    pub(crate) fn mingled<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        readied: &Readied,
        given: &Given,
        (light, format): (Picture, Format),
        laid: Option<Laid>,
    ) -> Mingled {
        let Some(laid) = laid else {
            return Mingled {
                light,
                given: *given,
            };
        };
        let size = readied.size;
        let mingling = Mingling {
            halves: (format == Format::FourHalves).into(),
        };
        let blank = graph.picture(size, format);
        let away = graph.picture(size, Guide::Away.format());
        let motion = graph.picture(size, Guide::Motion.format());

        let mut pass = graph.compute(&self.mingled, size, &mingling.bytes());

        pass.shares(mingled::bound::FRAME, &readied.frame)
            .reads(mingled::bound::LIGHT, light)
            .reads(mingled::bound::PUFFED, laid.over)
            .reads(mingled::bound::PUFFS_MOVED, laid.moved)
            .reads(mingled::bound::AWAY, given.surfaces.away)
            .reads(mingled::bound::MOTION, given.surfaces.motion);

        Mingled {
            light: pass.writes(mingled::bound::MINGLED, blank),
            given: Given {
                surfaces: Surfaces {
                    away: pass.writes(mingled::bound::AWAY_NOW, away),
                    motion: pass.writes(mingled::bound::MOTION_NOW, motion),
                    ..given.surfaces
                },
                puffed: Some(laid.over),
                ..*given
            },
        }
    }
}

#[cfg(test)]
mod tests;
