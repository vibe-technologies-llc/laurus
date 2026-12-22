use std::sync::Arc;

use laurus_color::Tabled;
use laurus_core::av1::{Frame, Sequence, Subsampled};
use laurus_platform::Size;
use laurus_vk::{
    Compute, Device, FilmDecoder, FilmPicture, Format, Load, Painting, Pixels, Seen, Texture,
};

use crate::{
    error::{Error, Result},
    footage::FOOTAGE,
    gpu::Gpu,
    shaders::{Projecting, projected},
};

const HALVED_ACROSS: u32 = 1;
const HALVED_DOWN: u32 = 2;
const CHROMA_TOGETHER: u32 = 4;
const RAISED_BY_ITS_LUMINANCE: u32 = 8;
const MOST_OF_A_BYTE: f32 = 255.0;
const MOST_OF_A_SHORT: f32 = 65_535.0;
const BITS_BELOW_A_DEEP_SAMPLE: u32 = 6;
const SIZE_OF_A_CURVE: Size = Size {
    width: Tabled::ACROSS as u32,
    height: Tabled::ACROSS as u32,
};

#[derive(Clone)]
pub struct Projected {
    texture: Texture,
}

#[derive(Clone, Copy)]
pub struct Samples<'a> {
    pub size: [u32; 2],
    pub subsampled: Subsampled,
    pub planes: [&'a [u16]; 3],
}

pub struct Projector {
    device: Device,
    with: Compute,
    curve: Texture,
    tabled: Arc<Tabled>,
    decoder: Option<FilmDecoder>,
}

struct Stored {
    whole: f32,
    below: u32,
    laid: u32,
    is_colourless: bool,
}

fn bytes_of(samples: &[u16]) -> Vec<u8> {
    samples
        .iter()
        .flat_map(|sample| sample.to_ne_bytes())
        .collect()
}

const fn sized([width, height]: [u32; 2]) -> Size {
    Size { width, height }
}

const fn halves(subsampled: Subsampled) -> u32 {
    match subsampled {
        Subsampled::Both => HALVED_ACROSS | HALVED_DOWN,
        Subsampled::Across => HALVED_ACROSS,
        Subsampled::Neither | Subsampled::Monochrome => 0,
    }
}

impl Samples<'_> {
    fn size_of_chroma(&self) -> [u32; 2] {
        let [width, height] = self.size;

        match self.subsampled {
            Subsampled::Both => [width.div_ceil(2), height.div_ceil(2)],
            Subsampled::Across => [width.div_ceil(2), height],
            Subsampled::Neither => self.size,
            Subsampled::Monochrome => [0, 0],
        }
    }

    fn are_as_many_as_it_needs(&self) -> bool {
        let holds = |[width, height]: [u32; 2]| width as usize * height as usize;
        let [luma, blue, red] = self.planes.map(<[u16]>::len);
        let of_chroma = holds(self.size_of_chroma());

        luma > 0 && luma == holds(self.size) && blue == of_chroma && red == of_chroma
    }
}

impl Projected {
    pub fn size(&self) -> Size {
        self.texture.size()
    }

    pub fn halves(&self) -> Result<Vec<u8>> {
        Ok(self.texture.texels()?)
    }

    pub(crate) fn into_texture(self) -> Texture {
        self.texture
    }

    pub fn of_halves(gpu: &Gpu, size: Size, halves: &[u8]) -> Result<Self> {
        let mut load = Load::new(gpu.device());

        let texture = load.texture(&Pixels {
            format: FOOTAGE,
            size,
            levels: &[halves],
        })?;

        load.finish()?;

        Ok(Self { texture })
    }
}

impl Projector {
    pub fn new(gpu: &Gpu, tabled: Arc<Tabled>) -> Result<Self> {
        let device = gpu.device().clone();
        let mut load = Load::new(&device);

        let table: Vec<u8> = tabled
            .curve
            .iter()
            .flat_map(|step| step.to_ne_bytes())
            .collect();
        let curve = load.texture(&Pixels {
            format: Format::OneFloat,
            size: SIZE_OF_A_CURVE,
            levels: &[&table],
        })?;

        load.finish()?;

        Ok(Self {
            with: Compute::new(&device, &projected::PROGRAM, &projected::COMPUTE_MAIN)?,
            device,
            curve,
            tabled,
            decoder: None,
        })
    }

