mod account;
mod clock;
mod placing;
mod plan;
mod recorder;
mod state;
mod trail;

use std::{iter, ptr, sync::Arc};

use laurus_platform::Size;

pub use self::{
    account::{
        Account, Barrier, Dropped, Fate, LaidOut, Life, Named, Origin, Point, Spot, Thing, Told,
        Touched, Weight, What,
    },
    clock::{Measured, Timed},
    placing::Lying,
    plan::Misdeclared,
    recorder::{Kept, Landed, Ran, Recorder},
};
use self::{
    clock::Clock,
    plan::{Declared, Version},
    recorder::Shape,
};
use crate::{
    binding::Sampler,
    error::{Error, Result},
    format::Format,
    heap::{Heap, Placed},
    ledger::Ledger,
    pipeline::{Compute, Pipeline, Raster},
    shader::Binding,
    structure::{BYTES_OF_AN_INSTANCE, Bending, Bottoms, Instance as Traced},
    swapchain::Frame,
    upscaled::{Generated, Upscaled},
    upscaler::{Generation, Upscaling},
};

const THE_FRAME: usize = 0;
const LEAST_INSTANCES: u32 = 64;
pub const BYTES_OF_A_WRITTEN_DRAW: u64 = 20;
pub const BYTES_OF_A_COUNT: u64 = 4;
const WORDS_OF_A_DISPATCH: u64 = 3;

#[derive(Clone, Copy, Debug)]
pub struct Picture(Version);

#[derive(Clone, Copy, Debug)]
pub struct Records(Version);

#[derive(Clone, Copy, Debug)]
pub struct Reading(usize);

