use std::{
    ffi::CStr,
    path::Path,
    time::{Duration, Instant},
};

use glam::Vec3;
use laurus_color::ImageDescription;
use laurus_core::{span, waiting};
use laurus_platform::{Size, Window};
use laurus_vk::{
    Account, Acquired, Behind, Brand, Canvas, Carries, Complaints, Format, Generable, Generated,
    Generator, Graph, Kept, Measured, Model, Pipeline, Presented, Presents, Recorder, Sampler,
    Spot, Swapchain, Timed, Upscaler, Validation, Vendor,
};

use crate::{
    culling::Culled,
    developing::Developing,
    display::display_for,
    encoding::{Passing, carried, encoding_for},
    error::{Error, Result},
    eye::{Eye, Shot},
    eyes::{Eyes, Onlooking},
    footage::{Footage, screened_into},
    gpu::Gpu,
    lasting::{Lost, MadeWhole},
    likeness::{Likeness, LikenessId, Likenesses},
    overlay::{Area, Cover, INK, LIGHT, Layer, Outlines, Under, unsignalled},
    painter::Painter,
    peeks::Peeks,
    plumb::{Plumbed, Plumbs, Sounded},
    rays::Rays,
    reconstructor::ReconstructedBy,
    shaders::{Display, Pattern, Screened, Waiting, pattern, screened, shown, waiting},
    sight::{Seeable, Sight, Sights},
    world::World,
};

pub(crate) const WORKING: Format = Format::FourHalves;
const LONGEST_WAIT_FOR_AN_IMAGE: Duration = Duration::from_millis(250);
const FRAMES_UNTIL_ALL_LANDED: usize = 3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    Presented,
    Skipped,
}

pub struct Seen<'a> {
    pub world: &'a World,
    pub eye: &'a mut Eye,
    pub others: &'a mut Eyes,
    pub shot: Shot<'a>,
    pub points_at: Option<[u32; 2]>,
    pub sights: &'a [Sight],
    pub plumbs: Option<&'a Plumbs>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Found {
    pub whose: u64,
    pub metres_ahead: f32,
    pub facing: Vec3,
}

