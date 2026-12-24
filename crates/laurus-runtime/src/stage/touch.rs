use std::collections::BTreeSet;

use bevy_ecs::entity::Entity;
use laurus_physics::{
    Bulk, Joint, Tread, all_one_with, bulk_of, joint_of, joints_that_hold, treads_of,
    would_be_a_body,
};
use laurus_scene::{Id, Known};

use super::Stage;
use crate::motion::what_swings_of;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Felt {
    pub bulks: Vec<Bulk>,
    pub joints: Vec<Joint>,
    pub treads: Vec<Tread>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Touch {
    pub own: Felt,
    pub held_with: Felt,
}

impl Stage {
    pub fn felt_alone(&self, id: &Id) -> Felt {
        let world = &self.game.world;

        world
            .resource::<Known>()
            .entity(id)
            .map_or_else(Felt::default, |entity| Felt {
                bulks: what_swings_of(world, entity).map_or_else(
                    || bulk_of(world, entity).into_iter().collect(),
                    |[bones, _]| bones,
                ),
                joints: joint_of(world, entity).into_iter().collect(),
                treads: Vec::new(),
            })
    }

    pub fn touch_of(&self, id: &Id) -> Touch {
        let world = &self.game.world;
        let Some(entity) = world.resource::<Known>().entity(id) else {
            return Touch::default();
        };

        if let Some([bones, limbs]) = what_swings_of(world, entity) {
            let of = |bulks| Felt {
                bulks,
                ..Felt::default()
            };

            return Touch {
                own: of(bones),
                held_with: of(limbs),
            };
        }

        let solids_of = |body: Entity| {
            all_one_with(world, body)
                .into_iter()
                .filter_map(|solid| bulk_of(world, solid))
        };
        let joint = joint_of(world, entity);

        let held: BTreeSet<Entity> = joint
            .iter()
            .flat_map(|joint| &joint.holds)
            .flat_map(|hold| [hold.one, hold.other])
            .flatten()
            .map(|end| end.of)
            .collect();

        Touch {
            own: Felt {
                bulks: if would_be_a_body(world, entity) {
                    solids_of(entity).collect()
                } else {
                    bulk_of(world, entity).into_iter().collect()
                },
                joints: joint.into_iter().collect(),
                treads: treads_of(world, entity),
            },
            held_with: Felt {
                bulks: held
                    .into_iter()
                    .filter(|body| *body != entity)
                    .flat_map(solids_of)
                    .collect(),
                joints: joints_that_hold(world, entity)
                    .into_iter()
                    .filter(|joint| *joint != entity)
                    .filter_map(|joint| joint_of(world, joint))
                    .collect(),
                treads: Vec::new(),
            },
        }
    }
}
