use std::{
    iter::{self, Peekable},
    mem,
    path::Path,
    time::{Duration, Instant},
};

use laurus_color::ImageDescription;
use laurus_core::span;
use laurus_platform::Size;
use laurus_vk::{
    Account, Brand, Canvas, Format, Graph, Measured, Model, Pipeline, Recorder, Spot, Timed,
    Upscaler,
};

use crate::{
    culling::{Culled, Culls, Cuts, DrawnCluster},
    decals::DecalsDrawn,
    developing::Developing,
    display::display_for,
    error::{Error, Result},
    eye::{Effort, Eye, Lit, Shot, Traced},
    eyes::{EyeId, Eyes, Glance, Onlooking},
    footage::{Footage, screened_into},
    gpu::Gpu,
    grain::{Grained, Looks, Until},
    lasting::MadeWhole,
    overlay::{Cover, LIGHT, Layer, Under, unsignalled},
    painter::Painter,
    particles::ParticlesDrawn,
    peeks::Peeks,
    plumb::{Plumbed, Plumbs, Sounded, sounded},
    rays::Rays,
    reconstructor::ReconstructedBy,
    renderer::{WORKING, screened_onto, shown_into},
    scene::Exposure,
    shaders::shown,
    shone::LampsLit,
    strip::Strip,
    wanted::{SLOTS_HEEDED_AT_ONCE, Tells},
    world::World,
};

const FRAMES_TO_METER_BY: usize = 2;
const FRAMES_PLAYED_TO_METER_BY: usize = 48;
const PLAYED_TO_METER_BY: Traced = Traced::percent_of_each_side(50);
const FRAMES_PLAYED_BEFORE_A_WALK: usize = 64;
const FRAMES_THAT_ASK: u32 = 4;
const TIMES_ASKED: usize = 2;
const FRAMES_UNTIL_ALL_LANDED: usize = 8;
const FRAMES_ANOTHER_EYE_SETTLES_OVER: usize = 48;

type HearsEachFrame = Box<dyn FnMut(&Measured)>;

pub struct Studio {
    recorder: Recorder,
    painter: Painter,
    developed: Developing,
    underneath: Developing,
    layer: Layer,
    peeks: Peeks,
    grained: Grained,
    screened: Pipeline,
    shown: Pipeline,
    shown_underneath: Pipeline,
    peeks_at: Option<Spot>,
    waited: Duration,
    run: u64,
    sent: u32,
    lamps: Option<LampsLit>,
    particles: ParticlesDrawn,
    decals: DecalsDrawn,
    culls: Option<Culls>,
    cuts: Option<Cuts>,
    accounts: bool,
    counts_rays: bool,
    hears: Option<HearsEachFrame>,
    gpu: Gpu,
}

#[derive(Clone, Debug, Default)]
pub struct Filmed {
    pub light: Vec<[f32; 4]>,
    pub developed: Vec<[f32; 4]>,
    pub spent: Spent,
}

#[derive(Clone, Debug, Default)]
pub struct Played {
    pub light: Vec<Vec<[f32; 4]>>,
    pub spent: Spent,
}

#[derive(Clone, Debug, Default)]
pub struct Spent {
    pub frames: u32,
    pub grain: Option<f32>,
    pub timed: Vec<Timed>,
    pub account: Option<Account>,
    pub processor: Duration,
    pub sent: u32,
    pub culled: Option<Culled>,
    pub rays: Option<Rays>,
    pub lamps: Option<LampsLit>,
    pub particles: ParticlesDrawn,
    pub decals: DecalsDrawn,
}

#[derive(Clone, Debug, Default)]
pub struct Sighting {
    pub seen: Vec<[u32; 2]>,
    pub depth: Vec<f32>,
    pub motion_in_halves: Vec<[u16; 4]>,
    pub sent: u32,
    pub culled: Option<Culled>,
    pub clusters: Vec<DrawnCluster>,
    pub lamps: Option<LampsLit>,
    pub particles: ParticlesDrawn,
    pub decals: DecalsDrawn,
}