    pub fn begins(&mut self, sequence: &Sequence) -> Result<()> {
        self.decoder = None;
        self.decoder = Some(FilmDecoder::new(&self.device, sequence)?);

        Ok(())
    }

    pub fn lets_the_decoder_go(&mut self) {
        self.decoder = None;
    }

    pub fn decodes(&mut self, frame: &Frame<'_>) -> Result<FilmPicture> {
        let decoder = self.decoder.as_mut().ok_or(Error::NoFilmBegun)?;

        Ok(decoder.decode(frame)?)
    }

    pub fn projects(&self, picture: &FilmPicture) -> Result<Projected> {
        let (whole, below) = if picture.bits() > 8 {
            (MOST_OF_A_SHORT, BITS_BELOW_A_DEEP_SAMPLE)
        } else {
            (MOST_OF_A_BYTE, 0)
        };

        let stored = Stored {
            whole,
            below,
            laid: HALVED_ACROSS | HALVED_DOWN | CHROMA_TOGETHER,
            is_colourless: false,
        };

        self.painted(
            Load::new(&self.device),
            sized(picture.size()),
            [
                Seen::Luma(picture),
                Seen::Chroma(picture),
                Seen::Chroma(picture),
            ],
            &stored,
        )
    }

    pub fn projects_samples(&self, samples: &Samples<'_>) -> Result<Projected> {
        let [width, height] = samples.size;

        if !samples.are_as_many_as_it_needs() {
            return Err(Error::NotAsManySamples { width, height });
        }

        let mut load = Load::new(&self.device);

        let mut plane = |samples: &[u16], size: [u32; 2]| {
            load.texture(&Pixels {
                format: Format::OneShort,
                size: sized(size),
                levels: &[&bytes_of(samples)],
            })
        };
        let is_colourless = samples.subsampled == Subsampled::Monochrome;
        let luma = plane(samples.planes[0], samples.size)?;

        let [blue, red] = if is_colourless {
            [luma.clone(), luma.clone()]
        } else {
            [
                plane(samples.planes[1], samples.size_of_chroma())?,
                plane(samples.planes[2], samples.size_of_chroma())?,
            ]
        };
        let stored = Stored {
            whole: MOST_OF_A_SHORT,
            below: 0,
            laid: halves(samples.subsampled),
            is_colourless,
        };

        self.painted(
            load,
            sized(samples.size),
            [
                Seen::Texture(&luma),
                Seen::Texture(&blue),
                Seen::Texture(&red),
            ],
            &stored,
        )
    }

    fn projecting(&self, size: Size, stored: &Stored) -> Projecting {
        let tabled = &self.tabled;
        let [neutral_blue, neutral_red] = tabled.colourless();
        let raised = tabled.raised;
        let weights = raised.map_or([0.0; 3], |raised| raised.weights);

        let to_signal = tabled.to_signal.map(|[luma, blue, red, of_nothing]| {
            if stored.is_colourless {
                let of_no_colour = blue * neutral_blue + red * neutral_red;

                [luma, 0.0, 0.0, of_nothing + of_no_colour]
            } else {
                [luma, blue, red, of_nothing]
            }
        });
        let to_working = [0, 1, 2].map(|row| {
            let [red, green, blue] = tabled.to_working[row];

            [red, green, blue, weights[row]]
        });
        let is_raised = if raised.is_some() {
            RAISED_BY_ITS_LUMINANCE
        } else {
            0
        };

        Projecting {
            to_signal,
            to_working,
            gain: raised.map_or(1.0, |raised| raised.gain),
            power: raised.map_or(0.0, |raised| raised.power),
            size: [size.width, size.height],
            whole: stored.whole,
            below: stored.below,
            laid: stored.laid | is_raised,
        }
    }

    fn painted(
        &self,
        mut load: Load,
        size: Size,
        [luma, blue, red]: [Seen<'_>; 3],
        stored: &Stored,
    ) -> Result<Projected> {
        let texture = load.painted(&Painting {
            with: &self.with,
            sees: &[
                (projected::bound::LUMA, luma),
                (projected::bound::BLUE, blue),
                (projected::bound::RED, red),
                (projected::bound::CURVE, Seen::Texture(&self.curve)),
            ],
            into: projected::bound::LIGHT,
            format: FOOTAGE,
            size,
            pushed: &self.projecting(size, stored).bytes(),
        })?;

        load.finish()?;

        Ok(Projected { texture })
    }
}
