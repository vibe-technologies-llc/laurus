use bevy_ecs::{
    entity::{Entity, EntityHashMap, EntityHashSet},
    hierarchy::ChildOf,
    system::Query,
};
use laurus_scene::Clock;
use rapier3d_f64::prelude::{
    ColliderHandle, ContactModificationContext, ModifiableManifold, PairFilterContext,
    PhysicsHooks, RigidBodyHandle, SolverFlags, Vector,
};

use crate::{
    breaking::Shard,
    physics::{IS_SOFT, is_a_platform, owner},
    plane::Plane,
};

const LEAST_UPWARD_TO_BEAR: f64 = 0.54;
const METRES_SUNK_BY_WHAT_RESTS: f64 = 0.02;
const LEAST_ACROSS_TO_STOP_ANYTHING: f64 = 1e-3;

const NOT_MET: u32 = 0;
const BEARS: u32 = 1;
const PASSES: u32 = 2;

#[derive(Debug, Default)]
pub struct KeptApart {
    slipping: EntityHashSet,
    broke_from: EntityHashMap<Entity>,
    seconds_of_a_step: f64,
    is_in_a_plane: bool,
}

fn faces_within_the_plane(met: &mut ModifiableManifold<'_>) {
    let through = met.normal.z;

    if through == 0.0 {
        return;
    }

    let across = met.normal.x.hypot(met.normal.y);

    if across < LEAST_ACROSS_TO_STOP_ANYTHING {
        met.solver_contacts.clear();

        return;
    }

    *met.normal = Vector::new(met.normal.x / across, met.normal.y / across, 0.0);

    for contact in met.solver_contacts.iter_mut() {
        contact.dist /= across;
    }
}

impl KeptApart {
    pub fn now(
        clock: &Clock,
        shards: &Query<'_, '_, (Entity, &Shard, &ChildOf)>,
        plane: Option<Plane>,
    ) -> Self {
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
            seconds_of_a_step: clock.passed.as_secs_f64(),
            is_in_a_plane: plane.is_some(),
        }
    }

    pub fn over_steps_of(seconds: f64, plane: Option<Plane>) -> Self {
        Self {
            seconds_of_a_step: seconds,
            is_in_a_plane: plane.is_some(),
            ..Self::default()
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
        let is_soft = |solid: ColliderHandle| {
            context
                .colliders
                .get(solid)
                .is_some_and(|solid| solid.user_data & IS_SOFT != 0)
        };

        if is_soft(context.collider1) || is_soft(context.collider2) {
            return None;
        }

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

    fn modify_solver_contacts(&self, context: &mut ContactModificationContext<'_>) {
        if self.is_in_a_plane
            && let Some(met) = context.rigid_mut()
        {
            faces_within_the_plane(met);
        }

        let [Some(one), Some(other)] =
            [context.collider1, context.collider2].map(|solid| context.colliders.get(solid))
        else {
            return;
        };

        let above_the_platform = if is_a_platform(one.user_data) {
            1.0
        } else if is_a_platform(other.user_data) {
            -1.0
        } else {
            return;
        };

        let speed = |body: Option<RigidBodyHandle>| {
            body.and_then(|body| context.bodies.get(body))
                .map_or(0.0, |body| body.linvel().y)
        };
        let falls = (speed(context.rigid_body1) - speed(context.rigid_body2)) * above_the_platform;
        let deepest_landed = METRES_SUNK_BY_WHAT_RESTS + falls.max(0.0) * self.seconds_of_a_step;

        let Some(met) = context.rigid_mut() else {
            return;
        };

        let faces_up = met.normal.y * above_the_platform >= LEAST_UPWARD_TO_BEAR;
        let sunk = met
            .solver_contacts
            .iter()
            .map(|contact| -contact.dist)
            .fold(0.0, f64::max);
        let is_among_it = sunk > deepest_landed;

        *met.user_data = match (*met.user_data, faces_up) {
            _ if met.solver_contacts.is_empty() => NOT_MET,
            (PASSES, true) if sunk <= 0.0 => BEARS,
            (NOT_MET, true) if !is_among_it => BEARS,
            (NOT_MET, false) if !is_among_it => NOT_MET,
            (NOT_MET, _) => PASSES,
            (before, _) => before,
        };

        if !faces_up || *met.user_data != BEARS {
            met.solver_contacts.clear();
        }
    }
}
