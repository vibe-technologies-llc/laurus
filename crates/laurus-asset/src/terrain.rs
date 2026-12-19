mod ground;
mod heights;
mod hills;
mod relief;
mod sown;
#[cfg(test)]
mod tests;

use std::sync::Arc;

use glam::Vec3;

pub use crate::terrain::{
    ground::{Ground, Tile, TileId},
    heights::Heights,
    sown::{Grown, PatchId, Sowing},
};

pub const MOST_LAID_OVER: usize = 4;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Lay {
    pub across: f32,
    pub rises: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Covering {
    pub flattest: f32,
    pub steepest: f32,
    pub lowest: Option<f32>,
    pub highest: Option<f32>,
    pub painted: Option<Arc<Heights>>,
}

impl Lay {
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