pub enum Showing<'a> {
    Pattern,
    Waiting { since: Duration },
    Footage(&'a Footage),
    World(Box<Seen<'a>>),
}

enum Backdrop {
    Nothing,
    Pattern,
    Waiting { since: Duration },
    Footage(Screened),
}

struct Underneath {
    shown: Pipeline,
    developed: Developing,
}

struct Following {
    recorder: Recorder,
    world: Kept,
    inked: Kept,
    generated: u64,
    pictures_a_frame: u32,
    grain: f32,
}

struct ForWorlds {
    painter: Painter,
    developed: Developing,
    developed_underneath: Developing,
    sights: Sights,
    plumbed: Plumbed,
    likenesses: Likenesses,
}

pub struct Renderer {
    compiling: Behind,
    recorder: Recorder,
    timed: Vec<Timed>,
    pattern: Pipeline,
    waiting: Pipeline,
    screened: Pipeline,
    shown: Pipeline,
    painter: Painter,
    developed: Developing,
    underneath: Underneath,
    layer: Layer,
    peeks: Peeks,
    peeks_at: Option<Spot>,
    sights: Sights,
    plumbed: Plumbed,
    likenesses: Likenesses,
    following: Following,
    display: Display,
    frames: u32,
    swapchain: Swapchain,
    wanted: Size,
    stale: bool,
    presents: Presents,
    carries: Carries,
    gave_way: bool,
    lowers_latency: bool,
    waited: Duration,
    found: Option<Found>,
    accounts: bool,
    run_drawn: Option<u64>,
    pixels: ImageDescription,
    gpu: Gpu,
}

impl Renderer {
    pub fn new<W: Window + ?Sized>(
        window: &W,
        application: &CStr,
        validation: Validation,
        compiles_beside: Option<&Path>,
    ) -> Result<Self> {
        let (gpu, surface) = Gpu::for_a_window(window, application, validation)?;
        let gpu = match compiles_beside {
            Some(folder) => gpu.compiling_beside(folder)?,
            None => gpu,
        };
        let wanted = window.size();

        let swapchain = Swapchain::new(gpu.device(), &surface, wanted)?;

        let canvas = swapchain.canvas();
        let working = Canvas::of_pictures(gpu.device(), WORKING);
        let light = Canvas::of_pictures(gpu.device(), LIGHT);

        let pattern = pattern_into(&working)?;
        let waiting = waiting_into(&working)?;
        let screened = screened_into(&working)?;
        let shown = shown_into(&canvas)?;
        let shown_underneath = shown_into(&light)?;
        let layer = Layer::new(&gpu, &canvas)?;

        let (for_worlds, compiling) = gpu.compiling_behind(|behind| {
            let canvas = canvas.compiling_as_on(behind.device());
            let light = light.compiling_as_on(behind.device());

            Ok(ForWorlds {
                painter: Painter::new(behind)?,
                developed: Developing::onto(&canvas)?,
                developed_underneath: Developing::onto(&light)?,
                sights: Sights::new(behind)?,
                plumbed: Plumbed::new(behind)?,
                likenesses: Likenesses::new(behind)?,
            })
        })?;

        Ok(Self {
            compiling,
            recorder: Recorder::new(gpu.device())?,
            timed: Vec::new(),
            pattern,
            waiting,
            screened,
            shown,
            painter: for_worlds.painter,
            developed: for_worlds.developed,
            underneath: Underneath {
                shown: shown_underneath,
                developed: for_worlds.developed_underneath,
            },
            layer,
            peeks: Peeks::new(&gpu)?,
            peeks_at: None,
            sights: for_worlds.sights,
            plumbed: for_worlds.plumbed,
            likenesses: for_worlds.likenesses,
            following: Following {
                recorder: Recorder::new(gpu.device())?,
                world: Kept::new(),
                inked: Kept::new(),
                generated: 0,
                pictures_a_frame: 1,
                grain: 0.0,
            },
            display: display_for(&ImageDescription::UNDESCRIBED).ok_or(Error::NoDisplay)?,
            frames: 0,
            swapchain,
            wanted,
            stale: false,
            presents: Presents::InTurn,
            carries: Carries::UpToOne,
            gave_way: false,
            lowers_latency: false,
            waited: Duration::ZERO,
            found: None,
            accounts: false,
            run_drawn: None,
            pixels: ImageDescription::UNDESCRIBED,
            gpu,
        })
    }

    pub fn is_ready_for_worlds(&mut self) -> Result<bool> {
        Ok(self.compiling.is_done()?)
    }

    pub fn gives_up_getting_ready(&self) {
        self.compiling.give_up();
    }

    pub const fn resize(&mut self, size: Size) {
        self.wanted = size;
    }

    pub fn presents(&mut self, presents: Presents) {
        if presents != self.presents {
            self.presents = presents;
            self.gave_way = false;
            self.stale = true;
        }
    }

    pub const fn presented(&self) -> Presents {
        self.swapchain.presents()
    }

    pub const fn lowers_latency(&mut self, lowered: bool) {
        self.lowers_latency = lowered;
    }

    pub fn waits_before_input(&mut self, on_their_way: u32) -> Result<()> {
        Ok(self
            .swapchain
            .waits_before_input(self.lowers_latency, on_their_way)?)
    }

    pub const fn waited(&self) -> Duration {
        self.waited
    }

    pub const fn size(&self) -> Size {
        self.swapchain.size()
    }

    pub const fn wanted(&self) -> Size {
        self.wanted
    }

    pub const fn found(&self) -> Option<Found> {
        self.found
    }

    pub fn take_what_was_seen(&mut self) -> Option<Vec<Seeable>> {
        self.sights.take_what_was_seen()
    }

    pub fn take_what_was_met(&mut self) -> Vec<Sounded> {
        self.plumbed.take_what_was_met()
    }

    pub const fn wants_a_likeness(&mut self, pixels: ImageDescription) {
        self.likenesses.wants(pixels);
    }

    pub const fn likeness_drawn(&self) -> Option<LikenessId> {
        self.likenesses.drawn()
    }

    pub fn take_likenesses(&mut self) -> Vec<Likeness> {
        self.likenesses.take_those_here()
    }

    pub fn wait_for_likenesses(&mut self) -> Result<()> {
        for _ in 0..FRAMES_UNTIL_ALL_LANDED {
            if !self.likenesses.are_coming() {
                return Ok(());
            }

            self.recorder.run(Graph::new())?;
            self.likenesses.hears(None, self.recorder.landed());
            self.sights.hears(None, self.recorder.landed());
            self.plumbed.hears(None, self.recorder.landed(), |_| None);
        }

        self.likenesses.none_will_come();

        Ok(())
    }

    pub fn culled(&self) -> Option<Culled> {
        Culled::landed(self.recorder.landed())
    }

    pub fn rays(&self) -> Option<Rays> {
        Rays::landed(self.recorder.landed())
    }

    pub const fn counts_rays(&mut self, is_asked: bool) {
        self.painter.counts_rays(is_asked);
    }

    pub const fn pixels(&self) -> &ImageDescription {
        &self.pixels
    }

    pub fn would_encode_for(&self, preferred: &ImageDescription) -> ImageDescription {
        let passing = if !self.swapchain.passes_pixels_through() {
            Passing::Described
        } else if self.swapchain.could_carry_past_one() {
            Passing::ThroughPastOne
        } else {
            Passing::Through
        };

        encoding_for(preferred, passing)
    }

    pub fn encode_as(&mut self, pixels: ImageDescription) -> Result<()> {
        let carries = carried(&pixels);

        self.display = display_for(&pixels).ok_or(Error::NoDisplay)?;
        self.pixels = pixels;

        if carries != self.carries {
            self.carries = carries;
            self.stale = true;
        }

        Ok(())
    }

    pub fn complaints(&self) -> Complaints {
        self.gpu.complaints()
    }

    pub const fn gpu(&self) -> &Gpu {
        &self.gpu
    }

    pub fn timed(&self) -> &[Timed] {
        &self.timed
    }

    pub const fn measured(&self) -> &Measured {
        self.recorder.measured()
    }

    pub const fn run_drawn(&self) -> Option<u64> {
        self.run_drawn
    }

    pub const fn accounts(&mut self, is_asked: bool) {
        self.accounts = is_asked;
    }

    pub const fn peeks_at(&mut self, spot: Option<Spot>) {
        self.peeks_at = spot;
    }

    pub const fn account(&self) -> Option<&Account> {
        self.recorder.account()
    }

    pub fn upscale_with(&mut self, brand: Brand, folder: &Path) -> Result<()> {
        let upscaler = Upscaler::open(self.gpu.device(), brand, folder)?;

        self.painter.upscale_with(Some(upscaler));

        Ok(())
    }

    pub fn upscale_by_laurus(&mut self) {
        self.painter.upscale_with(None);
    }

    pub fn ask_for_the_model(&mut self, model: Option<Model>) {
        self.painter.ask_for_the_model(model);
    }

    pub fn upscaled_by(&self) -> Option<Brand> {
        self.painter.upscaled_by()
    }

    pub const fn upscaler_lost(&self) -> Option<Lost> {
        self.painter.upscaler_lost()
    }

    pub const fn made_whole(&self) -> &MadeWhole {
        self.painter.made_whole()
    }

    pub const fn reconstructed_by(&self) -> ReconstructedBy {
        self.painter.reconstructed_by()
    }

    pub fn vendor(&self) -> Vendor {
        self.gpu.vendor()
    }

    pub fn generate_with(&mut self, folder: &Path) -> Result<()> {
        let generator = Generator::open(self.gpu.device(), folder)?;

        self.painter.generate_with(Some(generator));

        Ok(())
    }

    pub fn generate_no_frames(&mut self) {
        self.painter.generate_with(None);
    }

    pub fn generated_by(&self) -> Option<&str> {
        self.painter.generated_by()
    }

    pub const fn pictures_a_frame(&self) -> u32 {
        self.following.pictures_a_frame
    }

    pub const fn frames_generated(&self) -> u64 {
        self.following.generated
    }

    fn fit(&mut self) -> Result<()> {
        if !self.stale && self.wanted == self.swapchain.size() {
            return Ok(());
        }

        self.swapchain
            .remade(self.wanted, self.presents, self.carries)?;
        self.stale = false;

        let gives_way = self.swapchain.presents() != self.presents;

        if gives_way && !self.gave_way {
            tracing::warn!(
                asked = ?self.presents,
                "this display is not presented to so; every picture is shown in its turn"
            );
        }

        self.gave_way = gives_way;

        let canvas = self.swapchain.canvas();

        if !self.shown.fits(&canvas) {
            self.shown = shown_into(&canvas)?;
            self.developed = Developing::onto(&canvas)?;
        }

        self.layer.fits(&canvas)
    }

    pub fn draw(&mut self, showing: Showing<'_>) -> Result<Drawn> {
        self.draw_under(showing, None)
    }

    pub fn draw_under(&mut self, showing: Showing<'_>, cover: Option<&Cover<'_>>) -> Result<Drawn> {
        let _draws = span("draw the frame");
        let likeness = self.likenesses.take_what_is_wanted();

        self.waited = Duration::ZERO;
        self.run_drawn = None;

        self.is_ready_for_worlds()?;

        if self.wanted.width == 0 || self.wanted.height == 0 {
            return Ok(Drawn::Skipped);
        }

        self.fit()?;
        self.swapchain.begins_submitting()?;

        let whole = self.swapchain.size();
        let bare = Cover {
            world_in: Area::whole(whole),
            overlays: &[],
            outlines: Outlines::default(),
            helped: None,
            glances: &[],
        };
        let asked = cover;

        let cover =
            asked.filter(|cover| self.peeks_at.is_some() || cover.changes_what_is_seen(whole));
        let world_in = cover.map_or(Area::whole(whole), |cover| cover.world_in);
        let size = world_in.size;

        let mut pointing = None;
        let mut looked_for: &[Sight] = &[];
        let mut lowered_along: Option<&Plumbs> = None;
        let mut standing = None;
        let nobody = Eyes::new();
        let mut others = &nobody;

        let (mut seen, backdrop) = match showing {
            Showing::World(_) if world_in.is_empty() => (None, Backdrop::Nothing),

            Showing::World(seen) => {
                let Seen {
                    world,
                    eye,
                    others: beside,
                    shot,
                    points_at,
                    sights,
                    plumbs,
                } = *seen;

                beside.hear_as_does(eye);
                beside.see(
                    &mut Onlooking {
                        painter: &mut self.painter,
                        developed: &self.underneath.developed,
                        world,
                        device: self.gpu.device(),
                        pixels: &self.pixels,
                    },
                    asked.map_or(&[], |cover| cover.glances),
                )?;
                others = beside;

                let readied = self.painter.readied(world, eye, &Shot { size, ..shot })?;

                pointing = points_at;
                looked_for = sights;
                lowered_along = plumbs;
                standing = Some(shot.scene.placings);

                (Some((world, eye, readied)), Backdrop::Pattern)
            }

            Showing::Pattern => (None, Backdrop::Pattern),
            Showing::Waiting { since } => (None, Backdrop::Waiting { since }),
            Showing::Footage(footage) => (None, Backdrop::Footage(footage.screened(size))),
        };
        let generates = self.swapchain.presents() == Presents::InTurn
            && seen
                .as_ref()
                .is_some_and(|(_, eye, _)| eye.lasting.generation().is_some());
        let cover = if generates {
            Some(asked.unwrap_or(&bare))
        } else {
            cover
        };

        let bits = self.swapchain.bits_of_a_channel();
        let asked_for_an_image = Instant::now();
        let acquired = {
            let _waits = waiting("wait for the display");

            self.swapchain.acquire(LONGEST_WAIT_FOR_AN_IMAGE)?
        };

        self.waited = asked_for_an_image.elapsed();

        let frame = match acquired {
            Acquired::Frame(frame) => frame,
            Acquired::NotReady => return Ok(Drawn::Skipped),

            Acquired::OutOfDate => {
                self.stale = true;

                return Ok(Drawn::Skipped);
            }
        };
        let (mut graph, screen) =
            Graph::presenting(if generates { frame.generated() } else { frame });

        self.frames = self.frames.wrapping_add(1);

        let display = seen
            .as_ref()
            .and_then(|(_, _, readied)| readied.display(&self.pixels))
            .unwrap_or(self.display)
            .dithered_in(bits, self.frames);
        let grain = seen.as_ref().map_or(0.0, |(_, _, readied)| readied.grain());

        let (into, display_under, developed, shown_through) = match cover {
            None => (
                screen,
                display.grained(grain, self.frames),
                &self.developed,
                &self.shown,
            ),

            Some(_) => (
                graph.picture(at_least_a_pixel(size), LIGHT),
                unsignalled(&display),
                &self.underneath.developed,
                &self.underneath.shown,
            ),
        };

        let declares = span("declare the passes");
        let mut reading = None;
        let mut away = None;
        let mut silhouettes = None;
        let mut asked = None;
        let mut lowered = None;
        let mut likened = None;
        let mut handed = None;

        let under = if let Some((world, eye, readied)) = &seen {
            let painted = self.painter.painted(&mut graph, world, eye, readied)?;

            away = Some(painted.away);
            handed = painted.handed;
            silhouettes = cover.zip(standing).and_then(|(cover, placings)| {
                self.painter
                    .silhouettes(&mut graph, world, (readied, placings), &cover.outlines)
            });

            reading = pointing.map(|at| self.painter.found(&mut graph, &painted, at, size));
            asked = self.sights.looks(&mut graph, painted.away, looked_for);
            lowered = lowered_along.and_then(|plumbs| {
                self.plumbed
                    .lowers(&mut graph, world, (readied, painted.structure), plumbs)
            });

            likened = likeness.and_then(|pixels| {
                self.likenesses
                    .likens(&mut graph, &painted, (*world, readied), &pixels)
            });

            developed.developed(
                &mut graph,
                into,
                &painted,
                (*world, readied),
                &display_under,
            )
        } else {
            let blank = graph.picture(at_least_a_pixel(size), WORKING);

            let working = match backdrop {
                Backdrop::Pattern | Backdrop::Nothing => {
                    let pattern = Pattern {
                        headroom: self.display.headroom,
                    };

                    graph.fill(blank, &self.pattern, &pattern.bytes()).picture()
                }

                Backdrop::Waiting { since } => {
                    let waiting = Waiting {
                        seconds: since.as_secs_f32(),
                        across_over_down: size.width as f32 / size.height.max(1) as f32,
                    };

                    graph.fill(blank, &self.waiting, &waiting.bytes()).picture()
                }

                Backdrop::Footage(screened) => {
                    screened_onto(&mut graph, blank, &self.screened, &screened)
                }
            };

            graph
                .fill(into, shown_through, &display_under.bytes())
                .reads(shown::bound::WORKING, working)
                .picture()
        };

        let mut following = None;

        if let Some(cover) = cover {
            let beneath = Under {
                world: under,
                away,
                silhouettes,
            };
            let inked = self.layer.inks(
                &mut graph,
                cover,
                &beneath,
                (whole, others, self.pixels.primaries),
            )?;
            let world = self
                .peeks_at
                .and_then(|spot| {
                    self.peeks.over(
                        &mut graph,
                        &spot,
                        (under, at_least_a_pixel(size)),
                        &display_under,
                    )
                })
                .unwrap_or(under);
            let generated = seen
                .as_ref()
                .filter(|_| generates)
                .and_then(|(_, eye, readied)| {
                    let generation = eye.lasting.generation()?;
                    let handed = handed?;
                    let view = readied.view();
                    let from = Generable {
                        shown: world,
                        depth: handed.depth,
                        motion: handed.motion,
                    };

                    let told = Generated {
                        upscaled: handed.upscaled,
                        brightest: display_under.signal_of_peak,
                        forward: view.toward.to_array(),
                        up: view.up.to_array(),
                        right: view.toward.cross(view.up).normalize_or_zero().to_array(),
                    };
                    let blank = graph.picture(at_least_a_pixel(size), LIGHT);

                    Some(graph.generate(generation, from, blank, told))
                });

            self.layer.lays(
                &mut graph,
                cover,
                (generated.unwrap_or(world), inked),
                screen,
                (
                    &self.pixels,
                    self.display
                        .dithered_in(bits, self.frames)
                        .grained(grain, self.frames),
                ),
            )?;

            if generates {
                graph.keep_picture(world, &self.following.world);
                graph.keep_picture(inked, &self.following.inked);
                self.following.grain = grain;
                following = Some(*cover);
            }
        }

        if self.accounts {
            graph.is_accounted_for();
        }

        drop(declares);

        let ran = self.recorder.run(graph)?;

        self.waited += ran.waited();
        self.run_drawn = Some(ran.run());
        self.timed.clear();
        self.timed.extend_from_slice(self.recorder.timed());
        self.timed.extend(others.took());

        self.sights.hears(asked, self.recorder.landed());
        self.plumbed
            .hears(lowered, self.recorder.landed(), |instance| {
                let (_, _, readied) = seen.as_ref()?;

                readied.whose(standing?, instance)
            });
        self.likenesses.hears(likened, self.recorder.landed());

        if let Some((world, ..)) = &seen {
            world.hears(self.recorder.landed());
        }

        self.stale = ran.presented() == Some(Presented::Stale);
        self.following.pictures_a_frame = 1;

        if let Some(cover) = following
            && ran.presented().is_some()
        {
            self.following.pictures_a_frame = 2;

            if self.follow_with_the_real_picture(&cover, (size, whole), bits)? {
                self.following.generated += 1;
            }
        }

        self.found = reading.and_then(|reading| {
            let [number, metres_ahead, across, up] = *ran.pixels(reading).first()?;
            let (_, _, readied) = seen.as_ref()?;

            Some(Found {
                whose: readied.whose(standing?, (number as u32).checked_sub(1)?)?,
                metres_ahead,
                facing: unfolded([across, up]),
            })
        });

        if let Some((_, eye, readied)) = seen.take() {
            eye.saw(readied);
        }

        Ok(Drawn::Presented)
    }
}

pub(crate) fn unfolded([across, up]: [f32; 2]) -> Vec3 {
    let ahead = 1.0 - across.abs() - up.abs();
    let under = (-ahead).max(0.0);

    Vec3::new(
        across - under.copysign(across),
        up - under.copysign(up),
        ahead,
    )
    .normalize_or(Vec3::Y)
}

pub(crate) fn screened_onto<'a>(
    graph: &mut Graph<'a>,
    blank: laurus_vk::Picture,
    through: &'a Pipeline,
    screened: &Screened,
) -> laurus_vk::Picture {
    graph
        .fill(blank, through, &screened.bytes())
        .samples_with(screened::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge)
        .picture()
}

