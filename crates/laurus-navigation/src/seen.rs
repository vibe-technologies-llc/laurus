use glam::{DVec2, DVec3};

use crate::tile::TileAt;

#[derive(Clone, Copy, Debug, Default, Hash, PartialEq, Eq, PartialOrd, Ord)]
pub enum Seen {
    #[default]
    InDepth,
    FromTheSide,
    FromAbove,
}

impl Seen {
    pub fn laid(self, at: DVec3) -> DVec3 {
        match self {
            Self::InDepth => at,
            Self::FromTheSide => at.with_z(0.0),
            Self::FromAbove => DVec3::new(at.x, 0.0, -at.y),
        }
    }

    pub fn told(self, laid: DVec3, deep: f64) -> DVec3 {
        match self {
            Self::InDepth => laid,
            Self::FromTheSide => laid.with_z(deep),
            Self::FromAbove => DVec3::new(laid.x, -laid.z, deep),
        }
    }

    pub fn stood_up(self, laid: DVec3) -> DVec3 {
        match self {
            Self::InDepth | Self::FromTheSide => laid,
            Self::FromAbove => DVec3::new(laid.x, -laid.z, laid.y),
        }
    }

    pub fn toward(self, over_the_ground: DVec2) -> DVec3 {
        self.stood_up(DVec3::new(over_the_ground.x, 0.0, over_the_ground.y))
    }

    pub fn is_laid_at(self, tile: TileAt) -> bool {
        self != Self::FromTheSide || tile.z == 0
    }

    pub fn leaves_room_to_step_aside(self) -> bool {
        self != Self::FromTheSide
    }
}
