use std::{collections::BTreeMap, f32::consts::PI};

use glam::Vec3;
use laurus_core::{BYTES_OF_A_HOLD, Hold, Morph};
use laurus_vk::Placed;

use crate::shaders;

const CORNERS_OF_A_BLOCK: u32 = u32::BITS;
const WORDS_OF_A_BLOCK: u32 = 2;

pub type Went = [Vec3; 2];

pub struct Morphed {
    pub by: Placed,
    pub each: Vec<Shifting>,
}

pub struct Shifting {
    blocks: u32,
    first_block: u32,
    many_blocks: u32,
    shifts: u32,
    farthest: f32,
    tilts_at_most: f32,
    pub moves: Vec<(usize, Went)>,
}

#[derive(Default)]
pub struct Written {
    pub words: Vec<u32>,
    pub each: Vec<Shifting>,
}

fn moves_of(morph: &Morph, holds: &[[u8; BYTES_OF_A_HOLD]]) -> Vec<(usize, Went)> {
    let mut moves: BTreeMap<usize, Went> = BTreeMap::new();

    for (corner, shift) in morph.each() {
        let by = Vec3::from(shift.place);
        let hold = holds
            .get(corner as usize)
            .map_or(Hold::FIRST, Hold::unpacked);

        for (joint, _) in hold.pulls() {
            let went = moves.entry(usize::from(joint)).or_default();

            *went = [went[0].min(by), went[1].max(by)];
        }
    }

    moves.into_iter().collect()
}

impl Written {
    pub fn of(morphs: &[Morph], holds: &[u8]) -> Self {
        let holds = holds.as_chunks::<BYTES_OF_A_HOLD>().0;
        let mut written = Self::default();

        for morph in morphs {
            let blocks = written.words.len() as u32;
            let block_of = |corner: &u32| corner / CORNERS_OF_A_BLOCK;

            let first_block = morph.corners.first().map_or(0, block_of);
            let many_blocks = morph
                .corners
                .last()
                .map_or(0, |last| block_of(last) - first_block + 1);

            let mut table = vec![[0_u32; WORDS_OF_A_BLOCK as usize]; many_blocks as usize];

            for corner in &morph.corners {
                table[(block_of(corner) - first_block) as usize][0] |=
                    1 << (corner % CORNERS_OF_A_BLOCK);
            }

            let mut before = 0;

            for [held, first] in &mut table {
                *first = before;
                before += held.count_ones();
            }

            written.words.extend(table.as_flattened());
            written.each.push(Shifting {
                blocks,
                first_block,
                many_blocks,
                shifts: written.words.len() as u32,
                farthest: morph.farthest,
                tilts_at_most: morph.tilts_at_most,
                moves: moves_of(morph, holds),
            });
            written.words.extend(morph.shifts.as_flattened());
        }

        written
    }
}

impl Shifting {
    pub fn weighed(&self, by: &Placed, weight: f32) -> Option<shaders::Weighed> {
        let first = (by.offset() / 4) as u32;
        let [place, normal, turn] = [
            self.farthest * weight,
            self.tilts_at_most * weight,
            PI * weight,
        ];

        let is_felt = weight != 0.0
            && self.many_blocks > 0
            && [place, normal, turn].iter().all(|scale| scale.is_finite());

        is_felt.then_some(shaders::Weighed {
            blocks: first + self.blocks,
            first_block: self.first_block,
            many_blocks: self.many_blocks,
            shifts: first + self.shifts,
            place,
            normal,
            turn,
        })
    }

    pub fn goes(&self, weight: f32) -> impl Iterator<Item = (usize, Went)> {
        self.moves.iter().map(move |(joint, [least, most])| {
            let [one, other] = [*least * weight, *most * weight];

            (*joint, [one.min(other), one.max(other)])
        })
    }
}

#[cfg(test)]
mod tests {
    use glam::Vec3;
    use laurus_core::{Hold, Morph, Shift};

    use super::{Shifting, Written};

    fn shift(up: f32) -> Shift {
        Shift {
            place: [0.0, up, 0.0],
            ..Shift::default()
        }
    }

    fn found(written: &Written, of: &Shifting, corner: u32) -> Option<[u32; 3]> {
        let block = corner / 32;
        let within = block
            .checked_sub(of.first_block)
            .filter(|block| *block < of.many_blocks)?;
        let at = (of.blocks + within * 2) as usize;
        let bit = 1 << (corner % 32);
        let [held, first] = [written.words[at], written.words[at + 1]];

        (held & bit != 0).then(|| {
            let index = first + (held & (bit - 1)).count_ones();
            let at = (of.shifts + index * 3) as usize;

            [0, 1, 2].map(|word| written.words[at + word])
        })
    }

    #[test]
    fn a_shift_is_found_by_its_corner_and_a_corner_no_morph_moves_has_none() {
        let morphs = [
            Morph::of(&[(33, shift(1.0)), (64, shift(-0.5)), (65, shift(0.25))]),
            Morph::default(),
            Morph::of(&[(0, shift(2.0)), (31, shift(1.0)), (400, shift(-2.0))]),
        ];
        let written = Written::of(&morphs, &[]);

        for (morph, of) in morphs.iter().zip(&written.each) {
            for corner in 0..500 {
                let held = morph
                    .corners
                    .iter()
                    .position(|moved| *moved == corner)
                    .map(|index| morph.shifts[index]);

                assert_eq!(found(&written, of, corner), held, "{corner}");
            }
        }
    }

    #[test]
    fn a_morph_goes_as_far_with_each_joint_as_what_that_joint_holds_of_it() {
        let holds: Vec<u8> = [
            Hold::strongest([(0, 1.0)]),
            Hold::strongest([(0, 0.5), (3, 0.5)]),
        ]
        .iter()
        .flat_map(Hold::packed)
        .collect();

        let written = Written::of(&[Morph::of(&[(0, shift(-1.0)), (1, shift(2.0))])], &holds);
        let near = |found: Vec3, wanted: Vec3| found.distance(wanted) < 1e-3;

        let goes: Vec<_> = written.each[0].goes(-0.5).collect();
        let [(first, own), (last, theirs)] = goes[..] else {
            panic!("{goes:?}");
        };

        assert_eq!([first, last], [0, 3]);
        assert!(near(own[0], Vec3::NEG_Y) && near(own[1], Vec3::Y * 0.5));
        assert!(near(theirs[0], Vec3::NEG_Y) && near(theirs[1], Vec3::ZERO));
    }
}
