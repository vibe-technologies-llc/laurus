use std::{collections::BTreeMap, sync::Arc, time::Duration};

use laurus_color::ImageDescription;
use laurus_core::span;
use laurus_platform::Size;
use laurus_vk::{Device, Graph, Kept, Picture, Recorder, Timed};

use crate::{
    culling::Culls,
    developing::Developing,
    error::{Error, Result},
    eye::{Eye, Shot},
    lens::{Lens, Shutter},
    overlay::{LIGHT, unsignalled},
    painter::Painter,
    probes::Probes,
    shaders,
    world::World,
};

const FRAMES_KEPT_WHILE_UNASKED: u32 = 60;
const OTHER_EYES: &str = "other eyes";

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub struct EyeId(pub u64);

#[derive(Clone, Copy)]
pub struct Glance<'a> {
    pub eye: EyeId,
    pub world: Option<&'a World>,
    pub shot: Shot<'a>,
    pub one_frame_in: u32,
    pub rests_after: Option<u32>,
}

#[derive(Default)]
pub struct Eyes {
    of: BTreeMap<EyeId, Open>,
    drawn: u32,
    culls: Option<Culls>,
    probes: Arc<Probes>,
}

#[derive(Default)]
struct Open {
    eye: Eye,
    recorder: Option<Recorder>,
    shown: Kept,
    drawn: Option<Drawn>,
    waited: u32,
    unasked: u32,
    passed: Duration,
    is_back: bool,
    has_its_turn: bool,
}

#[derive(Clone, Copy, PartialEq)]
struct Drawn {
    size: Size,
    pixels: ImageDescription,
    grade: Option<shaders::Grade>,
    lens: Option<Lens>,
    shutter: Option<Shutter>,
}

pub(crate) struct Onlooking<'a> {
    pub painter: &'a mut Painter,
    pub developed: &'a Developing,
    pub world: &'a World,
    pub device: &'a Device,
    pub pixels: &'a ImageDescription,
}

impl Eyes {
    pub fn new() -> Self {
        Self::default()
    }

    pub const fn culls(&mut self, culls: Culls) {
        self.culls = Some(culls);
    }

    pub const fn drawn(&self) -> u32 {
        self.drawn
    }

    pub fn timed(&self) -> impl Iterator<Item = (EyeId, &[Timed])> {
        self.of.iter().filter_map(|(eye, open)| {
            (open.waited == 0).then_some(())?;

            Some((*eye, open.recorder.as_ref()?.timed()))
        })
    }

    pub fn took(&self) -> Option<Timed> {
        (self.drawn > 0).then(|| Timed {
            pass: OTHER_EYES,
            took: self
                .timed()
                .flat_map(|(_, timed)| timed)
                .map(|timed| timed.took)
                .sum(),
        })
    }

    pub(crate) fn hear_as_does(&mut self, eye: &Eye) {
        if !Arc::ptr_eq(&self.probes, &eye.probes) {
            self.probes = Arc::clone(&eye.probes);
        }
    }

    pub(crate) fn seen_by<'a>(&'a self, graph: &mut Graph<'a>, eye: EyeId) -> Option<Picture> {
        let open = self.of.get(&eye)?;

        graph.picture_left_in(&open.shown, open.drawn?.size, LIGHT)
    }

    pub(crate) fn see(&mut self, by: &mut Onlooking<'_>, glances: &[Glance<'_>]) -> Result<()> {
        self.drawn = 0;
        self.of.retain(|eye, open| {
            let is_asked = glances.iter().any(|glance| glance.eye == *eye);

            open.is_back = is_asked && open.unasked > 0;
            open.unasked = if is_asked { 0 } else { open.unasked + 1 };
            open.unasked < FRAMES_KEPT_WHILE_UNASKED
        });

        for (turn, glance) in (0..).zip(glances) {
            let open = self.of.entry(glance.eye).or_default();

            open.eye.hears_as(&self.probes);

            if let Some(culls) = self.culls {
                open.eye.culls(culls);
            }

            if open.sees(by, glance, turn)? {
                self.drawn += 1;
            }
        }

        Ok(())
    }
}

impl Open {
    fn is_due(&mut self, glance: &Glance<'_>, pixels: &ImageDescription, turn: u32) -> bool {
        let one_in = glance.one_frame_in.max(1);

        self.passed = self.passed.saturating_add(glance.shot.since_the_last);
        self.waited += 1;

        if self.is_back || self.drawn.is_none_or(|drawn| drawn.pixels != *pixels) {
            return true;
        }

        if !self.has_its_turn {
            self.has_its_turn = true;
            self.waited += turn % one_in;
        }

        self.waited >= one_in
    }

    fn sees(&mut self, by: &mut Onlooking<'_>, glance: &Glance<'_>, turn: u32) -> Result<bool> {
        let size = glance.shot.size;

        if size.width == 0 || size.height == 0 || !self.is_due(glance, by.pixels, turn) {
            return Ok(false);
        }

        let _draws = span("draw what another eye sees");
        let shot = Shot {
            since_the_last: self.passed,
            ..glance.shot
        };
        let world = glance.world.unwrap_or(by.world);

        let readied = by.painter.readied_beside(world, &mut self.eye, &shot)?;
        let drawn = Drawn {
            size,
            pixels: *by.pixels,
            grade: readied.grade().copied(),
            lens: readied.lens().copied(),
            shutter: readied.shutter().copied(),
        };

        if self.drawn == Some(drawn)
            && glance
                .rests_after
                .is_some_and(|frames| readied.settled >= frames)
        {
            return Ok(false);
        }

        let recorder = match &mut self.recorder {
            Some(recorder) => recorder,
            None => self.recorder.insert(Recorder::new(by.device)?),
        };
        let display = readied.display(by.pixels).ok_or(Error::NoDisplay)?;

        let mut graph = Graph::new();

        let painted = by.painter.painted(&mut graph, world, &self.eye, &readied)?;
        let blank = graph.picture(size, LIGHT);

        let seen = by.developed.developed(
            &mut graph,
            blank,
            &painted,
            (world, &readied),
            &unsignalled(&display),
        );

        graph.keep_picture(seen, &self.shown);
        recorder.run(graph)?;

        world.hears(recorder.landed());
        self.eye.saw(readied);
        self.drawn = Some(drawn);
        self.waited = 0;
        self.passed = Duration::ZERO;

        Ok(true)
    }
}
