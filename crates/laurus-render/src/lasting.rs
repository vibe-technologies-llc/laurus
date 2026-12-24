use std::fmt;

use laurus_platform::Size;
use laurus_vk::{
    Brand, Compute, Format, Generation, Generator, Graph, Kept, Model, Pass, Picture, Records,
    Rendered, Runs, Sampler, Structure, Upscaled, Upscaler, Upscaling, shader::Binding,
};

use crate::{
    error::Result,
    eye::{NEAREST, Readied, fogged_over},
    glazing::{Glazed, Glazier, Wiped},
    gpu::Gpu,
    heavens::{Charts, knows_the_heavens},
    painter::{Settled, Surfaces, shows_the_world_and_its_decals},
    particles::{Laid, Particles},
    patterned::Patterned,
    rays::{Either, Tally},
    reconstructor::{Denoiser, Filtered, Guide, History, ReconstructedBy, Remade},
    reveal::Live,
    shaders::{
        Drifting, Easing, Handing, Merged, Resolving, Reusing, Softening, Starring, bounced,
        composed, drifted, eased, fogged, handed, lit, merged, resolved, reused, seeped, softened,
        starred,
    },
    uncommonly::{Entries, Uncommonly, Walked, Wandered},
    watered::{Bouncing, Watered},
    withholding::{self, Fresh, Withheld},
    world::World,
};

const BYTES_OF_A_RESERVOIR: u64 = 16;
const BYTES_OF_A_BOUNCE: u64 = 32;
const STEPS_OF_SOFTENING: [u32; 4] = [1, 2, 4, 8];
const STILL_FRAMES_TO_EASE_FROM: f32 = 48.0;
const STILL_FRAMES_TO_EASE_BY: f32 = 256.0;

#[derive(Default)]
pub struct Lasting {
    facing: Kept,
    away: Kept,
    reservoirs: Kept,
    bounces: Kept,
    filtered: Filtered,
    resolved: Kept,
    fog_straight: Kept,
    fog_around: Kept,
    wiped: Wiped,
    withheld: Kept,
    upscaling: Option<Learning>,
    generation: Option<Generation>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub enum MadeWhole {
    #[default]
    NothingYet,
    ByLaurus,
    By(Runs),
}

impl MadeWhole {
    fn is_by(&self, runs: Option<&Runs>) -> bool {
        match (self, runs) {
            (Self::By(known), Some(runs)) => known == runs,
            (Self::ByLaurus, None) => true,
            _ => false,
        }
    }
}

impl fmt::Display for MadeWhole {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NothingYet => formatter.write_str("Nothing drawn yet"),
            Self::ByLaurus => formatter.write_str("Laurus"),
            Self::By(runs) => runs.fmt(formatter),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lost {
    ToTheSize,
    ToAFailure,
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
    pub puffed: Option<Picture>,
    pub glazed: Option<Glazed>,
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
    seeped: Option<Picture>,
    fog: Option<Fog>,
}

#[derive(Clone, Copy)]
struct Fog {
    straight: Picture,
    around: Picture,
    share: Picture,
}

#[derive(Clone, Copy)]
pub(crate) struct Before {
    pub facing: Picture,
    pub away: Picture,
}

pub struct Reconstruction {
    reused: Uncommonly<Watered<Either>>,
    bounced: Wandered<Bouncing>,
    seeped: Bouncing,
    merged: Compute,
    lit: Uncommonly<Patterned<Watered<Either>>>,
    denoiser: Denoiser,
    reconstructed_by: ReconstructedBy,
    composed: Uncommonly<Compute>,
    resolved: Compute,
    handed: Compute,
    upscaler: Option<Upscaler>,
    model: Option<Model>,
    lost: Option<Lost>,
    made_whole: MadeWhole,
    generator: Option<Generator>,
    eased: Compute,
    fogged: Walked<Either>,
    drifted: Compute,
    softened: Compute,
    starred: Compute,
    glazier: Glazier,
    withheld: Withheld,
}

pub(crate) struct Finishing<'a, 'r> {
    reconstruction: &'a Reconstruction,
    lasting: &'a Lasting,
    pub readied: &'r Readied,
    pub given: &'r Given,
    fog: Option<Fog>,
    glazed: Option<Glazed>,
    fresh: Fresh,
    over: Over<'a>,
}

#[derive(Clone, Copy)]
pub(crate) struct Over<'a> {
    pub particles: &'a Particles,
    pub laid: Option<Laid>,
}

impl<'a> Finishing<'a, '_> {
    pub fn composed(&self, graph: &mut Graph<'a>, light: Light) -> Picture {
        let filtered = withholding::Filtered {
            light,
            fog: self.fog.map(|fog| fog.around),
        };
        let restored = self.reconstruction.withheld.restored(
            graph,
            &self.lasting.withheld,
            self.readied,
            &self.given.surfaces,
            (self.fresh, filtered),
        );

        self.reconstruction.composed(
            graph,
            self.readied,
            self.given,
            light,
            (self.fog, self.glazed, restored),
        )
    }

