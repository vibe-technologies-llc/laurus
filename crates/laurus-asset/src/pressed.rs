use std::{iter, ops::Range};

use lz4_flex::block::{compress, decompress};
use meshoptimizer_rs::{
    Limits, Workspace,
    codec::{
        IndexEncoding, VertexEncoding, encode_index_buffer, encode_index_sequence,
        encode_vertex_buffer,
    },
};
use rayon::prelude::*;

use crate::{
    error::Result,
    gltf::{
        data::MOST_OUT_OF_A_BYTE,
        squeezed::{Filter, Mode, Squeezed},
    },
    packed::{Reader, Stream, Told, Writer},
    stored::Kind,
};

const BYTES_OF_AN_INDEX: usize = 4;
const CORNERS_OF_A_TRIANGLE: usize = 3;
const TURNS_IN_A_BYTE: usize = 4;
const BITS_OF_A_TURN: usize = 2;
const FEWEST_BYTES_PRESSED: usize = 256;
const NO_LIMITS: Limits = Limits {
    max_bytes: usize::MAX,
    max_work: u64::MAX,
};

const PLAINLY: u8 = 0;
const BY_ATTRIBUTES: u8 = 1;
const BY_TRIANGLES: u8 = 2;
const IN_SEQUENCE: u8 = 3;
const BY_CLUSTERS: u8 = 4;

#[derive(Clone, Copy)]
struct Piece {
    how: u8,
    stride: u8,
    whole: u64,
    coded: u64,
    kept: u64,
}

struct Coded {
    how: u8,
    stride: u8,
    bytes: Vec<u8>,
}

struct Pressed {
    piece: Piece,
    bytes: Vec<u8>,
}

fn indices_in(bytes: &[u8]) -> Vec<u32> {
    bytes
        .as_chunks::<BYTES_OF_AN_INDEX>()
        .0
        .iter()
        .map(|bytes| u32::from_le_bytes(*bytes))
        .collect()
}

const fn bytes_of_the_turns(triangles: usize) -> usize {
    triangles.div_ceil(TURNS_IN_A_BYTE)
}

fn turned_from(coded: [u32; 3], triangle: [u32; 3]) -> Option<u8> {
    (0..CORNERS_OF_A_TRIANGLE as u8).find(|turns| {
        let mut turned = coded;

        turned.rotate_left(usize::from(*turns));
        turned == triangle
    })
}

fn squeezed_triangles(coded: &[u8], count: usize) -> Option<Vec<u32>> {
    Squeezed {
        bytes: coded,
        stride: BYTES_OF_AN_INDEX,
        count,
        mode: Mode::Triangles,
        filter: Filter::None,
    }
    .unpacked()
    .map(|whole| indices_in(&whole))
}

fn by_triangles(indices: &[u32]) -> Option<Vec<u8>> {
    let mut coded = encode_index_buffer(
        indices,
        IndexEncoding::DEFAULT,
        &mut Workspace::new(NO_LIMITS),
    )
    .ok()?;

    let begun_elsewhere = squeezed_triangles(&coded, indices.len())?;
    let (triangles, _) = indices.as_chunks::<CORNERS_OF_A_TRIANGLE>();
    let mut turns = vec![0; bytes_of_the_turns(triangles.len())];

    for (at, (coded, triangle)) in begun_elsewhere
        .as_chunks()
        .0
        .iter()
        .zip(triangles)
        .enumerate()
    {
        turns[at / TURNS_IN_A_BYTE] |=
            turned_from(*coded, *triangle)? << (at % TURNS_IN_A_BYTE * BITS_OF_A_TURN);
    }

    coded.extend(turns);

    Some(coded)
}

fn triangles_from(coded: &[u8], count: usize) -> Option<Vec<u32>> {
    let bytes = bytes_of_the_turns(count / CORNERS_OF_A_TRIANGLE);
    let (coded, turns) = coded.split_at_checked(coded.len().checked_sub(bytes)?)?;
    let mut indices = squeezed_triangles(coded, count)?;

    for (at, triangle) in indices
        .as_chunks_mut::<CORNERS_OF_A_TRIANGLE>()
        .0
        .iter_mut()
        .enumerate()
    {
        let turned = turns[at / TURNS_IN_A_BYTE] >> (at % TURNS_IN_A_BYTE * BITS_OF_A_TURN);

        triangle.rotate_left(usize::from(turned) % TURNS_IN_A_BYTE % CORNERS_OF_A_TRIANGLE);
    }

    Some(indices)
}

