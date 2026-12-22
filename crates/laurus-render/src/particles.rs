use std::{collections::BTreeMap, f32::consts::SQRT_2};

use glam::{DVec3, Quat, Vec3};
use laurus_platform::Size;
use laurus_vk::{Clip, Compute, Flat, Format, Graph, Kept, Over, Picture, Raster, Records, Shared};

use crate::{
    culling::{SLOTS_OF_A_GROUP, over_groups, room_for},
    error::Result,
    eye::{Basis, NEAREST, Readied},
    gpu::Gpu,
    ground::Look,
    heavens::knows_the_heavens,
    lasting::Given,
    painter::{Surfaces, shows_the_world_and_its_decals},
    reconstructor::Guide,
    shaders::{
        self, Basking, Bathed, Bathing, Emitted, Mingling, Moment, Puff, Ranking, Wafting, basked,
        bathed, mingled, puffed, ranked, wafted,
    },
    shone::{Lamplit, Shiner, may_be_seen},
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
    leaves_some_out: bool,
}

pub(crate) struct Wafted {
    emitted: Shared,
    knots: Shared,
    slots: BTreeMap<u64, u32>,
    pub told: ParticlesDrawn,
}

pub(crate) struct Seen<'a> {
    pub basis: &'a Basis,
    pub eye: DVec3,
    pub exposure: f32,
}

