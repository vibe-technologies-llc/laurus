use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Picture, Sampler};

use crate::{
    error::Result,
    eye::Readied,
    gpu::Gpu,
    lens::Lens,
    scene::View,
    shaders::{
        Aperture, Dispersing, Evening, Lensing, Narrowing, Reaching, Widening, dispersed, evened,
        focused, lensed, narrowed, reached, widened,
    },
};

const WIDEST_SHARE_OF_THE_HEIGHT: f32 = 0.05;
const HALF_PIXELS_OF_A_TILE: u32 = 8;

pub struct Focusing {
    focused: Compute,
    narrowed: Compute,
    reached: Compute,
    widened: Compute,
    evened: Compute,
    dispersed: Compute,
    lensed: Compute,
}

fn over(size: Size, by: u32) -> Size {
    Size {
        width: size.width.div_ceil(by),
        height: size.height.div_ceil(by),
    }
}

const fn sides(size: Size) -> [u32; 2] {
    [size.width, size.height]
}

pub fn pixels_of_a_slope(view: &View, shown: Size) -> f32 {
    shown.height as f32 * 0.5 / (view.vertical_field * 0.5).tan()
}

fn aperture(lens: &Lens, view: &View, shown: Size) -> Aperture {
    Aperture {
        widest: shown.height as f32 * WIDEST_SHARE_OF_THE_HEIGHT,
        blurs: lens.radius * pixels_of_a_slope(view, shown),
        per_metre_in_focus: lens.per_metre_in_focus(),
        blades: lens.blades,
    }
}

impl Focusing {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            focused: Compute::new(device, &focused::PROGRAM, &focused::COMPUTE_MAIN)?,
            narrowed: Compute::new(device, &narrowed::PROGRAM, &narrowed::COMPUTE_MAIN)?,
            reached: Compute::new(device, &reached::PROGRAM, &reached::COMPUTE_MAIN)?,
            widened: Compute::new(device, &widened::PROGRAM, &widened::COMPUTE_MAIN)?,
            evened: Compute::new(device, &evened::PROGRAM, &evened::COMPUTE_MAIN)?,
            dispersed: Compute::new(device, &dispersed::PROGRAM, &dispersed::COMPUTE_MAIN)?,
            lensed: Compute::new(device, &lensed::PROGRAM, &lensed::COMPUTE_MAIN)?,
        })
    }

    pub fn through<'a>(
        &'a self,
        graph: &mut Graph<'a>,
        readied: &Readied,
        lens: &Lens,
        (light, away): (Picture, Picture),
    ) -> Picture {
        let shown = readied.shown;
        let narrow = over(shown, 2);
        let tiles = over(narrow, HALF_PIXELS_OF_A_TILE);
        let aperture = aperture(lens, readied.view(), shown);

        let blank = graph.picture(shown, Format::FourHalves);
        let mut pass = graph.compute(&self.focused, shown, &aperture.bytes());

        pass.shares(focused::bound::FRAME, &readied.frame)
            .reads(focused::bound::AWAY, away)
            .reads(focused::bound::LIGHT, light);

        let focused = pass.writes(focused::bound::FOCUSED, blank);

        let narrowing = Narrowing {
            from: sides(shown),
            to: sides(narrow),
        };
        let blank = graph.picture(narrow, Format::FourHalves);
        let mut pass = graph.compute(&self.narrowed, narrow, &narrowing.bytes());

        pass.reads(narrowed::bound::FOCUSED, focused);

        let half = pass.writes(narrowed::bound::NARROW, blank);

        let reaching = Reaching {
            from: sides(narrow),
            to: sides(tiles),
        };
        let blank = graph.picture(tiles, Format::OneFloat);
        let mut pass = graph.compute(&self.reached, tiles, &reaching.bytes());

        pass.reads(reached::bound::NARROW, half);

        let reach = pass.writes(reached::bound::REACH, blank);

        let widening = Widening {
            size: sides(tiles),
            tiles: ((aperture.widest * 0.5) as u32).div_ceil(HALF_PIXELS_OF_A_TILE) + 1,
        };
        let blank = graph.picture(tiles, Format::OneFloat);
        let mut pass = graph.compute(&self.widened, tiles, &widening.bytes());

        pass.reads(widened::bound::REACH, reach);

        let wide = pass.writes(widened::bound::WIDE, blank);

        let evening = Evening {
            size: sides(narrow),
            aperture,
        };
        let blank = graph.picture(narrow, Format::FourHalves);
        let mut pass = graph.compute(&self.evened, narrow, &evening.bytes());

        pass.reads(evened::bound::NARROW, half)
            .reads(evened::bound::WIDE, wide);

        let even = pass.writes(evened::bound::EVEN, blank);

        let dispersing = Dispersing {
            size: sides(narrow),
            aperture,
        };
        let blank = [(); 2].map(|()| graph.picture(narrow, Format::FourHalves));
        let mut pass = graph.compute(&self.dispersed, narrow, &dispersing.bytes());

        pass.reads(dispersed::bound::EVEN, even)
            .reads(dispersed::bound::WIDE, wide);

        let behind = pass.writes(dispersed::bound::BEHIND, blank[0]);
        let before = pass.writes(dispersed::bound::BEFORE, blank[1]);

        let lensing = Lensing {
            size: sides(shown),
            narrow: sides(narrow),
            aperture,
        };
        let blank = graph.picture(shown, Format::FourFloats);
        let mut pass = graph.compute(&self.lensed, shown, &lensing.bytes());

        pass.reads(lensed::bound::FOCUSED, focused)
            .reads(lensed::bound::BEHIND, behind)
            .reads(lensed::bound::BEFORE, before)
            .samples_with(lensed::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge);

        pass.writes(lensed::bound::LENSED, blank)
    }
}
