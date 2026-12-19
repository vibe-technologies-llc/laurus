use std::collections::HashMap;

use laurus_platform::Size;
use laurus_vk::{
    Bottom, Compute, Draw, Format, Graph, Over, Pass, Picture, Raster, Reading, Run, Sampler,
    Shared, Structure, Traced, Upscaler, shader::Binding,
};

use crate::{
    crowd::SHARED_OUT_AT_ONCE,
    error::Result,
    eye::{Basis, Eye, Readied, Shot, Strewn, Written},
    glare::Glare,
    gpu::Gpu,
    lasting::{Given, Reconstruction},
    overlay::Outlines,
    reveal::{Revealer, Told},
    scene::Exposure,
    shaders::{
        self, Blanking, Cast, Casting, Drawing, Finding, Metering, Settling, Share, Strewing, bent,
        cut, found, gathered, metered, passed, settled, silhouette, sky, strewn, surface, traced,
        undrawn, visible,
    },
    world::World,
};

const PASSED: Size = Size {
    width: 256,
    height: 64,
};
const GATHERED: Size = Size {
    width: 65,
    height: 32,
};
const SKY: Size = Size {
    width: 512,
    height: 256,
};
pub(crate) const ONE_NUMBER: Size = Size {
    width: 1,
    height: 1,
};
const EVERY_RAY: u8 = 0xff;
const NOTHING_LISTED: [u8; 4] = [0; 4];

pub struct Painter {
    bent: Compute,
    undrawn: Compute,
    strewn: Compute,
    visible: Raster,
    cut: Raster,
    silhouette: Raster,
    surface: Compute,
    passed: Compute,
    gathered: Compute,
    sky: Compute,
    traced: Compute,
    settled: Compute,
    metered: Compute,
    found: Compute,
    reconstruction: Reconstruction,
    glare: Glare,
    revealer: Revealer,
}

#[derive(Clone, Copy)]
pub(crate) struct Painted {
    pub light: Picture,
    pub glare: Picture,
    pub metered: Picture,
    pub bare: Option<Picture>,
    seen: Picture,
    pub away: Picture,
}

#[derive(Clone, Copy)]
pub(crate) struct Settled {
    pub mean: Picture,
    pub squares: Picture,
}

#[derive(Clone, Copy)]
pub(crate) struct Surfaces {
    pub diffuse: Picture,
    pub specular: Picture,
    pub glow: Picture,
    pub facing: Picture,
    pub away: Picture,
    pub motion: Picture,
}

pub(crate) fn shows_the_world<'a>(pass: &mut Pass<'_, 'a>, world: &'a World, readied: &Readied) {
    pass.shares(surface::bound::FRAME, &readied.frame)
        .reads_heap(surface::bound::HEAP, &world.heap)
        .reads_placed(surface::bound::MATERIALS, &world.table)
        .samples_with(surface::bound::REPEATED, Sampler::SmoothRepeated);

    match readied.strewn_into() {
        Some((_, written)) => pass.reads_records(surface::bound::INSTANCES, written.instances),
        None => pass.shares(surface::bound::INSTANCES, &readied.instances),
    };
}

fn drawing_of(readied: &Readied) -> Drawing {
    Drawing {
        placings: readied
            .strewn
            .as_ref()
            .map_or(u32::MAX, |strewn| strewn.placings),
    }
}

fn draws_what_was_strewn(
    pass: &mut Pass<'_, '_>,
    listed: Binding,
    readied: &Readied,
    runs: impl Fn(&Strewn) -> &Vec<Run>,
) {
    match readied.strewn_into() {
        Some((strewn, written)) => pass
            .reads_records(listed, written.listed)
            .draws_as_written(written.drawn, runs(strewn).clone()),
        None => pass.is_given(listed, &NOTHING_LISTED),
    };
}

impl Painter {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();
        let seen = [Format::TwoUints];

