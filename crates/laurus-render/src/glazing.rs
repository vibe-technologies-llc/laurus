use laurus_vk::{Compute, Format, Graph, Kept, Picture, Structure};

use crate::{
    error::Result,
    eye::Readied,
    gpu::Gpu,
    heavens::{Charts, knows_the_heavens},
    painter::{Surfaces, shows_the_world_and_its_decals},
    rays::{Either, Tally},
    reconstructor::{History, in_blocks},
    shaders::{Wiping, fronted, glazed, glinted, wiped},
    weather::Weathered,
    world::World,
};

const STEPS_OF_WIPING: [u32; 3] = [1, 2, 4];

pub(crate) struct Glazier {
    glazed: Weathered<Either>,
    glinted: Weathered<Either>,
    glinted_where_light_seeps: Either,
    wiped: Compute,
    fronted: Compute,
}

#[derive(Default)]
pub(crate) struct Wiped {
    glass: Kept,
    scattered: Kept,
    mirrored: Kept,
}

#[derive(Clone, Copy)]
pub(crate) struct Glazed {
    pub behind: Picture,
    pub shares: Picture,
    pub passed: Picture,
    pub glass: Picture,
    pub moved: Picture,
    pub scattered: Picture,
    pub mirrored: Picture,
}

impl Glazier {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            glazed: Weathered::made(|switches| {
                Either::switched(device, &glazed::PROGRAM, &glazed::COMPUTE_MAIN, switches)
            })?,
            glinted: Weathered::made(|switches| {
                Either::switched(device, &glinted::PROGRAM, &glinted::COMPUTE_MAIN, switches)
            })?,
            glinted_where_light_seeps: Either::new(
                device,
                &glinted::PROGRAM,
                &glinted::SEEPING_MAIN,
            )?,
            wiped: Compute::new(device, &wiped::PROGRAM, &wiped::COMPUTE_MAIN)?,
            fronted: Compute::new(device, &fronted::PROGRAM, &fronted::COMPUTE_MAIN)?,
        })
    }

    pub fn glazed<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
        (seen, structure, charts): (Picture, Structure, &Charts),
        metered: Option<Picture>,
        tally: &mut Tally,
    ) -> Glazed {
        let size = readied.size;
        let behind = graph.picture(size, Format::TwoUints);
        let blank = [(); 4].map(|()| graph.picture(size, Format::FourHalves));
        let room = tally.room(graph);
        let glazed = match world.joint() {
            Some(joint) => joint.glazed.by(tally),
            None => self.glazed.by(readied).by(tally),
        };

        let mut pass = graph.compute(glazed, size, &[]);

        shows_the_world_and_its_decals(&mut pass, world, readied);
        pass.traces(glazed::bound::TRACED, structure)
            .reads(glazed::bound::SEEN, seen);
        tally.writes(&mut pass, glazed::bound::RAY_COUNTS, room);
        tally.tells(&mut pass, glazed::bound::WANTED, room);

        let behind = pass.writes(glazed::bound::BEHIND, behind);
        let shares = pass.writes(glazed::bound::SHARES, blank[0]);
        let passed = pass.writes(glazed::bound::PASSED, blank[1]);
        let glass = pass.writes(glazed::bound::GLASS, blank[2]);
        let moved = pass.writes(glazed::bound::GLASS_MOVED, blank[3]);

        let blocks = in_blocks(size);
        let blank = [(); 2].map(|()| graph.picture(blocks, Format::FourHalves));
        let room = tally.room(graph);
        let glinted = match world.joint() {
            Some(joint) => joint.glinted.by(tally),
            None if readied.shows.seeps => self.glinted_where_light_seeps.by(tally),
            None => self.glinted.by(readied).by(tally),
        };

        let mut pass = graph.compute(glinted, blocks, &[]);

        shows_the_world_and_its_decals(&mut pass, world, readied);
        pass.traces(glinted::bound::TRACED, structure)
            .shares(glinted::bound::LIGHTS, &readied.lights)
            .shares(glinted::bound::BOUGHS, &readied.boughs)
            .shares(glinted::bound::LAMPS, &readied.lamps)
            .reads(glinted::bound::SEEN, seen)
            .reads(glinted::bound::SHARES, shares)
            .reads(glinted::bound::METERED, metered.unwrap_or(charts.sky));
        knows_the_heavens(&mut pass, charts);
        tally.writes(&mut pass, glinted::bound::RAY_COUNTS, room);
        tally.tells(&mut pass, glinted::bound::WANTED, room);

        Glazed {
            behind,
            shares,
            passed,
            glass,
            moved,
            scattered: pass.writes(glinted::bound::SCATTERED_LIGHT, blank[0]),
            mirrored: pass.writes(glinted::bound::MIRRORED_LIGHT, blank[1]),
        }
    }

    pub fn wiped<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        kept: &'a Wiped,
        readied: &Readied,
        glazed: Glazed,
        history: History,
    ) -> Glazed {
        let size = readied.size;
        let [glass, scattered, mirrored] = [&kept.glass, &kept.scattered, &kept.mirrored]
            .map(|kept| graph.picture_left_in(kept, history.size_before, Format::FourHalves));

        let had = history.before.and(glass).zip(scattered).zip(mirrored);
        let remembers = had.is_some().into();
        let ((glass_before, scattered_before), mirrored_before) =
            had.unwrap_or(((glazed.glass, glazed.scattered), glazed.mirrored));

        let once = |graph: &mut Graph<'a>, from: Glazed, step: u32| {
            let blank = [(); 2].map(|()| graph.picture(size, Format::FourHalves));
            let mut pass = graph.compute(&self.wiped, size, &Wiping { step, remembers }.bytes());

            pass.shares(wiped::bound::FRAME, &readied.frame)
                .reads(wiped::bound::SCATTERED_LIGHT, from.scattered)
                .reads(wiped::bound::MIRRORED_LIGHT, from.mirrored)
                .reads(wiped::bound::SCATTERED_BEFORE, scattered_before)
                .reads(wiped::bound::MIRRORED_BEFORE, mirrored_before)
                .reads(wiped::bound::GLASS, glazed.glass)
                .reads(wiped::bound::GLASS_BEFORE, glass_before)
                .reads(wiped::bound::GLASS_MOVED, glazed.moved);

            Glazed {
                scattered: pass.writes(wiped::bound::SCATTERED_NOW, blank[0]),
                mirrored: pass.writes(wiped::bound::MIRRORED_NOW, blank[1]),
                ..from
            }
        };
        let remembered = once(graph, glazed, 0);

        graph.keep_picture(glazed.glass, &kept.glass);
        graph.keep_picture(remembered.scattered, &kept.scattered);
        graph.keep_picture(remembered.mirrored, &kept.mirrored);

        STEPS_OF_WIPING
            .into_iter()
            .fold(remembered, |from, step| once(graph, from, step))
    }

    pub fn fronted<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        readied: &Readied,
        surfaces: Surfaces,
        glazed: Glazed,
    ) -> Surfaces {
        let away = graph.picture(readied.size, Format::OneFloat);
        let motion = graph.picture(readied.size, Format::FourHalves);
        let mut pass = graph.compute(&self.fronted, readied.size, &[]);

        pass.shares(fronted::bound::FRAME, &readied.frame)
            .reads(fronted::bound::AWAY, surfaces.away)
            .reads(fronted::bound::MOTION, surfaces.motion)
            .reads(fronted::bound::PASSED, glazed.passed)
            .reads(fronted::bound::GLASS, glazed.glass)
            .reads(fronted::bound::GLASS_MOVED, glazed.moved);

        Surfaces {
            away: pass.writes(fronted::bound::AWAY_OF_THE_FRONT, away),
            motion: pass.writes(fronted::bound::MOTION_OF_THE_FRONT, motion),
            ..surfaces
        }
    }
}
