use laurus_core::av1::{Chosen, Described, Numbered, Sequence, Subsampled, Tools};

use crate::{
    bits::{Bits, Unit, obus},
    error::{Error, Result},
};

const KEY_FRAME: u32 = 0;
const BYTES_BEFORE_THE_OBUS_OF_AN_AV1C: usize = 4;
const LEVEL_FROM_WHICH_A_TIER_IS_SAID: u32 = 7;
const MOST_OPERATING_POINTS: usize = 32;
const PRIMARIES_OF_BT709: u8 = 1;
const CURVE_OF_SRGB: u8 = 13;
const IDENTITY_MATRIX: u8 = 0;
const UNSPECIFIED: u8 = 2;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Point {
    pub serves: u32,
    pub has_a_decoder_model: bool,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Timed {
    pub points: Vec<Point>,
    pub shows_evenly: bool,
    pub model: Option<Model>,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Model {
    pub bits_of_a_delay: u32,
    pub bits_of_a_removal: u32,
    pub bits_of_a_showing: u32,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Said {
    pub sequence: Sequence,
    pub timed: Timed,
}

pub fn is_a_key_picture(bytes: &[u8]) -> bool {
    obus(bytes)
        .find(|obu| matches!(obu.unit, Unit::Header | Unit::Whole))
        .is_some_and(|obu| {
            let mut bits = Bits::of(obu.payload);

            matches!(bits.flag(), Ok(false)) && bits.read(2).ok() == Some(KEY_FRAME)
        })
}

pub fn in_obus(bytes: &[u8]) -> Result<Sequence> {
    let obu = obus(bytes)
        .find(|obu| obu.unit == Unit::Sequence)
        .ok_or(Error::NoSequence)?;

    Ok(Said::read(obu.payload)?.sequence)
}

pub fn in_a_configuration(bytes: &[u8]) -> Result<Sequence> {
    in_obus(
        bytes
            .get(BYTES_BEFORE_THE_OBUS_OF_AN_AV1C..)
            .ok_or(Error::NoSequence)?,
    )
}

impl Said {
    pub fn read(payload: &[u8]) -> Result<Self> {
        let mut bits = Bits::of(payload);

        let profile = bits.read(3)?;
        let is_still = bits.flag()?;
        let is_reduced = bits.flag()?;

        let timed = if is_reduced {
            bits.read(5)?;

            Timed {
                points: vec![Point::default()],
                ..Timed::default()
            }
        } else {
            timed(&mut bits)?
        };

        let bits_of_a_side = [bits.read(4)? + 1, bits.read(4)? + 1];

        let most = [
            bits.read(bits_of_a_side[0])? + 1,
            bits.read(bits_of_a_side[1])? + 1,
        ];

        let numbered = if !is_reduced && bits.flag()? {
            let bits_of_a_difference = bits.read(4)? + 2;

            Some(Numbered {
                bits_of_a_difference,
                bits_of_a_number: bits_of_a_difference + bits.read(3)? + 1,
            })
        } else {
            None
        };

        let mut tools = Tools {
            large_blocks: bits.flag()?,
            filter_intra: bits.flag()?,
            intra_edge_filter: bits.flag()?,
            screen_content: Chosen::ByThePicture,
            integer_motion: Chosen::ByThePicture,
            ..Tools::default()
        };

        let bits_of_an_order = if is_reduced {
            0
        } else {
            tools_between(&mut bits, &mut tools)?
        };

        tools.superres = bits.flag()?;
        tools.cdef = bits.flag()?;
        tools.restoration = bits.flag()?;

        let coloured = colour(&mut bits, profile)?;

        tools.separate_uv_delta_q = coloured.separate_uv_delta_q;
        tools.film_grain = bits.flag()?;

        Ok(Self {
            sequence: Sequence {
                profile,
                is_still,
                is_reduced,
                most,
                bits_of_a_side,
                bits: coloured.bits,
                subsampled: coloured.subsampled,
                described: coloured.described,
                chroma_sited: coloured.chroma_sited,
                bits_of_an_order,
                numbered,
                tools,
            },
            timed,
        })
    }
}

fn timed(bits: &mut Bits<'_>) -> Result<Timed> {
    let mut timed = Timed::default();

    if bits.flag()? {
        bits.read(32)?;
        bits.read(32)?;
        timed.shows_evenly = bits.flag()?;

        if timed.shows_evenly {
            bits.uvlc()?;
        }

        if bits.flag()? {
            let bits_of_a_delay = bits.read(5)? + 1;

            bits.read(32)?;

            timed.model = Some(Model {
                bits_of_a_delay,
                bits_of_a_removal: bits.read(5)? + 1,
                bits_of_a_showing: bits.read(5)? + 1,
            });
        }
    }

    let has_display_delays = bits.flag()?;
    let count = bits.read(5)? as usize + 1;

    for _ in 0..count.min(MOST_OPERATING_POINTS) {
        let mut point = Point {
            serves: bits.read(12)?,
            has_a_decoder_model: false,
        };

        if bits.read(5)? > LEVEL_FROM_WHICH_A_TIER_IS_SAID {
            bits.read(1)?;
        }

        if let Some(model) = timed.model
            && bits.flag()?
        {
            bits.read(model.bits_of_a_delay)?;
            bits.read(model.bits_of_a_delay)?;
            bits.read(1)?;
            point.has_a_decoder_model = true;
        }

        if has_display_delays && bits.flag()? {
            bits.read(4)?;
        }

        timed.points.push(point);
    }

    Ok(timed)
}

fn tools_between(bits: &mut Bits<'_>, tools: &mut Tools) -> Result<u32> {
    let chosen = |is_on| {
        if is_on { Chosen::Always } else { Chosen::Never }
    };

    tools.interintra_compound = bits.flag()?;
    tools.masked_compound = bits.flag()?;
    tools.warped_motion = bits.flag()?;
    tools.dual_filter = bits.flag()?;
    tools.order_hint = bits.flag()?;

    if tools.order_hint {
        tools.jnt_comp = bits.flag()?;
        tools.ref_frame_mvs = bits.flag()?;
    }

    if !bits.flag()? {
        tools.screen_content = chosen(bits.flag()?);
    }

    if tools.screen_content != Chosen::Never && !bits.flag()? {
        tools.integer_motion = chosen(bits.flag()?);
    }

    Ok(if tools.order_hint {
        bits.read(3)? + 1
    } else {
        0
    })
}

struct Coloured {
    bits: u32,
    subsampled: Subsampled,
    described: Described,
    chroma_sited: u8,
    separate_uv_delta_q: bool,
}

fn colour(bits: &mut Bits<'_>, profile: u32) -> Result<Coloured> {
    let is_high = bits.flag()?;
    let depth = match (profile, is_high) {
        (2, true) if bits.flag()? => 12,
        (_, true) => 10,
        (_, false) => 8,
    };
    let is_monochrome = profile != 1 && bits.flag()?;
    let (primaries, curve, matrix) = if bits.flag()? {
        (bits.small(8)?, bits.small(8)?, bits.small(8)?)
    } else {
        (UNSPECIFIED, UNSPECIFIED, UNSPECIFIED)
    };

    let mut coloured = Coloured {
        bits: depth,
        subsampled: Subsampled::Neither,
        described: Described {
            primaries,
            curve,
            matrix,
            is_full_range: true,
        },
        chroma_sited: 0,
        separate_uv_delta_q: false,
    };

    if is_monochrome {
        coloured.subsampled = Subsampled::Monochrome;
        coloured.described.is_full_range = bits.flag()?;

        return Ok(coloured);
    }

    if primaries != PRIMARIES_OF_BT709 || curve != CURVE_OF_SRGB || matrix != IDENTITY_MATRIX {
        coloured.described.is_full_range = bits.flag()?;
        coloured.subsampled = match profile {
            0 => Subsampled::Both,
            1 => Subsampled::Neither,

            _ if depth == 12 => match bits.flag()? {
                true if bits.flag()? => Subsampled::Both,
                true => Subsampled::Across,
                false => Subsampled::Neither,
            },

            _ => Subsampled::Across,
        };

        if coloured.subsampled == Subsampled::Both {
            coloured.chroma_sited = bits.small(2)?;
        }
    }

    coloured.separate_uv_delta_q = bits.flag()?;

    Ok(coloured)
}
