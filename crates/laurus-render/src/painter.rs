use std::collections::BTreeMap;

use laurus_core::span;
use laurus_platform::Size;
use laurus_vk::{
    Brand, Compute, Draw, Format, Generator, Graph, Model, Over, Pass, Picture, Raster, Reading,
    Records, Sampler, Shared, Structure, Upscaler,
};

use crate::{
    aspect::Aspect,
    berths::{Berthed, Sender, within},
    clouds::Forecast,
    culling::{Culler, SLOTS_OF_A_GROUP, Seen, over_groups, room_for},
    error::Result,
    eye::{Eye, Readied, Shot, Strewn, Written},
    focusing::Focusing,
    glare::Glare,
    gpu::Gpu,
    heavens::{Charting, knows_the_heavens},
    lasting::{self, Given, Handed, Lost, MadeWhole, Reconstruction, Resolved},
    lens::Shutter,
    overlay::Outlines,
    particles::{Bath, Mingled, Particles},
    placings::Placings,
    rays::{Counter, Either, Tally},
    reconstructor::{Guide, ReconstructedBy},
    reveal::{Revealer, Told},
    rings::{NO_RINGS, Ringer, Ringing, States},
    scene::Exposure,
    shaders::{
        self, Cast, Casting, Finding, Metering, Placing, Settling, Share, Stand, Strewing, bent,
        found, grounded, metered, placed, settled, silhouette, strewn, surface, traced,
    },
    shone::Shiner,
    smearing::Smearing,
    uncommonly::{Entries, Wandered},
    wanted::{Heeder, Telling},
    weather::Roofer,
    world::World,
};

pub(crate) const ONE_NUMBER: Size = Size {
    width: 1,
    height: 1,
};

pub struct Painter {
    bent: Compute,
    ringer: Ringer,
    sender: Sender,
    placed: Compute,
    strewn: Compute,
    culler: Culler,
    silhouette: Raster,
    surface: Compute,
    surface_with_decals: Compute,
    surface_in_weather: Compute,
    grounded: Compute,
    charting: Charting,
    forecast: Forecast,
    traced: Wandered<Either>,
    settled: Compute,
    metered: Compute,
    found: Compute,
    reconstruction: Reconstruction,
    shiner: Shiner,
    particles: Particles,
    roofer: Roofer,
    glare: Glare,
    focusing: Focusing,
    smearing: Smearing,
    revealer: Revealer,
    counter: Counter,
    heeder: Heeder,
    counts_rays: bool,
}

const NO_RIPPLE: [u8; 16] = [0; 16];
const NOTHING_OVERHEAD: [u8; 4] = [0; 4];
const NO_RINGS_THERE: shaders::Ringed = shaders::Ringed {
    before: NO_RINGS,
    ..shaders::Ringed::ZEROED
};

#[derive(Clone, Copy)]
struct Stands {
    instances: Records,
    standing: Records,
    boxes: Records,
}

#[derive(Clone, Copy)]
pub(crate) struct Painted {
    pub light: Picture,
    pub glare: Picture,
    pub metered: Picture,
    pub bare: Option<Picture>,
    pub seen: Seen,
    pub away: Picture,
    pub facing: Picture,
    pub motion: Picture,
    pub glass: Option<Picture>,
    pub handed: Option<Handed>,
    pub structure: Structure,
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
    pub sheens: Picture,
    pub seepings: Picture,
    pub polishes: Picture,
}

pub(crate) fn shows_the_world<'a>(pass: &mut Pass<'_, 'a>, world: &'a World, readied: &Readied) {
    shows_the_world_from(pass, world, readied, &readied.frame);
}

pub(crate) fn shows_the_world_and_its_decals<'a>(
    pass: &mut Pass<'_, 'a>,
    world: &'a World,
    readied: &Readied,
) {
    shows_the_world(pass, world, readied);
    pass.shares(surface::bound::DECALS, &readied.decals.table)
        .shares(surface::bound::TWIGS, &readied.decals.tree);
    stands_in_the_weather(pass, readied);
}

