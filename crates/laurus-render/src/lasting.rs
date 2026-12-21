use laurus_platform::Size;
use laurus_vk::{
    Brand, Compute, Format, Generation, Generator, Graph, Kept, Pass, Picture, Records, Rendered,
    Sampler, Structure, Upscaled, Upscaler, Upscaling, shader::Binding,
};

use crate::{
    error::Result,
    eye::{NEAREST, Readied, fogged_over},
    gpu::Gpu,
    heavens::{Charts, knows_the_heavens},
    painter::{Settled, Surfaces, shows_the_world},
    rays::{Either, Tally},
    reveal::Live,
    shaders::{
        Blending, Drifting, Easing, Handing, Merged, Resolving, Reusing, Shading, Smoothing,
        Softening, blended, bounced, composed, drifted, eased, fogged, handed, lit, merged,
        resolved, reused, shaded, smoothed, softened, starred,
    },
    world::World,
};

const BYTES_OF_A_RESERVOIR: u64 = 16;
const BYTES_OF_A_BOUNCE: u64 = 32;
const STEPS_OF_SMOOTHING: [u32; 5] = [1, 2, 4, 8, 16];
const STEPS_OF_SOFTENING: [u32; 4] = [1, 2, 4, 8];
const STILL_FRAMES_TO_EASE_FROM: f32 = 48.0;
const STILL_FRAMES_TO_EASE_BY: f32 = 256.0;

#[derive(Default)]
pub struct Lasting {
    facing: Kept,
    away: Kept,
    reservoirs: Kept,
    bounces: Kept,
    scattered: Kept,
    mirrored: Kept,
    sun: Kept,
    moments: Kept,
    resolved: Kept,
    fog_straight: Kept,
    fog_around: Kept,
    upscaling: Option<Learning>,
    generation: Option<Generation>,
}

struct Learning {
    upscaling: Upscaling,
    has_begun: bool,
}

impl Lasting {
    pub const fn generation(&self) -> Option<&Generation> {
        self.generation.as_ref()
    }

    pub fn saw(&mut self) {
        if let Some(learning) = &mut self.upscaling {
            learning.has_begun = true;
        }
    }
}

#[derive(Clone, Copy)]
pub struct Given {
    pub structure: Structure,
    pub surfaces: Surfaces,
    pub charts: Charts,
    pub clouded: Option<Picture>,
    pub metered: Option<Picture>,
    pub seen: Picture,
}

#[derive(Clone, Copy)]
pub struct Light {
    pub scattered: Picture,
    pub mirrored: Picture,
    pub sun: Picture,
}

#[derive(Clone, Copy)]
struct Chosen {
    held: Records,
    fresh: Picture,
}

#[derive(Clone, Copy)]
struct Bounces {
    held: Records,
    fresh: Picture,
    sharp: Picture,
}

#[derive(Clone, Copy)]
struct Found {
    chosen: Chosen,
    bounces: Bounces,
    fog: Option<Fog>,
}

#[derive(Clone, Copy)]
struct Fog {
    straight: Picture,
    around: Picture,
    share: Picture,
}

#[derive(Clone, Copy)]
struct Before {
    facing: Picture,
    away: Picture,
}

pub struct Reconstruction {
    reused: Either,
    bounced: Either,
    merged: Compute,
    lit: Either,
    shaded: Compute,
    blended: Compute,
    smoothed: Compute,
    composed: Compute,
    resolved: Compute,
    handed: Compute,
    upscaler: Option<Upscaler>,
    generator: Option<Generator>,
    eased: Compute,
    fogged: Either,
    drifted: Compute,
    softened: Compute,
    starred: Compute,
}

pub struct Reconstructed {
    pub live: Live,
    pub resolved: Picture,
    pub handed: Option<Handed>,
}

#[derive(Clone, Copy)]
pub struct Handed {
    pub depth: Picture,
    pub motion: Picture,
    pub upscaled: Upscaled,
}

