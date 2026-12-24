use std::collections::{HashMap, HashSet};

use bevy_ecs::entity::Entity;
use glam::DVec3;
use rapier3d_f64::prelude::{Aabb, ColliderHandle, InteractionGroups, Pose};

#[derive(Clone, Copy, Debug, Hash, PartialEq, Eq)]
pub enum Vessel {
    Solid(ColliderHandle),
    Tiles(Entity),
}

#[derive(Clone, Copy)]
pub struct Lay {
    pub stands: Pose,
    pub velocity: DVec3,
    pub reaches: Aabb,
    pub meets: InteractionGroups,
}

#[derive(Default)]
pub struct Poured(HashMap<Vessel, Lay>);

impl Vessel {
    fn numbered(self) -> (bool, u64) {
        match self {
            Self::Solid(solid) => {
                let (index, generation) = solid.into_raw_parts();

                (false, u64::from(index) << u32::BITS | u64::from(generation))
            }

            Self::Tiles(entity) => (true, entity.to_bits()),
        }
    }
}

impl Lay {
    fn stands_as(&self, other: &Self) -> bool {
        self.stands == other.stands && self.velocity == other.velocity
    }
}

impl Poured {
    pub fn stands_now(&mut self, vessel: Vessel, now: Lay) -> Option<Lay> {
        self.0
            .insert(vessel, now)
            .filter(|before| !before.stands_as(&now))
    }

    pub fn lets_go_of_all_but(&mut self, there: &[Vessel]) -> Vec<Lay> {
        if self.0.len() == there.len() {
            return Vec::new();
        }

        let there: HashSet<Vessel> = there.iter().copied().collect();
        let mut gone: Vec<(Vessel, Lay)> = self
            .0
            .extract_if(|vessel, _| !there.contains(vessel))
            .collect();

        gone.sort_unstable_by_key(|(vessel, _)| vessel.numbered());
        gone.into_iter().map(|(_, lay)| lay).collect()
    }
}