fn over_all_clusters(local: &[u8], clusters: &[[u8; 2]]) -> Option<Vec<u32>> {
    let mut indices = Vec::with_capacity(local.len());
    let mut left = local;
    let mut first = 0_u32;

    for [corners, triangles] in clusters {
        let (own, rest) = left.split_at_checked(usize::from(*triangles) * CORNERS_OF_A_TRIANGLE)?;

        indices.extend(own.iter().map(|corner| first + u32::from(*corner)));
        first = first.checked_add(u32::from(*corners))?;
        left = rest;
    }

    left.is_empty().then_some(indices)
}

fn within_each_cluster(indices: &[u32], clusters: &[[u8; 2]]) -> Option<Vec<u8>> {
    let mut local = Vec::with_capacity(indices.len());
    let mut left = indices;
    let mut first = 0_u32;

    for [corners, triangles] in clusters {
        let (own, rest) = left.split_at_checked(usize::from(*triangles) * CORNERS_OF_A_TRIANGLE)?;

        for index in own {
            local.push(u8::try_from(index.checked_sub(first)?).ok()?);
        }

        first = first.checked_add(u32::from(*corners))?;
        left = rest;
    }

    left.is_empty().then_some(local)
}

fn by_clusters(local: &[u8], clusters: &[[u8; 2]]) -> Option<Vec<u8>> {
    let count = u32::try_from(clusters.len()).ok()?;
    let triangles = by_triangles(&over_all_clusters(local, clusters)?)?;

    Some([&count.to_le_bytes(), clusters.as_flattened(), &triangles].concat())
}

fn from_clusters(coded: &[u8], whole: usize) -> Option<Vec<u8>> {
    let (count, rest) = coded.split_first_chunk()?;
    let count = u32::from_le_bytes(*count) as usize;

    let (clusters, triangles) = rest.split_at_checked(count.checked_mul(2)?)?;

    within_each_cluster(
        &triangles_from(triangles, whole)?,
        clusters.as_chunks::<2>().0,
    )
}

fn in_sequence(indices: &[u32]) -> Option<Vec<u8>> {
    encode_index_sequence(
        indices,
        IndexEncoding::DEFAULT,
        &mut Workspace::new(NO_LIMITS),
    )
    .ok()
}

impl Told {
    const fn else_told(&self) -> Option<Self> {
        match self {
            Self::Triangles => Some(Self::Sequence),
            Self::Attributes { .. } | Self::Sequence | Self::Clusters { .. } => None,
        }
    }

    fn coded(&self, whole: &[u8]) -> Option<Coded> {
        let (how, stride, bytes) = match self {
            Self::Attributes { stride } => {
                let each = usize::from(*stride);
                let coded = encode_vertex_buffer(
                    whole,
                    whole.len().checked_div(each)?,
                    each,
                    VertexEncoding::DEFAULT,
                    &mut Workspace::new(NO_LIMITS),
                );

                (BY_ATTRIBUTES, *stride, coded.ok()?)
            }

            Self::Triangles => (BY_TRIANGLES, 0, by_triangles(&indices_in(whole))?),
            Self::Sequence => (IN_SEQUENCE, 0, in_sequence(&indices_in(whole))?),
            Self::Clusters { each } => (BY_CLUSTERS, 0, by_clusters(whole, each)?),
        };

        Some(Coded { how, stride, bytes })
    }
}

fn uncoded(piece: &Piece, coded: &[u8]) -> Option<Vec<u8>> {
    let whole = usize::try_from(piece.whole).ok()?;
    let squeezed = |mode, stride: usize| {
        (stride > 0 && whole.is_multiple_of(stride)).then_some(Squeezed {
            bytes: coded,
            stride,
            count: whole / stride,
            mode,
            filter: Filter::None,
        })
    };

    match piece.how {
        PLAINLY => (coded.len() == whole).then(|| coded.to_vec()),
        BY_ATTRIBUTES => squeezed(Mode::Attributes, usize::from(piece.stride))?.unpacked(),
        BY_TRIANGLES => whole.is_multiple_of(BYTES_OF_AN_INDEX).then(|| {
            triangles_from(coded, whole / BYTES_OF_AN_INDEX)
                .map(|indices| indices.into_iter().flat_map(u32::to_le_bytes).collect())
        })?,
        IN_SEQUENCE => squeezed(Mode::Indices, BYTES_OF_AN_INDEX)?.unpacked(),
        BY_CLUSTERS => from_clusters(coded, whole),
        _ => None,
    }
}

