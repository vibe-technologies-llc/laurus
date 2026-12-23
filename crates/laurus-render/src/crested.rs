use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Kept, Picture, Sampler};

use crate::{
    culling::over_groups,
    error::Result,
    gpu::Gpu,
    lampward::{ATLAS, Maps, SidesDrawn},
    shaders::crested,
};

const TEXELS_OF_A_CREST: u32 = 8;
const FORMAT: Format = Format::OneFloat;
const CRESTS: Size = Size {
    width: ATLAS.width / TEXELS_OF_A_CREST,
    height: ATLAS.height / TEXELS_OF_A_CREST,
};

pub(crate) struct Crester {
    crested: Compute,
}

pub(crate) fn holds_the_crests(kept: &Kept) -> bool {
    kept.holds_a_picture_of(CRESTS, FORMAT)
}

impl Crester {
    pub(crate) fn new(gpu: &Gpu) -> Result<Self> {
        Ok(Self {
            crested: Compute::new(gpu.device(), &crested::PROGRAM, &crested::COMPUTE_MAIN)?,
        })
    }

    pub(crate) fn crested<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        drawn: &SidesDrawn,
        maps: &'a Maps,
        lampward: Picture,
    ) -> Option<Picture> {
        if drawn.count == 0 {
            return graph.picture_left_in(&maps.crests, CRESTS, FORMAT);
        }

        let staying = graph.picture_staying_in(&maps.crests, CRESTS, FORMAT);
        let onto = staying.unwrap_or_else(|| graph.picture(CRESTS, FORMAT));
        let mut pass = graph.compute(&self.crested, over_groups(drawn.count), &[]);

        pass.samples_with(crested::bound::EXACT, Sampler::ExactHeldAtTheEdge)
            .is_given(crested::bound::TILES, &drawn.tiles)
            .reads(crested::bound::LAMPWARD, lampward);

        if staying.is_some() {
            return Some(pass.writes_upon(crested::bound::CRESTS, onto));
        }

        let crests = pass.writes(crested::bound::CRESTS, onto);

        graph.keep_picture(crests, &maps.crests);

        Some(crests)
    }
}