enum Then<'a, 'o> {
    GoesOn,
    IsKept((&'a ImageDescription, Option<(&'a Cover<'o>, Size)>)),

    IsLookedAt {
        looks: &'a mut Looks,
        pixels: &'a ImageDescription,
        still_to_come: u32,
    },
}

#[derive(Default)]
struct Times {
    shots: u32,
    averaged: u32,
    processor: Duration,
    frames: u32,
    together: Vec<Timed>,
    sent: u32,
    culled: Option<Culled>,
    rays: Option<Rays>,
    lamps: Option<LampsLit>,
    particles: ParticlesDrawn,
    decals: DecalsDrawn,
}

impl Times {
    fn adds(&mut self, timed: &[Timed]) {
        self.frames += u32::from(!timed.is_empty());

        for one in timed {
            match self.together.iter_mut().find(|had| had.pass == one.pass) {
                Some(had) => had.took += one.took,
                None => self.together.push(*one),
            }
        }
    }

    fn of_a_frame(self) -> Spent {
        let before_the_last = self.averaged.max(1);

        Spent {
            frames: self.shots,
            grain: None,
            timed: self
                .together
                .into_iter()
                .map(|timed| Timed {
                    took: timed.took / self.frames.max(1),
                    ..timed
                })
                .collect(),
            account: None,
            processor: self.processor / before_the_last,
            sent: self.sent / before_the_last,
            culled: self.culled,
            rays: self.rays,
            lamps: self.lamps,
            particles: self.particles,
            decals: self.decals,
        }
    }
}

fn metered_as_played<'a>(settling: &Shot<'a>) -> Option<Shot<'a>> {
    let is_metered = matches!(settling.view.exposure, Exposure::Metered { .. });

    (is_metered && settling.effort.lit == Lit::Traced).then_some(Shot {
        effort: Effort {
            traced: PLAYED_TO_METER_BY,
            ..Effort::LIVE
        },
        reveals: None,
        ..*settling
    })
}