impl Pressed {
    fn of(coded: Coded, whole: usize) -> Self {
        let Coded { how, stride, bytes } = coded;

        let tighter = compress(&bytes);
        let coded = bytes.len() as u64;
        let bytes = if tighter.len() < bytes.len() {
            tighter
        } else {
            bytes
        };

        Self {
            piece: Piece {
                how,
                stride,
                whole: whole as u64,
                coded,
                kept: bytes.len() as u64,
            },
            bytes,
        }
    }

    fn from(told: Option<&Told>, whole: &[u8]) -> Self {
        iter::successors(told.cloned(), Told::else_told)
            .filter_map(|told| told.coded(whole))
            .map(|coded| Self::of(coded, whole.len()))
            .find(|pressed| pressed.piece.unpressed(&pressed.bytes).as_deref() == Some(whole))
            .unwrap_or_else(|| {
                Self::of(
                    Coded {
                        how: PLAINLY,
                        stride: 0,
                        bytes: whole.to_vec(),
                    },
                    whole.len(),
                )
            })
    }
}

impl Piece {
    fn write(&self, writer: &mut Writer) {
        writer.byte(self.how);
        writer.byte(self.stride);
        writer.long(self.whole);
        writer.long(self.coded);
        writer.long(self.kept);
    }

    fn read(reader: &mut Reader<'_>) -> Result<Self> {
        Ok(Self {
            how: reader.byte()?,
            stride: reader.byte()?,
            whole: reader.long()?,
            coded: reader.long()?,
            kept: reader.long()?,
        })
    }

    fn holds_no_more_than_it_may(&self) -> bool {
        let most = |bytes: u64| bytes.saturating_mul(MOST_OUT_OF_A_BYTE as u64);

        self.kept <= self.coded && self.coded <= most(self.kept) && self.whole <= most(self.coded)
    }

    fn unpressed(&self, kept: &[u8]) -> Option<Vec<u8>> {
        if !self.holds_no_more_than_it_may() {
            return None;
        }

        if self.kept == self.coded {
            return uncoded(self, kept);
        }

        let coded = decompress(kept, usize::try_from(self.coded).ok()?).ok()?;

        (coded.len() as u64 == self.coded)
            .then_some(coded)
            .and_then(|coded| uncoded(self, &coded))
    }
}

fn cut_up<'a>(whole: &'a [u8], streams: &'a [Stream]) -> Vec<(Option<&'a Told>, Range<usize>)> {
    let mut pieces = Vec::new();
    let mut at = 0;

    let worth_it = streams
        .iter()
        .filter(|stream| stream.within.len() >= FEWEST_BYTES_PRESSED);

    for Stream { within, told } in worth_it {
        if at < within.start {
            pieces.push((None, at..within.start));
        }

        pieces.push((Some(told), within.clone()));
        at = within.end;
    }

    if at < whole.len() {
        pieces.push((None, at..whole.len()));
    }

    pieces
}

pub fn pressed(whole: &[u8], streams: &[Stream]) -> Vec<u8> {
    let pressed: Vec<Pressed> = cut_up(whole, streams)
        .into_par_iter()
        .map(|(told, within)| Pressed::from(told, &whole[within]))
        .collect();

    let mut writer = Writer::default();

    writer.each(&pressed, |writer, pressed| pressed.piece.write(writer));

    let mut bytes = writer.done();

    for pressed in pressed {
        bytes.extend(pressed.bytes);
    }

    bytes
}

pub fn pressed_not_at_all(whole: &[u8]) -> Vec<u8> {
    let mut writer = Writer::default();
    let piece = Piece {
        how: PLAINLY,
        stride: 0,
        whole: whole.len() as u64,
        coded: whole.len() as u64,
        kept: whole.len() as u64,
    };

    writer.each(&[piece], |writer, piece| piece.write(writer));

    [&writer.done(), whole].concat()
}

pub fn unpressed(kind: Kind, bytes: &[u8]) -> Result<Vec<u8>> {
    let mut reader = Reader::new(kind, bytes);

    let pieces = reader.each(Piece::read)?;
    let together = pieces
        .iter()
        .try_fold(0_u64, |all, piece| all.checked_add(piece.whole))
        .filter(|all| *all <= (bytes.len() as u64).saturating_mul(MOST_OUT_OF_A_BYTE as u64))
        .and_then(|all| usize::try_from(all).ok())
        .ok_or_else(|| reader.unreadable())?;

    let kept = pieces
        .iter()
        .map(|piece| Ok((piece, reader.taken_as_long_as(piece.kept)?)))
        .collect::<Result<Vec<_>>>()?;

    reader.end()?;

    let whole = kept
        .into_par_iter()
        .map(|(piece, kept)| {
            piece
                .unpressed(kept)
                .filter(|whole| whole.len() as u64 == piece.whole)
        })
        .collect::<Option<Vec<_>>>()
        .ok_or_else(|| reader.unreadable())?;

    let mut joined = Vec::with_capacity(together);

    for piece in whole {
        joined.extend(piece);
    }

    Ok(joined)
}

