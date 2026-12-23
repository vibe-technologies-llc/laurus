mod written;

use std::{fmt, time::Duration};

use ash::vk;
use laurus_platform::Size;

pub use self::written::Weight;
pub use super::plan::{Dropped, Life, Origin};
use super::{
    Work,
    clock::Timed,
    placing::Lying,
    plan::{Declared, Plan, Version},
    recorder::Shape,
    state::Moved,
};
use crate::format::Format;

const POINTS: [(Point, vk::PipelineStageFlags2); 9] = [
    (Point::Indirect, vk::PipelineStageFlags2::DRAW_INDIRECT),
    (Point::Vertex, vk::PipelineStageFlags2::VERTEX_SHADER),
    (
        Point::Depth,
        vk::PipelineStageFlags2::from_raw(
            vk::PipelineStageFlags2::EARLY_FRAGMENT_TESTS.as_raw()
                | vk::PipelineStageFlags2::LATE_FRAGMENT_TESTS.as_raw(),
        ),
    ),
    (Point::Fragment, vk::PipelineStageFlags2::FRAGMENT_SHADER),
    (
        Point::Drawing,
        vk::PipelineStageFlags2::COLOR_ATTACHMENT_OUTPUT,
    ),
    (Point::Compute, vk::PipelineStageFlags2::COMPUTE_SHADER),
    (
        Point::Launch,
        vk::PipelineStageFlags2::RAY_TRACING_SHADER_KHR,
    ),
    (
        Point::Building,
        vk::PipelineStageFlags2::ACCELERATION_STRUCTURE_BUILD_KHR,
    ),
    (Point::Copying, vk::PipelineStageFlags2::COPY),
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Point {
    Indirect,
    Vertex,
    Depth,
    Fragment,
    Drawing,
    Compute,
    Launch,
    Building,
    Copying,
    Everything,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LaidOut {
    Undefined,
    General,
    Drawn,
    DepthTested,
    Sampled,
    CopiedFrom,
    Presented,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Barrier {
    pub after: Vec<Point>,
    pub before: Vec<Point>,
    pub flushes: bool,
    pub laid_out: Option<(LaidOut, LaidOut)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Spot {
    pub pass: &'static str,
    pub nth: usize,
    pub through: &'static str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Frame,
    Written(Spot),
    LeftFor(Spot),
    NeverTouched,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum What {
    Frame { size: Size },
    Picture { format: Format, size: Size },
    Records { bytes: u64 },
    Structure { most: u32 },
    Scratch,
    Bent,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Thing {
    pub named: Named,
    pub what: What,
    pub origin: Origin,
    pub is_kept: bool,
    pub lives: Option<Life>,
    pub laid: Option<Lying>,
    pub bytes: Option<u64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Touched {
    pub thing: usize,
    pub version: usize,
    pub through: &'static str,
    pub is_built_upon: bool,
    pub barrier: Option<Barrier>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Fate {
    Ran { at: usize, took: Option<Duration> },
    Dropped(Dropped),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Told {
    pub name: &'static str,
    pub nth: usize,
    pub fate: Fate,
    pub reads: Vec<Touched>,
    pub writes: Vec<Touched>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Account {
    pub passes: Vec<Told>,
    pub order: Vec<usize>,
    pub things: Vec<Thing>,
    pub stretches: Vec<u64>,
    pub presented: Option<Barrier>,
}

#[derive(Default)]
pub struct Moves {
    pub of_a_pass: Vec<Vec<Option<Moved>>>,
    pub presented: Option<Moved>,
}

#[derive(Clone, Copy)]
pub struct Lies {
    pub shape: Shape,
    pub bytes: u64,
    pub laid: Option<Lying>,
}

fn points_in(stages: vk::PipelineStageFlags2) -> Vec<Point> {
    if stages.contains(vk::PipelineStageFlags2::ALL_COMMANDS) {
        return vec![Point::Everything];
    }

    POINTS
        .into_iter()
        .filter(|(_, flags)| stages.intersects(*flags))
        .map(|(point, _)| point)
        .collect()
}

const fn laid_out(layout: vk::ImageLayout) -> LaidOut {
    match layout {
        vk::ImageLayout::COLOR_ATTACHMENT_OPTIMAL => LaidOut::Drawn,
        vk::ImageLayout::DEPTH_ATTACHMENT_OPTIMAL => LaidOut::DepthTested,
        vk::ImageLayout::SHADER_READ_ONLY_OPTIMAL => LaidOut::Sampled,
        vk::ImageLayout::TRANSFER_SRC_OPTIMAL => LaidOut::CopiedFrom,
        vk::ImageLayout::PRESENT_SRC_KHR => LaidOut::Presented,
        vk::ImageLayout::GENERAL => LaidOut::General,
        _ => LaidOut::Undefined,
    }
}

impl Barrier {
    fn of(moved: Moved, is_a_picture: bool) -> Self {
        Self {
            after: points_in(moved.from.0),
            before: points_in(moved.to.0),
            flushes: !moved.from.1.is_empty(),
            laid_out: is_a_picture.then(|| (laid_out(moved.old), laid_out(moved.new))),
        }
    }
}

impl From<Shape> for What {
    fn from(shape: Shape) -> Self {
        match shape {
            Shape::Picture { format, size } => Self::Picture { format, size },
            Shape::Records { bytes } => Self::Records { bytes },
            Shape::Structure { most } => Self::Structure { most },
            Shape::ScratchToBuild { .. } | Shape::ScratchToBend { .. } => Self::Scratch,
            Shape::Bent => Self::Bent,
        }
    }
}

impl What {
    pub const fn is_a_picture(self) -> bool {
        matches!(self, Self::Frame { .. } | Self::Picture { .. })
    }
}

impl Told {
    pub const fn ran(&self) -> bool {
        matches!(self.fate, Fate::Ran { .. })
    }

    pub const fn took(&self) -> Option<Duration> {
        match self.fate {
            Fate::Ran { took, .. } => took,
            Fate::Dropped(_) => None,
        }
    }

    pub const fn spot(&self, through: &'static str) -> Spot {
        Spot {
            pass: self.name,
            nth: self.nth,
            through,
        }
    }

    pub fn touches(&self) -> impl Iterator<Item = &Touched> {
        self.reads.iter().chain(&self.writes)
    }
}

impl Thing {
    pub const fn is_held_apart(&self) -> bool {
        self.laid.is_none() && self.lives.is_some() && self.bytes.is_some()
    }
}

impl Account {
    pub(super) fn of(
        declared: &Declared<Shape>,
        plan: &Plan,
        works: &[Work<'_>],
        moves: &Moves,
        frame: Option<Size>,
        (lies, stretches): (impl Fn(usize) -> Option<Lies>, Vec<u64>),
    ) -> Self {
        let mut things: Vec<Thing> = declared
            .resources()
            .enumerate()
            .map(|(resource, (origin, shape, is_kept))| {
                let lies = lies(resource);
                let shape = shape.copied().or(lies.map(|lies| lies.shape));

                Thing {
                    named: Named::NeverTouched,
                    what: shape.map_or(
                        What::Frame {
                            size: frame.unwrap_or(Size {
                                width: 0,
                                height: 0,
                            }),
                        },
                        What::from,
                    ),
                    origin,
                    is_kept,
                    lives: plan.life_of(resource),
                    laid: lies.and_then(|lies| lies.laid),
                    bytes: lies.map(|lies| lies.bytes),
                }
            })
            .collect();

        let mut passes: Vec<Told> = Vec::with_capacity(works.len());

        for (pass, work) in works.iter().enumerate() {
            let at = plan.order.iter().position(|ran| *ran == pass);
            let moved = at.and_then(|at| moves.of_a_pass.get(at));
            let (writes, reads) = work
                .uses()
                .into_iter()
                .enumerate()
                .filter_map(|(index, touch)| {
                    let is_made = |version: Version| version.resource() == touch.resource;
                    let write = declared.written_by(pass).find(|write| is_made(write.makes));
                    let read = declared
                        .read_by(pass)
                        .iter()
                        .copied()
                        .find(|version| is_made(*version));
                    let moved = moved.and_then(|moved| *moved.get(index)?);

                    Some((
                        write.is_some(),
                        Touched {
                            thing: touch.resource,
                            version: write.map(|write| write.makes).or(read)?.number(),
                            through: work.word_of(touch.through),
                            is_built_upon: write.is_some_and(|write| write.is_built_upon),
                            barrier: moved.map(|moved| {
                                Barrier::of(moved, things[touch.resource].what.is_a_picture())
                            }),
                        },
                    ))
                })
                .partition::<Vec<_>, _>(|(is_written, _)| *is_written);
            let name = work.name();

            let [reads, writes] =
                [reads, writes].map(|side| side.into_iter().map(|(_, touched)| touched).collect());

            passes.push(Told {
                name,
                nth: passes.iter().filter(|told| told.name == name).count(),
                fate: at.map_or_else(
                    || Fate::Dropped(declared.why_dropped(pass)),
                    |at| Fate::Ran { at, took: None },
                ),
                reads,
                writes,
            });
        }

        for (index, thing) in things.iter_mut().enumerate() {
            thing.named = named(&passes, &plan.order, index, thing.origin);
        }

        Self {
            passes,
            order: plan.order.clone(),
            things,
            stretches,
            presented: moves.presented.map(|moved| Barrier::of(moved, true)),
        }
    }

    pub(super) fn timed(mut self, timed: &[Timed]) -> Self {
        for (pass, measured) in self.order.iter().zip(timed) {
            if let Fate::Ran { took, .. } = &mut self.passes[*pass].fate {
                *took = Some(measured.took);
            }
        }

        self
    }

    pub fn ran(&self) -> impl Iterator<Item = (usize, &Told)> {
        self.order.iter().map(|pass| (*pass, &self.passes[*pass]))
    }

    pub fn dropped(&self) -> impl Iterator<Item = (&Told, &Dropped)> {
        self.passes.iter().filter_map(|told| match &told.fate {
            Fate::Dropped(why) => Some((told, why)),
            Fate::Ran { .. } => None,
        })
    }

    pub fn took(&self) -> Duration {
        self.passes.iter().filter_map(Told::took).sum()
    }

    pub fn shares_with(&self, thing: usize) -> impl Iterator<Item = usize> {
        let laid = self.things.get(thing).and_then(|thing| thing.laid);

        self.things
            .iter()
            .enumerate()
            .filter(move |(other, held)| {
                *other != thing
                    && laid
                        .zip(held.laid)
                        .is_some_and(|(one, other)| one.meets(other))
            })
            .map(|(other, _)| other)
    }

    pub fn bytes_shared(&self) -> u64 {
        self.stretches.iter().sum()
    }

    pub fn bytes(&self) -> u64 {
        let apart: u64 = self
            .things
            .iter()
            .filter(|thing| thing.is_held_apart())
            .filter_map(|thing| thing.bytes)
            .sum();

        self.bytes_shared() + apart
    }

    pub fn writer_of(&self, thing: usize, version: usize) -> Option<(usize, &Touched)> {
        self.passes.iter().enumerate().find_map(|(pass, told)| {
            told.writes
                .iter()
                .find(|write| write.thing == thing && write.version == version)
                .map(|write| (pass, write))
        })
    }

    pub fn written_at(&self, spot: &Spot) -> Option<(usize, &Touched)> {
        self.passes
            .iter()
            .enumerate()
            .find(|(_, told)| told.name == spot.pass && told.nth == spot.nth)
            .and_then(|(pass, told)| {
                told.writes
                    .iter()
                    .find(|write| write.through == spot.through)
                    .map(|write| (pass, write))
            })
    }
}

fn named(passes: &[Told], order: &[usize], thing: usize, origin: Origin) -> Named {
    let in_order = || {
        order
            .iter()
            .map(|pass| &passes[*pass])
            .chain(passes.iter().filter(|told| !told.ran()))
    };
    let spot_among = |touched: fn(&Told) -> &[Touched]| {
        in_order().find_map(|told| {
            touched(told)
                .iter()
                .find(|one| one.thing == thing)
                .map(|one| told.spot(one.through))
        })
    };

    if origin == Origin::Lent {
        return Named::Frame;
    }

    spot_among(|told| &told.writes)
        .map(Named::Written)
        .or_else(|| spot_among(|told| &told.reads).map(Named::LeftFor))
        .unwrap_or(Named::NeverTouched)
}

impl fmt::Display for Account {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        written::report(self, formatter)
    }
}
