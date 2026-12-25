mod weave;

use glam::DVec2;

pub use self::weave::{At, Weave};
use crate::parts::Tilemap;

pub const SQUARE: &str = "square";
pub const ISOMETRIC: &str = "isometric";
pub const HEXAGONS: &str = "hexagons";
pub const HEXAGONS_FLAT: &str = "hexagons-flat";
const ISOMETRIC_IS_HIGH: f64 = 0.5;
const REGULAR_HEXAGON_IS_HIGH: f64 = 1.154_700_538_379_251_5;
const REGULAR_HEXAGON_ON_ITS_SIDE_IS_HIGH: f64 = 1.0 / REGULAR_HEXAGON_IS_HIGH;
const LEAST_HIGH: f64 = 1e-3;
const MOST_HIGH: f64 = 1e3;
const MOST_PIXELS_OF_A_TILE: f64 = 4096.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lattice {
    weave: Weave,
    high: f64,
}

impl Default for Lattice {
    fn default() -> Self {
        Self::plain(Weave::Square)
    }
}

impl Lattice {
    pub const fn plain(weave: Weave) -> Self {
        let high = match weave {
            Weave::Square => 1.0,
            Weave::Isometric => ISOMETRIC_IS_HIGH,
            Weave::Hexagons => REGULAR_HEXAGON_IS_HIGH,
            Weave::HexagonsFlat => REGULAR_HEXAGON_ON_ITS_SIDE_IS_HIGH,
        };

        Self { weave, high }
    }

    pub fn of(tilemap: &Tilemap) -> Self {
        let plain = Self::plain(Weave::of_or_square(tilemap));
        let said = tilemap
            .metres_high
            .map(|high| f64::from(high) / f64::from(tilemap.metres))
            .filter(|high| !plain.weave.is_square() && high.is_finite());

        said.map_or(plain, |high| Self {
            high: high.clamp(LEAST_HIGH, MOST_HIGH),
            ..plain
        })
    }

    pub const fn weave(&self) -> Weave {
        self.weave
    }

    pub const fn high(&self) -> f64 {
        self.high
    }

    pub fn pixels_of_a_picture(&self, tilemap: &Tilemap) -> [u32; 2] {
        let wide = tilemap.pixels.max(1);

        if self.weave.is_square() {
            return [wide; 2];
        }

        let as_the_cell = (f64::from(wide) * self.high)
            .round()
            .clamp(1.0, MOST_PIXELS_OF_A_TILE);

        [
            wide,
            tilemap.pixels_high.unwrap_or(as_the_cell as u32).max(1),
        ]
    }

    pub fn high_of_a_picture(&self, tilemap: &Tilemap) -> f64 {
        let [wide, high] = self.pixels_of_a_picture(tilemap).map(f64::from);

        let is_as_the_cell = (high - self.high * wide).abs() < 1.0;

        if is_as_the_cell {
            self.high
        } else {
            high / wide
        }
    }

    #[inline]
    pub fn laid(&self, over_the_cells: DVec2) -> DVec2 {
        let DVec2 { x, y } = over_the_cells;

        match self.weave {
            Weave::Square => over_the_cells,
            Weave::Isometric => DVec2::new((x + y) * 0.5, (y - x) * 0.5 * self.high),
            Weave::Hexagons | Weave::HexagonsFlat => DVec2::new(x, y * self.high),
        }
    }

    fn over_the_cells(&self, at: DVec2) -> DVec2 {
        let up = at.y / self.high;

        match self.weave {
            Weave::Square => at,
            Weave::Isometric => DVec2::new(at.x - up, at.x + up),
            Weave::Hexagons | Weave::HexagonsFlat => DVec2::new(at.x, up),
        }
    }

    pub fn cell_at(&self, at: DVec2) -> At {
        self.weave.cell_over(self.over_the_cells(at))
    }

    pub fn corners(&self, cell: At) -> Vec<DVec2> {
        (0..self.weave.sides().len())
            .map(|corner| self.laid(self.weave.corner(cell, corner)))
            .collect()
    }

    pub fn middle(&self, cell: At) -> DVec2 {
        self.laid(self.weave.middle(cell))
    }

    pub fn foot(&self, cell: At) -> DVec2 {
        self.middle(cell) - DVec2::new(0.5, self.high * 0.5)
    }

    pub fn origin(&self, cell: At) -> DVec2 {
        self.laid(self.weave.origin(cell))
    }

    pub fn cells_within(&self, [least, most]: [DVec2; 2]) -> [At; 2] {
        let corners = [
            least,
            DVec2::new(most.x, least.y),
            most,
            DVec2::new(least.x, most.y),
        ]
        .map(|corner| self.over_the_cells(corner));

        self.weave.cells_within([
            corners.into_iter().fold(DVec2::INFINITY, DVec2::min),
            corners.into_iter().fold(DVec2::NEG_INFINITY, DVec2::max),
        ])
    }

    pub fn bounds(&self, [wide, high]: [usize; 2]) -> [DVec2; 2] {
        let [least, most] = self.weave.bounds([wide, high]);

        [
            least,
            DVec2::new(most.x, least.y),
            most,
            DVec2::new(least.x, most.y),
        ]
        .map(|corner| self.laid(corner))
        .into_iter()
        .fold(
            [DVec2::INFINITY, DVec2::NEG_INFINITY],
            |[least, most], corner| [least.min(corner), most.max(corner)],
        )
    }

    pub fn ranks_between(&self, low: f64, high: f64) -> [i64; 2] {
        let apart = self.weave.share_of_a_cell_between_ranks();
        let [top, foot] = [-high / self.high, -low / self.high];

        [
            ((top - 1.0) / apart).ceil() as i64,
            (foot / apart).floor() as i64,
        ]
    }
}

#[cfg(test)]
mod tests;