fn knows_the_surfaces(pass: &mut Pass<'_, '_>, surfaces: &Surfaces) {
    pass.reads(lit::bound::DIFFUSE, surfaces.diffuse)
        .reads(lit::bound::SPECULAR, surfaces.specular)
        .reads(lit::bound::GLOW, surfaces.glow)
        .reads(lit::bound::FACING, surfaces.facing)
        .reads(lit::bound::AWAY, surfaces.away);
}

impl Before {
    const fn of(surfaces: &Surfaces) -> Self {
        Self {
            facing: surfaces.facing,
            away: surfaces.away,
        }
    }
}

fn bytes_for(size: Size, each: u64) -> u64 {
    u64::from(size.width) * u64::from(size.height) * each
}

fn remembers(pass: &mut Pass<'_, '_>, at: Binding, had: Option<Records>) {
    match had {
        Some(had) => pass.reads_records(at, had),
        None => pass.is_given(at, &[0; BYTES_OF_A_BOUNCE as usize]),
    };
}

impl Reconstruction {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            reused: Either::new(device, &reused::PROGRAM, &reused::COMPUTE_MAIN)?,
            bounced: Either::new(device, &bounced::PROGRAM, &bounced::COMPUTE_MAIN)?,
            merged: Compute::new(device, &merged::PROGRAM, &merged::COMPUTE_MAIN)?,
            lit: Either::new(device, &lit::PROGRAM, &lit::COMPUTE_MAIN)?,
            shaded: Compute::new(device, &shaded::PROGRAM, &shaded::COMPUTE_MAIN)?,
            blended: Compute::new(device, &blended::PROGRAM, &blended::COMPUTE_MAIN)?,
            smoothed: Compute::new(device, &smoothed::PROGRAM, &smoothed::COMPUTE_MAIN)?,
            composed: Compute::new(device, &composed::PROGRAM, &composed::COMPUTE_MAIN)?,
            resolved: Compute::new(device, &resolved::PROGRAM, &resolved::COMPUTE_MAIN)?,
            handed: Compute::new(device, &handed::PROGRAM, &handed::COMPUTE_MAIN)?,
            upscaler: None,
            generator: None,
            eased: Compute::new(device, &eased::PROGRAM, &eased::COMPUTE_MAIN)?,
            fogged: Either::new(device, &fogged::PROGRAM, &fogged::COMPUTE_MAIN)?,
            drifted: Compute::new(device, &drifted::PROGRAM, &drifted::COMPUTE_MAIN)?,
            softened: Compute::new(device, &softened::PROGRAM, &softened::COMPUTE_MAIN)?,
            starred: Compute::new(device, &starred::PROGRAM, &starred::COMPUTE_MAIN)?,
        })
    }

    pub fn upscale_with(&mut self, upscaler: Option<Upscaler>) {
        self.upscaler = upscaler;
    }

    pub fn upscaled_by(&self) -> Option<(Brand, &str)> {
        self.upscaler
            .as_ref()
            .map(|upscaler| (upscaler.brand(), upscaler.version()))
    }

    fn upscales_by(&self, brand: Brand) -> bool {
        self.upscaler
            .as_ref()
            .is_some_and(|upscaler| upscaler.brand() == brand)
    }

    pub fn generate_with(&mut self, generator: Option<Generator>) {
        self.generator = generator;
    }

    pub fn generated_by(&self) -> Option<&str> {
        self.generator.as_ref().map(Generator::version)
    }

    pub fn makes_ready(&mut self, lasting: &mut Lasting, readied: &Readied) {
        self.makes_upscaling_ready(lasting, readied);
        self.makes_generation_ready(lasting, readied);
    }

    fn makes_generation_ready(&mut self, lasting: &mut Lasting, readied: &Readied) {
        let shown = readied.shown;
        let Some(generator) = self
            .generator
            .as_ref()
            .filter(|_| lasting.upscaling.is_some() && self.upscales_by(Brand::Fsr))
        else {
            lasting.generation = None;

            return;
        };

        if lasting
            .generation
            .as_ref()
            .is_some_and(|generation| generation.shown() == shown)
        {
            return;
        }

        lasting.generation = None;
        lasting.generation = match Generation::new(generator, shown, shown) {
            Ok(generation) => Some(generation),

            Err(wrong) => {
                tracing::error!(%wrong, "generates no frames from here on");

                self.generator = None;

                None
            }
        };
    }

    fn makes_upscaling_ready(&mut self, lasting: &mut Lasting, readied: &Readied) {
        let (shown, rendered) = (readied.shown, readied.size);
        let Some(upscaler) = self.upscaler.as_ref().filter(|_| readied.reconstructs()) else {
            lasting.upscaling = None;

            return;
        };

        if lasting
            .upscaling
            .as_ref()
            .is_some_and(|learning| learning.upscaling.suits(upscaler, shown, rendered))
        {
            return;
        }

        lasting.upscaling = None;
        lasting.upscaling = match Upscaling::new(upscaler, shown, rendered) {
            Ok(upscaling) => Some(Learning {
                upscaling,
                has_begun: false,
            }),

            Err(wrong) => {
                let brand = upscaler.brand();

                tracing::error!(%wrong, %brand, "upscales by laurus itself from here on");

                self.upscaler = None;

                None
            }
        };
    }

    fn reused<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        lasting: &'a Lasting,
        (readied, given): (&Readied, &Given),
        tally: &mut Tally,
        before: Option<Before>,
    ) -> Chosen {
        let size = readied.size;
        let bytes = bytes_for(size, BYTES_OF_A_RESERVOIR);
        let had = graph
            .records_left_in(
                &lasting.reservoirs,
                bytes_for(readied.size_before, BYTES_OF_A_RESERVOIR),
            )
            .filter(|_| before.is_some() && readied.same_lights);
        let blank = graph.records(bytes);
        let fresh = graph.picture(size, Format::FourHalves);
        let reusing = Reusing {
            remembers: had.is_some().into(),
        };
        let before = before.unwrap_or_else(|| Before::of(&given.surfaces));
        let room = tally.room(graph);

        let mut pass = graph.compute(self.reused.by(tally), size, &reusing.bytes());

        shows_the_world(&mut pass, world, readied);
        knows_the_surfaces(&mut pass, &given.surfaces);
        pass.traces(reused::bound::TRACED, given.structure)
            .shares(reused::bound::LIGHTS, &readied.lights)
            .shares(reused::bound::BOUGHS, &readied.boughs)
            .shares(reused::bound::LAMPS, &readied.lamps)
            .reads(reused::bound::MOTION, given.surfaces.motion)
            .reads(reused::bound::FACING_BEFORE, before.facing)
            .reads(reused::bound::AWAY_BEFORE, before.away);
        remembers(&mut pass, reused::bound::BEFORE, had);
        tally.writes(&mut pass, reused::bound::RAY_COUNTS, room);

        let chosen = Chosen {
            held: pass.writes_records(reused::bound::HELD, blank),
            fresh: pass.writes(reused::bound::FRESH, fresh),
        };

        graph.keep_records(chosen.held, &lasting.reservoirs);

        chosen
    }

    fn bounced<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
        given: &Given,
        tally: &mut Tally,
    ) -> Bounces {
        let size = readied.size;
        let blank = graph.records(bytes_for(size, BYTES_OF_A_BOUNCE));
        let [fresh, sharp] = [(); 2].map(|()| graph.picture(size, Format::FourHalves));
        let room = tally.room(graph);
        let mut pass = graph.compute(self.bounced.by(tally), readied.traced_over(), &[]);

        shows_the_world(&mut pass, world, readied);
        knows_the_surfaces(&mut pass, &given.surfaces);
        pass.traces(bounced::bound::TRACED, given.structure)
            .shares(bounced::bound::LIGHTS, &readied.lights)
            .shares(bounced::bound::BOUGHS, &readied.boughs)
            .shares(bounced::bound::LAMPS, &readied.lamps)
            .reads(bounced::bound::SEEN, given.seen)
            .reads(
                bounced::bound::METERED,
                given.metered.unwrap_or(given.charts.sky),
            );
        knows_the_heavens(&mut pass, &given.charts);
        tally.writes(&mut pass, bounced::bound::RAY_COUNTS, room);

        Bounces {
            held: pass.writes_records(bounced::bound::ARRIVED, blank),
            fresh: pass.writes(bounced::bound::FRESH, fresh),
            sharp: pass.writes(bounced::bound::SHARP, sharp),
        }
    }

    fn merged<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        lasting: &'a Lasting,
        readied: &Readied,
        given: &Given,
        bounces: Bounces,
        before: Option<Before>,
    ) -> Bounces {
        let size = readied.size;
        let bytes = bytes_for(size, BYTES_OF_A_BOUNCE);
        let had = graph
            .records_left_in(
                &lasting.bounces,
                bytes_for(readied.size_before, BYTES_OF_A_BOUNCE),
            )
            .filter(|_| before.is_some());
        let blank = graph.records(bytes);
        let merging = Merged {
            remembers: had.is_some().into(),
        };
        let before = before.unwrap_or_else(|| Before::of(&given.surfaces));

        let mut pass = graph.compute(&self.merged, size, &merging.bytes());

        knows_the_surfaces(&mut pass, &given.surfaces);
        pass.shares(merged::bound::FRAME, &readied.frame)
            .reads(merged::bound::MOTION, given.surfaces.motion)
            .reads(merged::bound::FACING_BEFORE, before.facing)
            .reads(merged::bound::AWAY_BEFORE, before.away)
            .reads_records(merged::bound::ARRIVED, bounces.held);
        remembers(&mut pass, merged::bound::BEFORE, had);

        let held = pass.writes_records(merged::bound::HELD, blank);

        graph.keep_records(held, &lasting.bounces);

        Bounces { held, ..bounces }
    }

    fn lit<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
        given: &Given,
        found: Found,
        tally: &mut Tally,
    ) -> (Light, Picture) {
        let Found {
            chosen,
            bounces,
            fog,
        } = found;

        let size = readied.size;
        let [scattered, mirrored, sun] = [(); 3].map(|()| graph.picture(size, Format::FourHalves));
        let raw = graph.picture(size, Format::FourHalves);
        let room = tally.room(graph);
        let mut pass = graph.compute(self.lit.by(tally), size, &[]);

        shows_the_world(&mut pass, world, readied);
        knows_the_surfaces(&mut pass, &given.surfaces);
        pass.traces(lit::bound::TRACED, given.structure)
            .shares(lit::bound::LIGHTS, &readied.lights)
            .shares(lit::bound::BOUGHS, &readied.boughs)
            .shares(lit::bound::LAMPS, &readied.lamps)
            .reads_records(lit::bound::HELD, chosen.held)
            .reads_records(lit::bound::BOUNCES, bounces.held)
            .reads(lit::bound::FRESH_LIGHT, chosen.fresh)
            .reads(lit::bound::FRESH_BOUNCE, bounces.fresh)
            .reads(lit::bound::SHARP_BOUNCE, bounces.sharp)
            .reads(
                lit::bound::CLOUDS_SEEN,
                given.clouded.unwrap_or(given.charts.sky),
            )
            .reads(
                lit::bound::FOG_STRAIGHT,
                fog.map_or(given.charts.sky, |fog| fog.straight),
            )
            .reads(
                lit::bound::FOG_AROUND,
                fog.map_or(given.charts.sky, |fog| fog.around),
            );

        knows_the_heavens(&mut pass, &given.charts);
        tally.writes(&mut pass, lit::bound::RAY_COUNTS, room);

        let light = Light {
            scattered: pass.writes(lit::bound::SCATTERED_LIGHT, scattered),
            mirrored: pass.writes(lit::bound::MIRRORED_LIGHT, mirrored),
            sun: pass.writes(lit::bound::SUN_REACHED, sun),
        };

        (light, pass.writes(lit::bound::RAW, raw))
    }

    fn shaded<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        lasting: &'a Lasting,
        readied: &Readied,
        surfaces: &Surfaces,
        light: Light,
        before: Option<Before>,
    ) -> Light {
        let size = readied.size;
        let had = graph
            .picture_left_in(&lasting.sun, readied.size_before, Format::FourHalves)
            .filter(|_| before.is_some());
        let shading = Shading {
            remembers: had.is_some().into(),
        };
        let before = before.unwrap_or_else(|| Before::of(surfaces));
        let blank = graph.picture(size, Format::FourHalves);

        let mut pass = graph.compute(&self.shaded, size, &shading.bytes());

        pass.shares(shaded::bound::FRAME, &readied.frame)
            .reads(shaded::bound::FACING, surfaces.facing)
            .reads(shaded::bound::AWAY, surfaces.away)
            .reads(shaded::bound::MOTION, surfaces.motion)
            .reads(shaded::bound::FACING_BEFORE, before.facing)
            .reads(shaded::bound::AWAY_BEFORE, before.away)
            .reads(shaded::bound::SUN_REACHED, light.sun)
            .reads(shaded::bound::SUN_BEFORE, had.unwrap_or(light.sun));

        let sun = pass.writes(shaded::bound::SUN_NOW, blank);

        graph.keep_picture(sun, &lasting.sun);

        Light { sun, ..light }
    }

    fn blended<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        lasting: &'a Lasting,
        readied: &Readied,
        surfaces: &Surfaces,
        light: Light,
        before: Option<Before>,
    ) -> (Light, Picture) {
        let size = readied.size;
        let [scattered, mirrored, moments] =
            [&lasting.scattered, &lasting.mirrored, &lasting.moments]
                .map(|kept| graph.picture_left_in(kept, readied.size_before, Format::FourHalves));

        let had = before.zip(scattered).zip(mirrored).zip(moments);
        let blending = Blending {
            remembers: had.is_some().into(),
        };
        let spare = Before::of(surfaces);

        let (((before, scattered), mirrored), moments) =
            had.unwrap_or((((spare, light.scattered), light.mirrored), light.scattered));
        let blank = [(); 3].map(|()| graph.picture(size, Format::FourHalves));
        let mut pass = graph.compute(&self.blended, size, &blending.bytes());

        pass.shares(blended::bound::FRAME, &readied.frame)
            .reads(blended::bound::DIFFUSE, surfaces.diffuse)
            .reads(blended::bound::SPECULAR, surfaces.specular)
            .reads(blended::bound::FACING, surfaces.facing)
            .reads(blended::bound::AWAY, surfaces.away)
            .reads(blended::bound::SCATTERED_LIGHT, light.scattered)
            .reads(blended::bound::MIRRORED_LIGHT, light.mirrored)
            .reads(blended::bound::MOTION, surfaces.motion)
            .reads(blended::bound::FACING_BEFORE, before.facing)
            .reads(blended::bound::AWAY_BEFORE, before.away)
            .reads(blended::bound::SCATTERED_BEFORE, scattered)
            .reads(blended::bound::MIRRORED_BEFORE, mirrored)
            .reads(blended::bound::MOMENTS_BEFORE, moments);

        let blended = Light {
            scattered: pass.writes(blended::bound::SCATTERED_NOW, blank[0]),
            mirrored: pass.writes(blended::bound::MIRRORED_NOW, blank[1]),
            ..light
        };
        let moments = pass.writes(blended::bound::MOMENTS, blank[2]);

        graph.keep_picture(moments, &lasting.moments);

        (blended, moments)
    }

    fn smoothed<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        lasting: &'a Lasting,
        readied: &Readied,
        surfaces: &Surfaces,
        light: Light,
        moments: Picture,
    ) -> Light {
        let size = readied.size;
        let mut light = light;

        for (index, step) in STEPS_OF_SMOOTHING.into_iter().enumerate() {
            let blank = [(); 2].map(|()| graph.picture(size, Format::FourHalves));
            let mut pass = graph.compute(&self.smoothed, size, &Smoothing { step }.bytes());

            pass.shares(smoothed::bound::FRAME, &readied.frame)
                .reads(smoothed::bound::DIFFUSE, surfaces.diffuse)
                .reads(smoothed::bound::SPECULAR, surfaces.specular)
                .reads(smoothed::bound::FACING, surfaces.facing)
                .reads(smoothed::bound::AWAY, surfaces.away)
                .reads(smoothed::bound::SCATTERED_LIGHT, light.scattered)
                .reads(smoothed::bound::MIRRORED_LIGHT, light.mirrored)
                .reads(smoothed::bound::MOMENTS, moments);

            light = Light {
                scattered: pass.writes(smoothed::bound::SCATTERED_NOW, blank[0]),
                mirrored: pass.writes(smoothed::bound::MIRRORED_NOW, blank[1]),
                ..light
            };

            if index == 0 {
                graph.keep_picture(light.scattered, &lasting.scattered);
                graph.keep_picture(light.mirrored, &lasting.mirrored);
            }
        }

        light
    }

    fn fogged<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
        given: &Given,
        tally: &mut Tally,
    ) -> Fog {
        let size = readied.fogged_over();
        let blank = [(); 2].map(|()| graph.picture(size, Format::FourHalves));
        let share = graph.picture(size, Format::OneFloat);
        let room = tally.room(graph);
        let mut pass = graph.compute(self.fogged.by(tally), size, &[]);

        shows_the_world(&mut pass, world, readied);
        pass.traces(fogged::bound::TRACED, given.structure)
            .shares(fogged::bound::LIGHTS, &readied.lights)
            .shares(fogged::bound::BOUGHS, &readied.boughs)
            .shares(fogged::bound::LAMPS, &readied.lamps)
            .reads(fogged::bound::AWAY, given.surfaces.away)
            .reads(
                fogged::bound::METERED,
                given.metered.unwrap_or(given.charts.sky),
            );
        knows_the_heavens(&mut pass, &given.charts);
        tally.writes(&mut pass, fogged::bound::RAY_COUNTS, room);

        Fog {
            straight: pass.writes(fogged::bound::STRAIGHT, blank[0]),
            around: pass.writes(fogged::bound::AROUND, blank[1]),
            share: pass.writes(fogged::bound::SHARE, share),
        }
    }

    fn drifted<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        lasting: &'a Lasting,
        readied: &Readied,
        given: &Given,
        met: Fog,
        before: Option<Before>,
    ) -> Fog {
        let size = readied.fogged_over();
        let size_before = fogged_over(readied.size_before);
        let [straight, around] = [&lasting.fog_straight, &lasting.fog_around]
            .map(|kept| graph.picture_left_in(kept, size_before, Format::FourHalves));

        let had = before.zip(straight).zip(around);
        let drifting = Drifting {
            remembers: had.is_some().into(),
        };
        let ((before, straight), around) =
            had.unwrap_or(((Before::of(&given.surfaces), met.straight), met.around));
        let blank = [(); 2].map(|()| graph.picture(size, Format::FourHalves));

        let mut pass = graph.compute(&self.drifted, size, &drifting.bytes());

        pass.shares(drifted::bound::FRAME, &readied.frame)
            .reads(drifted::bound::AWAY, given.surfaces.away)
            .reads(drifted::bound::AWAY_BEFORE, before.away)
            .reads(drifted::bound::STRAIGHT, met.straight)
            .reads(drifted::bound::AROUND, met.around)
            .reads(drifted::bound::FOG_SHARE, met.share)
            .reads(drifted::bound::STRAIGHT_BEFORE, straight)
            .reads(drifted::bound::AROUND_BEFORE, around);

        let fog = Fog {
            straight: pass.writes(drifted::bound::STRAIGHT_NOW, blank[0]),
            around: pass.writes(drifted::bound::AROUND_NOW, blank[1]),
            ..met
        };

        graph.keep_picture(fog.straight, &lasting.fog_straight);
        graph.keep_picture(fog.around, &lasting.fog_around);

        fog
    }

    fn softened<'a>(&'a self, graph: &mut Graph<'a>, readied: &Readied, fog: Fog) -> Fog {
        let size = readied.fogged_over();

        STEPS_OF_SOFTENING.into_iter().fold(fog, |fog, step| {
            let blank = [(); 2].map(|()| graph.picture(size, Format::FourHalves));
            let mut pass = graph.compute(&self.softened, size, &Softening { step }.bytes());

            pass.reads(softened::bound::STRAIGHT, fog.straight)
                .reads(softened::bound::AROUND, fog.around)
                .reads(softened::bound::FOG_SHARE, fog.share);

            Fog {
                straight: pass.writes(softened::bound::STRAIGHT_NOW, blank[0]),
                around: pass.writes(softened::bound::AROUND_NOW, blank[1]),
                ..fog
            }
        })
    }

    fn composed<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        readied: &Readied,
        given: &Given,
        light: Light,
        fog: Option<Fog>,
    ) -> Picture {
        let blank = graph.picture(readied.size, Format::FourHalves);
        let mut pass = graph.compute(&self.composed, readied.size, &[]);

        knows_the_surfaces(&mut pass, &given.surfaces);
        pass.shares(composed::bound::FRAME, &readied.frame)
            .samples_with(composed::bound::REPEATED, Sampler::SmoothRepeated)
            .reads(composed::bound::SCATTERED_LIGHT, light.scattered)
            .reads(composed::bound::MIRRORED_LIGHT, light.mirrored)
            .reads(composed::bound::SUN_REACHED, light.sun)
            .reads(
                composed::bound::CLOUDS_SEEN,
                given.clouded.unwrap_or(given.charts.sky),
            )
            .reads(
                composed::bound::FOG_STRAIGHT,
                fog.map_or(given.charts.sky, |fog| fog.straight),
            )
            .reads(
                composed::bound::FOG_AROUND,
                fog.map_or(given.charts.sky, |fog| fog.around),
            )
            .reads(
                composed::bound::FOG_SHARE,
                fog.map_or(given.surfaces.away, |fog| fog.share),
            );

        knows_the_heavens(&mut pass, &given.charts);

        pass.writes(composed::bound::LIGHT, blank)
    }

    fn resolved<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        lasting: &'a Lasting,
        readied: &Readied,
        given: &Given,
        light: Picture,
    ) -> Picture {
        let size = readied.shown;
        let had = graph
            .picture_left_in(&lasting.resolved, size, Format::FourHalves)
            .filter(|_| readied.follows);
        let resolving = Resolving {
            remembers: had.is_some().into(),
        };
        let blank = graph.picture(size, Format::FourHalves);

        let mut pass = graph.compute(&self.resolved, size, &resolving.bytes());

        pass.shares(resolved::bound::FRAME, &readied.frame)
            .reads(resolved::bound::AWAY, given.surfaces.away)
            .reads(resolved::bound::MOTION, given.surfaces.motion)
            .reads(resolved::bound::LIGHT, light)
            .reads(resolved::bound::HAD, had.unwrap_or(light))
            .reads(resolved::bound::METERED, given.metered.unwrap_or(light))
            .samples_with(resolved::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge);

        let resolved = pass.writes(resolved::bound::RESOLVED, blank);

        graph.keep_picture(resolved, &lasting.resolved);

        resolved
    }

    fn upscaled<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        learning: &'a Learning,
        readied: &Readied,
        given: &Given,
        light: Picture,
    ) -> (Picture, Handed) {
        let size = readied.size;
        let view = readied.view();
        let against_the_metered = view.exposure.against_the_metered(&readied.overhead.sky);
        let handing = Handing { nearest: NEAREST };
        let depth = graph.picture(size, Format::OneFloat);
        let motion = graph.picture(size, Format::TwoHalves);

        let mut pass = graph.compute(&self.handed, size, &handing.bytes());

        pass.shares(handed::bound::FRAME, &readied.frame)
            .reads(handed::bound::AWAY, given.surfaces.away)
            .reads(handed::bound::MOTION, given.surfaces.motion);

        let rendered = Rendered {
            light,
            depth: pass.writes(handed::bound::DEPTH, depth),
            motion: pass.writes(handed::bound::MOVED, motion),
        };
        let blank = graph.picture(readied.shown, Format::FourHalves);
        let upscaled = Upscaled {
            jitter: readied.jitter,
            since_the_last: readied.since_the_last,
            exposed: against_the_metered,
            near: NEAREST,
            field_of_view_down: view.vertical_field,
            starts_over: !readied.follows || !learning.has_begun,
        };

        let handed = Handed {
            depth: rendered.depth,
            motion: rendered.motion,
            upscaled,
        };

        (
            graph.upscale(&learning.upscaling, rendered, blank, upscaled),
            handed,
        )
    }

    fn starred<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        readied: &Readied,
        given: &Given,
        resolved: Picture,
    ) -> Picture {
        let blank = graph.picture(readied.shown, Format::FourHalves);
        let mut pass = graph.compute(&self.starred, readied.shown, &[]);

        pass.shares(starred::bound::FRAME, &readied.frame)
            .samples_with(starred::bound::REPEATED, Sampler::SmoothRepeated)
            .reads(starred::bound::AWAY, given.surfaces.away)
            .reads(
                starred::bound::CLOUDS_SEEN,
                given.clouded.unwrap_or(given.charts.sky),
            )
            .reads(starred::bound::RESOLVED, resolved);
        knows_the_heavens(&mut pass, &given.charts);

        pass.writes(starred::bound::STARRED, blank)
    }

    pub fn of<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        lasting: &'a Lasting,
        readied: &Readied,
        given: &Given,
        tally: &mut Tally,
    ) -> Reconstructed {
        let size_before = readied.size_before;
        let before = graph
            .picture_left_in(&lasting.facing, size_before, Format::FourHalves)
            .zip(graph.picture_left_in(&lasting.away, size_before, Format::OneFloat))
            .filter(|_| readied.follows)
            .map(|(facing, away)| Before { facing, away });

        let chosen = self.reused(graph, world, lasting, (readied, given), tally, before);
        let bounces = self.bounced(graph, world, readied, given, tally);
        let bounces = self.merged(graph, lasting, readied, given, bounces, before);

        let met = readied
            .sees_fog()
            .then(|| self.fogged(graph, world, readied, given, tally));
        let fog = met.map(|met| {
            let drifted = self.drifted(graph, lasting, readied, given, met, before);

            self.softened(graph, readied, drifted)
        });

        let (light, raw) = self.lit(
            graph,
            world,
            readied,
            given,
            Found {
                chosen,
                bounces,
                fog: met,
            },
            tally,
        );
        let light = self.shaded(graph, lasting, readied, &given.surfaces, light, before);
        let (light, moments) =
            self.blended(graph, lasting, readied, &given.surfaces, light, before);

        let light = self.smoothed(graph, lasting, readied, &given.surfaces, light, moments);
        let composed = self.composed(graph, readied, given, light, fog);
        let (resolved, handed) = self.resolved_whole(graph, lasting, readied, given, composed);

        graph.keep_picture(given.surfaces.facing, &lasting.facing);
        graph.keep_picture(given.surfaces.away, &lasting.away);

        Reconstructed {
            live: Live {
                light,
                moments,
                fresh: raw,
            },
            resolved,
            handed,
        }
    }

    pub fn resolved_whole<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        lasting: &'a Lasting,
        readied: &Readied,
        given: &Given,
        composed: Picture,
    ) -> (Picture, Option<Handed>) {
        let (resolved, handed) = match &lasting.upscaling {
            Some(learning) => {
                let (upscaled, handed) = self.upscaled(graph, learning, readied, given, composed);

                (upscaled, Some(handed))
            }

            None => (
                self.resolved(graph, lasting, readied, given, composed),
                None,
            ),
        };

        if readied.shows_stars {
            (self.starred(graph, readied, given, resolved), handed)
        } else {
            (resolved, handed)
        }
    }

    pub fn eased<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        size: Size,
        still: u32,
        resolved: Picture,
        settled: Settled,
    ) -> Picture {
        let share =
            ((still as f32 - STILL_FRAMES_TO_EASE_FROM) / STILL_FRAMES_TO_EASE_BY).clamp(0.0, 1.0);

        let easing = Easing {
            size: [size.width, size.height],
            share: share * share * (3.0 - 2.0 * share),
        };
        let blank = graph.picture(size, Format::FourFloats);
        let mut pass = graph.compute(&self.eased, size, &easing.bytes());

        pass.reads(eased::bound::RESOLVED, resolved)
            .reads(eased::bound::MEAN, settled.mean)
            .reads(eased::bound::SQUARES, settled.squares);

        pass.writes(eased::bound::EASED, blank)
    }
}
