use std::iter;

use super::sides::Sides;

const EDGES_COUNTED_BY: [&str; 4] = ["n", "w", "e", "s"];
const BLOB_COUNTED_BY: [&str; 8] = ["nw", "n", "ne", "w", "e", "sw", "s", "se"];
const NOT_LAID: u8 = 0xaa;
const ACROSS_THE_EDGES: u32 = 4;
const ACROSS_THE_BLOB: u32 = 12;
const BLOB: [u8; 48] = [
    0x10, 0x14, 0x54, 0x50, 0xd5, 0x5c, 0x74, 0x57, 0x1c, 0x7d, 0x7c, 0x70, 0x11, 0x15, 0x55, 0x51,
    0x1d, 0x7f, 0xfd, 0x71, 0x1f, 0x77, NOT_LAID, 0xf5, 0x01, 0x05, 0x45, 0x41, 0x17, 0xdf, 0xf7,
    0xd1, 0x5f, 0xff, 0xdd, 0xf1, 0x00, 0x04, 0x44, 0x40, 0x75, 0x47, 0xc5, 0x5d, 0x07, 0xc7, 0xd7,
    0xc1,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum Layout {
    Edges,
    Blob,
    CountedEdges,
    CountedBlob,
}

impl Layout {
    pub const ALL: [Self; 4] = [
        Self::Edges,
        Self::Blob,
        Self::CountedEdges,
        Self::CountedBlob,
    ];

    pub const fn name(self) -> &'static str {
        match self {
            Self::Edges => "edges",
            Self::Blob => "blob",
            Self::CountedEdges => "counted-edges",
            Self::CountedBlob => "counted-blob",
        }
    }

    pub const fn said(self) -> &'static str {
        match self {
            Self::Edges => "16 tiles by their edges, 4 × 4",
            Self::Blob => "47 tiles by edges and corners, 12 × 4",
            Self::CountedEdges => "16 tiles by their edges, counted along the set",
            Self::CountedBlob => "47 tiles by edges and corners, counted along the set",
        }
    }

    pub fn named(word: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|layout| layout.name() == word)
    }

    pub const fn is_a_block(self) -> bool {
        matches!(self, Self::Edges | Self::Blob)
    }

    pub fn tiles(self, first: u32, across: u32) -> Vec<(u32, Sides)> {
        let in_a_block = |wide: u32, at: u32| {
            let down = (at / wide).checked_mul(across)?;

            first.checked_add(down)?.checked_add(at % wide)
        };

        let laid: Vec<(Option<u32>, Sides)> = match self {
            Self::Edges => (0..)
                .zip(BLOB)
                .filter(|(at, _)| at % ACROSS_THE_BLOB < ACROSS_THE_EDGES)
                .zip(0..)
                .map(|((_, sides), at)| (in_a_block(ACROSS_THE_EDGES, at), Sides::of_bits(sides)))
                .collect(),

            Self::Blob => (0..)
                .zip(BLOB)
                .filter(|(_, sides)| *sides != NOT_LAID)
                .map(|(at, sides)| (in_a_block(ACROSS_THE_BLOB, at), Sides::of_bits(sides)))
                .collect(),

            Self::CountedEdges => counted(
                Sides::every().filter(|sides| !sides.has_a_corner()),
                &EDGES_COUNTED_BY,
                first,
            ),

            Self::CountedBlob => counted(Sides::every(), &BLOB_COUNTED_BY, first),
        };

        laid.into_iter()
            .filter_map(|(tile, sides)| Some((tile?, sides)))
            .collect()
    }
}

fn counted(
    all: impl Iterator<Item = Sides>,
    order: &[&str],
    first: u32,
) -> Vec<(Option<u32>, Sides)> {
    let mut all: Vec<Sides> = all.collect();

    all.sort_by_key(|sides| sides.counted_by(order));

    iter::zip(0.., all)
        .map(|(at, sides)| (first.checked_add(at), sides))
        .collect()
}