#[cfg(test)]
mod tests {
    use super::{Pressed, pressed, pressed_not_at_all, unpressed};
    use crate::{
        packed::{Told, Writer},
        stored::Kind,
    };

    const KIND: Kind = Kind::Model;

    fn strip(triangles: u32) -> Vec<u32> {
        (0..triangles).flat_map(|at| [at, at + 1, at + 2]).collect()
    }

    fn whole_of_each() -> (Vec<u8>, Vec<crate::packed::Stream>) {
        let corners: Vec<u8> = (0..400_u32)
            .flat_map(|at| [at, at * at, 7, at / 3, at ^ 0x55].map(u32::to_le_bytes))
            .flatten()
            .collect();
        let clusters = [[4, 100], [4, 100]];
        let local: Vec<u8> = (0..600_u32).map(|at| (at / 3 + at % 3) as u8 % 4).collect();

        let mut writer = Writer::default();

        writer.floats(&[1.0, 2.0]);
        writer.stream(&corners, Told::Attributes { stride: 20 });
        writer.indices(&strip(500), Told::Triangles);
        writer.indices(&strip(90), Told::Sequence);
        writer.stream(
            &local,
            Told::Clusters {
                each: clusters.to_vec(),
            },
        );
        writer.number(9);

        writer.with_its_streams()
    }

    #[test]
    fn what_is_pressed_comes_out_to_the_last_byte_and_is_smaller() {
        let (whole, streams) = whole_of_each();

        let kept = pressed(&whole, &streams);

        assert_eq!(streams.len(), 4);
        assert!(
            kept.len() * 2 < whole.len(),
            "{} {}",
            kept.len(),
            whole.len()
        );
        assert_eq!(unpressed(KIND, &kept).expect("what was pressed"), whole);
        assert_eq!(
            unpressed(KIND, &pressed_not_at_all(&whole)).expect("what was not"),
            whole
        );
    }

    fn is_kept(told: &Told, whole: &[u8]) -> u8 {
        let pressed = Pressed::from(Some(told), whole);

        assert_eq!(
            pressed.piece.unpressed(&pressed.bytes).as_deref(),
            Some(whole)
        );

        pressed.piece.how
    }

    #[test]
    fn triangles_that_begin_at_any_corner_begin_there_again() {
        let whole: Vec<u8> = strip(400)
            .as_chunks::<3>()
            .0
            .iter()
            .enumerate()
            .flat_map(|(at, triangle)| {
                let mut turned = *triangle;

                turned.rotate_left(at * at % 3);
                turned
            })
            .flat_map(u32::to_le_bytes)
            .collect();

        assert_eq!(is_kept(&Told::Triangles, &whole), super::BY_TRIANGLES);
    }

    #[test]
    fn what_a_code_cannot_keep_is_kept_another_way() {
        let whole: Vec<u8> = (0..400_u32).flat_map(u32::to_le_bytes).collect();
        let in_no_corners = Told::Attributes { stride: 28 };

        assert_eq!(is_kept(&Told::Triangles, &whole), super::IN_SEQUENCE);
        assert_eq!(is_kept(&in_no_corners, &whole), super::PLAINLY);
    }

    #[test]
    fn a_piece_that_claims_more_than_it_may_or_ends_early_is_refused() {
        let (whole, streams) = whole_of_each();

        let kept = pressed(&whole, &streams);
        let claims = |at: usize, bytes: u64| {
            let mut claiming = kept.clone();

            claiming[at..at + 8].copy_from_slice(&bytes.to_le_bytes());

            unpressed(KIND, &claiming).is_err()
        };

        assert!(claims(6, u64::MAX));
        assert!(claims(6, 1 << 40));
        assert!(claims(14, 1 << 40));
        assert!(claims(22, 1));
        assert!(unpressed(KIND, &kept[..kept.len() - 1]).is_err());
        assert!(unpressed(KIND, &[&kept[..], &[0]].concat()).is_err());
        assert!(unpressed(KIND, &[]).is_err());
    }
}