        Ok(Self {
            bent: Compute::new(device, &bent::PROGRAM, &bent::COMPUTE_MAIN)?,
            undrawn: Compute::new(device, &undrawn::PROGRAM, &undrawn::COMPUTE_MAIN)?,
            strewn: Compute::new(device, &strewn::PROGRAM, &strewn::COMPUTE_MAIN)?,
            visible: Raster::new(
                device,
                &visible::PROGRAM,
                [&visible::VERTEX_MAIN, &visible::FRAGMENT_MAIN],
                &seen,
                Some(Format::Depth),
            )?,
            cut: Raster::new(
                device,
                &cut::PROGRAM,
                [&cut::VERTEX_MAIN, &cut::FRAGMENT_MAIN],
                &seen,
                Some(Format::Depth),
            )?,
            silhouette: Raster::new(
                device,
                &silhouette::PROGRAM,
                [&silhouette::VERTEX_MAIN, &silhouette::FRAGMENT_MAIN],
                &seen,
                Some(Format::Depth),
            )?,
            surface: Compute::new(device, &surface::PROGRAM, &surface::COMPUTE_MAIN)?,
            passed: Compute::new(device, &passed::PROGRAM, &passed::COMPUTE_MAIN)?,
            gathered: Compute::new(device, &gathered::PROGRAM, &gathered::COMPUTE_MAIN)?,
            sky: Compute::new(device, &sky::PROGRAM, &sky::COMPUTE_MAIN)?,
            traced: Compute::new(device, &traced::PROGRAM, &traced::COMPUTE_MAIN)?,
            settled: Compute::new(device, &settled::PROGRAM, &settled::COMPUTE_MAIN)?,
            metered: Compute::new(device, &metered::PROGRAM, &metered::COMPUTE_MAIN)?,
            found: Compute::new(device, &found::PROGRAM, &found::COMPUTE_MAIN)?,
            reconstruction: Reconstruction::new(gpu)?,
            glare: Glare::new(gpu)?,
            revealer: Revealer::new(gpu)?,
        })
    }

    pub(crate) fn upscale_with(&mut self, upscaler: Option<Upscaler>) {
        self.reconstruction.upscale_with(upscaler);
    }

    pub(crate) fn upscaled_by(&self) -> Option<&str> {
        self.reconstruction.upscaled_by()
    }

    pub(crate) fn readied(
        &mut self,
        world: &World,
        eye: &mut Eye,
        shot: &Shot<'_>,
    ) -> Result<Readied> {
        let readied = eye.readied(world, shot)?;

        self.reconstruction.makes_ready(&mut eye.lasting, &readied);

        Ok(readied)
    }

    fn sky<'a>(&'a self, graph: &mut Graph<'a>, readied: &Readied) -> Picture {
        let blank = [(); 2].map(|()| graph.picture(PASSED, Format::FourHalves));
        let mut pass = graph.compute(&self.passed, PASSED, &[]);

        pass.shares(passed::bound::DOME, &readied.dome);

        let passed = [
            pass.writes(passed::bound::PASSED_LOW, blank[0]),
            pass.writes(passed::bound::PASSED_HIGH, blank[1]),
        ];

        let blank = [(); 2].map(|()| graph.picture(GATHERED, Format::FourFloats));
        let mut pass = graph.compute(&self.gathered, GATHERED, &[]);

        pass.shares(gathered::bound::DOME, &readied.dome)
            .reads(gathered::bound::PASSED_LOW, passed[0])
            .reads(gathered::bound::PASSED_HIGH, passed[1])
            .samples_with(gathered::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge);

        let gathered = [
            pass.writes(gathered::bound::GATHERED_LOW, blank[0]),
            pass.writes(gathered::bound::GATHERED_HIGH, blank[1]),
        ];

        let blank = graph.picture(SKY, Format::FourHalves);
        let mut pass = graph.compute(&self.sky, SKY, &[]);

        pass.shares(sky::bound::DOME, &readied.dome)
            .reads(sky::bound::PASSED_LOW, passed[0])
            .reads(sky::bound::PASSED_HIGH, passed[1])
            .reads(sky::bound::GATHERED_LOW, gathered[0])
            .reads(sky::bound::GATHERED_HIGH, gathered[1])
            .samples_with(sky::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge);

        pass.writes(sky::bound::SKY, blank)
    }

    fn bent<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        eye: &'a Eye,
        readied: &Readied,
    ) {
        if readied.posing.is_empty() {
            return;
        }

        graph
            .bend(
                &self.bent,
                (bent::bound::HEAP, &world.heap),
                eye.bodies.bends(&readied.posing),
            )
            .is_given(bent::bound::JOINTS, &readied.posing.joints);
    }

    fn seen<'a>(&'a self, graph: &mut Graph<'a>, world: &'a World, readied: &Readied) -> Picture {
        let blank = graph.picture(readied.size, Format::TwoUints);
        let far = graph.picture(readied.size, Format::Depth);
        let drawing = drawing_of(readied);
        let mut pass = graph.raster(
            &self.visible,
            &world.heap,
            readied.solid.clone(),
            &drawing.bytes(),
        );

        shows_the_world(&mut pass, world, readied);
        draws_what_was_strewn(&mut pass, visible::bound::LISTED, readied, |strewn| {
            &strewn.solid
        });

        let seen = pass.draws_onto(blank, Over::Nothing);
        let depth = pass.tests_depth_in(far, Over::Nothing);

        let is_any_strewn_cut = readied
            .strewn
            .as_ref()
            .is_some_and(|strewn| !strewn.cut.is_empty());

        if readied.cut.is_empty() && !is_any_strewn_cut {
            return seen;
        }

        let mut pass = graph.raster(
            &self.cut,
            &world.heap,
            readied.cut.clone(),
            &drawing.bytes(),
        );

        shows_the_world(&mut pass, world, readied);
        draws_what_was_strewn(&mut pass, cut::bound::LISTED, readied, |strewn| &strewn.cut);
        pass.tests_depth_in(depth, Over::WhatIsThere);

        pass.draws_onto(seen, Over::WhatIsThere)
    }

    fn surfaces<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
        seen: Picture,
    ) -> Surfaces {
        let size = readied.size;
        let [diffuse, specular, glow, facing] =
            [(); 4].map(|()| graph.picture(size, Format::FourHalves));
        let away = graph.picture(size, Format::OneFloat);
        let motion = graph.picture(size, Format::FourHalves);
        let mut pass = graph.compute(&self.surface, size, &[]);

        shows_the_world(&mut pass, world, readied);
        pass.reads(surface::bound::SEEN, seen);

        Surfaces {
            diffuse: pass.writes(surface::bound::DIFFUSE, diffuse),
            specular: pass.writes(surface::bound::SPECULAR, specular),
            glow: pass.writes(surface::bound::GLOW, glow),
            facing: pass.writes(surface::bound::FACING, facing),
            away: pass.writes(surface::bound::AWAY, away),
            motion: pass.writes(surface::bound::MOTION, motion),
        }
    }

    fn traced_of<'a>(world: &'a World, eye: &'a Eye, readied: &Readied) -> Result<Vec<Traced<'a>>> {
        (0..)
            .zip(&readied.stood)
            .map(|(number, stood)| {
                let bent = stood.body.as_ref().and_then(|key| eye.bodies.bending(key));

                Ok(Traced {
                    of: match bent {
                        Some(bending) => bending.bottom(),
                        None => &world.mesh(stood.mesh)?.bottom,
                    },
                    rows: stood.rows,
                    number,
                    mask: EVERY_RAY,
                })
            })
            .collect()
    }

    fn strewn<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        strewn: &Strewn,
        basis: &Basis,
        (instances, standing): (&Shared, Vec<Traced<'a>>),
    ) -> Result<Structure> {
        let device = world.device();

        let mut bottoms: Vec<&Bottom> = standing.iter().map(|one| one.of).collect();
        let mut stood = standing
            .iter()
            .map(|one| one.written(device))
            .collect::<laurus_vk::Result<Vec<_>>>()?
            .concat();

        if stood.is_empty() {
            stood.extend(shaders::Standing::ZEROED.bytes());
        }

        for mesh in &strewn.meshes {
            bottoms.push(&world.mesh(*mesh)?.bottom);
        }

        let Basis {
            forward,
            right,
            down,
            tangents,
        } = basis;

        let strewing = Strewing {
            forward: forward.to_array(),
            placings: strewn.placings,
            rightward: right.to_array(),
            wide: tangents.x,
            downward: down.to_array(),
            tall: tangents.y,
            blows: strewn.blows,
        };
        let groups = (strewn.shares.len() / size_of::<Share>()) as u32;
        let over = Size {
            width: groups * SHARED_OUT_AT_ONCE,
            height: 1,
        };
        let room = |graph: &mut Graph<'a>, count: u32, bytes: usize| {
            graph.records(u64::from(count.next_power_of_two()) * bytes as u64)
        };
        let blank = (
            room(graph, strewn.slots, size_of::<shaders::Instance>()),
            room(graph, strewn.slots, size_of::<shaders::Standing>()),
            room(graph, strewn.draws, size_of::<shaders::Drawn>()),
            room(graph, strewn.listed, size_of::<u32>()),
        );
        let blanking = Blanking {
            count: strewn.draws,
        };
        let over_the_draws = Size {
            width: strewn.draws,
            height: 1,
        };

        let mut pass = graph.compute(&self.undrawn, over_the_draws, &blanking.bytes());

        pass.is_given(undrawn::bound::ASKED, &strewn.undrawn);

        let undrawn = pass.writes_records(undrawn::bound::DRAWN, blank.2);

        let mut pass = graph.compute(&self.strewn, over, &strewing.bytes());

        pass.reads_heap(strewn::bound::HEAP, &world.heap)
            .shares(strewn::bound::PLACED_INSTANCES, instances)
            .is_given(strewn::bound::PLACED_STANDING, &stood)
            .is_given(strewn::bound::CROWDS, &strewn.crowds)
            .is_given(strewn::bound::DETAILS, &strewn.details)
            .is_given(strewn::bound::SHARES, &strewn.shares);

        let instances = pass.writes_records(strewn::bound::ALL_INSTANCES, blank.0);
        let standing = pass.writes_records(strewn::bound::ALL_STANDING, blank.1);

        let drawn = pass.writes_upon_records(strewn::bound::DRAWN, undrawn);
        let listed = pass.writes_records(strewn::bound::LISTED, blank.3);

        strewn
            .written
            .set(Written {
                instances,
                drawn,
                listed,
            })
            .ok();

        Ok(graph.structure_of_records(standing, strewn.slots, bottoms))
    }

    fn traced<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
        given: &Given,
    ) -> Picture {
        let blank = graph.picture(readied.size, Format::FourFloats);
        let mut pass = graph.compute(&self.traced, readied.size, &[]);

        shows_the_world(&mut pass, world, readied);
        pass.traces(traced::bound::TRACED, given.structure)
            .shares(traced::bound::LIGHTS, &readied.lights)
            .shares(traced::bound::BOUGHS, &readied.boughs)
            .shares(traced::bound::LAMPS, &readied.lamps)
            .reads(traced::bound::SKY, given.sky)
            .reads(traced::bound::SEEN, given.seen)
            .reads(traced::bound::DIFFUSE, given.surfaces.diffuse)
            .reads(traced::bound::SPECULAR, given.surfaces.specular)
            .reads(traced::bound::GLOW, given.surfaces.glow)
            .reads(traced::bound::FACING, given.surfaces.facing)
            .reads(traced::bound::AWAY, given.surfaces.away)
            .reads(traced::bound::METERED, given.metered.unwrap_or(given.sky));

        pass.writes(traced::bound::LIGHT, blank)
    }

    fn settled<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        eye: &'a Eye,
        readied: &Readied,
        light: Picture,
    ) -> Settled {
        let shown = readied.shown;
        let had = graph
            .picture_left_in(&eye.mean, shown, Format::FourFloats)
            .zip(graph.picture_left_in(&eye.squares, shown, Format::OneFloat))
            .filter(|_| readied.settled > 0);

        let settling = Settling {
            traced: [readied.size.width, readied.size.height],
            shown: [shown.width, shown.height],
            jitter: readied.jitter,
            before: had.map_or(0, |_| readied.settled),
        };
        let (mean, squares) = had.unwrap_or((light, light));
        let blank = (
            graph.picture(shown, Format::FourFloats),
            graph.picture(shown, Format::OneFloat),
        );
        let mut pass = graph.compute(&self.settled, shown, &settling.bytes());

        pass.reads(settled::bound::LIGHT, light)
            .reads(settled::bound::HAD, mean)
            .reads(settled::bound::SQUARES_BEFORE, squares);

        let settled = Settled {
            mean: pass.writes(settled::bound::MEAN, blank.0),
            squares: pass.writes(settled::bound::SQUARES, blank.1),
        };

        graph.keep_picture(settled.mean, &eye.mean);
        graph.keep_picture(settled.squares, &eye.squares);

        settled
    }

    pub(crate) fn painted<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        eye: &'a Eye,
        readied: &Readied,
    ) -> Result<Painted> {
        self.bent(graph, world, eye, readied);

        let standing = Self::traced_of(world, eye, readied)?;
        let structure = match &readied.strewn {
            None => graph.structure(standing),
            Some(strewn) => self.strewn(
                graph,
                world,
                strewn,
                &readied.basis,
                (&readied.instances, standing),
            )?,
        };
        let sky = self.sky(graph, readied);
        let seen = self.seen(graph, world, readied);

        let given = Given {
            surfaces: self.surfaces(graph, world, readied, seen),
            structure,
            sky,
            metered: graph.picture_left_in(&eye.metered, ONE_NUMBER, Format::FourFloats),
            seen,
        };

        let (light, reference, live) = if readied.reconstructs() {
            let found = self
                .reconstruction
                .of(graph, world, &eye.lasting, readied, &given);
            let settled = self.settled(graph, eye, readied, found.live.fresh);

            let eased = self.reconstruction.eased(
                graph,
                readied.shown,
                readied.settled,
                found.resolved,
                settled,
            );

            (eased, settled.mean, Some(found.live))
        } else {
            let light = self.traced(graph, world, readied, &given);

            let mean = self.settled(graph, eye, readied, light).mean;

            (mean, mean, None)
        };

        let told = Told {
            seen,
            surfaces: given.surfaces,
            reference,
            live,
        };
        let bare = readied
            .reveals
            .and_then(|reveal| self.revealer.revealed(graph, readied, reveal, &told));

        Ok(Painted {
            light,
            glare: self.glare.around(graph, readied.shown, light),
            metered: self.metered(graph, eye, readied, light),
            bare,
            seen,
            away: given.surfaces.away,
        })
    }

    pub(crate) fn silhouettes<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
        outlines: &Outlines<'_>,
    ) -> Option<Picture> {
        let outlined: HashMap<u32, u32> = outlines
            .of
            .iter()
            .filter(|one| (one.outline as usize) < outlines.colours.len())
            .map(|one| (one.placing, one.outline))
            .collect();

        let cast: Vec<(Draw, Cast)> = readied
            .solid
            .iter()
            .chain(&readied.cut)
            .filter_map(|draw| {
                let outline = *outlined.get(&draw.number)?;
                let instance = draw.number;

                Some((*draw, Cast { instance, outline }))
            })
            .collect();

        if cast.is_empty() {
            return None;
        }

        let casts: Vec<u8> = cast.iter().flat_map(|(_, cast)| cast.bytes()).collect();
        let draws = (0..)
            .zip(&cast)
            .map(|(number, (draw, _))| Draw { number, ..*draw })
            .collect();
        let casting = Casting {
            clip_from_world: readied.clip_from_world_held_still,
        };
        let blank = graph.picture(readied.shown, Format::TwoUints);
        let far = graph.picture(readied.shown, Format::Depth);

        let mut pass = graph.raster(&self.silhouette, &world.heap, draws, &casting.bytes());

        shows_the_world(&mut pass, world, readied);
        pass.is_given(silhouette::bound::CASTS, &casts);

        let silhouettes = pass.draws_onto(blank, Over::Nothing);

        pass.tests_depth_in(far, Over::Nothing);

        Some(silhouettes)
    }

    pub(crate) fn found<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        painted: &Painted,
        at: [u32; 2],
        shown: Size,
    ) -> Reading {
        let finding = Finding {
            shown_at: at,
            shown: [shown.width, shown.height],
        };
        let blank = graph.picture(ONE_NUMBER, Format::FourFloats);
        let mut pass = graph.compute(&self.found, ONE_NUMBER, &finding.bytes());

        pass.reads(found::bound::SEEN, painted.seen)
            .reads(found::bound::AWAY, painted.away);

        let found = pass.writes(found::bound::FOUND, blank);

        graph.read(found)
    }

    fn metered<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        eye: &'a Eye,
        readied: &Readied,
        light: Picture,
    ) -> Picture {
        let had = graph.picture_left_in(&eye.metered, ONE_NUMBER, Format::FourFloats);
        let (held, brighter) = match readied.view().exposure {
            Exposure::Held { .. } => (1, 0.0),
            Exposure::Metered { brighter } => (0, brighter),
        };

        let metering = Metering {
            size: [readied.shown.width, readied.shown.height],
            exposure: readied.view().exposure.while_tracing(),
            brighter,
            share: had.map_or(1.0, |_| readied.share_of_new_light),
            held,
        };
        let blank = graph.picture(ONE_NUMBER, Format::FourFloats);
        let mut pass = graph.compute(&self.metered, ONE_NUMBER, &metering.bytes());

        pass.reads(metered::bound::LIGHT, light)
            .reads(metered::bound::HAD, had.unwrap_or(light));

        let metered = pass.writes(metered::bound::METERED, blank);

        graph.keep_picture(metered, &eye.metered);

        metered
    }
}
