use std::{collections::VecDeque, mem};

use laurus_color::ImageDescription;
use laurus_platform::Size;
use laurus_vk::{Canvas, Format, Graph, Landed, Pipeline, Sampler};

use crate::{
    culling::THE_TALLY,
    error::Result,
    eye::Readied,
    gpu::Gpu,
    painter::Painted,
    shaders::{Grade, Likening, likened},
    world::World,
};

pub(crate) const THE_LIKENESS: u64 = THE_TALLY + 1;

const LONGER_SIDE: u32 = 480;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct LikenessId(pub u64);

#[derive(Clone, Debug)]
pub struct Likeness {
    pub id: LikenessId,
    pub size: Size,
    landed: Landed,
}

pub(crate) struct Likenesses {
    likened: Pipeline,
    wanted: Option<ImageDescription>,
    drawn: Option<LikenessId>,
    named: u64,
    coming: VecDeque<(LikenessId, Size)>,
    here: Vec<Likeness>,
}

impl Likeness {
    pub fn pixels(&self) -> Vec<[f32; 4]> {
        self.landed.pixels()
    }
}

fn small(size: Size) -> Size {
    let longer = u64::from(size.width.max(size.height).max(1));
    let side = |side: u32| {
        let shrunk = u64::from(side) * u64::from(LONGER_SIDE) / longer;

        side.min(shrunk as u32).max(1)
    };

    Size {
        width: side(size.width),
        height: side(size.height),
    }
}

impl Likenesses {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        Ok(Self {
            likened: Pipeline::filling(
                &Canvas::of_pictures(gpu.device(), Format::FourFloats),
                &likened::PROGRAM,
                &likened::VERTEX_MAIN,
                &likened::FRAGMENT_MAIN,
            )?,
            wanted: None,
            drawn: None,
            named: 0,
            coming: VecDeque::new(),
            here: Vec::new(),
        })
    }

    pub const fn wants(&mut self, pixels: ImageDescription) {
        self.wanted = Some(pixels);
    }

    pub const fn take_what_is_wanted(&mut self) -> Option<ImageDescription> {
        self.drawn = None;
        self.wanted.take()
    }

    pub fn likens<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        painted: &Painted,
        (world, readied): (&'a World, &Readied),
        pixels: &ImageDescription,
    ) -> Option<Size> {
        let size = readied.shown;
        let to = small(size);

        let likening = Likening {
            display: readied.display(pixels)?,
            from: [size.width, size.height],
            to: [to.width, to.height],
        };
        let blank = graph.picture(to, Format::FourFloats);

        let mut pass = graph.fill(blank, &self.likened, &likening.bytes());

        pass.reads(likened::bound::WORKING, painted.light)
            .reads(likened::bound::METERED, painted.metered)
            .reads(likened::bound::GLARE, painted.glare)
            .samples_with(likened::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge)
            .is_given(
                likened::bound::GRADE,
                &readied.grade().unwrap_or(&Grade::ZEROED).bytes(),
            )
            .reads_heap(likened::bound::HEAP, &world.heap);

        let drawn = pass.picture();

        graph.read_once_it_lands(drawn, THE_LIKENESS);

        Some(to)
    }

    pub fn hears(&mut self, drawn: Option<Size>, landed: &[Landed]) {
        for landed in landed.iter().filter(|one| one.named == THE_LIKENESS) {
            if let Some((id, size)) = self.coming.pop_front() {
                self.here.push(Likeness {
                    id,
                    size,
                    landed: landed.clone(),
                });
            }
        }

        if let Some(size) = drawn {
            let id = LikenessId(self.named);

            self.named += 1;
            self.drawn = Some(id);
            self.coming.push_back((id, size));
        }
    }

    pub const fn drawn(&self) -> Option<LikenessId> {
        self.drawn
    }

    pub fn are_coming(&self) -> bool {
        !self.coming.is_empty()
    }

    pub fn none_will_come(&mut self) {
        self.coming.clear();
    }

    pub fn take_those_here(&mut self) -> Vec<Likeness> {
        mem::take(&mut self.here)
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::Size;

    use super::small;

    #[test]
    fn a_likeness_keeps_the_shape_of_the_frame_and_is_never_larger() {
        let sizes = [
            ([3840, 2160], [480, 270]),
            ([1080, 1920], [270, 480]),
            ([800, 600], [480, 360]),
            ([320, 200], [320, 200]),
            ([4000, 2], [480, 1]),
        ];

        for ([width, height], [narrow, low]) in sizes {
            let found = small(Size { width, height });

            assert_eq!([found.width, found.height], [narrow, low]);
        }
    }
}
