use laurus_core::Grid;

use crate::world::TextureId;

pub const MOST_COVERS: usize = 5;
const SHORTEST_REPEAT: f64 = 1e-3;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Look(pub(crate) u32);

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Covered {
    pub look: Look,
    pub repeats_after: f32,
}

#[derive(Clone, Copy, Debug)]
pub struct Ground<'a> {
    pub grid: Grid,
    pub leans: TextureId,
    pub shares: [TextureId; 2],
    pub texels_a_metre: f32,
    pub aside: [f32; 2],
    pub covers: &'a [Covered],
}

impl Ground<'_> {
    pub(crate) fn bytes(&self) -> Vec<u8> {
        let covers = &self.covers[..self.covers.len().min(MOST_COVERS)];
        let Grid { centre, half } = self.grid;

        let [aside_x, aside_z] = self.aside.map(f64::from);
        let [x, y, z] = centre.map(f64::from);

        let middle = [x + aside_x, y, z + aside_z];
        let [x, y, z] = middle.map(|part| (part as f32).to_bits());

        let mut words = vec![
            half.to_bits(),
            x,
            y,
            z,
            self.texels_a_metre.to_bits(),
            covers.len() as u32,
        ];

        for cover in covers {
            let turns = 1.0 / f64::from(cover.repeats_after).max(SHORTEST_REPEAT);

            words.extend([cover.look.0, (turns as f32).to_bits()]);
            words.extend(middle.map(|part| ((part * turns).rem_euclid(1.0) as f32).to_bits()));
        }

        words.into_iter().flat_map(u32::to_ne_bytes).collect()
    }
}