pub(crate) fn stands_in_the_weather(pass: &mut Pass<'_, '_>, readied: &Readied) {
    match readied.roofed.get() {
        Some(roofed) => pass
            .reads_records(surface::bound::ROOFS, roofed.heights)
            .reads_records(surface::bound::OPENED, roofed.opened),
        None => pass
            .is_given(surface::bound::ROOFS, &NOTHING_OVERHEAD)
            .is_given(surface::bound::OPENED, &shaders::Opened::ZEROED.bytes()),
    };

    match &readied.tracked {
        Some(tracked) => pass
            .shares(surface::bound::CELLS_OF_TRACKS, &tracked.cells)
            .shares(surface::bound::TRACKS, &tracked.tracks),
        None => pass
            .is_given(
                surface::bound::CELLS_OF_TRACKS,
                &shaders::Tracks::ZEROED.bytes(),
            )
            .is_given(surface::bound::TRACKS, &shaders::Track::ZEROED.bytes()),
    };
}

pub(crate) fn shows_the_world_from<'a>(
    pass: &mut Pass<'_, 'a>,
    world: &'a World,
    readied: &Readied,
    frame: &Shared,
) {
    pass.shares(surface::bound::FRAME, frame)
        .reads_heap(surface::bound::HEAP, &world.heap)
        .reads_ledger(surface::bound::MATERIALS, &world.table)
        .samples_with(surface::bound::REPEATED, Sampler::SmoothRepeated);

    if let Some(written) = readied.written.get() {
        pass.reads_records(surface::bound::INSTANCES, written.instances);
    }
}

impl Painter {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();
        let for_what_stands_still = device.compiling_once_used();
        let seen = [Format::TwoUints];

