use laurus_platform::Size;
use laurus_vk::{Compute, Format, Graph, Picture, Sampler};

use crate::{
    error::Result,
    gpu::Gpu,
    shaders::{Glaring, Halving, glared, halved},
};

const MOST_OCTAVES: usize = 8;
const LEAST_ACROSS: u32 = 4;
const SCATTERED_IN_AN_OCTAVE: f32 = 0.004;

pub struct Glare {
    halved: Compute,
    glared: Compute,
}

fn half(size: Size) -> Size {
    Size {
        width: size.width.div_ceil(2),
        height: size.height.div_ceil(2),
    }
}

fn octaves(size: Size) -> Vec<Size> {
    let mut octaves = vec![half(size)];

    while let Some(last) = octaves.last().copied()
        && octaves.len() < MOST_OCTAVES
        && last.width.min(last.height) > LEAST_ACROSS
    {
        octaves.push(half(last));
    }

    octaves
}

impl Glare {
    pub fn new(gpu: &Gpu) -> Result<Self> {
        let device = gpu.device();

        Ok(Self {
            halved: Compute::new(device, &halved::PROGRAM, &halved::COMPUTE_MAIN)?,
            glared: Compute::new(device, &glared::PROGRAM, &glared::COMPUTE_MAIN)?,
        })
    }

    pub fn around<'a>(&'a self, graph: &mut Graph<'a>, shown: Size, light: Picture) -> Picture {
        let octaves = octaves(shown);
        let scattered = SCATTERED_IN_AN_OCTAVE * octaves.len() as f32;
        let mut narrowed = Vec::with_capacity(octaves.len());
        let mut finer = (light, shown);

        for size in octaves {
            let halving = Halving {
                from: [finer.1.width, finer.1.height],
                to: [size.width, size.height],
            };
            let blank = graph.picture(size, Format::FourHalves);
            let mut pass = graph.compute(&self.halved, size, &halving.bytes());

            pass.reads(halved::bound::FINER, finer.0);

            let coarser = pass.writes(halved::bound::COARSER, blank);

            narrowed.push((coarser, size));
            finer = (coarser, size);
        }

        let mut glare = finer.0;

        for (gathered, (narrow, size)) in (1_u16..).zip(narrowed.into_iter().rev()) {
            let glaring = Glaring {
                size: [size.width, size.height],
                wider: f32::from(gathered - 1) / f32::from(gathered),
                scattered,
            };
            let blank = graph.picture(size, Format::FourHalves);
            let mut pass = graph.compute(&self.glared, size, &glaring.bytes());

            pass.reads(glared::bound::NARROW, narrow)
                .reads(glared::bound::WIDE, glare)
                .samples_with(glared::bound::SMOOTH, Sampler::SmoothHeldAtTheEdge);

            glare = pass.writes(glared::bound::GLARE, blank);
        }

        glare
    }
}

#[cfg(test)]
mod tests {
    use laurus_platform::Size;

    use super::{LEAST_ACROSS, MOST_OCTAVES, octaves};

    #[test]
    fn a_glare_reaches_across_the_picture_however_large_it_is() {
        for (width, height) in [(1, 1), (48, 48), (640, 360), (1920, 1080), (7680, 4320)] {
            let octaves = octaves(Size { width, height });
            let widest = octaves.last().expect("an octave");

            assert!((1..=MOST_OCTAVES).contains(&octaves.len()));
            assert!(widest.height <= LEAST_ACROSS.max(height.div_ceil(1 << MOST_OCTAVES)));
        }
    }
}
