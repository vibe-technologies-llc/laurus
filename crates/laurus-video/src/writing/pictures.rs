use laurus_color::Chromaticity;
use rav1e::{
    color::{ChromaSamplePosition, ChromaticityPoint},
    prelude::{
        ChromaSampling, ColorDescription, ColorPrimaries, Config, Context, EncoderConfig,
        EncoderStatus, FrameType, MasteringDisplay, MatrixCoefficients, PixelRange, Rational,
        TransferCharacteristics,
    },
};

use super::{Rate, colours::Colours};
use crate::{
    bits::{Unit, obus},
    converting::Planes,
    error::{Error, Result},
};

pub const BITS: u32 = 10;

const SPEED: u8 = 6;
const QUANTIZER: usize = 60;
const SECONDS_BETWEEN_KEYS: u64 = 2;
const FEWEST_PICTURES_BETWEEN_KEYS: u64 = 12;
const PIXELS_OF_A_TILE: usize = 512 * 512;
const MOST_TILES: usize = 16;
const BYTES_OF_A_SAMPLE: usize = 2;
const MARKER_AND_VERSION: u8 = 0x81;
const ANY_LEVEL: u8 = 31;
const TEN_BITS_HALVED_BOTH_WAYS: u8 = 0b0100_1101;

pub struct Shown {
    pub data: Vec<u8>,
    pub number: u64,
    pub is_a_key: bool,
}

pub struct Pictures {
    context: Context<u16>,
    size: [u32; 2],
}

fn on_sixteen_bits(at: Chromaticity) -> ChromaticityPoint {
    let part = |part: f64| (part * 65_536.0).round() as u16;

    ChromaticityPoint {
        x: part(at.x),
        y: part(at.y),
    }
}

fn mastering(colours: Colours) -> Option<MasteringDisplay> {
    let mastered = colours.mastered()?;
    let primaries = mastered.primaries;

    Some(MasteringDisplay {
        primaries: [primaries.red, primaries.green, primaries.blue].map(on_sixteen_bits),
        white_point: on_sixteen_bits(primaries.white),
        max_luminance: (mastered.maximum * f64::from(1 << 8)).round() as u32,
        min_luminance: (mastered.minimum * f64::from(1 << 14)).round() as u32,
    })
}

const fn description(colours: Colours) -> ColorDescription {
    match colours {
        Colours::Bt709 => ColorDescription {
            color_primaries: ColorPrimaries::BT709,
            transfer_characteristics: TransferCharacteristics::BT709,
            matrix_coefficients: MatrixCoefficients::BT709,
        },
        Colours::Hdr10 { .. } => ColorDescription {
            color_primaries: ColorPrimaries::BT2020,
            transfer_characteristics: TransferCharacteristics::SMPTE2084,
            matrix_coefficients: MatrixCoefficients::BT2020NCL,
        },
    }
}

pub fn told_by(key_picture: &[u8]) -> Vec<u8> {
    let mut told = vec![MARKER_AND_VERSION, ANY_LEVEL, TEN_BITS_HALVED_BOTH_WAYS, 0];

    told.extend(only(key_picture, |unit| unit == Unit::Sequence));

    told
}

fn only(bytes: &[u8], keeps: impl Fn(Unit) -> bool) -> Vec<u8> {
    let begins: Vec<(usize, Unit)> = obus(bytes).map(|obu| (obu.at, obu.unit)).collect();
    let ends = begins
        .iter()
        .skip(1)
        .map(|(at, _)| *at)
        .chain([bytes.len()]);

    begins
        .iter()
        .zip(ends)
        .filter(|((_, unit), _)| keeps(*unit))
        .flat_map(|((at, _), ends)| &bytes[*at..ends])
        .copied()
        .collect()
}

impl Pictures {
    pub fn begins(size: [u32; 2], rate: Rate, colours: Colours) -> Result<Self> {
        let [width, height] = size.map(|side| side as usize);
        let a_second = u64::from(rate.a_second());

        let mut config = EncoderConfig::with_speed_preset(SPEED);

        config.width = width;
        config.height = height;
        config.time_base = Rational::new(1, a_second);
        config.bit_depth = BITS as usize;
        config.chroma_sampling = ChromaSampling::Cs420;
        config.chroma_sample_position = ChromaSamplePosition::Vertical;
        config.pixel_range = PixelRange::Limited;
        config.color_description = Some(description(colours));
        config.mastering_display = mastering(colours);
        config.quantizer = QUANTIZER;
        config.min_key_frame_interval = FEWEST_PICTURES_BETWEEN_KEYS;
        config.max_key_frame_interval = SECONDS_BETWEEN_KEYS * a_second;
        config.tiles = (width * height / PIXELS_OF_A_TILE).clamp(1, MOST_TILES);

        let context = Config::new()
            .with_encoder_config(config)
            .new_context()
            .map_err(|source| Error::NoEncoderOfPictures {
                source: Box::new(source),
            })?;

        Ok(Self { context, size })
    }

    fn encoded(&mut self) -> Result<Vec<Shown>> {
        let mut shown = Vec::new();

        loop {
            match self.context.receive_packet() {
                Ok(packet) => shown.push(Shown {
                    data: only(&packet.data, |unit| unit != Unit::Delimiter),
                    number: packet.input_frameno,
                    is_a_key: packet.frame_type == FrameType::KEY,
                }),

                Err(EncoderStatus::Encoded) => {}

                Err(EncoderStatus::NeedMoreData | EncoderStatus::LimitReached) => {
                    return Ok(shown);
                }

                Err(source) => return Err(Error::PictureRefused { source }),
            }
        }
    }

    pub fn takes(&mut self, planes: &Planes) -> Result<Vec<Shown>> {
        if planes.size != self.size || planes.bits != BITS || !planes.is_whole() {
            return Err(Error::OfAnotherShape {
                size: planes.size,
                bits: planes.bits,
            });
        }

        let mut frame = self.context.new_frame();
        let across = [
            self.size[0],
            self.size[0].div_ceil(2),
            self.size[0].div_ceil(2),
        ];

        for ((plane, samples), width) in frame.planes.iter_mut().zip(&planes.samples).zip(across) {
            let bytes: Vec<u8> = samples
                .iter()
                .flat_map(|sample| sample.to_le_bytes())
                .collect();

            plane.copy_from_raw_u8(
                &bytes,
                width as usize * BYTES_OF_A_SAMPLE,
                BYTES_OF_A_SAMPLE,
            );
        }

        self.context
            .send_frame(frame)
            .map_err(|source| Error::PictureRefused { source })?;
        self.encoded()
    }

    pub fn ends(&mut self) -> Result<Vec<Shown>> {
        self.context.flush();
        self.encoded()
    }
}
