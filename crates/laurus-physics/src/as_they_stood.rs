use bevy_ecs::{
    entity::EntityHashMap,
    world::{Mut, World},
};
use laurus_scene::Place;
use rapier3d_f64::prelude::{ColliderHandle, Pose};

use crate::{
    physics::{Embodied, Physics},
    underway::standing_as,
};

impl Physics {
    fn solid_is_met_at(&mut self, solid: ColliderHandle, pose: Pose) -> Option<Pose> {
        let collider = self.world.colliders.get_mut(solid)?;
        let was = *collider.position();

        collider.set_position(pose);

        let around = collider.compute_aabb();

        self.world
            .broad_phase
            .set_aabb(&self.world.integration_parameters, solid, around);

        Some(was)
    }

    fn solids_borne_as(
        &self,
        world: &World,
        stood: &EntityHashMap<Place>,
    ) -> Vec<(ColliderHandle, Pose)> {
        let borne = stood.keys().filter_map(|entity| {
            let body = self
                .world
                .bodies
                .get(world.get::<Embodied>(*entity)?.body)?;

            Some((self.pose_of(&standing_as(world, *entity, stood)), body))
        });

        borne
            .flat_map(|(stands, body)| {
                body.colliders().iter().filter_map(move |solid| {
                    let within = *self.world.colliders.get(*solid)?.position_wrt_parent()?;

                    Some((*solid, stands * within))
                })
            })
            .collect()
    }
}

pub fn with_bodies_met_where_they_stood(
    world: &mut World,
    stood: &EntityHashMap<Place>,
    does: impl FnOnce(&mut World),
) {
    if stood.is_empty() {
        does(world);

        return;
    }

    let lent = world.resource_scope(|world, mut physics: Mut<'_, Physics>| {
        let lent = physics.solids_borne_as(world, stood);

        lent.into_iter()
            .filter_map(|(solid, pose)| Some((solid, physics.solid_is_met_at(solid, pose)?)))
            .collect::<Vec<_>>()
    });

    does(world);

    let mut physics = world.resource_mut::<Physics>();

    for (solid, pose) in lent {
        physics.solid_is_met_at(solid, pose);
    }
}
