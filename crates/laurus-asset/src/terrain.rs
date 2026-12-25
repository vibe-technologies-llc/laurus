mod beside;
mod ground;
mod heights;
mod hills;
mod holes;
mod met;
mod paged;
mod relief;
mod road;
mod sounded;
mod sown;
mod stroke;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use glam::{Vec2, Vec3};

pub use crate::terrain::{
    beside::{Beside, Neighbour, Side, Sides, Touched},
    ground::{Ground, Tile, TileId},
    heights::Heights,
    holes::Pierced,
    paged::Area,
    relief::Relief,
    road::{Bed, Road},
    sounded::Underfoot,
    sown::{Grown, PatchId, Sowing},
    stroke::{Brush, Does, Limit, Stroke},
};

pub const MOST_LAID_OVER: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lay {
    pub across: f32,
    pub rises: f32,
    pub aside: Vec2,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Covering {
    pub flattest: f32,
    pub steepest: f32,
    pub lowest: Option<f32>,
    pub highest: Option<f32>,
    pub painted: Option<Arc<Heights>>,
}

impl Covering {
    fn lies_alike(&self, other: &Self) -> bool {
        [self.flattest, self.steepest] == [other.flattest, other.steepest]
            && [self.lowest, self.highest] == [other.lowest, other.highest]
    }

    pub fn lies_otherwise_in(&self, before: &Self, over: &Heights) -> Option<Area> {
        let whole = || Area::whole(over.wide(), over.deep());

        if !self.lies_alike(before) {
            return Some(whole());
        }

        let (painted, differs) = match (&self.painted, &before.painted) {
            (None, None) => return None,
            (Some(painted), None) | (None, Some(painted)) => (painted, painted.is_not_whole_in()),

            (Some(after), Some(before)) => {
                if !after.is_as_large_as(before) {
                    return Some(whole());
                }

                (after, after.differs_in(before))
            }
        };

        differs.map(|area| area.laid_over([painted, over].map(|of| [of.wide(), of.deep()])))
    }
}

impl Area {
    fn laid_over(self, [from, to]: [[u32; 2]; 2]) -> Self {
        let along = |at: u32, axis: usize| {
            f64::from(at) * f64::from(to[axis] - 1) / f64::from(from[axis] - 1)
        };

        Self {
            least: [0, 1]
                .map(|axis| along(self.least[axis].saturating_sub(1), axis).floor() as u32),
            most: [0, 1].map(|axis| along(self.most[axis] + 1, axis).ceil() as u32),
        }
        .wider_by(1)
        .within(to[0], to[1])
    }
}

impl Lay {
    fn number(&self) -> u32 {
        if self.aside == Vec2::ZERO {
            return 0;
        }

        self.aside.x.to_bits().rotate_left(16) ^ self.aside.y.to_bits()
    }

    pub fn spacing(&self, heights: &Heights) -> f32 {
        self.across / (heights.wide() - 1) as f32
    }

    pub fn size(&self, heights: &Heights) -> Vec3 {
        Vec3::new(
            self.across,
            self.rises,
            self.spacing(heights) * (heights.deep() - 1) as f32,
        )
    }

    fn place(&self, heights: &Heights, x: u32, z: u32) -> Vec3 {
        let x = x.min(heights.wide() - 1);
        let z = z.min(heights.deep() - 1);
        let size = self.size(heights);
        let spacing = self.spacing(heights);

        Vec3::new(
            x as f32 * spacing - size.x * 0.5,
            heights.at(x, z) * self.rises,
            z as f32 * spacing - size.z * 0.5,
        )
    }

    pub fn height_at(&self, heights: &Heights, x: f32, z: f32) -> Option<f32> {
        let half = self.size(heights) * 0.5;
        let spacing = self.spacing(heights);

        (x.abs() <= half.x && z.abs() <= half.z)
            .then(|| heights.between((x + half.x) / spacing, (z + half.z) / spacing) * self.rises)
    }
}
