use std::io::Cursor;

use exr::{
    block::{
        self, UncompressedBlock,
        chunk::{CompressedBlock, TileCoordinates},
    },
    compression::Compression,
    math::Vec2,
    meta::{
        attribute::{ChannelList, Chromaticities, EnvironmentMap, SampleType},
        header::Header,
    },
};
use half::f16;
use laurus_color::{Chromaticity, Primaries};

use super::{Canvas, Told, whole_sky};
use crate::error::{Coded, Error, Result, Unsupported};

const MAGIC: &[u8] = &[0x76, 0x2f, 0x31, 0x01];
const WHOLE: Vec2<usize> = Vec2(0, 0);
const COUNTS_OF_WHAT_IS_UNFOLDED: [usize; 5] = [1, 6, 7, 8, 9];
const TIMES_ITS_PIXELS: usize = 4;
const BYTES_BESIDE_ITS_PIXELS: usize = 1 << 16;

struct Parts {
    layer: usize,
    held: [usize; 3],
}

const fn damaged() -> Error {
    Error::DamagedPicture {
        coded: Coded::OpenExr,
    }
}

pub fn is_openexr(bytes: &[u8]) -> bool {
    bytes.starts_with(MAGIC)
}

fn primaries_of(said: Chromaticities) -> Primaries {
    let at = |Vec2(x, y): Vec2<f32>| Chromaticity::at(f64::from(x), f64::from(y));

    Primaries {
        red: at(said.red),
        green: at(said.green),
        blue: at(said.blue),
        white: at(said.white),
    }
}

fn parts_among(channels: &ChannelList) -> Option<[usize; 3]> {
    let is_at_every_pixel = channels
        .list
        .iter()
        .all(|channel| channel.sampling == Vec2(1, 1));
    let named = |name: &str| {
        channels
            .list
            .iter()
            .position(|channel| channel.name.eq_case_insensitive(name))
    };

    if !is_at_every_pixel {
        return None;
    }

    match [named("R"), named("G"), named("B")] {
        [Some(red), Some(green), Some(blue)] => Some([red, green, blue]),
        _ => named("Y").map(|grey| [grey; 3]),
    }
}

fn parts_of(headers: &[Header]) -> Option<Parts> {
    headers.iter().enumerate().find_map(|(layer, header)| {
        Some(Parts {
            layer,
            held: parts_among(&header.channels).filter(|_| !header.deep)?,
        })
    })
}

fn samples(bytes: &[u8], of: SampleType) -> Vec<f32> {
    match of {
        SampleType::F16 => bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|sample| f16::from_ne_bytes(*sample).to_f32())
            .collect(),

        SampleType::F32 => bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|sample| f32::from_ne_bytes(*sample))
            .collect(),

        SampleType::U32 => bytes
            .as_chunks::<4>()
            .0
            .iter()
            .map(|sample| u32::from_ne_bytes(*sample) as f32)
            .collect(),
    }
}

fn laid_onto(
    canvas: &mut impl Canvas,
    block: &UncompressedBlock,
    channels: &ChannelList,
    held: [usize; 3],
) -> Option<()> {
    let Vec2(left, top) = block.index.pixel_position;
    let Vec2(across, down) = block.index.pixel_size;

    let mut texels = vec![[0.0; 3]; across.checked_mul(down)?];

    for line in block.lines(channels) {
        let at = line.location;
        let of = channels.list.get(at.channel)?.sample_type;

        if !held.contains(&at.channel) {
            continue;
        }

        let samples = samples(line.value, of);
        let first = at.position.1.checked_sub(top)?.checked_mul(across)?;

        let row = texels.get_mut(first..first.checked_add(samples.len())?)?;

        for (texel, sample) in row.iter_mut().zip(samples) {
            for (part, held) in texel.iter_mut().zip(held) {
                if held == at.channel {
                    *part = sample;
                }
            }
        }
    }

    for (down, row) in texels.chunks_exact(across.max(1)).enumerate() {
        canvas.takes([left, top + down], row)?;
    }

    Some(())
}

fn bytes_unfolded(header: &Header, block: &CompressedBlock) -> Option<usize> {
    let place = header.get_block_data_indices(block).ok()?;
    let covers = header.get_absolute_block_pixel_coordinates(place).ok()?;

    covers
        .size
        .0
        .checked_mul(covers.size.1)?
        .checked_mul(header.channels.bytes_per_pixel)
}

fn promises_no_more_than_it_covers(header: &Header, block: &CompressedBlock) -> Option<bool> {
    if !matches!(
        header.compression,
        Compression::DWAA(_) | Compression::DWAB(_)
    ) {
        return Some(true);
    }

    let packed = match block {
        CompressedBlock::ScanLine(block) => &block.compressed_pixels_le,
        CompressedBlock::Tile(block) => &block.compressed_pixels_le,
        CompressedBlock::DeepScanLine(_) | CompressedBlock::DeepTile(_) => return None,
    };
    let unfolded = bytes_unfolded(header, block)?;

    let is_as_it_was = packed.len() == unfolded;
    let most = unfolded
        .saturating_mul(TIMES_ITS_PIXELS)
        .saturating_add(BYTES_BESIDE_ITS_PIXELS) as u64;
    let (counts, _) = packed.as_chunks::<8>();

    let promises_enough = COUNTS_OF_WHAT_IS_UNFOLDED
        .iter()
        .filter_map(|at| counts.get(*at))
        .all(|count| u64::from_le_bytes(*count) <= most);

    Some(is_as_it_was || promises_enough)
}

pub fn read_onto(canvas: &mut impl Canvas, bytes: &[u8]) -> Result<Told> {
    let reader = block::read(Cursor::new(bytes), false).map_err(|_| damaged())?;
    let headers = reader.headers();
    let Parts { layer, held } =
        parts_of(headers).ok_or(Error::Unsupported(Unsupported::ExrChannels))?;

    let header = &headers[layer];

    if header.own_attributes.environment_map == Some(EnvironmentMap::Cube) {
        return Err(Error::Unsupported(Unsupported::ExrCube));
    }

    let Vec2(across, down) = header.layer_size;
    let side = |side: usize| u32::try_from(side).unwrap_or(u32::MAX);

    let (width, height) = (side(across), side(down));

    whole_sky(width, height)?;
    canvas.is_as_large_as(width, height);

    let channels = header.channels.clone();
    let told = reader.meta_data().clone();
    let primaries = header
        .shared_attributes
        .chromaticities
        .map_or(Primaries::BT709, primaries_of);

    let is_wanted = |at: TileCoordinates, of: usize| of == layer && at.level_index == WHOLE;
    let chunks = reader
        .filter_chunks(false, |_, at, block| is_wanted(at, block.layer))
        .map_err(|_| damaged())?;

    for chunk in chunks {
        let chunk = chunk.map_err(|_| damaged())?;

        if chunk.layer_index != layer
            || promises_no_more_than_it_covers(&told.headers[layer], &chunk.compressed_block)
                != Some(true)
        {
            return Err(damaged());
        }

        let block =
            UncompressedBlock::decompress_chunk(chunk, &told, false).map_err(|_| damaged())?;

        if block.index.level == WHOLE {
            laid_onto(canvas, &block, &channels, held).ok_or_else(damaged)?;
        }
    }

    Ok(Told {
        width,
        height,
        primaries,
        coded: Coded::OpenExr,
    })
}
