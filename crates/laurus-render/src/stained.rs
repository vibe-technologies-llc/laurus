use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Kept, Pass, Picture, Sampler};

use crate::{
    culling::over_groups,
    error::Result,
    eye::Readied,
    gpu::Gpu,
    lampward::{ATLAS, Mapped, Maps},
    lasting::Given,
    painter::shows_the_world,
    plots::TEXELS_ACROSS_THE_LEAST,
    shaders::{stained, tinged},
    sunward::{CASCADES, Sunward},
    world::World,
};

pub(crate) const TEXELS_OF_A_STAIN: u32 = 2;
const TEXELS_OF_A_GROUP: u32 = 8;
const STAINS_ACROSS_A_CASCADE: u32 = 512;
const CASCADES_ACROSS: u32 = 2;
const FORMAT: Format = Format::FourHalves;
const STAINS_OF_THE_LAMPS: Size = Size {
    width: ATLAS.width / TEXELS_OF_A_STAIN,
    height: ATLAS.height / TEXELS_OF_A_STAIN,
};
const STAINS_OF_THE_SUN: Size = Size {
    width: STAINS_ACROSS_A_CASCADE * CASCADES_ACROSS,
    height: STAINS_ACROSS_A_CASCADE * CASCADES_ACROSS,
};
const GROUPS_OF_A_TILE: u32 =
    (TEXELS_ACROSS_THE_LEAST / TEXELS_OF_A_STAIN / TEXELS_OF_A_GROUP).pow(2);

pub(crate) struct Stainer {
    sunward: Compute,
    lampward: Compute,
}

pub(crate) fn holds_the_stains(kept: &Kept) -> bool {
    kept.holds_a_picture_of(STAINS_OF_THE_LAMPS, FORMAT)
}

fn looks_for_glass<'a>(
    pass: &mut Pass<'_, 'a>,
    world: &'a World,
    (readied, given): (&Readied, &Given),
) {
    shows_the_world(pass, world, readied);
    pass.traces(stained::bound::TRACED, given.structure)
        .samples_with(stained::bound::EXACT, Sampler::ExactHeldAtTheEdge);
}

impl Stainer {
    pub(crate) fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            sunward: Compute::new(device, &stained::PROGRAM, &stained::COMPUTE_MAIN)?,
            lampward: Compute::new(device, &tinged::PROGRAM, &tinged::COMPUTE_MAIN)?,
        })
    }

    pub(crate) fn of_the_sun<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        (readied, given): (&Readied, &Given),
        (sunward, cast): (&Sunward, [Picture; CASCADES]),
    ) -> Picture {
        let [nearest, near, far, farthest] = cast;
        let blank = graph.picture(STAINS_OF_THE_SUN, FORMAT);
        let mut pass = graph.compute(&self.sunward, STAINS_OF_THE_SUN, &[]);

        looks_for_glass(&mut pass, world, (readied, given));
        pass.is_given(stained::bound::CASCADES, &sunward.cascades)
            .reads(stained::bound::NEAREST_CASCADE, nearest)
            .reads(stained::bound::NEAR_CASCADE, near)
            .reads(stained::bound::FAR_CASCADE, far)
            .reads(stained::bound::FARTHEST_CASCADE, farthest);

        pass.writes(stained::bound::STAINED, blank)
    }

    pub(crate) fn of_the_lamps<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        world: &'a World,
        (readied, given): (&Readied, &Given),
        (mapped, maps): (&Mapped, &'a Maps),
        lampward: Picture,
    ) -> Option<Picture> {
        let drawn = mapped.sides_drawn(readied.from[0]);

        if drawn.tiles == 0 {
            return graph.picture_left_in(&maps.stains, STAINS_OF_THE_LAMPS, FORMAT);
        }

        let staying = graph.picture_staying_in(&maps.stains, STAINS_OF_THE_LAMPS, FORMAT);
        let onto = staying.unwrap_or_else(|| graph.picture(STAINS_OF_THE_LAMPS, FORMAT));
        let mut pass = graph.compute(
            &self.lampward,
            over_groups(drawn.tiles * GROUPS_OF_A_TILE),
            &[],
        );

        looks_for_glass(&mut pass, world, (readied, given));
        pass.is_given(tinged::bound::SIDES, &drawn.sides)
            .is_given(tinged::bound::STAINS, &drawn.stains)
            .reads(tinged::bound::LAMPWARD, lampward);

        if staying.is_some() {
            return Some(pass.writes_upon(tinged::bound::STAINED, onto));
        }

        let stains = pass.writes(tinged::bound::STAINED, onto);

        graph.keep_picture(stains, &maps.stains);

        Some(stains)
    }
}