#[derive(Clone, Copy)]
pub(crate) struct Bath<'g> {
    pub lamplit: &'g Lamplit,
    pub sky: Option<Records>,
    pub cells: Option<Records>,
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
    basked: Compute,
    bathed: Compute,
    ranked: Compute,
    puffed: Raster,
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

    fn alive(&self) -> (u64, u64) {
        let Some(now) = self.now().filter(|_| self.puffs.may_ever_be_seen()) else {
            return (0, 0);
        };
        let first = self
            .births_at(now.seconds - f64::from(self.puffs.life))
            .max(0.0) as u64;

        (first, (now.births.max(0.0) as u64).saturating_sub(first))
    }

    pub fn count(&self) -> u32 {
        self.alive().1.min(u64::from(u32::MAX)) as u32
    }

    fn reaches(&self) -> Option<Reaches> {
        let now = self.now()?;
        let puffs = &self.puffs;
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

        for knot in &self.trail {
            born = [born[0].min(knot.at), born[1].max(knot.at)];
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
        before: Option<&Self>,
        exposure: f32,
        eye: DVec3,
    ) -> Option<(Emitted, Vec<u8>)> {
        let now = self.now()?;
        let before = self.before(before)?;
        let (first, alive) = self.alive();

        let first = first + alive.saturating_sub(u64::from(puffs));

        let written: Vec<u8> = self
            .trail
            .iter()
            .flat_map(|knot| written(knot, now, eye, first).bytes())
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
            first_birth: first as u32,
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

pub(crate) fn those_shown(emitters: &[Emitter], seen: &Seen<'_>) -> (Vec<Emitter>, ParticlesDrawn) {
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
    let mut told = ParticlesDrawn::default();

    let shown: Vec<Emitter> = near
        .into_iter()
        .take(MOST_EMITTERS)
        .map_while(|(_, emitter, count)| {
            let drawn = count.min(room);

            room -= drawn;
            told.particles += drawn;

            (drawn > 0).then(|| emitter.clone())
        })
        .collect();

    told.emitters = shown.len() as u32;
    told.left_out = alive
        .saturating_sub(u64::from(told.particles))
        .min(u64::from(u32::MAX)) as u32;

    (shown, told)
}

impl Berth {
    fn slots_for(&self, shown: &[Emitter]) -> BTreeMap<u64, u32> {
        let mut slots: BTreeMap<u64, u32> = shown
            .iter()
            .filter_map(|emitter| Some((emitter.whose, *self.slots.get(&emitter.whose)?)))
            .collect();

        let taken: Vec<u32> = slots.values().copied().collect();
        let mut free = (0..MOST_EMITTERS as u32).filter(|slot| !taken.contains(slot));

        for emitter in shown {
            if !slots.contains_key(&emitter.whose)
                && let Some(slot) = free.next()
            {
                slots.insert(emitter.whose, slot);
            }
        }

        slots
    }

    pub(crate) fn wafts(
        &self,
        (shown, before): (&[Emitter], &[Emitter]),
        told: ParticlesDrawn,
        seen: &Seen<'_>,
    ) -> Option<Wafted> {
        let slots = self.slots_for(shown);
        let mut emitted = Vec::new();
        let mut knots = Vec::new();
        let mut knots_so_far = 0;
        let mut puffs_so_far = 0;

        for emitter in shown {
            let puffs = emitter.count().min(MOST_PARTICLES - puffs_so_far);
            let was = before.iter().find(|was| was.whose == emitter.whose);

            let written = emitter.emitted(
                (puffs_so_far, puffs),
                knots_so_far,
                was,
                seen.exposure,
                seen.eye,
            );
            let Some((mut one, trail)) = written else {
                continue;
            };

            one.slot = slots.get(&emitter.whose).copied().unwrap_or_default();
            one.remembers = self.slots.contains_key(&emitter.whose).into();
            emitted.extend(one.bytes());
            knots.extend(trail);
            knots_so_far += emitter.trail.len() as u32;
            puffs_so_far += puffs;
        }

        (puffs_so_far > 0).then(|| Wafted {
            emitted: Shared::of(&emitted),
            knots: Shared::of(&knots),
            slots,
            told,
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
        self.slots = wafted.map(|wafted| wafted.slots).unwrap_or_default();
    }
}

impl Wafted {
    const fn in_line(&self) -> u32 {
        if self.told.particles < A_BLOCK_IN_LINE {
            A_BLOCK_IN_LINE
        } else {
            self.told.particles.next_power_of_two()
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
            basked: Compute::new(device, &basked::PROGRAM, &basked::COMPUTE_MAIN)?,
            bathed: Compute::new(device, &bathed::PROGRAM, &bathed::COMPUTE_MAIN)?,
            ranked: Compute::new(device, &ranked::PROGRAM, &ranked::COMPUTE_MAIN)?,
            puffed: Raster::laying_over(
                device,
                &puffed::PROGRAM,
                [&puffed::VERTEX_MAIN, &puffed::FRAGMENT_MAIN],
                &PUFFS_LAID,
            )?,
            mingled: Compute::new(device, &mingled::PROGRAM, &mingled::COMPUTE_MAIN)?,
        })
    }

    fn wafted<'a>(&'a self, graph: &mut Graph<'a>, readied: &Readied, wafted: &Wafted) -> Adrift {
        let count = wafted.in_line();
        let wafting = Wafting {
            emitters: wafted.told.emitters,
            puffs: wafted.told.particles,
            line: count,
            nearest: NEAREST,
        };
        let puffs = room_for(graph, wafted.told.particles, size_of::<Puff>() as u64);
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
            emitters: wafted.told.emitters,
            remembers: had.is_some().into(),
        };
        let is_fresh = had.is_none();

        let room = had.unwrap_or_else(|| graph.records(bytes));
        let [uncounted, untold] = [(); 2].map(|()| graph.records(BYTES_OF_A_PLACE_IN_LINE));
        let mut pass = graph.compute(
            &self.basked,
            over_groups(wafted.told.emitters),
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
            puffs: wafted.told.particles,
            is_gathered: bath.sky.is_none().into(),
        };
        let blank = room_for(graph, wafted.told.particles, size_of::<Bathed>() as u64);
        let mut pass = graph.compute(
            &self.bathed,
            over_groups(wafted.told.particles.div_ceil(SLOTS_OF_A_GROUP)),
            &bathing.bytes(),
        );

        shows_the_world_and_its_decals(&mut pass, world, readied);
        pass.traces(bathed::bound::TRACED, given.structure)
            .shares(bathed::bound::LAMPS, &bath.lamplit.lamps)
            .shares(bathed::bound::GLEAMS, &bath.lamplit.gleams)
            .reads_records(bathed::bound::CELLS, cells)
            .reads_records(bathed::bound::HARMONICS, around)
            .shares(bathed::bound::EMITTERS, &wafted.emitted)
            .reads_records(bathed::bound::PUFFS, adrift.puffs)
            .reads_records(bathed::bound::LINE, adrift.line);
        knows_the_heavens(&mut pass, &given.charts);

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
            corners: wafted.told.particles * CORNERS_OF_A_PUFF,
            number: 0,
            within: Clip {
                at: [0, 0],
                size: readied.size,
            },
        };
        let mut pass = graph.raster_flat(&self.puffed, vec![draw], &[]);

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