    pub fn resolved(&self, graph: &mut Graph<'a>, composed: Picture) -> Resolved {
        let surfaces = self.glazed.map_or(self.given.surfaces, |glazed| {
            self.reconstruction
                .glazier
                .fronted(graph, self.readied, self.given.surfaces, glazed)
        });
        let fronted = Given {
            surfaces,
            ..*self.given
        };
        let mingled = self.over.particles.mingled(
            graph,
            self.readied,
            &fronted,
            (composed, self.readied.format_of_the_light()),
            self.over.laid,
        );

        self.reconstruction.resolved_whole(
            graph,
            self.lasting,
            self.readied,
            &mingled.given,
            mingled.light,
        )
    }
}

#[derive(Clone, Copy)]
pub struct Resolved {
    pub picture: Picture,
    pub handed: Option<Handed>,
    pub away: Picture,
    pub motion: Picture,
}

pub struct Reconstructed {
    pub live: Live,
    pub resolved: Resolved,
}

#[derive(Clone, Copy)]
pub struct Handed {
    pub depth: Picture,
    pub motion: Picture,
    pub upscaled: Upscaled,
}

pub(crate) fn knows_the_surfaces(pass: &mut Pass<'_, '_>, surfaces: &Surfaces) {
    pass.reads(lit::bound::DIFFUSE, surfaces.diffuse)
        .reads(lit::bound::SPECULAR, surfaces.specular)
        .reads(lit::bound::GLOW, surfaces.glow)
        .reads(lit::bound::FACING, surfaces.facing)
        .reads(lit::bound::AWAY, surfaces.away)
        .reads(lit::bound::SHEENS, surfaces.sheens)
        .reads(lit::bound::SEEPINGS, surfaces.seepings)
        .reads(lit::bound::POLISHES, surfaces.polishes);
}

impl Before {
    pub(crate) const fn of(surfaces: &Surfaces) -> Self {
        Self {
            facing: surfaces.facing,
            away: surfaces.away,
        }
    }
}