#[derive(Clone, Copy, Debug)]
pub struct Structure(Version);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Over {
    Nothing,
    WhatIsThere,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Draw {
    pub first_index: u32,
    pub indices: u32,
    pub number: u32,
    pub times: u32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IndicesIn {
    Words,
    HalfWords,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Counted {
    pub first: u32,
    pub most: u32,
    pub count_at: u32,
    pub indices: IndicesIn,
}

struct AsCounted {
    draws: usize,
    counts: usize,
    each: Vec<Counted>,
}

impl Counted {
    const fn stays_within(&self, holds: u64, counts_held: u64) -> Result<()> {
        let Self {
            first,
            most,
            count_at,
            ..
        } = *self;

        if first as u64 + most as u64 > holds {
            Err(Error::MoreIsDrawnThanWasWritten { first, most, holds })
        } else if count_at as u64 >= counts_held {
            Err(Error::CountedPastTheEnd {
                at: count_at,
                holds: counts_held,
            })
        } else {
            Ok(())
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Clip {
    pub at: [u32; 2],
    pub size: Size,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Flat {
    pub corners: u32,
    pub number: u32,
    pub within: Clip,
}

#[derive(Clone, Copy, Debug)]
enum ReadInto {
    WhatRan(usize),
    WhatLands { named: u64 },
}

pub struct Bend<'a> {
    pub of: Option<&'a Bending>,
    pub into: Placed,
    pub over: Size,
    pub pushed: Vec<u8>,
    pub then: Vec<Then>,
}

pub struct Then {
    pub over: Size,
    pub pushed: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
pub struct Rendered {
    pub light: Picture,
    pub depth: Picture,
    pub motion: Picture,
}

#[derive(Clone, Copy, Debug)]
pub struct Generable {
    pub shown: Picture,
    pub depth: Picture,
    pub motion: Picture,
}

struct Generates<'a> {
    with: &'a Generation,
    generated: Generated,
    shown: usize,
    depth: usize,
    motion: usize,
    into: usize,
    rendered: Size,
    size: Size,
}

struct Upscales<'a> {
    with: &'a Upscaling,
    upscaled: Upscaled,
    light: usize,
    depth: usize,
    motion: usize,
    into: usize,
    rendered: Size,
    shown: Size,
}

enum Drawing<'a> {
    Indexed {
        indices: &'a Heap,
        draws: Vec<Draw>,
        as_counted: Option<AsCounted>,
    },
    Flat(Vec<Flat>),
}

#[derive(Clone, Debug)]
pub struct Shared(Arc<[u8]>);

impl Shared {
    pub fn of(bytes: &[u8]) -> Self {
        Self(Arc::from(bytes))
    }

    fn is(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

struct Onto {
    resource: usize,
    over: Over,
}

enum Bound<'a> {
    Sampled(usize),
    Stored { into: usize, builds_upon_it: bool },
    RecordsRead(usize),
    RecordsWritten { into: usize, builds_upon_them: bool },
    Bytes(Shared),
    Sampler(Sampler),
    Heap(&'a Heap),
    HeapWritten(&'a Heap),
    Ledger(&'a Ledger),
    Traced(usize),
}

enum Standing<'a> {
    Given(Vec<Traced<'a>>),
    Written {
        records: usize,
        count: u32,
        of: Vec<&'a Bottoms>,
    },
}

enum Does<'a> {
    Fill {
        into: usize,
        pipeline: &'a Pipeline,
    },
    Compute {
        pipeline: &'a Compute,
        over: Size,
    },
    ComputeAsWritten {
        pipeline: &'a Compute,
        groups: usize,
        at: u32,
    },
    Bend {
        pipeline: &'a Compute,
        bends: Vec<Bend<'a>>,
        into: usize,
        scratch: usize,
    },
    Raster {
        pipeline: &'a Raster,
        drawing: Drawing<'a>,
        onto: Vec<Onto>,
        depth: Option<Onto>,
        wiped: Vec<Clip>,
    },
    Build {
        into: usize,
        scratch: usize,
        standing: Standing<'a>,
    },
    Upscale(Box<Upscales<'a>>),
    Generate(Box<Generates<'a>>),
    Read {
        from: usize,
        into: ReadInto,
    },
}

struct Work<'a> {
    does: Does<'a>,
    pushed: Vec<u8>,
    bound: Vec<(Binding, Bound<'a>)>,
    after_what_was_bent: Option<usize>,
}

struct Left<'a> {
    version: Version,
    kept: &'a Kept,
    shape: Shape,
    stays: bool,
}

#[must_use]
#[derive(Default)]
pub struct Graph<'a> {
    declared: Declared<Shape>,
    works: Vec<Work<'a>>,
    frame: Option<Frame<'a>>,
    bent: Option<Version>,
    left: Vec<Left<'a>>,
    keeps: Vec<(Version, &'a Kept)>,
    readings: usize,
    is_accounted_for: bool,
    wrong: Option<Error>,
}

impl<'a> Graph<'a> {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn presenting(frame: Frame<'a>) -> (Self, Picture) {
        let mut graph = Self::new();

        let shown = Picture(graph.declared.lent());

        graph.frame = Some(frame);

        (graph, shown)
    }

    pub const fn is_accounted_for(&mut self) {
        self.is_accounted_for = true;
    }

    pub fn picture_at(&self, spot: &Spot) -> Option<(Picture, Size, Format)> {
        let (pass, work) = self
            .works
            .iter()
            .enumerate()
            .filter(|(_, work)| work.name() == spot.pass)
            .nth(spot.nth)?;
        let touch = work
            .uses()
            .into_iter()
            .find(|touch| touch.used.writes && work.word_of(touch.through) == spot.through)?;

        let version = self
            .declared
            .written_by(pass)
            .map(|write| write.makes)
            .find(|made| made.resource() == touch.resource)?;
        let Some(Shape::Picture { format, size }) = self.declared.shape_of(version) else {
            return None;
        };

        Some((Picture(version), *size, *format))
    }

    fn heard<T>(&mut self, said: Result<T>) -> Option<T> {
        match said {
            Ok(value) => Some(value),

            Err(wrong) => {
                self.wrong.get_or_insert(wrong);

                None
            }
        }
    }

    pub fn picture(&mut self, size: Size, format: Format) -> Picture {
        if size.width == 0 || size.height == 0 {
            self.wrong.get_or_insert(Error::EmptyPicture {
                width: size.width,
                height: size.height,
            });
        }

        Picture(self.declared.transient(Shape::Picture { format, size }))
    }

    pub fn records(&mut self, bytes: u64) -> Records {
        if bytes == 0 {
            self.wrong.get_or_insert(Error::NoRecords);
        }

        Records(self.declared.transient(Shape::Records { bytes }))
    }

    fn left_in(&mut self, kept: &'a Kept, shape: Shape, stays: bool) -> Option<Version> {
        let already = self
            .left
            .iter()
            .find(|left| ptr::eq(left.kept, kept))
            .map(|left| (left.version, left.shape == shape && left.stays == stays));

        match already {
            Some((version, is_the_same)) => is_the_same.then_some(version),

            None if kept.holds(shape) => {
                let version = if stays {
                    self.declared.staying()
                } else {
                    self.declared.left_by_an_earlier_graph()
                };

                self.left.push(Left {
                    version,
                    kept,
                    shape,
                    stays,
                });

                Some(version)
            }

            None => None,
        }
    }

    pub fn picture_left_in(
        &mut self,
        kept: &'a Kept,
        size: Size,
        format: Format,
    ) -> Option<Picture> {
        self.left_in(kept, Shape::Picture { format, size }, false)
            .map(Picture)
    }

    pub fn picture_staying_in(
        &mut self,
        kept: &'a Kept,
        size: Size,
        format: Format,
    ) -> Option<Picture> {
        self.left_in(kept, Shape::Picture { format, size }, true)
            .map(Picture)
    }

    pub fn records_left_in(&mut self, kept: &'a Kept, bytes: u64) -> Option<Records> {
        self.left_in(kept, Shape::Records { bytes }, false)
            .map(Records)
    }

    pub fn records_staying_in(&mut self, kept: &'a Kept, bytes: u64) -> Option<Records> {
        self.left_in(kept, Shape::Records { bytes }, true)
            .map(Records)
    }

    fn keep(&mut self, version: Version, kept: &'a Kept) {
        let twice = self.keeps.iter().any(|(_, other)| ptr::eq(*other, kept));
        let said = if twice {
            Err(Error::KeptTwice)
        } else if self.declared.is_lent(version) {
            Err(Error::FrameNotRead)
        } else {
            self.declared
                .keeps(version)
                .map_err(|why| Error::Misdeclared { why })
        };

        if self.heard(said).is_some() {
            self.keeps.push((version, kept));
        }
    }

    pub fn keep_picture(&mut self, picture: Picture, kept: &'a Kept) {
        self.keep(picture.0, kept);
    }

    pub fn keep_records(&mut self, records: Records, kept: &'a Kept) {
        self.keep(records.0, kept);
    }

    fn pass(&mut self, does: Does<'a>, pushed: &[u8], has_an_effect: bool) -> Pass<'_, 'a> {
        let index = self.declared.pass(has_an_effect);

        self.works.push(Work {
            does,
            pushed: pushed.to_vec(),
            bound: Vec::new(),
            after_what_was_bent: None,
        });

        Pass { graph: self, index }
    }

    fn is_filled_through(&self, into: Picture, pipeline: &Pipeline) -> Result<()> {
        let format = match &self.frame {
            Some(frame) if self.declared.is_lent(into.0) => Some(frame.format()),
            _ => match self.declared.shape_of(into.0) {
                Some(Shape::Picture { format, .. }) => Some(format.in_vulkan()),
                _ => None,
            },
        };

        if format.is_some_and(|format| !pipeline.draws_into(format)) {
            return Err(Error::PipelineOfAnotherFormat);
        }

        Ok(())
    }

    pub fn fill(
        &mut self,
        into: Picture,
        pipeline: &'a Pipeline,
        pushed: &[u8],
    ) -> Filling<'_, 'a> {
        let said = self
            .is_filled_through(into, pipeline)
            .and_then(|()| pipeline.laid().takes(pushed));

        self.heard(said);

        let mut pass = self.pass(
            Does::Fill {
                into: into.0.resource(),
                pipeline,
            },
            pushed,
            false,
        );

        let filled = pass.replaced(into.0).map_or(into, Picture);

        Filling { pass, filled }
    }

    pub fn compute(&mut self, pipeline: &'a Compute, over: Size, pushed: &[u8]) -> Pass<'_, 'a> {
        let said = pipeline.laid().takes(pushed);

        self.heard(said);
        self.pass(Does::Compute { pipeline, over }, pushed, false)
    }

    pub fn compute_as_written(
        &mut self,
        pipeline: &'a Compute,
        (groups, at): (Records, u32),
        pushed: &[u8],
    ) -> Pass<'_, 'a> {
        let holds = self.holds(groups, BYTES_OF_A_COUNT);
        let said = pipeline.laid().takes(pushed).and_then(|()| {
            if pipeline.launches() {
                Err(Error::LaunchedAsWritten)
            } else if u64::from(at) + WORDS_OF_A_DISPATCH > holds {
                Err(Error::DispatchedPastTheEnd { at, holds })
            } else {
                Ok(())
            }
        });

        self.heard(said);

        let mut pass = self.pass(
            Does::ComputeAsWritten {
                pipeline,
                groups: groups.0.resource(),
                at,
            },
            pushed,
            false,
        );

        pass.read(groups.0);

        pass
    }

    fn upscaled_sizes(&self, rendered: Rendered, into: Picture) -> Result<(Size, Size)> {
        let size_of = |picture: Picture, wanted: Format| match self.declared.shape_of(picture.0) {
            Some(Shape::Picture { format, size }) if *format == wanted => Some(*size),
            _ => None,
        };
        let sizes = [
            size_of(rendered.light, Format::FourHalves),
            size_of(rendered.depth, Format::OneFloat),
            size_of(rendered.motion, Format::TwoHalves),
        ];

        match (sizes, size_of(into, Format::FourHalves)) {
            ([Some(light), Some(depth), Some(motion)], Some(shown))
                if light == depth && light == motion =>
            {
                Ok((light, shown))
            }

            _ => Err(Error::NotUpscaledFrom),
        }
    }

    pub fn upscale(
        &mut self,
        with: &'a Upscaling,
        from: Rendered,
        into: Picture,
        upscaled: Upscaled,
    ) -> Picture {
        let said = self.upscaled_sizes(from, into);
        let Some((rendered, shown)) = self.heard(said) else {
            return into;
        };

        let mut pass = self.pass(
            Does::Upscale(Box::new(Upscales {
                with,
                upscaled,
                light: from.light.0.resource(),
                depth: from.depth.0.resource(),
                motion: from.motion.0.resource(),
                into: into.0.resource(),
                rendered,
                shown,
            })),
            &[],
            false,
        );

        for read in [from.light, from.depth, from.motion] {
            pass.read(read.0);
        }

        pass.replaced(into.0).map_or(into, Picture)
    }

    fn generated_sizes(&self, from: Generable, into: Picture) -> Result<(Size, Size)> {
        let size_of = |picture: Picture, wanted: Format| match self.declared.shape_of(picture.0) {
            Some(Shape::Picture { format, size }) if *format == wanted => Some(*size),
            _ => None,
        };
        let sizes = [
            size_of(from.shown, Format::FourHalves),
            size_of(into, Format::FourHalves),
            size_of(from.depth, Format::OneFloat),
            size_of(from.motion, Format::TwoHalves),
        ];

        match sizes {
            [Some(shown), Some(output), Some(depth), Some(motion)]
                if shown == output && depth == motion =>
            {
                Ok((depth, shown))
            }

            _ => Err(Error::NotGeneratedFrom),
        }
    }

    pub fn generate(
        &mut self,
        with: &'a Generation,
        from: Generable,
        into: Picture,
        generated: Generated,
    ) -> Picture {
        let said = self.generated_sizes(from, into);
        let Some((rendered, size)) = self.heard(said) else {
            return into;
        };

        let mut pass = self.pass(
            Does::Generate(Box::new(Generates {
                with,
                generated,
                shown: from.shown.0.resource(),
                depth: from.depth.0.resource(),
                motion: from.motion.0.resource(),
                into: into.0.resource(),
                rendered,
                size,
            })),
            &[],
            false,
        );

        for read in [from.shown, from.depth, from.motion] {
            pass.read(read.0);
        }

        pass.replaced(into.0).map_or(into, Picture)
    }

    pub fn bend(
        &mut self,
        pipeline: &'a Compute,
        (binding, heap): (Binding, &'a Heap),
        bends: Vec<Bend<'a>>,
    ) -> Pass<'_, 'a> {
        let said = if self.bent.is_some() {
            Err(Error::BentTwice)
        } else {
            bends
                .iter()
                .flat_map(|bend| {
                    let then = bend.then.iter().map(|then| &then.pushed);

                    iter::once(&bend.pushed).chain(then)
                })
                .try_for_each(|pushed| pipeline.laid().takes(pushed))
        };

        self.heard(said);

        let bytes: u64 = bends
            .iter()
            .filter_map(|bend| Some(bend.of?.scratch()))
            .sum();
        let straight = self.declared.transient(Shape::Bent);
        let scratch = self.declared.transient(Shape::ScratchToBend {
            bytes: bytes.next_power_of_two(),
        });

        let mut pass = self.pass(
            Does::Bend {
                pipeline,
                bends,
                into: straight.resource(),
                scratch: scratch.resource(),
            },
            &[],
            false,
        );

        let bent = pass.replaced(straight);

        pass.replaced(scratch);

        pass.bind(binding, Bound::HeapWritten(heap));
        pass.graph.bent = bent;

        pass
    }

    pub fn raster(
        &mut self,
        pipeline: &'a Raster,
        indices: &'a Heap,
        draws: Vec<Draw>,
        pushed: &[u8],
    ) -> Pass<'_, 'a> {
        self.drawn(
            pipeline,
            Drawing::Indexed {
                indices,
                draws,
                as_counted: None,
            },
            pushed,
        )
    }

    pub fn raster_flat(
        &mut self,
        pipeline: &'a Raster,
        draws: Vec<Flat>,
        pushed: &[u8],
    ) -> Pass<'_, 'a> {
        self.drawn(pipeline, Drawing::Flat(draws), pushed)
    }

    fn drawn(&mut self, pipeline: &'a Raster, drawing: Drawing<'a>, pushed: &[u8]) -> Pass<'_, 'a> {
        let said = pipeline.laid().takes(pushed);

        self.heard(said);
        self.pass(
            Does::Raster {
                pipeline,
                drawing,
                onto: Vec::new(),
                depth: None,
                wiped: Vec::new(),
            },
            pushed,
            false,
        )
    }

    pub fn structure(&mut self, instances: Vec<Traced<'a>>) -> Structure {
        let count = u32::try_from(instances.len()).unwrap_or(u32::MAX);

        self.built_over(count, Standing::Given(instances), None)
    }

    pub fn structure_of_records(
        &mut self,
        records: Records,
        count: u32,
        of: Vec<&'a Bottoms>,
    ) -> Structure {
        let holds = self.holds(records, BYTES_OF_AN_INSTANCE as u64);

        if u64::from(count) > holds {
            self.wrong
                .get_or_insert(Error::MoreStandThanWereWritten { count, holds });
        }

        self.built_over(
            count,
            Standing::Written {
                records: records.0.resource(),
                count,
                of,
            },
            Some(records.0),
        )
    }

    fn built_over(
        &mut self,
        count: u32,
        standing: Standing<'a>,
        reads: Option<Version>,
    ) -> Structure {
        let most = count
            .max(LEAST_INSTANCES)
            .checked_next_power_of_two()
            .unwrap_or(u32::MAX);
        let unbuilt = self.declared.transient(Shape::Structure { most });
        let scratch = self.declared.transient(Shape::ScratchToBuild { most });

        let mut pass = self.pass(
            Does::Build {
                into: unbuilt.resource(),
                scratch: scratch.resource(),
                standing,
            },
            &[],
            false,
        );

        if let Some(records) = reads {
            pass.read(records);
        }

        pass.waits_for_what_is_bent();
        pass.replaced(scratch);

        Structure(pass.replaced(unbuilt).unwrap_or(unbuilt))
    }

    fn read_version(&mut self, from: Version, into: ReadInto) {
        if self.declared.is_lent(from) {
            self.wrong.get_or_insert(Error::FrameNotRead);
        }

        let mut pass = self.pass(
            Does::Read {
                from: from.resource(),
                into,
            },
            &[],
            true,
        );

        pass.read(from);
    }

    fn read_now(&mut self, from: Version) -> Reading {
        let reading = self.readings;

        self.readings += 1;
        self.read_version(from, ReadInto::WhatRan(reading));

        Reading(reading)
    }

    pub fn read(&mut self, from: Picture) -> Reading {
        self.read_now(from.0)
    }

    pub fn read_once_it_lands(&mut self, from: Picture, named: u64) {
        self.read_version(from.0, ReadInto::WhatLands { named });
    }

    pub fn read_records(&mut self, from: Records) -> Reading {
        self.read_now(from.0)
    }

    pub fn read_records_once_they_land(&mut self, from: Records, named: u64) {
        self.read_version(from.0, ReadInto::WhatLands { named });
    }

    fn holds(&self, records: Records, bytes_of_one: u64) -> u64 {
        match self.declared.shape_of(records.0) {
            Some(Shape::Records { bytes }) => bytes / bytes_of_one,
            _ => 0,
        }
    }
}

pub struct Pass<'g, 'a> {
    graph: &'g mut Graph<'a>,
    index: usize,
}

impl<'a> Pass<'_, 'a> {
    fn heard<T>(&mut self, said: std::result::Result<T, Misdeclared>) -> Option<T> {
        self.graph
            .heard(said.map_err(|why| Error::Misdeclared { why }))
    }

    fn read(&mut self, version: Version) {
        let said = self.graph.declared.reads(self.index, version);

        self.heard(said);
    }

    fn waits_for_what_is_bent(&mut self) {
        let Some(bent) = self.graph.bent else {
            return;
        };

        if let Some(work) = self.graph.works.get_mut(self.index)
            && work.after_what_was_bent.replace(bent.resource()).is_none()
        {
            self.read(bent);
        }
    }

    fn replaced(&mut self, version: Version) -> Option<Version> {
        let said = self.graph.declared.replaces(self.index, version);

        self.heard(said)
    }

    fn built_upon(&mut self, version: Version) -> Option<Version> {
        let said = self.graph.declared.builds_upon(self.index, version);

        self.heard(said)
    }

    fn bind(&mut self, binding: Binding, bound: Bound<'a>) {
        if let Some(work) = self.graph.works.get_mut(self.index) {
            work.bound.push((binding, bound));
        }
    }

    pub fn reads(&mut self, binding: Binding, picture: Picture) -> &mut Self {
        if self.graph.declared.is_lent(picture.0) {
            self.graph.wrong.get_or_insert(Error::FrameNotRead);
        }

        self.read(picture.0);
        self.bind(binding, Bound::Sampled(picture.0.resource()));

        self
    }

    pub fn reads_records(&mut self, binding: Binding, records: Records) -> &mut Self {
        self.read(records.0);
        self.bind(binding, Bound::RecordsRead(records.0.resource()));

        self
    }

    pub fn is_given(&mut self, binding: Binding, bytes: &[u8]) -> &mut Self {
        self.shares(binding, &Shared::of(bytes))
    }

    pub fn shares(&mut self, binding: Binding, bytes: &Shared) -> &mut Self {
        self.bind(binding, Bound::Bytes(bytes.clone()));

        self
    }

    pub fn reads_ledger(&mut self, binding: Binding, ledger: &'a Ledger) -> &mut Self {
        self.bind(binding, Bound::Ledger(ledger));

        self
    }

    pub fn samples_with(&mut self, binding: Binding, sampler: Sampler) -> &mut Self {
        self.bind(binding, Bound::Sampler(sampler));

        self
    }

    pub fn reads_heap(&mut self, binding: Binding, heap: &'a Heap) -> &mut Self {
        self.waits_for_what_is_bent();
        self.bind(binding, Bound::Heap(heap));

        self
    }

    pub fn traces(&mut self, binding: Binding, structure: Structure) -> &mut Self {
        self.waits_for_what_is_bent();
        self.read(structure.0);
        self.bind(binding, Bound::Traced(structure.0.resource()));

        self
    }

    pub fn draws_as_counted(
        &mut self,
        draws: Records,
        counts: Records,
        each: &[Counted],
    ) -> &mut Self {
        let holds = self.graph.holds(draws, BYTES_OF_A_WRITTEN_DRAW);
        let counts_held = self.graph.holds(counts, BYTES_OF_A_COUNT);

        for counted in each {
            self.graph.heard(counted.stays_within(holds, counts_held));
        }

        if let Some(Work {
            does:
                Does::Raster {
                    drawing: Drawing::Indexed { as_counted, .. },
                    ..
                },
            ..
        }) = self.graph.works.get_mut(self.index)
        {
            let had = as_counted.replace(AsCounted {
                draws: draws.0.resource(),
                counts: counts.0.resource(),
                each: each.to_vec(),
            });

            if had.is_some() {
                self.graph.wrong.get_or_insert(Error::CountedTwice);
            }
        } else {
            self.graph.wrong.get_or_insert(Error::DrawsNothing);
        }

        self.read(draws.0);
        self.read(counts.0);

        self
    }

    fn drawn_over(&mut self, picture: Picture, over: Over) -> Option<Version> {
        match over {
            Over::Nothing => self.replaced(picture.0),
            Over::WhatIsThere => self.built_upon(picture.0),
        }
    }

    pub fn draws_onto(&mut self, picture: Picture, over: Over) -> Picture {
        if let Some(Work {
            does: Does::Raster { onto, .. },
            ..
        }) = self.graph.works.get_mut(self.index)
        {
            onto.push(Onto {
                resource: picture.0.resource(),
                over,
            });
        } else {
            self.graph.wrong.get_or_insert(Error::DrawsNothing);
        }

        self.drawn_over(picture, over).map_or(picture, Picture)
    }

    pub fn tests_depth_in(&mut self, picture: Picture, over: Over) -> Picture {
        if let Some(Work {
            does: Does::Raster { depth, .. },
            ..
        }) = self.graph.works.get_mut(self.index)
        {
            *depth = Some(Onto {
                resource: picture.0.resource(),
                over,
            });
        } else {
            self.graph.wrong.get_or_insert(Error::DrawsNothing);
        }

        self.drawn_over(picture, over).map_or(picture, Picture)
    }

    pub fn wipes_the_depth_within(&mut self, clips: Vec<Clip>) -> &mut Self {
        if let Some(Work {
            does: Does::Raster { wiped, .. },
            ..
        }) = self.graph.works.get_mut(self.index)
        {
            *wiped = clips;
        } else {
            self.graph.wrong.get_or_insert(Error::DrawsNothing);
        }

        self
    }

    fn stores(&mut self, binding: Binding, picture: Picture, builds_upon_it: bool) {
        if self.graph.declared.is_lent(picture.0) {
            self.graph.wrong.get_or_insert(Error::FrameOnlyDrawnInto);
        }

        self.bind(
            binding,
            Bound::Stored {
                into: picture.0.resource(),
                builds_upon_it,
            },
        );
    }

    pub fn writes(&mut self, binding: Binding, picture: Picture) -> Picture {
        self.stores(binding, picture, false);
        self.replaced(picture.0).map_or(picture, Picture)
    }

    pub fn writes_upon(&mut self, binding: Binding, picture: Picture) -> Picture {
        self.stores(binding, picture, true);
        self.built_upon(picture.0).map_or(picture, Picture)
    }

    pub fn writes_records(&mut self, binding: Binding, records: Records) -> Records {
        self.bind(
            binding,
            Bound::RecordsWritten {
                into: records.0.resource(),
                builds_upon_them: false,
            },
        );
        self.replaced(records.0).map_or(records, Records)
    }

    pub fn writes_upon_records(&mut self, binding: Binding, records: Records) -> Records {
        self.bind(
            binding,
            Bound::RecordsWritten {
                into: records.0.resource(),
                builds_upon_them: true,
            },
        );
        self.built_upon(records.0).map_or(records, Records)
    }
}

pub struct Filling<'g, 'a> {
    pass: Pass<'g, 'a>,
    filled: Picture,
}

impl<'a> Filling<'_, 'a> {
    pub const fn picture(&self) -> Picture {
        self.filled
    }

    pub fn reads(&mut self, binding: Binding, picture: Picture) -> &mut Self {
        self.pass.reads(binding, picture);

        self
    }

    pub fn reads_records(&mut self, binding: Binding, records: Records) -> &mut Self {
        self.pass.reads_records(binding, records);

        self
    }

    pub fn is_given(&mut self, binding: Binding, bytes: &[u8]) -> &mut Self {
        self.pass.is_given(binding, bytes);

        self
    }

    pub fn samples_with(&mut self, binding: Binding, sampler: Sampler) -> &mut Self {
        self.pass.samples_with(binding, sampler);

        self
    }

    pub fn reads_heap(&mut self, binding: Binding, heap: &'a Heap) -> &mut Self {
        self.pass.reads_heap(binding, heap);

        self
    }
}
