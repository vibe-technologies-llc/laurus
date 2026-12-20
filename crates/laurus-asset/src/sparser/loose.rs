use laurus_core::{Beside, Besides, WHITE, packed_spot, packed_tint};

use crate::model::Mesh;

const PARTS_OF_A_TINT: usize = 4;
const PARTS_OF_A_SPOT: usize = 2;

#[derive(Clone, Debug, Default)]
pub struct Loose {
    what: Beside,
    parts: Vec<f32>,
}

impl Loose {
    pub const fn empty(what: Beside) -> Self {
        Self {
            what,
            parts: Vec::new(),
        }
    }

    pub fn another(&self) -> Self {
        Self::empty(self.what)
    }

    pub fn of(mesh: &Mesh, corners: usize) -> Self {
        let mut loose = Self::empty(mesh.besides.what);

        if loose.what.is_anything() {
            for corner in 0..corners {
                loose.takes(mesh, corner, [0.0; 2]);
            }
        }

        loose
    }

    const fn parts_a_corner(&self) -> usize {
        (if self.what.is_tinted {
            PARTS_OF_A_TINT
        } else {
            0
        }) + self.what.sets as usize * PARTS_OF_A_SPOT
    }

    pub fn takes(&mut self, mesh: &Mesh, corner: usize, own_spot: [f32; 2]) {
        if self.what.is_tinted {
            self.parts.extend(mesh.besides.tint(corner));
        }

        for set in 1..=self.what.sets {
            self.parts
                .extend(mesh.besides.spot(corner, set).unwrap_or(own_spot));
        }
    }

    pub fn takes_as_it_is(&mut self, from: &Self, corner: usize) {
        self.parts.extend_from_slice(from.of_corner(corner));
    }

    pub fn takes_nothing_yet(&mut self) {
        self.parts
            .resize(self.parts.len() + self.parts_a_corner(), 0.0);
    }

    pub fn adds(&mut self, to: usize, from: &Self, corner: usize) {
        let each = self.parts_a_corner();

        for (sum, part) in self.parts[to * each..][..each]
            .iter_mut()
            .zip(from.of_corner(corner))
        {
            *sum += part;
        }
    }

    pub fn shares_among(&mut self, corner: usize, count: f32) {
        let each = self.parts_a_corner();

        for part in &mut self.parts[corner * each..][..each] {
            *part /= count;
        }
    }

    fn of_corner(&self, corner: usize) -> &[f32] {
        let each = self.parts_a_corner();

        &self.parts[corner * each..][..each]
    }

    pub fn packed(&self) -> Besides<Vec<u8>> {
        let mut bytes = Vec::new();

        for parts in self.parts.chunks(self.parts_a_corner().max(1)) {
            let (tint, spots) = if self.what.is_tinted {
                parts.split_at(PARTS_OF_A_TINT)
            } else {
                (&[][..], parts)
            };

            if self.what.is_tinted {
                bytes.extend(packed_tint(tint.first_chunk().copied().unwrap_or(WHITE)));
            }

            for spot in spots.as_chunks::<PARTS_OF_A_SPOT>().0 {
                bytes.extend(packed_spot(*spot));
            }
        }

        Besides {
            what: self.what,
            bytes,
        }
    }
}