impl Studio {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        gpu.compiling_together(|together| {
            let canvas = Canvas::of_pictures(together.device(), Format::FourFloats);
            let light = Canvas::of_pictures(together.device(), LIGHT);
            let working = Canvas::of_pictures(together.device(), WORKING);

            Ok(Self {
                recorder: Recorder::new(gpu.device())?,
                painter: Painter::new(together)?,
                developed: Developing::onto(&canvas)?,
                underneath: Developing::onto(&light)?,
                layer: Layer::new(together, &canvas)?,
                peeks: Peeks::new(together)?,
                grained: Grained::new(together)?,
                screened: screened_into(&working)?,
                shown: shown_into(&canvas)?,
                shown_underneath: shown_into(&light)?,
                peeks_at: None,
                waited: Duration::ZERO,
                run: 0,
                sent: 0,
                lamps: None,
                particles: ParticlesDrawn::default(),
                decals: DecalsDrawn::default(),
                culls: None,
                cuts: None,
                accounts: false,
                counts_rays: false,
                hears: None,
                gpu: gpu.clone(),
            })
        })
    }

    pub const fn culls(&mut self, culls: Culls) {
        self.culls = Some(culls);
    }

    pub const fn cuts(&mut self, cuts: Cuts) {
        self.cuts = Some(cuts);
    }

    pub const fn accounts(&mut self, is_asked: bool) {
        self.accounts = is_asked;
    }

    pub const fn counts_rays(&mut self, is_asked: bool) {
        self.counts_rays = is_asked;
    }

    pub const fn spoils_what_is_taken_over(&mut self, with: Option<u32>) {
        self.recorder.spoils_what_is_taken_over(with);
    }

    pub const fn peeks_at(&mut self, spot: Option<Spot>) {
        self.peeks_at = spot;
    }

    pub fn upscale_with(&mut self, brand: Brand, folder: &Path) -> Result<()> {
        let upscaler = Upscaler::open(self.gpu.device(), brand, folder)?;

        self.painter.upscale_with(Some(upscaler));

        Ok(())
    }

    pub fn ask_for_the_model(&mut self, model: Option<Model>) {
        self.painter.ask_for_the_model(model);
    }

    pub fn upscaled_by(&self) -> Option<Brand> {
        self.painter.upscaled_by()
    }

    pub const fn made_whole(&self) -> &MadeWhole {
        self.painter.made_whole()
    }

    pub const fn reconstructed_by(&self) -> ReconstructedBy {
        self.painter.reconstructed_by()
    }

    pub fn sighted(&mut self, world: &World, eye: &mut Eye, shot: &Shot<'_>) -> Result<Sighting> {
        let readied = self.painter.readied(world, eye, shot)?;
        let mut graph = Graph::new();

        let painted = self.painter.painted(&mut graph, world, eye, &readied)?;
        let [seen, depth] =
            [painted.seen.seen, painted.seen.depth].map(|picture| graph.read(picture));
        let motion = graph.read(painted.motion);
        let tally = graph.read_records(painted.seen.tally);
        let parted = painted.seen.parted.map(|parted| {
            parted.map(|parted| {
                [parted.tasks, parted.dispatched, parted.taken]
                    .map(|records| graph.read_records(records))
            })
        });

        let ran = self.recorder.run(graph)?;
        let words = |reading| {
            let (words, _) = ran.bytes(reading).as_chunks::<4>();

            words.to_vec()
        };

        let sighting = Sighting {
            seen: words(seen)
                .as_chunks::<2>()
                .0
                .iter()
                .map(|pixel| pixel.map(u32::from_ne_bytes))
                .collect(),
            depth: words(depth).into_iter().map(f32::from_ne_bytes).collect(),
            motion_in_halves: ran
                .bytes(motion)
                .as_chunks::<2>()
                .0
                .as_chunks::<4>()
                .0
                .iter()
                .map(|pixel| pixel.map(u16::from_ne_bytes))
                .collect(),
            sent: readied.sent.count(),
            culled: Culled::read(ran.bytes(tally)),
            clusters: parted
                .into_iter()
                .flatten()
                .flat_map(|parted| {
                    let [tasks, dispatched, taken] = parted.map(|reading| ran.bytes(reading));

                    DrawnCluster::each_of(tasks, dispatched, taken)
                })
                .collect(),
            lamps: readied.lamps_lit(),
            particles: readied.particles,
            decals: readied.decals_drawn,
        };

        eye.saw(readied);

        Ok(sighting)
    }

    pub fn sounds(
        &mut self,
        world: &World,
        eye: &mut Eye,
        shot: &Shot<'_>,
        plumbs: &Plumbs,
    ) -> Result<Sounded> {
        let plumbed = Plumbed::new(&self.gpu)?;
        let readied = self.painter.readied(world, eye, shot)?;
        let mut graph = Graph::new();

        let painted = self.painter.painted(&mut graph, world, eye, &readied)?;
        let met = plumbed
            .meets(&mut graph, world, (&readied, painted.structure), plumbs)
            .map(|met| graph.read(met));

        let ran = self.recorder.run(graph)?;
        let pixels = met.map(|met| ran.pixels(met)).unwrap_or_default();

        let answered = sounded(plumbs.number, plumbs.lines.len(), pixels, |instance| {
            readied.whose(shot.scene.placings, instance)
        });

        eye.saw(readied);

        Ok(answered)
    }

    pub fn filmed<'a>(
        &mut self,
        world: &World,
        shots: impl IntoIterator<Item = Shot<'a>>,
        pixels: &ImageDescription,
    ) -> Result<Filmed> {
        self.filmed_under(world, shots, pixels, None)
    }

    pub fn filmed_under<'a>(
        &mut self,
        world: &World,
        shots: impl IntoIterator<Item = Shot<'a>>,
        pixels: &ImageDescription,
        cover: Option<(&Cover<'_>, Size)>,
    ) -> Result<Filmed> {
        let cover = self.heeds(cover);
        let mut shots = shots.into_iter().peekable();

        let mut eye = self.adapted(world, shots.peek())?;

        self.filmed_onward(world, &mut eye, &mut shots, (pixels, cover))
    }

    pub fn settled_under(
        &mut self,
        world: &World,
        shot: &Shot<'_>,
        until: Until,
        pixels: &ImageDescription,
        cover: Option<(&Cover<'_>, Size)>,
    ) -> Result<Filmed> {
        let mut eye = self.adapted(world, Some(shot))?;

        self.settles(
            world,
            &mut eye,
            shot,
            (until, &|| false),
            (pixels, self.heeds(cover)),
        )
    }

    fn settles(
        &mut self,
        world: &World,
        eye: &mut Eye,
        shot: &Shot<'_>,
        (until, is_to_stop): (Until, &dyn Fn() -> bool),
        (pixels, cover): (&ImageDescription, Option<(&Cover<'_>, Size)>),
    ) -> Result<Filmed> {
        let has_grain_told = !shot.effort.reconstructed && shot.reveals.is_none();
        let mut looks = Looks::new(until);
        let mut times = Times::default();

        for left in (0..until.frames).rev() {
            if is_to_stop() {
                return Err(Error::Stopped);
            }

            let then = if left == 0 || looks.is_clean() {
                Then::IsKept((pixels, cover))
            } else if has_grain_told {
                Then::IsLookedAt {
                    looks: &mut looks,
                    pixels,
                    still_to_come: left - 1,
                }
            } else {
                Then::GoesOn
            };

            if let Some(filmed) = self.filmed_and_timed(world, eye, shot, (then, &mut times))? {
                return Ok(Filmed {
                    spent: Spent {
                        grain: looks.left(),
                        ..filmed.spent
                    },
                    ..filmed
                });
            }
        }

        Err(Error::NothingToSee)
    }

    pub fn filmed_onto(
        &mut self,
        world: &World,
        strip: &mut Strip,
        shot: &Shot<'_>,
        until: Until,
        (pixels, cover): (&ImageDescription, Option<(&Cover<'_>, Size)>),
    ) -> Result<Filmed> {
        let as_played = Shot {
            effort: Effort {
                lit: shot.effort.lit,
                ..Effort::LIVE
            },
            reveals: None,
            ..*shot
        };

        self.painter.counts_rays(self.counts_rays);

        if strip.begins() {
            let metering = Shot {
                since_the_last: Duration::MAX,
                ..as_played
            };

            for _ in 0..FRAMES_PLAYED_TO_METER_BY {
                self.filmed_once(world, &mut strip.played, &metering, Then::GoesOn)?;
            }
        }

        self.filmed_once(world, &mut strip.played, &as_played, Then::GoesOn)?;

        let standing_still = Shot {
            since_the_last: Duration::ZERO,
            ..*shot
        };

        let is_to_stop = strip.is_to_stop();

        strip.lends_what_was_played();

        let settled = self.settles(
            world,
            &mut strip.still,
            &standing_still,
            (until, &is_to_stop),
            (pixels, self.heeds(cover)),
        );

        strip.lends_what_was_played();

        settled
    }

    fn heeds<'c, 'o>(&self, cover: Option<(&'c Cover<'o>, Size)>) -> Option<(&'c Cover<'o>, Size)> {
        cover.filter(|(cover, whole)| self.peeks_at.is_some() || cover.changes_what_is_seen(*whole))
    }

    fn adapted(&mut self, world: &World, first: Option<&Shot<'_>>) -> Result<Eye> {
        self.painter.counts_rays(self.counts_rays);

        let mut eye = Eye::new();

        if let Some(culls) = self.culls {
            eye.culls(culls);
        }

        if let Some(cuts) = self.cuts {
            eye.cuts(cuts);
        }

        let metering = first
            .filter(|first| !first.effort.reconstructed)
            .map(|settling| {
                metered_as_played(settling).map_or((*settling, FRAMES_TO_METER_BY), |played| {
                    (played, FRAMES_PLAYED_TO_METER_BY)
                })
            });

        for shot in metering
            .into_iter()
            .flat_map(|(shot, frames)| iter::repeat_n(shot, frames))
        {
            self.filmed_once(world, &mut eye, &shot, Then::GoesOn)?;
        }

        eye.start_over();

        Ok(eye)
    }

    pub fn filmed_through<'a>(
        &mut self,
        world: &World,
        eye: &mut Eye,
        shots: impl IntoIterator<Item = Shot<'a>>,
        pixels: &ImageDescription,
    ) -> Result<Filmed> {
        self.painter.counts_rays(self.counts_rays);

        self.filmed_onward(
            world,
            eye,
            &mut shots.into_iter().peekable(),
            (pixels, None),
        )
    }

    fn filmed_onward<'a>(
        &mut self,
        world: &World,
        eye: &mut Eye,
        shots: &mut Peekable<impl Iterator<Item = Shot<'a>>>,
        kept: (&ImageDescription, Option<(&Cover<'_>, Size)>),
    ) -> Result<Filmed> {
        let mut times = Times::default();

        while let Some(shot) = shots.next() {
            let then = match shots.peek() {
                None => Then::IsKept(kept),
                Some(_) => Then::GoesOn,
            };

            if let Some(filmed) = self.filmed_and_timed(world, eye, &shot, (then, &mut times))? {
                return Ok(filmed);
            }
        }

        Err(Error::NothingToSee)
    }

    fn filmed_and_timed(
        &mut self,
        world: &World,
        eye: &mut Eye,
        shot: &Shot<'_>,
        (then, times): (Then<'_, '_>, &mut Times),
    ) -> Result<Option<Filmed>> {
        let begun = Instant::now();
        let filmed = self.filmed_once(world, eye, shot, then)?;

        times.shots += 1;

        if filmed.is_none() {
            times.averaged += 1;
            times.processor += begun.elapsed().saturating_sub(self.waited);
            times.sent += self.sent;
        }

        if let Some(hears) = &mut self.hears {
            hears(self.recorder.measured());
        }

        times.adds(self.recorder.timed());
        times.culled = Culled::landed(self.recorder.landed()).or(times.culled);
        times.rays = Rays::landed(self.recorder.landed()).or(times.rays);
        times.lamps = self.lamps;
        times.particles = self.particles;
        times.decals = self.decals;

        let Some(filmed) = filmed else {
            return Ok(None);
        };

        Ok(Some(Filmed {
            spent: Spent {
                account: self.recorder.waits_for_the_account_of_the_last()?,
                ..mem::take(times).of_a_frame()
            },
            ..filmed
        }))
    }

    pub fn played<'a>(
        &mut self,
        world: &World,
        shots: impl IntoIterator<Item = Shot<'a>>,
        kept: impl Fn(usize) -> bool,
    ) -> Result<Played> {
        self.painter.counts_rays(self.counts_rays);

        let mut shots = shots.into_iter().peekable();
        let mut eye = Eye::new();
        let mut times = Times::default();
        let mut light = Vec::new();

        if let Some(culls) = self.culls {
            eye.culls(culls);
        }

        if let Some(cuts) = self.cuts {
            eye.cuts(cuts);
        }

        let first = shots.peek().map(|first| Shot {
            since_the_last: Duration::MAX,
            ..*first
        });

        for shot in iter::repeat_n(first, FRAMES_PLAYED_BEFORE_A_WALK).flatten() {
            self.lit_once(world, &mut eye, &shot, false)?;
        }

        eye.start_over();

        for (index, shot) in shots.enumerate() {
            let begun = Instant::now();

            light.extend(self.lit_once(world, &mut eye, &shot, kept(index))?);

            times.shots += 1;
            times.averaged += 1;
            times.processor += begun.elapsed().saturating_sub(self.waited);
            times.sent += self.sent;
            times.lamps = self.lamps;
            times.particles = self.particles;
            times.decals = self.decals;
            times.adds(self.recorder.timed());
        }

        if times.shots == 0 {
            return Err(Error::NothingToSee);
        }

        Ok(Played {
            light,
            spent: times.of_a_frame(),
        })
    }

    fn asks(&mut self, world: &World, shots: &[Shot<'_>]) -> Result<()> {
        let mut eye = Eye::new();
        let turns_until_all_are_told = world
            .slots_told_of()
            .map_or(0, |slots| slots.div_ceil(SLOTS_HEEDED_AT_ONCE));

        eye.tells(Tells::EveryPixel);

        let last = shots.last().map(|last| (last, turns_until_all_are_told));
        let all = shots.iter().map(|shot| (shot, FRAMES_THAT_ASK)).chain(last);

        for (shot, frames) in all {
            let shot = Shot {
                effort: Effort {
                    candidates: 1,
                    reconstructed: false,
                    ..shot.effort
                },
                reveals: None,
                ..*shot
            };

            for _ in 0..frames {
                self.lit_once(world, &mut eye, &shot, false)?;
            }
        }

        for _ in 0..FRAMES_UNTIL_ALL_LANDED {
            self.recorder.run(Graph::new())?;
            world.hears(self.recorder.landed());
        }

        Ok(())
    }

    pub fn brings_what_is_wanted(&mut self, world: &mut World, shots: &[Shot<'_>]) -> Result<()> {
        world.brings_every_shape_wanted(shots)?;

        for _ in 0..TIMES_ASKED {
            if !world.streams_anything() {
                return Ok(());
            }

            self.asks(world, shots)?;

            if !world.settles_what_was_asked()? {
                return Ok(());
            }
        }

        Ok(())
    }

    pub fn plays_one(&mut self, world: &World, eye: &mut Eye, shot: &Shot<'_>) -> Result<u64> {
        let _draws = span("draw the frame");

        self.lit_once(world, eye, shot, false)?;

        Ok(self.run)
    }

    pub const fn measured(&self) -> &Measured {
        self.recorder.measured()
    }

    pub fn culled(&self) -> Option<Culled> {
        Culled::landed(self.recorder.landed())
    }

    pub const fn particles_drawn(&self) -> ParticlesDrawn {
        self.particles
    }

    pub fn hears_each_frame(&mut self, hears: impl FnMut(&Measured) + 'static) {
        self.hears = Some(Box::new(hears));
    }

    pub fn screens(
        &mut self,
        footage: &Footage,
        size: Size,
        pixels: &ImageDescription,
    ) -> Result<Vec<[f32; 4]>> {
        self.screens_under(footage, size, pixels, None)
    }

    pub fn screens_under(
        &mut self,
        footage: &Footage,
        size: Size,
        pixels: &ImageDescription,
        cover: Option<&Cover<'_>>,
    ) -> Result<Vec<[f32; 4]>> {
        let display = display_for(pixels).ok_or(Error::NoDisplay)?;
        let cover = cover.filter(|cover| cover.changes_what_is_seen(size));
        let nobody = Eyes::new();
        let mut graph = Graph::new();

        let blank = graph.picture(size, WORKING);
        let developed = graph.picture(size, Format::FourFloats);
        let working = screened_onto(&mut graph, blank, &self.screened, &footage.screened(size));

        let shown = match cover {
            None => graph
                .fill(developed, &self.shown, &display.bytes())
                .reads(shown::bound::WORKING, working)
                .picture(),

            Some(cover) => {
                let display_under = unsignalled(&display);
                let light = graph.picture(size, LIGHT);

                let under = graph
                    .fill(light, &self.shown_underneath, &display_under.bytes())
                    .reads(shown::bound::WORKING, working)
                    .picture();
                let beneath = Under {
                    world: under,
                    away: None,
                    silhouettes: None,
                };
                let inked = self.layer.inks(
                    &mut graph,
                    cover,
                    &beneath,
                    (size, &nobody, pixels.primaries),
                )?;

                self.layer.lays(
                    &mut graph,
                    cover,
                    (under, inked),
                    developed,
                    (pixels, display),
                )?
            }
        };
        let reading = graph.read(shown);

        let ran = self.recorder.run(graph)?;

        Ok(ran.pixels(reading))
    }

    fn lit_once(
        &mut self,
        world: &World,
        eye: &mut Eye,
        shot: &Shot<'_>,
        is_kept: bool,
    ) -> Result<Option<Vec<[f32; 4]>>> {
        let readied = self.painter.readied(world, eye, shot)?;
        let mut graph = Graph::new();

        let painted = self.painter.painted(&mut graph, world, eye, &readied)?;
        let reading = is_kept.then(|| graph.read(painted.light));
        let ran = self.recorder.run(graph)?;

        self.waited = ran.waited();
        self.run = ran.run();
        self.sent = readied.sent.count();
        self.lamps = readied.lamps_lit();
        self.particles = readied.particles;
        self.decals = readied.decals_drawn;

        let light = reading.map(|reading| ran.pixels(reading));

        world.hears(self.recorder.landed());

        eye.saw(readied);

        Ok(light)
    }

    pub fn sees_beside(
        &mut self,
        world: &World,
        others: &mut Eyes,
        glances: &[Glance<'_>],
        pixels: &ImageDescription,
    ) -> Result<()> {
        others.see(
            &mut Onlooking {
                painter: &mut self.painter,
                developed: &self.underneath,
                world,
                device: self.gpu.device(),
                pixels,
            },
            glances,
        )
    }

    pub fn seen_in_halves_by(
        &mut self,
        others: &Eyes,
        eye: EyeId,
    ) -> Result<Option<Vec<[u16; 4]>>> {
        let mut graph = Graph::new();

        let Some(seen) = others.seen_by(&mut graph, eye) else {
            return Ok(None);
        };
        let reading = graph.read(seen);
        let ran = self.recorder.run(graph)?;

        let (halves, _) = ran.bytes(reading).as_chunks::<2>();
        let (pixels, _) = halves.as_chunks::<4>();

        Ok(Some(
            pixels
                .iter()
                .map(|pixel| pixel.map(u16::from_ne_bytes))
                .collect(),
        ))
    }

    fn filmed_once(
        &mut self,
        world: &World,
        eye: &mut Eye,
        shot: &Shot<'_>,
        then: Then<'_, '_>,
    ) -> Result<Option<Filmed>> {
        let mut others = Eyes::new();
        let (pixels, looking) = match then {
            Then::GoesOn => (None, None),
            Then::IsKept(kept) => (Some(kept), None),

            Then::IsLookedAt {
                looks,
                pixels,
                still_to_come,
            } => (None, Some((looks, pixels, still_to_come))),
        };

        others.hear_as_does(eye);

        if let Some((pixels, Some((cover, _)))) = pixels {
            for _ in 0..FRAMES_ANOTHER_EYE_SETTLES_OVER {
                self.sees_beside(world, &mut others, cover.glances, pixels)?;
            }
        }

        let readied = self.painter.readied(world, eye, shot)?;
        let mut graph = Graph::new();

        let painted = self.painter.painted(&mut graph, world, eye, &readied)?;
        let painted = if pixels.is_some() && !readied.reconstructs() {
            self.painter.smeared_as_was_played(
                &mut graph,
                eye,
                painted,
                (readied.shown, shot.view.shutter),
            )
        } else {
            painted
        };
        let readings = match pixels {
            Some((pixels, cover)) => {
                let display = readied.display(pixels).ok_or(Error::NoDisplay)?;
                let (format, display_under, developed) = match cover {
                    None => (
                        Format::FourFloats,
                        display.grained(readied.grain(), readied.index()),
                        &self.developed,
                    ),
                    Some(_) => (LIGHT, unsignalled(&display), &self.underneath),
                };
                let blank = graph.picture(shot.size, format);

                let under = developed.developed(
                    &mut graph,
                    blank,
                    &painted,
                    (world, &readied),
                    &display_under,
                );
                let shown = match cover {
                    None => under,

                    Some((cover, size)) => {
                        let whole = graph.picture(size, Format::FourFloats);

                        let silhouettes = self.painter.silhouettes(
                            &mut graph,
                            world,
                            (&readied, shot.scene.placings),
                            &cover.outlines,
                        );

                        let beneath = Under {
                            world: under,
                            away: Some(painted.away),
                            silhouettes,
                        };
                        let inked = self.layer.inks(
                            &mut graph,
                            cover,
                            &beneath,
                            (size, &others, pixels.primaries),
                        )?;
                        let world = self
                            .peeks_at
                            .and_then(|spot| {
                                self.peeks.over(
                                    &mut graph,
                                    &spot,
                                    (under, shot.size),
                                    &display_under,
                                )
                            })
                            .unwrap_or(under);

                        self.layer.lays(
                            &mut graph,
                            cover,
                            (world, inked),
                            whole,
                            (pixels, display.grained(readied.grain(), readied.index())),
                        )?
                    }
                };

                Some((graph.read(painted.light), graph.read(shown)))
            }

            None => None,
        };

        if self.accounts && pixels.is_some() {
            graph.is_accounted_for();
        }

        let settled = readied.settled + 1;
        let looking = looking.and_then(|(looks, pixels, still_to_come)| {
            looks
                .is_due(settled, still_to_come)
                .then_some((looks, pixels))
        });

        let looked = match &looking {
            None => None,

            Some((looks, pixels)) => {
                let display = readied.display(pixels).ok_or(Error::NoDisplay)?;

                Some(looks.compares(
                    &mut graph,
                    &self.grained,
                    &painted,
                    (world, &readied),
                    &display,
                    settled,
                ))
            }
        };

        let ran = self.recorder.run(graph)?;

        if let Some(((looks, _), looked)) = looking.zip(looked) {
            looks.saw(&looked, &ran);
        }

        self.waited = ran.waited();
        self.sent = readied.sent.count();
        self.lamps = readied.lamps_lit();
        self.particles = readied.particles;
        self.decals = readied.decals_drawn;

        let filmed = readings.map(|(light, shown)| Filmed {
            light: ran.pixels(light),
            developed: ran.pixels(shown),
            spent: Spent::default(),
        });

        world.hears(self.recorder.landed());
        eye.saw(readied);

        Ok(filmed)
    }
}
