use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Kept, Picture};

use crate::{
    error::Result,
    eye::Readied,
    gpu::Gpu,
    lasting::{Light, knows_the_surfaces},
    painter::Surfaces,
    shaders::{Withholding, restored, withheld},
    uncommonly::Uncommonly,
};

const PIXELS_OF_A_CELL: u32 = 32;
const RUNGS: u32 = 8;
const LADDERS: u32 = 2;
const BYTES_OF_A_RUNG: u64 = 28;

#[derive(Clone, Copy)]
pub(crate) struct Fresh {
    pub bounce: Picture,
    pub fog: Option<Picture>,
}

#[derive(Clone, Copy)]
pub(crate) struct Filtered {
    pub light: Light,
    pub fog: Option<Picture>,
}

pub(crate) struct Withheld {
    withheld: Uncommonly<Compute>,
    restored: Compute,
}

const fn cells_over(size: Size) -> Size {
    Size {
        width: size.width.div_ceil(PIXELS_OF_A_CELL),
        height: size.height.div_ceil(PIXELS_OF_A_CELL),
    }
}

const fn rungs_over(size: Size, ladders: u32) -> Size {
    let cells = cells_over(size);

    Size {
        height: cells.height * RUNGS * ladders,
        ..cells
    }
}

fn bytes_over(size: Size) -> u64 {
    let cells = rungs_over(size, LADDERS);

    u64::from(cells.width) * u64::from(cells.height) * BYTES_OF_A_RUNG
}

impl Withheld {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            withheld: Uncommonly::made(|switches| {
                Ok(Compute::switched(
                    device,
                    &withheld::PROGRAM,
                    &withheld::COMPUTE_MAIN,
                    switches,
                )?)
            })?,
            restored: Compute::new(device, &restored::PROGRAM, &restored::COMPUTE_MAIN)?,
        })
    }

    pub fn restored<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        remembered: &'a Kept,
        readied: &Readied,
        surfaces: &Surfaces,
        (fresh, filtered): (Fresh, Filtered),
    ) -> Picture {
        let cells = cells_over(readied.size);
        let had = graph
            .records_left_in(remembered, bytes_over(readied.size_before))
            .filter(|_| readied.follows);
        let withholding = Withholding {
            remembers: had.is_some().into(),
        };
        let blank = graph.records(bytes_over(readied.size));

        let mut pass = graph.compute(
            self.withheld.by(readied),
            Size {
                width: cells.width * PIXELS_OF_A_CELL,
                ..cells
            },
            &withholding.bytes(),
        );

        knows_the_surfaces(&mut pass, surfaces);
        pass.shares(withheld::bound::FRAME, &readied.frame)
            .reads(withheld::bound::MOTION, surfaces.motion)
            .reads(withheld::bound::SCATTERED_LIGHT, filtered.light.scattered)
            .reads(withheld::bound::MIRRORED_LIGHT, filtered.light.mirrored)
            .reads(withheld::bound::FRESH_BOUNCE, fresh.bounce)
            .reads(
                withheld::bound::FRESH_FOG,
                fresh.fog.unwrap_or(fresh.bounce),
            )
            .reads(
                withheld::bound::FOG_AROUND,
                filtered.fog.unwrap_or(fresh.bounce),
            );

        match had {
            Some(had) => pass.reads_records(withheld::bound::BEFORE, had),
            None => pass.is_given(withheld::bound::BEFORE, &[0; BYTES_OF_A_RUNG as usize]),
        };

        let now = pass.writes_records(withheld::bound::NOW, blank);

        graph.keep_records(now, remembered);

        let ladders = if fresh.fog.is_some() { LADDERS } else { 1 };
        let blank = graph.picture(rungs_over(readied.size, LADDERS), Format::FourHalves);
        let mut pass = graph.compute(&self.restored, rungs_over(readied.size, ladders), &[]);

        pass.shares(restored::bound::FRAME, &readied.frame)
            .reads_records(restored::bound::WITHHELD, now)
            .writes(restored::bound::RESTORED, blank)
    }
}
