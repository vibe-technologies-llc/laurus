use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::ChildOf,
    system::Query,
};
use laurus_scene::Clock;
use rapier3d_f64::prelude::{ColliderHandle, PairFilterContext, PhysicsHooks, SolverFlags};

use crate::{breaking::Shard, physics::owner};

#[derive(Debug, Default)]
pub struct KeptApart {
    slipping: EntityHashSet,
    broke_from: EntityHashMap<Entity>,
}

impl KeptApart {
    pub fn now(clock: &Clock, shards: &Query<'_, '_, (Entity, &Shard, &ChildOf)>) -> Self {
        let now = clock.steps as f64 * clock.passed.as_secs_f64();

        let slipping: EntityHashSet = shards
            .iter()
            .filter(|(_, shard, _)| shard.slips_until.is_some_and(|until| now < until))
            .map(|(entity, ..)| entity)
            .collect();
        let broke_from = if slipping.is_empty() {
            EntityHashMap::default()
        } else {
            shards
                .iter()
                .map(|(entity, _, whole)| (entity, whole.parent()))
                .collect()
        };

        Self {
            slipping,
            broke_from,
        }
    }

    fn pass(&self, one: Entity, other: Entity) -> bool {
        let is_slipping = self.slipping.contains(&one) || self.slipping.contains(&other);

        one == other
            || is_slipping
                && self
                    .broke_from
                    .get(&one)
                    .is_some_and(|whole| self.broke_from.get(&other) == Some(whole))
    }
}

impl PhysicsHooks for KeptApart {
    fn filter_contact_pair(&self, context: &PairFilterContext<'_>) -> Option<SolverFlags> {
        let whose = |solid: ColliderHandle| {
            context
                .colliders
                .get(solid)
                .and_then(|solid| owner(solid.user_data))
        };
        let pass = whose(context.collider1)
            .zip(whose(context.collider2))
            .is_some_and(|(one, other)| self.pass(one, other));

        (!pass).then_some(SolverFlags::COMPUTE_RIGID_IMPULSES)
    }
}
