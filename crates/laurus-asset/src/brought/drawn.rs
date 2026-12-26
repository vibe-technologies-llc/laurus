use std::{fmt, io::Read as _, path::PathBuf, sync::Arc};

use glam::Vec3;
use laurus_core::span;

use crate::{
    error::Result,
    files,
    folder::MOST_BYTES,
    picture::{Picture, as_png, decoded, is_a_plain_picture},
    stored::read_whole,
    tailored::Tailored,
};

const WHOLE: u8 = 255;
const BYTES_THAT_TELL: u64 = 16;
const HEIGHT_IN_SHARES_OF_THE_PICTURE: f32 = 0.01;
const A_NORMAL_IS_BLUER_BY: f32 = 0.15;
const PARTLY_COVERED: std::ops::RangeInclusive<u8> = 26..=229;
const ONE_IN_PARTLY_COVERED: usize = 20;

#[derive(Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Source {
    File(PathBuf),
    Within(Arc<[u8]>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Part {
    Red,
    Green,
    Blue,
    Alpha,
    Brightness,
    AlphaOrBrightness,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Channel {
    pub source: Source,
    pub part: Part,
    pub is_turned_over: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Drawn {
    AsItIs(Source),
    Finish {
        rough: Option<Channel>,
        metal: Option<Channel>,
    },
    CutOut {
        colour: Option<Source>,
        covers: Channel,
    },
    ReliefOfEitherKind(Source),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Covers {
    Everything,
    AllOrNothing,
    ByShares,
}

struct Shares {
    size: [u32; 2],
    texels: Vec<u8>,
}

impl fmt::Debug for Source {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::File(path) => write!(formatter, "{}", path.display()),
            Self::Within(bytes) => write!(formatter, "{} bytes", bytes.len()),
        }
    }
}

impl Source {
    pub fn bytes(&self) -> Result<Vec<u8>> {
        match self {
            Self::File(path) => read_whole(path, MOST_BYTES),
            Self::Within(bytes) => Ok(bytes.to_vec()),
        }
    }

    fn tailored(&self) -> Tailored {
        match self {
            Self::File(path) => Tailored::of(path),
            Self::Within(_) => Tailored::default(),
        }
    }

    pub fn can_be_taken_apart(&self) -> bool {
        match self {
            Self::File(path) => {
                let mut beginning = Vec::new();

                files::opened(path)
                    .and_then(|file| file.take(BYTES_THAT_TELL).read_to_end(&mut beginning))
                    .is_ok_and(|_| is_a_plain_picture(&beginning))
            }

            Self::Within(bytes) => is_a_plain_picture(bytes),
        }
    }

    fn picture(&self) -> Result<Picture> {
        decoded(&self.bytes()?)
    }
}

const fn brightness([red, green, blue, _]: [u8; 4]) -> u8 {
    ((red as u32 * 2 + green as u32 * 5 + blue as u32 + 4) / 8) as u8
}

impl Part {
    fn of(self, picture: &Picture) -> impl Fn([u8; 4]) -> u8 {
        let lets_something_through = self == Self::AlphaOrBrightness
            && picture.pixels.iter().any(|[_, _, _, alpha]| *alpha < WHOLE);

        move |texel| {
            let [red, green, blue, alpha] = texel;

            match self {
                Self::Red => red,
                Self::Green => green,
                Self::Blue => blue,
                Self::Alpha => alpha,
                Self::AlphaOrBrightness if lets_something_through => alpha,
                Self::Brightness | Self::AlphaOrBrightness => brightness(texel),
            }
        }
    }
}

impl Channel {
    fn shares(&self) -> Result<Shares> {
        let picture = self.source.picture()?;
        let part = self.part.of(&picture);
        let over = if self.is_turned_over { WHOLE } else { 0 };

        Ok(Shares {
            size: [picture.width, picture.height],
            texels: picture
                .pixels
                .iter()
                .map(|texel| part(*texel) ^ over)
                .collect(),
        })
    }

    pub fn covers(&self) -> Result<Covers> {
        let Shares { texels, .. } = self.shares()?;
        let partly = texels
            .iter()
            .filter(|share| PARTLY_COVERED.contains(share))
            .count();

        Ok(if texels.iter().all(|share| *share == WHOLE) {
            Covers::Everything
        } else if partly * ONE_IN_PARTLY_COVERED <= texels.len() {
            Covers::AllOrNothing
        } else {
            Covers::ByShares
        })
    }
}

impl Shares {
    fn whole() -> Self {
        Self {
            size: [1, 1],
            texels: vec![WHOLE],
        }
    }

    fn of(channel: Option<&Channel>) -> Result<Self> {
        channel.map_or_else(|| Ok(Self::whole()), Channel::shares)
    }
}

fn nearest(at: [u32; 2], among: [u32; 2], size: [u32; 2]) -> usize {
    let [across, down] =
        [0, 1].map(|axis| u64::from(at[axis]) * u64::from(size[axis]) / u64::from(among[axis]));

    (down * u64::from(size[0]) + across) as usize
}

fn joined(sizes: [[u32; 2]; 2], texel: impl Fn([usize; 2]) -> [u8; 4]) -> Picture {
    let [one, other] = sizes;

    let size = [one[0].max(other[0]), one[1].max(other[1])];
    let [width, height] = size;

    Picture {
        width,
        height,
        pixels: (0..height)
            .flat_map(|down| (0..width).map(move |across| [across, down]))
            .map(|at| texel(sizes.map(|each| nearest(at, size, each))))
            .collect(),
    }
}

fn finish(rough: Option<&Channel>, metal: Option<&Channel>) -> Result<Picture> {
    let rough = Shares::of(rough)?;
    let metal = Shares::of(metal)?;

    Ok(joined([rough.size, metal.size], |[at_rough, at_metal]| {
        [WHOLE, rough.texels[at_rough], metal.texels[at_metal], WHOLE]
    }))
}

fn cut_out(colour: Option<&Source>, covers: &Channel) -> Result<Picture> {
    let covers = covers.shares()?;
    let colour = match colour {
        Some(source) => source.picture()?,

        None => Picture {
            width: 1,
            height: 1,
            pixels: vec![[WHOLE; 4]],
        },
    };

    Ok(joined(
        [[colour.width, colour.height], covers.size],
        |[at_colour, at_covers]| {
            let [red, green, blue, _] = colour.pixels[at_colour];

            [red, green, blue, covers.texels[at_covers]]
        },
    ))
}

fn holds_normals(picture: &Picture) -> bool {
    let mut sums = [0_u64; 3];

    for texel in &picture.pixels {
        for (sum, part) in sums.iter_mut().zip(texel) {
            *sum += u64::from(*part);
        }
    }

    let [red, green, blue] =
        sums.map(|sum| sum as f32 / (picture.pixels.len().max(1) as f32 * f32::from(WHOLE)));

    blue > red + A_NORMAL_IS_BLUER_BY && blue > green + A_NORMAL_IS_BLUER_BY
}

fn leaning(heights: &Picture) -> Picture {
    let [width, height] = [heights.width, heights.height];
    let height_at = |across: u32, down: u32| {
        let at = down as usize * width as usize + across as usize;

        f32::from(brightness(heights.pixels[at])) / f32::from(WHOLE)
    };

    let steepness = [width, height].map(|side| side as f32 * HEIGHT_IN_SHARES_OF_THE_PICTURE * 0.5);
    let normal_at = |across: u32, down: u32| {
        let [left, right] = [across + width - 1, across + 1].map(|at| height_at(at % width, down));
        let [above, below] = [down + height - 1, down + 1].map(|at| height_at(across, at % height));

        let normal = Vec3::new(
            (left - right) * steepness[0],
            (below - above) * steepness[1],
            1.0,
        )
        .normalize();
        let [red, green, blue] = (normal * 0.5 + 0.5)
            .to_array()
            .map(|part| (part * f32::from(WHOLE)).round() as u8);

        [red, green, blue, WHOLE]
    };

    Picture {
        width,
        height,
        pixels: (0..height)
            .flat_map(|down| (0..width).map(move |across| normal_at(across, down)))
            .collect(),
    }
}

impl Drawn {
    pub fn tailored(&self) -> Tailored {
        match self {
            Self::AsItIs(source) | Self::ReliefOfEitherKind(source) => source.tailored(),

            Self::Finish { rough, metal } => {
                let each: Vec<Tailored> = [rough, metal]
                    .into_iter()
                    .flatten()
                    .map(|channel| channel.source.tailored())
                    .collect();

                Tailored {
                    most_across: each
                        .iter()
                        .map(|says| says.most_across)
                        .collect::<Option<Vec<u32>>>()
                        .and_then(|sides| sides.into_iter().max()),
                    packs: each
                        .iter()
                        .any(|says| says.packs == Some(false))
                        .then_some(false),
                    ..Tailored::default()
                }
            }

            Self::CutOut { colour, covers } => {
                let of_colour = colour.as_ref().map(Source::tailored);
                let as_numbers = of_colour.as_ref().and_then(|says| says.as_numbers);
                let of_covers = covers.source.tailored();

                let each: Vec<Tailored> = of_colour.into_iter().chain([of_covers]).collect();

                Tailored {
                    most_across: each
                        .iter()
                        .map(|says| says.most_across)
                        .collect::<Option<Vec<u32>>>()
                        .and_then(|sides| sides.into_iter().max()),
                    as_numbers,
                    packs: each
                        .iter()
                        .any(|says| says.packs == Some(false))
                        .then_some(false),
                    ..Tailored::default()
                }
            }
        }
    }

    pub fn bytes(&self) -> Result<Vec<u8>> {
        let _draws = span("draw what a material names");

        match self {
            Self::AsItIs(source) => source.bytes(),
            Self::Finish { rough, metal } => as_png(&finish(rough.as_ref(), metal.as_ref())?),
            Self::CutOut { colour, covers } => as_png(&cut_out(colour.as_ref(), covers)?),

            Self::ReliefOfEitherKind(source) => {
                let bytes = source.bytes()?;

                match decoded(&bytes) {
                    Ok(picture) if !holds_normals(&picture) => as_png(&leaning(&picture)),
                    _ => Ok(bytes),
                }
            }
        }
    }
}