        Ok(Self {
            bent: Compute::new(device, &bent::PROGRAM, &bent::COMPUTE_MAIN)?,
            ringer: Ringer::new(gpu)?,
            sender: Sender::new(gpu)?,
            placed: Compute::new(device, &placed::PROGRAM, &placed::COMPUTE_MAIN)?,
            strewn: Compute::new(device, &strewn::PROGRAM, &strewn::COMPUTE_MAIN)?,
            culler: Culler::new(gpu)?,
            silhouette: Raster::new(
                device,
                &silhouette::PROGRAM,
                [&silhouette::VERTEX_MAIN, &silhouette::FRAGMENT_MAIN],
                &seen,
                Some(Format::Depth),
            )?,
            surface: Compute::new(device, &surface::PROGRAM, &surface::COMPUTE_MAIN)?,
            surface_with_decals: Compute::new(device, &surface::PROGRAM, &surface::DECALLED_MAIN)?,
            surface_in_weather: Compute::new(device, &surface::PROGRAM, &surface::WEATHERED_MAIN)?,
            grounded: Compute::new(device, &grounded::PROGRAM, &grounded::COMPUTE_MAIN)?,
            charting: Charting::new(gpu)?,
            forecast: Forecast::new(gpu)?,
            traced: Wandered::made(
                &Entries {
                    where_light_seeps: &traced::SEEPING_MAIN,
                    where_none_does: &traced::COMPUTE_MAIN,
                },
                |entry, switches| {
                    Either::switched(&for_what_stands_still, &traced::PROGRAM, entry, switches)
                },
            )?,
            settled: Compute::new(device, &settled::PROGRAM, &settled::COMPUTE_MAIN)?,
            metered: Compute::new(device, &metered::PROGRAM, &metered::COMPUTE_MAIN)?,
            found: Compute::new(device, &found::PROGRAM, &found::COMPUTE_MAIN)?,
            reconstruction: Reconstruction::new(gpu)?,
            shiner: Shiner::new(gpu)?,
            particles: Particles::new(gpu)?,
            roofer: Roofer::new(gpu)?,
            glare: Glare::new(gpu)?,
            focusing: Focusing::new(gpu)?,
            smearing: Smearing::new(gpu)?,
            revealer: Revealer::new(gpu)?,
            counter: Counter::new(gpu)?,
            heeder: Heeder::new(gpu)?,
            counts_rays: false,
        })
    }

    pub(crate) const fn counts_rays(&mut self, is_asked: bool) {
        self.counts_rays = is_asked;
    }

    pub(crate) const fn reconstructed_by(&self) -> ReconstructedBy {
        self.reconstruction.reconstructed_by()
    }

    pub(crate) fn upscale_with(&mut self, upscaler: Option<Upscaler>) {
        self.reconstruction.upscale_with(upscaler);
    }

    pub(crate) fn ask_for_the_model(&mut self, model: Option<Model>) {
        self.reconstruction.ask_for_the_model(model);
    }

    pub(crate) fn upscaled_by(&self) -> Option<Brand> {
        self.reconstruction.upscaled_by()
    }

    pub(crate) const fn upscaler_lost(&self) -> Option<Lost> {
        self.reconstruction.upscaler_lost()
    }

    pub(crate) const fn made_whole(&self) -> &MadeWhole {
        self.reconstruction.made_whole()
    }

    pub(crate) fn generate_with(&mut self, generator: Option<Generator>) {
        self.reconstruction.generate_with(generator);
    }

    pub(crate) fn generated_by(&self) -> Option<&str> {
        self.reconstruction.generated_by()
    }

    pub(crate) fn readied(
        &mut self,
        world: &World,
        eye: &mut Eye,
        shot: &Shot<'_>,
    ) -> Result<Readied> {
        let _stages = span("stage the world for the card");
        let mut readied = self.readied_beside(world, eye, shot)?;

        readied.counts_rays |= self.counts_rays && readied.shone.is_none();

        self.reconstruction.makes_ready(&mut eye.lasting, &readied);

        Ok(readied)
    }

    pub(crate) fn readied_beside(
        &self,
        world: &World,
        eye: &mut Eye,
        shot: &Shot<'_>,
    ) -> Result<Readied> {
        let mut readied = eye.readied(world, shot)?;

        readied.counts_rays = readied
            .reveals
            .is_some_and(|reveal| reveal.aspect == Aspect::Rays)
            && readied.shone.is_none();

        Ok(readied)
    }

    fn bent<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        eye: &'a Eye,
        readied: &Readied,
    ) {
        let ringing = readied.ringing.as_ref();
        let states = ringing.and_then(|ringing| self.ringer.ripples(graph, &eye.rings, ringing));
        let mut bends = eye.bodies.bends(&readied.posing);

        if let (Some(ringing), Some(_)) = (ringing, states) {
            bends.extend(eye.rings.bend(ringing));
        }

        if bends.is_empty() {
            return;
        }

        let swelling = &readied.posing.swelling;

        let ringed = states
            .and(ringing)
            .map_or_else(|| NO_RINGS_THERE.bytes().to_vec(), Ringing::told);
        let mut pass = graph.bend(&self.bent, (bent::bound::HEAP, &world.heap), bends);

        match states {
            Some(States { before, now }) => pass
                .reads_records(bent::bound::RINGS_BEFORE, before)
                .reads_records(bent::bound::RINGS_NOW, now),
            None => pass
                .is_given(bent::bound::RINGS_BEFORE, &NO_RIPPLE)
                .is_given(bent::bound::RINGS_NOW, &NO_RIPPLE),
        };

        pass.is_given(bent::bound::RINGED, &ringed)
            .is_given(bent::bound::JOINTS, &readied.posing.joints_or_nothing())
            .is_given(bent::bound::WEIGHED, &readied.posing.weighed_or_nothing())
            .is_given(bent::bound::RIGIDS, &readied.posing.rigids_or_nothing())
            .is_given(bent::bound::SWELLS, &swelling.swells_or_nothing())
            .is_given(bent::bound::LINES, &swelling.lines_or_nothing())
            .is_given(bent::bound::TRAINS, &swelling.trains_or_nothing());
    }

    fn surfaces<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
        seen: Picture,
        telling: &mut Telling,
    ) -> Surfaces {
        let size = readied.size;
        let picture_of = |graph: &mut Graph<'a>, guide: Guide| graph.picture(size, guide.format());
        let diffuse = picture_of(graph, Guide::Diffuse);
        let specular = picture_of(graph, Guide::Specular);
        let glow = graph.picture(size, Format::FourHalves);
        let facing = picture_of(graph, Guide::Facing);
        let away = picture_of(graph, Guide::Away);
        let motion = picture_of(graph, Guide::Motion);
        let where_shown = |is_shown| if is_shown { size } else { ONE_NUMBER };
        let sheens = graph.picture(where_shown(readied.shows.sheens), Format::OneUint);
        let seepings = graph.picture(where_shown(readied.shows.seeps), Format::TwoUints);
        let polishes = graph.picture(where_shown(readied.shows.polished), Format::TwoUints);
        let room = telling.room(graph);
        let (plain, with_decals, in_weather) = world.joint().map_or(
            (
                &self.surface,
                &self.surface_with_decals,
                &self.surface_in_weather,
            ),
            |joint| {
                (
                    &joint.surface,
                    &joint.surface_with_decals,
                    &joint.surface_in_weather,
                )
            },
        );

        let resolving = if readied.lookout.is_some() {
            in_weather
        } else if readied.decals.twigs > 0 {
            with_decals
        } else {
            plain
        };

        let mut pass = graph.compute(resolving, size, &[]);

        shows_the_world_and_its_decals(&mut pass, world, readied);
        pass.reads(surface::bound::SEEN, seen);
        telling.writes(&mut pass, surface::bound::WANTED, room);

        Surfaces {
            diffuse: pass.writes(surface::bound::DIFFUSE, diffuse),
            specular: pass.writes(surface::bound::SPECULAR, specular),
            glow: pass.writes(surface::bound::GLOW, glow),
            facing: pass.writes(surface::bound::FACING, facing),
            away: pass.writes(surface::bound::AWAY, away),
            motion: pass.writes(surface::bound::MOTION, motion),
            sheens: pass.writes(surface::bound::SHEENS, sheens),
            seepings: pass.writes(surface::bound::SEEPINGS, seepings),
            polishes: pass.writes(surface::bound::POLISHES, polishes),
        }
    }

    fn grounded<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
        (seen, structure): (Picture, Structure),
        surfaces: Surfaces,
    ) -> Surfaces {
        let mut pass = graph.compute(&self.grounded, readied.size, &[]);

        pass.traces(grounded::bound::TRACED, structure)
            .shares(grounded::bound::FRAME, &readied.frame)
            .reads_heap(grounded::bound::HEAP, &world.heap)
            .reads(grounded::bound::SEEN, seen)
            .reads(grounded::bound::DIFFUSE, surfaces.diffuse)
            .reads(grounded::bound::FACING, surfaces.facing)
            .reads(grounded::bound::AWAY, surfaces.away);

        if let Some(written) = readied.written.get() {
            pass.reads_records(grounded::bound::INSTANCES, written.instances);
        }

        Surfaces {
            glow: pass.writes_upon(grounded::bound::GLOW, surfaces.glow),
            ..surfaces
        }
    }

    fn placed<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        eye: &'a Eye,
        readied: &Readied,
    ) -> Stands {
        let slots = readied.judging.slots;
        let groups = readied.judging.slots_of_the_placings / SLOTS_OF_A_GROUP;
        let [(cell, aside), (cell_before, aside_before)] = readied.from.map(within);
        let berthed = self.sender.berthed(graph, &eye.berths, &readied.sent);

        let placing = Placing {
            cell,
            within: aside,
            cell_before,
            within_before: aside_before,
            slots: berthed.map_or(0, |_| readied.sent.slots()),
            slots_before: readied.sent.slots_before(),
            index: readied.index(),
            cuts_through: readied.judging.cuts_through().into(),
        };
        let blank = (
            room_for(graph, slots, size_of::<shaders::Instance>() as u64),
            room_for(graph, slots, size_of::<shaders::Standing>() as u64),
            room_for(graph, slots, size_of::<shaders::Boxed>() as u64),
        );
        let mut pass = graph.compute(&self.placed, over_groups(groups), &placing.bytes());

        pass.reads_ledger(placed::bound::MATERIALS, &world.table)
            .reads_heap(placed::bound::HEAP, &world.heap);

        match berthed {
            Some(Berthed { berths, .. }) => pass.reads_records(placed::bound::BERTHS, berths),
            None => pass.is_given(placed::bound::BERTHS, &shaders::Berth::ZEROED.bytes()),
        };

        match berthed.and_then(|berthed| berthed.stood_before) {
            Some(stood) => pass.reads_records(placed::bound::STOOD_BEFORE, stood),
            None => pass.is_given(placed::bound::STOOD_BEFORE, &Stand::ZEROED.bytes()),
        };

        let stands = Stands {
            instances: pass.writes_records(placed::bound::ALL_INSTANCES, blank.0),
            standing: pass.writes_records(placed::bound::ALL_STANDING, blank.1),
            boxes: pass.writes_records(placed::bound::ALL_BOXES, blank.2),
        };

        match &readied.strewn {
            Some(strewn) => self.strewn(graph, world, strewn, stands),
            None => stands,
        }
    }

    fn strewn<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        strewn: &Strewn,
        upon: Stands,
    ) -> Stands {
        let strewing = Strewing {
            blows: strewn.blows,
        };
        let groups = (strewn.shares.len() / size_of::<Share>()) as u32;

        let mut pass = graph.compute(&self.strewn, over_groups(groups), &strewing.bytes());

        pass.reads_ledger(strewn::bound::MATERIALS, &world.table)
            .reads_heap(strewn::bound::HEAP, &world.heap)
            .is_given(strewn::bound::CROWDS, &strewn.crowds)
            .is_given(strewn::bound::DETAILS, &strewn.details)
            .is_given(strewn::bound::SHARES, &strewn.shares)
            .is_given(strewn::bound::TRODS, &strewn.trod);

        Stands {
            instances: pass.writes_upon_records(strewn::bound::ALL_INSTANCES, upon.instances),
            standing: pass.writes_upon_records(strewn::bound::ALL_STANDING, upon.standing),
            boxes: pass.writes_upon_records(strewn::bound::ALL_BOXES, upon.boxes),
        }
    }

    fn traced<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        readied: &Readied,
        given: &Given,
        tally: &mut Tally,
    ) -> Picture {
        let blank = graph.picture(readied.size, Format::FourFloats);
        let room = tally.room(graph);
        let mut pass = graph.compute(
            world
                .joint()
                .map_or_else(|| self.traced.by(readied), |joint| &joint.traced)
                .by(tally),
            readied.size,
            &[],
        );

        shows_the_world_and_its_decals(&mut pass, world, readied);
        pass.traces(traced::bound::TRACED, given.structure)
            .shares(traced::bound::LIGHTS, &readied.lights)
            .shares(traced::bound::BOUGHS, &readied.boughs)
            .shares(traced::bound::LAMPS, &readied.lamps)
            .reads(traced::bound::SEEN, given.seen)
            .reads(traced::bound::DIFFUSE, given.surfaces.diffuse)
            .reads(traced::bound::SPECULAR, given.surfaces.specular)
            .reads(traced::bound::GLOW, given.surfaces.glow)
            .reads(traced::bound::FACING, given.surfaces.facing)
            .reads(traced::bound::AWAY, given.surfaces.away)
            .reads(traced::bound::SHEENS, given.surfaces.sheens)
            .reads(traced::bound::SEEPINGS, given.surfaces.seepings)
            .reads(traced::bound::POLISHES, given.surfaces.polishes)
            .reads(
                traced::bound::METERED,
                given.metered.unwrap_or(given.charts.sky),
            );
        knows_the_heavens(&mut pass, &given.charts);
        tally.writes(&mut pass, traced::bound::RAY_COUNTS, room);
        tally.tells(&mut pass, traced::bound::WANTED, room);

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

        let stands = self.placed(graph, world, eye, readied);
        let bottoms = [Some(world.bottoms()), eye.bodies.bottoms()]
            .into_iter()
            .flatten()
            .collect();

        let structure = graph.structure_of_records(stands.standing, readied.judging.slots, bottoms);

        readied
            .written
            .set(Written {
                instances: stands.instances,
            })
            .ok();

        if let Some(lookout) = &readied.lookout {
            let roofed =
                self.roofer
                    .roofed(graph, (world, &eye.roofs), readied, lookout, structure);

            readied.roofed.set(roofed).ok();
        }

        let mut charts = self.charting.charts(graph, &eye.charted, readied);

        charts.clouds = readied.overcast.as_ref().map(|overcast| {
            self.forecast
                .aloft(graph, &eye.clouding, readied, overcast, &charts)
        });

        let whole = self
            .culler
            .seen(graph, world, &eye.seen, readied, stands.boxes);
        let seen = whole.seen;

        let telling = self.heeder.heeds(graph, &eye.wants.kept, readied.heeded);
        let mut tally = if readied.shone.is_none() {
            self.counter
                .begins(graph, readied.size, readied.counts_rays, telling)
        } else {
            Tally::not_counting(telling)
        };
        let metered = graph.picture_left_in(&eye.metered, ONE_NUMBER, Format::FourFloats);

        let glazed = readied.sees_panes.then(|| {
            self.reconstruction.glazier().glazed(
                graph,
                world,
                readied,
                (seen, structure, &charts),
                metered,
                &mut tally,
            )
        });
        let seen = glazed.map_or(seen, |glazed| glazed.behind);

        let mut surfaces = self.surfaces(graph, world, readied, seen, tally.as_told());

        if readied.judging.cuts_through() && readied.shone.is_none() {
            surfaces = self.grounded(graph, world, readied, (seen, structure), surfaces);
        }

        let clouded = readied.overcast.as_ref().map(|_| {
            self.forecast
                .clouded(graph, readied, &charts, surfaces.away)
        });

        let given = Given {
            surfaces,
            clouded,
            structure,
            charts,
            metered,
            seen,
            puffed: None,
            glazed,
        };

        let shone = self.shiner.shone(
            graph,
            (world, &self.culler),
            (readied, &eye.maps, &eye.probes),
            &given,
            stands.boxes,
        );

        let lamplit = readied
            .lamplit
            .as_ref()
            .or_else(|| readied.shone.as_ref().map(|shone| &shone.lamplit));
        let laid = lamplit.and_then(|lamplit| {
            self.particles.laid(
                graph,
                (world, &eye.adrift, &self.shiner),
                readied,
                &given,
                &Bath {
                    lamplit,
                    lamps: shone.and_then(|shone| shone.lamps),
                    sky: shone.map(|shone| shone.harmonics),
                    cells: shone.map(|shone| shone.cells),
                    probes: shone.and_then(|shone| shone.probes),
                },
            )
        });
        let over = lasting::Over {
            particles: &self.particles,
            laid,
        };

        let (light, reference, live, resolved) = if let Some(shone) = shone {
            let Mingled {
                light: shone,
                given,
            } = self.particles.mingled(
                graph,
                readied,
                &given,
                (shone.light, readied.format_of_the_light()),
                laid,
            );

            if readied.reconstructs() {
                let resolved =
                    self.reconstruction
                        .resolved_whole(graph, &eye.lasting, readied, &given, shone);
                let settled = self.settled(graph, eye, readied, shone);

                let eased = self.reconstruction.eased(
                    graph,
                    readied.shown,
                    readied.settled,
                    resolved.picture,
                    settled,
                );

                (eased, settled.mean, None, Some(resolved))
            } else {
                let mean = self.settled(graph, eye, readied, shone).mean;

                (mean, mean, None, None)
            }
        } else if readied.reconstructs() {
            let found = self.reconstruction.of(
                graph,
                world,
                &eye.lasting,
                readied,
                (&given, over),
                &mut tally,
            );
            let settled = self.settled(graph, eye, readied, found.live.fresh);

            let eased = self.reconstruction.eased(
                graph,
                readied.shown,
                readied.settled,
                found.resolved.picture,
                settled,
            );

            (eased, settled.mean, Some(found.live), Some(found.resolved))
        } else {
            let light = self.traced(graph, world, readied, &given, &mut tally);
            let light = self
                .particles
                .mingled(
                    graph,
                    readied,
                    &given,
                    (light, readied.format_of_the_light()),
                    laid,
                )
                .light;

            let mean = self.settled(graph, eye, readied, light).mean;

            (mean, mean, None, None)
        };

        tally.telling().stays_in(graph, &eye.wants.kept);

        let told = Told {
            seen,
            surfaces: given.surfaces,
            reference,
            live,
            rays: self.counter.ends(
                graph,
                &eye.rays,
                readied.size,
                readied.rays_remembered,
                tally,
            ),
        };
        let bare = readied.reveals.and_then(|reveal| {
            self.revealer
                .revealed(graph, (world, readied), reveal, &told)
        });

        let filmed = resolved.map_or(light, |resolved| {
            self.filmed(graph, (eye, readied), light, &resolved)
        });

        Ok(Painted {
            light: filmed,
            glare: self.glare.around(graph, readied.shown, filmed),
            metered: self.metered(graph, eye, readied, light, given.clouded),
            bare,
            seen: whole,
            away: given.surfaces.away,
            facing: given.surfaces.facing,
            motion: given.surfaces.motion,
            glass: given.glazed.map(|glazed| glazed.glass),
            handed: resolved.and_then(|resolved| resolved.handed),
            structure,
        })
    }

    fn filmed<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        (eye, readied): (&'a Eye, &Readied),
        light: Picture,
        resolved: &Resolved,
    ) -> Picture {
        let Resolved { away, motion, .. } = *resolved;

        let light = readied.lens().map_or(light, |lens| {
            self.focusing.through(graph, readied, lens, (light, away))
        });

        readied.shutter().map_or(light, |shutter| {
            self.smearing.while_open(
                graph,
                readied,
                (shutter, eye.strides.as_ref()),
                light,
                (away, motion),
            )
        })
    }

    pub(crate) fn smeared_as_was_played<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        eye: &'a Eye,
        painted: Painted,
        (shown, shutter): (Size, Shutter),
    ) -> Painted {
        let smeared = eye
            .strides
            .as_ref()
            .filter(|_| shutter.is_open())
            .and_then(|played| {
                self.smearing
                    .as_was_played(graph, shown, played, painted.light)
            });

        smeared.map_or(painted, |light| Painted {
            light,
            glare: self.glare.around(graph, shown, light),
            ..painted
        })
    }

    pub(crate) fn silhouettes<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        (readied, placings): (&Readied, &Placings),
        outlines: &Outlines<'_>,
    ) -> Option<Picture> {
        let outlined: BTreeMap<u32, u32> = outlines
            .of
            .iter()
            .filter(|one| (one.outline as usize) < outlines.colours.len())
            .map(|one| (one.placing, one.outline))
            .collect();

        let cast: Vec<(Draw, Cast)> = outlined
            .into_iter()
            .filter_map(|(instance, outline)| {
                let mesh = world.mesh(placings.get(instance)?.mesh).ok()?;
                let draw = Draw {
                    first_index: mesh.first_index(),
                    indices: mesh.count,
                    number: instance,
                    times: 1,
                };

                Some((draw, Cast { instance, outline }))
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

        let mut pass = graph.raster(
            world
                .holes()
                .map_or(&self.silhouette, |holes| &holes.silhouette),
            &world.heap,
            draws,
            &casting.bytes(),
        );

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
            through_panes: painted.glass.is_some().into(),
        };
        let blank = graph.picture(ONE_NUMBER, Format::FourFloats);
        let mut pass = graph.compute(&self.found, ONE_NUMBER, &finding.bytes());

        pass.reads(found::bound::SEEN, painted.seen.seen)
            .reads(found::bound::AWAY, painted.away)
            .reads(found::bound::FACING, painted.facing)
            .reads(found::bound::GLASS, painted.glass.unwrap_or(painted.facing));

        let found = pass.writes(found::bound::FOUND, blank);

        graph.read(found)
    }

    fn metered<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        eye: &'a Eye,
        readied: &Readied,
        light: Picture,
        clouded: Option<Picture>,
    ) -> Picture {
        let had = graph.picture_left_in(&eye.metered, ONE_NUMBER, Format::FourFloats);
        let (held, brighter) = match readied.view().exposure {
            Exposure::Held { .. } => (1, 0.0),
            Exposure::Metered { brighter } => (0, brighter),
        };

        let metering = Metering {
            size: [readied.shown.width, readied.shown.height],
            exposure: readied.exposure,
            exposure_before: readied.exposure_before,
            brighter,
            lowest_stop: readied.lowest_stop,
            share: had.map_or(1.0, |_| readied.share_of_new_light),
            held,
            cloudy: clouded.is_some().into(),
            is_made_whole: (had.is_none() || readied.reconstructs()).into(),
            settled: readied.settled,
        };
        let blank = graph.picture(ONE_NUMBER, Format::FourFloats);
        let mut pass = graph.compute(&self.metered, ONE_NUMBER, &metering.bytes());

        pass.reads(metered::bound::LIGHT, light)
            .reads(metered::bound::HAD, had.unwrap_or(light))
            .reads(metered::bound::CLOUDS, clouded.unwrap_or(light));

        let metered = pass.writes(metered::bound::METERED, blank);

        graph.keep_picture(metered, &eye.metered);

        metered
    }
}