const fn panes_or(blank: Picture, glazed: Option<Glazed>) -> [Picture; 4] {
    match glazed {
        Some(glazed) => [
            glazed.shares,
            glazed.passed,
            glazed.scattered,
            glazed.mirrored,
        ],
        None => [blank; 4],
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
        let (denoiser, reconstructed_by) = Denoiser::chosen(gpu)?;

        Ok(Self {
            reused: Uncommonly::made(|sheens| {
                Watered::made(|waters| {
                    let switches = sheens.and(waters);

                    Either::switched(device, &reused::PROGRAM, &reused::COMPUTE_MAIN, switches)
                })
            })?,
            bounced: Wandered::made(
                &Entries {
                    where_light_seeps: &bounced::SEEPING_MAIN,
                    where_none_does: &bounced::COMPUTE_MAIN,
                },
                |entry, uncommon| {
                    Bouncing::made(|others| {
                        let switches = uncommon.and(others);

                        Either::switched(device, &bounced::PROGRAM, entry, switches)
                    })
                },
            )?,
            seeped: Bouncing::made(|switches| {
                Either::switched(device, &seeped::PROGRAM, &seeped::COMPUTE_MAIN, switches)
            })?,
            merged: Compute::new(device, &merged::PROGRAM, &merged::COMPUTE_MAIN)?,
            lit: Uncommonly::made(|sheens| {
                Patterned::made(|patterns| {
                    Watered::made(|waters| {
                        let switches = sheens.and(patterns).and(waters);

                        Either::switched(device, &lit::PROGRAM, &lit::COMPUTE_MAIN, switches)
                    })
                })
            })?,
            denoiser,
            reconstructed_by,
            composed: Uncommonly::made(|switches| {
                Ok(Compute::switched(
                    device,
                    &composed::PROGRAM,
                    &composed::COMPUTE_MAIN,
                    switches,
                )?)
            })?,
            resolved: Compute::new(device, &resolved::PROGRAM, &resolved::COMPUTE_MAIN)?,
            handed: Compute::new(device, &handed::PROGRAM, &handed::COMPUTE_MAIN)?,
            upscaler: None,
            model: None,
            lost: None,
            made_whole: MadeWhole::NothingYet,
            generator: None,
            eased: Compute::new(device, &eased::PROGRAM, &eased::COMPUTE_MAIN)?,
            fogged: Walked::made(
                &Entries {
                    where_light_seeps: &fogged::SEEPING_MAIN,
                    where_none_does: &fogged::COMPUTE_MAIN,
                },
                |entry, switches| Either::switched(device, &fogged::PROGRAM, entry, switches),
            )?,
            drifted: Compute::new(device, &drifted::PROGRAM, &drifted::COMPUTE_MAIN)?,
            softened: Compute::new(device, &softened::PROGRAM, &softened::COMPUTE_MAIN)?,
            starred: Compute::new(device, &starred::PROGRAM, &starred::COMPUTE_MAIN)?,
            glazier: Glazier::new(gpu)?,
            withheld: Withheld::new(gpu)?,
        })
    }

    pub const fn glazier(&self) -> &Glazier {
        &self.glazier
    }

    pub const fn reconstructed_by(&self) -> ReconstructedBy {
        self.reconstructed_by
    }

    pub fn upscale_with(&mut self, upscaler: Option<Upscaler>) {
        self.lost = None;
        self.upscaler = upscaler;

        self.ask_for_the_model(self.model);
    }

    pub fn ask_for_the_model(&mut self, model: Option<Model>) {
        self.model = model;

        if let Some(upscaler) = &mut self.upscaler {
            upscaler.ask_for(model);
        }
    }

    pub fn upscaled_by(&self) -> Option<Brand> {
        self.upscaler.as_ref().map(Upscaler::brand)
    }

    pub const fn upscaler_lost(&self) -> Option<Lost> {
        self.lost
    }

    pub const fn made_whole(&self) -> &MadeWhole {
        &self.made_whole
    }

    fn upscales_by(&self, brand: Brand) -> bool {
        self.upscaled_by() == Some(brand)
    }

    pub fn generate_with(&mut self, generator: Option<Generator>) {
        self.generator = generator;
    }

    pub fn generated_by(&self) -> Option<&str> {
        self.generator.as_ref().map(Generator::version)
    }

    pub fn makes_ready(&mut self, lasting: &mut Lasting, readied: &Readied) {
        self.makes_upscaling_ready(lasting, readied);
        self.is_made_whole_by(lasting.upscaling.as_ref().map(|by| by.upscaling.runs()));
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

    fn is_upscaled_here(&self, readied: &Readied) -> bool {
        let is_traced = readied.shone.is_none();

        readied.reconstructs() && !(is_traced && self.reconstructed_by.upscales())
    }

    fn is_made_whole_by(&mut self, runs: Option<&Runs>) {
        if self.made_whole.is_by(runs) {
            return;
        }

        self.made_whole = runs.map_or(MadeWhole::ByLaurus, |runs| MadeWhole::By(runs.clone()));

        tracing::info!(by = %self.made_whole, "a picture is made whole of its frames");
    }

    fn loses_the_upscaler(&mut self, brand: Brand, lost: Lost) {
        tracing::error!(%brand, "an upscaler is lost and let go");

        self.upscaler = None;
        self.lost = Some(lost);
    }

    fn makes_upscaling_ready(&mut self, lasting: &mut Lasting, readied: &Readied) {
        let (shown, rendered) = (readied.shown, readied.size);

        if let Some(learning) = &lasting.upscaling
            && learning.upscaling.has_failed()
        {
            let brand = learning.upscaling.runs().brand();

            lasting.upscaling = None;

            if self.upscales_by(brand) {
                self.loses_the_upscaler(brand, Lost::ToAFailure);
            }
        }

        let Some(upscaler) = self
            .upscaler
            .as_ref()
            .filter(|_| self.is_upscaled_here(readied))
        else {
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
                let lost = match wrong {
                    laurus_vk::Error::UpscaledTooFar { .. } => Lost::ToTheSize,
                    _ => Lost::ToAFailure,
                };

                tracing::error!(%wrong, "an upscaler makes no view of this size");

                self.loses_the_upscaler(brand, lost);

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

        let mut pass = graph.compute(
            world
                .holes()
                .map_or(&self.reused, |holes| &holes.reused)
                .by(readied)
                .by(readied)
                .by(tally),
            size,
            &reusing.bytes(),
        );

        shows_the_world_and_its_decals(&mut pass, world, readied);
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

        Chosen {
            held: pass.writes_records(reused::bound::HELD, blank),
            fresh: pass.writes(reused::bound::FRESH, fresh),
        }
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
        let mut pass = graph.compute(
            match world.joint() {
                Some(joint) => joint.bounced.by(tally),
                None => self.bounced.by(readied).by(readied).by(tally),
            },
            readied.traced_over(),
            &[],
        );

        shows_the_world_and_its_decals(&mut pass, world, readied);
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
        tally.tells(&mut pass, bounced::bound::WANTED, room);

        Bounces {
            held: pass.writes_records(bounced::bound::ARRIVED, blank),
            fresh: pass.writes(bounced::bound::FRESH, fresh),
            sharp: pass.writes(bounced::bound::SHARP, sharp),
        }
    }

    fn seeped<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
        given: &Given,
        tally: &mut Tally,
    ) -> Picture {
        let blank = graph.picture(readied.size, Format::FourHalves);
        let room = tally.room(graph);
        let mut pass = graph.compute(
            world
                .joint()
                .map_or_else(|| self.seeped.by(readied), |joint| &joint.seeped)
                .by(tally),
            readied.traced_over(),
            &[],
        );

        shows_the_world_and_its_decals(&mut pass, world, readied);
        knows_the_surfaces(&mut pass, &given.surfaces);
        pass.traces(seeped::bound::TRACED, given.structure)
            .shares(seeped::bound::LIGHTS, &readied.lights)
            .shares(seeped::bound::BOUGHS, &readied.boughs)
            .shares(seeped::bound::LAMPS, &readied.lamps)
            .reads(seeped::bound::SEEN, given.seen)
            .reads(
                seeped::bound::METERED,
                given.metered.unwrap_or(given.charts.sky),
            );
        knows_the_heavens(&mut pass, &given.charts);
        tally.writes(&mut pass, seeped::bound::RAY_COUNTS, room);
        tally.tells(&mut pass, seeped::bound::WANTED, room);

        pass.writes(seeped::bound::SEEPED, blank)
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

        Bounces { held, ..bounces }
    }

    fn lit<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        lasting: &'a Lasting,
        (readied, given): (&Readied, &Given),
        found: Found,
        tally: &mut Tally,
    ) -> (Light, Picture, Picture) {
        let Found {
            chosen,
            bounces,
            seeped,
            fog,
        } = found;

        let size = readied.size;
        let [scattered, mirrored, sun] = [Guide::Scattered, Guide::Mirrored, Guide::Sun]
            .map(|guide| graph.picture(size, guide.format()));
        let [raw, leaning] = [(); 2].map(|()| graph.picture(size, Format::FourHalves));
        let lights_kept = graph.records(bytes_for(size, BYTES_OF_A_RESERVOIR));
        let bounces_kept = graph.records(bytes_for(size, BYTES_OF_A_BOUNCE));
        let room = tally.room(graph);
        let mut pass = graph.compute(
            world
                .holes()
                .map_or_else(
                    || self.lit.by(readied).by(readied),
                    |holes| holes.lit.by(readied),
                )
                .by(readied)
                .by(tally),
            size,
            &[],
        );

        shows_the_world_and_its_decals(&mut pass, world, readied);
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
            .reads(lit::bound::SEEPED_LIGHT, seeped.unwrap_or(given.charts.sky))
            .reads(lit::bound::THOSE_SEEN, given.seen)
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

        let [shares, passed, scattered_on_it, mirrored_by_it] =
            panes_or(given.charts.sky, given.glazed);

        pass.reads(lit::bound::PANE_SHARES, shares)
            .reads(lit::bound::PANE_PASSED, passed)
            .reads(lit::bound::PANE_SCATTERED, scattered_on_it)
            .reads(lit::bound::PANE_MIRRORED, mirrored_by_it);

        knows_the_heavens(&mut pass, &given.charts);
        tally.writes(&mut pass, lit::bound::RAY_COUNTS, room);

        let lights_kept = pass.writes_records(lit::bound::LIGHTS_KEPT, lights_kept);
        let bounces_kept = pass.writes_records(lit::bound::BOUNCES_KEPT, bounces_kept);

        let light = Light {
            scattered: pass.writes(lit::bound::SCATTERED_LIGHT, scattered),
            mirrored: pass.writes(lit::bound::MIRRORED_LIGHT, mirrored),
            sun: pass.writes(lit::bound::SUN_REACHED, sun),
        };

        let raw = pass.writes(lit::bound::RAW, raw);
        let leaning = pass.writes(lit::bound::LEANING, leaning);

        graph.keep_records(lights_kept, &lasting.reservoirs);
        graph.keep_records(bounces_kept, &lasting.bounces);

        (light, raw, leaning)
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
        let mut pass = graph.compute(
            world
                .joint()
                .map_or_else(|| self.fogged.by(readied), |joint| &joint.fogged)
                .by(tally),
            size,
            &[],
        );

        shows_the_world_and_its_decals(&mut pass, world, readied);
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
        tally.tells(&mut pass, fogged::bound::WANTED, room);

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
        (fog, glazed, restored): (Option<Fog>, Option<Glazed>, Picture),
    ) -> Picture {
        let blank = graph.picture(readied.size, Format::FourHalves);
        let mut pass = graph.compute(self.composed.by(readied), readied.size, &[]);

        knows_the_surfaces(&mut pass, &given.surfaces);
        pass.shares(composed::bound::FRAME, &readied.frame)
            .samples_with(composed::bound::REPEATED, Sampler::SmoothRepeated)
            .reads(composed::bound::SCATTERED_LIGHT, light.scattered)
            .reads(composed::bound::MIRRORED_LIGHT, light.mirrored)
            .reads(composed::bound::SUN_REACHED, light.sun)
            .reads(composed::bound::RESTORED, restored)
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

        let [shares, passed, scattered, mirrored] = panes_or(given.charts.sky, glazed);

        pass.reads(composed::bound::PANE_SHARES, shares)
            .reads(composed::bound::PANE_PASSED, passed)
            .reads(composed::bound::PANE_SCATTERED, scattered)
            .reads(composed::bound::PANE_MIRRORED, mirrored);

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
            .reads(resolved::bound::DIFFUSE, given.surfaces.diffuse)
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
        let starring = Starring {
            behind_puffs: given.puffed.is_some().into(),
        };
        let mut pass = graph.compute(&self.starred, readied.shown, &starring.bytes());

        pass.shares(starred::bound::FRAME, &readied.frame)
            .samples_with(starred::bound::REPEATED, Sampler::SmoothRepeated)
            .reads(starred::bound::AWAY, given.surfaces.away)
            .reads(
                starred::bound::CLOUDS_SEEN,
                given.clouded.unwrap_or(given.charts.sky),
            )
            .reads(
                starred::bound::PUFFED,
                given.puffed.unwrap_or(given.charts.sky),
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
        (given, over): (&Given, Over<'a>),
        tally: &mut Tally,
    ) -> Reconstructed {
        let size_before = readied.size_before;
        let before = graph
            .picture_left_in(&lasting.facing, size_before, Format::FourHalves)
            .zip(graph.picture_left_in(&lasting.away, size_before, Format::OneFloat))
            .filter(|_| readied.follows)
            .map(|(facing, away)| Before { facing, away });

        let chosen = self.reused(graph, world, lasting, (readied, given), tally, before);
        let seeped = readied
            .shows
            .seeps
            .then(|| self.seeped(graph, world, readied, given, tally));
        let bounces = self.bounced(graph, world, readied, given, tally);
        let bounces = self.merged(graph, lasting, readied, given, bounces, before);

        let met = readied
            .sees_fog()
            .then(|| self.fogged(graph, world, readied, given, tally));
        let fog = met.map(|met| {
            let drifted = self.drifted(graph, lasting, readied, given, met, before);

            self.softened(graph, readied, drifted)
        });

        let (light, raw, leaning) = self.lit(
            graph,
            world,
            lasting,
            (readied, given),
            Found {
                chosen,
                bounces,
                seeped,
                fog: met,
            },
            tally,
        );
        let history = History {
            before,
            size_before,
        };
        let glazed = given.glazed.map(|glazed| {
            self.glazier
                .wiped(graph, &lasting.wiped, readied, glazed, history)
        });
        let finishing = Finishing {
            reconstruction: self,
            lasting,
            readied,
            given,
            fog,
            glazed,
            fresh: Fresh {
                bounce: bounces.fresh,
                fog: met.map(|met| met.around),
            },
            over,
        };

        let Remade {
            resolved,
            light,
            moments,
        } = self.denoiser.reconstructed(
            graph,
            &lasting.filtered,
            (light, leaning),
            history,
            &finishing,
        );

        graph.keep_picture(given.surfaces.facing, &lasting.facing);
        graph.keep_picture(given.surfaces.away, &lasting.away);

        let fresh = over
            .particles
            .mingled(
                graph,
                readied,
                given,
                (raw, readied.format_of_the_light()),
                over.laid,
            )
            .light;

        Reconstructed {
            live: Live {
                light,
                moments,
                fresh,
            },
            resolved,
        }
    }

    pub fn resolved_whole<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        lasting: &'a Lasting,
        readied: &Readied,
        given: &Given,
        composed: Picture,
    ) -> Resolved {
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

        let picture = if readied.shows_stars {
            self.starred(graph, readied, given, resolved)
        } else {
            resolved
        };

        Resolved {
            picture,
            handed,
            away: given.surfaces.away,
            motion: given.surfaces.motion,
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