impl Renderer {
    fn follow_with_the_real_picture(
        &mut self,
        cover: &Cover<'_>,
        (size, whole): (Size, Size),
        bits: Option<u32>,
    ) -> Result<bool> {
        let _follows = span("follow with the real picture");
        let asked_for_an_image = Instant::now();
        let acquired = {
            let _waits = waiting("wait for the display");

            self.swapchain.acquire(LONGEST_WAIT_FOR_AN_IMAGE)?
        };

        self.waited += asked_for_an_image.elapsed();

        let frame = match acquired {
            Acquired::Frame(frame) => frame,
            Acquired::NotReady => return Ok(false),

            Acquired::OutOfDate => {
                self.stale = true;

                return Ok(false);
            }
        };
        let (mut graph, screen) = Graph::presenting(frame);

        self.frames = self.frames.wrapping_add(1);

        let world = graph.picture_left_in(&self.following.world, at_least_a_pixel(size), LIGHT);
        let inked = graph.picture_left_in(&self.following.inked, whole, INK);

        if let Some(kept) = world.zip(inked) {
            self.layer.lays(
                &mut graph,
                cover,
                kept,
                screen,
                (
                    &self.pixels,
                    self.display
                        .dithered_in(bits, self.frames)
                        .grained(self.following.grain, self.frames),
                ),
            )?;
        }

        let ran = self.following.recorder.run(graph)?;

        self.waited += ran.waited();
        self.stale |= ran.presented() == Some(Presented::Stale);

        Ok(ran.presented().is_some())
    }
}

const fn at_least_a_pixel(size: Size) -> Size {
    Size {
        width: if size.width == 0 { 1 } else { size.width },
        height: if size.height == 0 { 1 } else { size.height },
    }
}

pub fn pattern_into(canvas: &Canvas) -> Result<Pipeline> {
    Ok(Pipeline::filling(
        canvas,
        &pattern::PROGRAM,
        &pattern::VERTEX_MAIN,
        &pattern::FRAGMENT_MAIN,
    )?)
}

pub fn waiting_into(canvas: &Canvas) -> Result<Pipeline> {
    Ok(Pipeline::filling(
        canvas,
        &waiting::PROGRAM,
        &waiting::VERTEX_MAIN,
        &waiting::FRAGMENT_MAIN,
    )?)
}

pub fn shown_into(canvas: &Canvas) -> Result<Pipeline> {
    Ok(Pipeline::filling(
        canvas,
        &shown::PROGRAM,
        &shown::VERTEX_MAIN,
        &shown::FRAGMENT_MAIN,
    )?)
}
