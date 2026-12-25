use std::{collections::VecDeque, mem};

use glam::{DVec3, Vec3};
use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Landed, Picture, Sampler, Structure};

use crate::{
    error::Result,
    eye::Readied,
    gpu::Gpu,
    rays::THE_RAYS,
    renderer::unfolded,
    shaders::{self, Plumbing, plumbed},
    world::World,
};

pub(crate) const THE_PLUMBS: u64 = THE_RAYS + 1;
pub const MOST_PLUMBS: usize = 1 << 18;
const ACROSS: usize = 1 << 9;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ItsOwn {
    pub from: DVec3,
    pub toward: Vec3,
    pub high: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plumb {
    pub from: DVec3,
    pub toward: Vec3,
    pub farthest: f32,
    pub climbs: f32,
    pub itself: Option<ItsOwn>,
    pub passes: usize,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Plumbs {
    pub number: u64,
    pub things: Vec<Vec<u32>>,
    pub lines: Vec<Plumb>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Met {
    IsNotThere,
    Nothing,
    Something {
        thing: u32,
        gap: f32,
        facing: Vec3,
        part: Option<u32>,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Sounded {
    pub number: u64,
    pub met: Vec<Met>,
}

pub(crate) struct Lowered {
    number: u64,
    lines: usize,
}

fn laid(lines: usize) -> Size {
    Size {
        width: lines.min(ACROSS) as u32,
        height: lines.div_ceil(ACROSS) as u32,
    }
}

pub(crate) struct Plumbed {
    plumbed: Compute,
    lowered: VecDeque<Lowered>,
    sounded: Vec<Sounded>,
}

fn met_by(
    [gap, thing, across, up]: [f32; 4],
    [instance, ..]: [f32; 4],
    whose: impl Fn(u32) -> Option<u64>,
) -> Met {
    const MET_NOTHING: f32 = -1.0;

    if thing < MET_NOTHING {
        Met::IsNotThere
    } else if thing < 0.0 {
        Met::Nothing
    } else {
        Met::Something {
            thing: thing as u32,
            gap,
            facing: unfolded([across, up]),
            part: whose(instance as u32).map(|whose| whose as u32),
        }
    }
}

impl Plumbs {
    fn listed(&self) -> (Vec<u8>, Vec<u32>) {
        let mut words = Vec::new();
        let mut starts = Vec::with_capacity(self.things.len() + 1);

        for things in self.things.iter().map(Vec::as_slice).chain([&[][..]]) {
            let mut sorted = things.to_vec();

            sorted.sort_unstable();
            sorted.dedup();
            starts.push(words.len() as u32);
            words.push(sorted.len() as u32);
            words.extend(sorted);
        }

        (
            words.into_iter().flat_map(u32::to_ne_bytes).collect(),
            starts,
        )
    }

    fn written(&self, eye: DVec3) -> [Vec<u8>; 2] {
        let (things, starts) = self.listed();
        let lines = self
            .lines
            .iter()
            .take(MOST_PLUMBS)
            .flat_map(|plumb| {
                let itself = plumb.itself.unwrap_or(ItsOwn {
                    from: plumb.from,
                    toward: Vec3::ZERO,
                    high: 0.0,
                });
                let of_nothing = starts[self.things.len()];

                shaders::Plumb {
                    from: (plumb.from - eye).as_vec3().to_array(),
                    farthest: plumb.farthest,
                    toward: plumb.toward.to_array(),
                    climbs: plumb.climbs,
                    itself_from: (itself.from - eye).as_vec3().to_array(),
                    high: itself.high,
                    itself_toward: itself.toward.to_array(),
                    itself: starts.get(plumb.passes).copied().unwrap_or(of_nothing),
                }
                .bytes()
            })
            .collect();

        [lines, things]
    }
}

impl Plumbed {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        Ok(Self {
            plumbed: Compute::new(gpu.device(), &plumbed::PROGRAM, &plumbed::COMPUTE_MAIN)?,
            lowered: VecDeque::new(),
            sounded: Vec::new(),
        })
    }

    pub fn meets<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        (readied, structure): (&Readied, Structure),
        plumbs: &Plumbs,
    ) -> Option<Picture> {
        let lines = plumbs.lines.len().min(MOST_PLUMBS);

        if lines == 0 {
            return None;
        }

        let size = laid(lines);
        let plumbing = Plumbing {
            lines: lines as u32,
            across: size.width,
            down: size.height,
        };
        let [lines, things] = plumbs.written(readied.from[0]);
        let blank = graph.picture(
            Size {
                height: size.height * 2,
                ..size
            },
            Format::FourFloats,
        );

        let mut pass = graph.compute(
            world.holes().map_or(&self.plumbed, |holes| &holes.plumbed),
            size,
            &plumbing.bytes(),
        );

        pass.traces(plumbed::bound::TRACED, structure)
            .shares(plumbed::bound::FRAME, &readied.frame)
            .reads_heap(plumbed::bound::HEAP, &world.heap)
            .reads_ledger(plumbed::bound::MATERIALS, &world.table)
            .samples_with(plumbed::bound::REPEATED, Sampler::SmoothRepeated)
            .is_given(plumbed::bound::PLUMBS, &lines)
            .is_given(plumbed::bound::THINGS, &things);

        if let Some(written) = readied.written.get() {
            pass.reads_records(plumbed::bound::INSTANCES, written.instances);
        }

        Some(pass.writes(plumbed::bound::MET, blank))
    }

    pub fn lowers<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        seen: (&Readied, Structure),
        plumbs: &Plumbs,
    ) -> Option<Lowered> {
        let met = self.meets(graph, world, seen, plumbs)?;

        graph.read_once_it_lands(met, THE_PLUMBS);

        Some(Lowered {
            number: plumbs.number,
            lines: plumbs.lines.len().min(MOST_PLUMBS),
        })
    }

    pub fn hears(
        &mut self,
        lowered: Option<Lowered>,
        landed: &[Landed],
        whose: impl Fn(u32) -> Option<u64>,
    ) {
        self.lowered.extend(lowered);

        for landed in landed.iter().filter(|landed| landed.named == THE_PLUMBS) {
            if let Some(Lowered { number, lines }) = self.lowered.pop_front() {
                self.sounded
                    .push(sounded(number, lines, landed.pixels(), &whose));
            }
        }
    }

    pub fn take_what_was_met(&mut self) -> Vec<Sounded> {
        mem::take(&mut self.sounded)
    }
}

pub(crate) fn sounded(
    number: u64,
    lines: usize,
    pixels: impl IntoIterator<Item = [f32; 4]>,
    whose: impl Fn(u32) -> Option<u64>,
) -> Sounded {
    let size = laid(lines);
    let pixels: Vec<[f32; 4]> = pixels.into_iter().collect();

    let (met, parts) =
        pixels.split_at(pixels.len().min(size.width as usize * size.height as usize));

    Sounded {
        number,
        met: met
            .iter()
            .zip(parts)
            .take(lines)
            .map(|(met, part)| met_by(*met, *part, &whose))
            .collect(),
    }
}
