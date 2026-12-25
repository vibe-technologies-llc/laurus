use std::sync::Arc;

use bevy_ecs::{
    component::Component,
    entity::{Entity, EntityHashMap},
    lifecycle::HookContext,
    world::{DeferredWorld, World},
};
use glam::DVec3;
use rapier3d_f64::prelude::{
    ActiveHooks, CoefficientCombineRule, Collider, ColliderHandle, ContactModificationContext,
    PairFilterContext, PhysicsHooks, SolverFlags, Vector,
};

use crate::{
    apart::KeptApart,
    parts::Solid,
    physics::{IS_A_SOLID, InSolids, Physics, owner, stuff_of, wide},
    sounds::Sounds,
};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Surface {
    pub friction: Option<f32>,
    pub bounce: Option<f32>,
    pub sounds: Option<Sounds>,
}

pub trait Surfacing: Send + Sync {
    fn surface_at(&self, place: DVec3) -> Option<Surface>;

    fn says_how_it_grips(&self) -> bool;
}

pub(crate) type Surfaces = EntityHashMap<Arc<dyn Surfacing>>;

#[derive(Clone, Component)]
#[component(on_insert = is_laid_under, on_discard = is_taken_from_under)]
pub struct Surfaced(pub Arc<dyn Surfacing>);

fn is_laid_under(mut world: DeferredWorld<'_>, context: HookContext) {
    let Some(surfacing) = world
        .get::<Surfaced>(context.entity)
        .map(|surfaced| Arc::clone(&surfaced.0))
    else {
        return;
    };

    let solids: Vec<ColliderHandle> = world
        .get::<InSolids>(context.entity)
        .into_iter()
        .flat_map(|held| held.solids.iter().map(|(_, solid)| *solid))
        .collect();
    let says_how_it_grips = surfacing.says_how_it_grips();

    let Some(mut physics) = world.get_resource_mut::<Physics>() else {
        return;
    };

    physics.surfaces.insert(context.entity, surfacing);

    if says_how_it_grips {
        for solid in solids {
            if let Some(solid) = physics.world.colliders.get_mut(solid) {
                solid.set_active_hooks(solid.active_hooks() | ActiveHooks::MODIFY_SOLVER_CONTACTS);
            }
        }
    }
}

fn is_taken_from_under(mut world: DeferredWorld<'_>, context: HookContext) {
    if let Some(mut physics) = world.get_resource_mut::<Physics>() {
        physics.surfaces.remove(&context.entity);
    }
}

pub(crate) struct Hooked<'a> {
    kept_apart: &'a KeptApart,
    surfaces: &'a Surfaces,
}

impl<'a> Hooked<'a> {
    pub fn of(kept_apart: &'a KeptApart, surfaces: &'a Surfaces) -> Self {
        Self {
            kept_apart,
            surfaces,
        }
    }

    fn surfacing(&self, solid: &Collider) -> Option<&dyn Surfacing> {
        owner(solid.user_data)
            .and_then(|entity| self.surfaces.get(&entity))
            .map(AsRef::as_ref)
    }

    fn grips_by_what_lies_there(&self, context: &mut ContactModificationContext<'_>) {
        if self.surfaces.is_empty() {
            return;
        }

        let colliders = context.colliders;
        let [Some(one), Some(other)] =
            [context.collider1, context.collider2].map(|solid| colliders.get(solid))
        else {
            return;
        };

        let (ground, terrain, on, is_first) = match (self.surfacing(one), self.surfacing(other)) {
            (Some(ground), _) => (ground, one, other, true),
            (None, Some(ground)) => (ground, other, one, false),
            (None, None) => return,
        };
        let Some(met) = context.rigid_mut() else {
            return;
        };

        if met.solver_contacts.is_empty() {
            return;
        }

        let middle = met
            .solver_contacts
            .iter()
            .map(|contact| {
                if is_first {
                    contact.anchor1
                } else {
                    contact.anchor2
                }
            })
            .sum::<Vector>()
            / met.solver_contacts.len() as f64;
        let Some(surface) = ground.surface_at(wide(middle)) else {
            return;
        };

        if let Some(friction) = surface.friction {
            *met.friction = CoefficientCombineRule::combine(
                f64::from(friction),
                on.friction(),
                terrain.friction_combine_rule(),
                on.friction_combine_rule(),
            );
        }

        if let Some(bounce) = surface.bounce {
            *met.restitution = CoefficientCombineRule::combine(
                f64::from(bounce),
                on.restitution(),
                terrain.restitution_combine_rule(),
                on.restitution_combine_rule(),
            );
        }
    }
}

impl PhysicsHooks for Hooked<'_> {
    fn filter_contact_pair(&self, context: &PairFilterContext<'_>) -> Option<SolverFlags> {
        self.kept_apart.filter_contact_pair(context)
    }

    fn modify_solver_contacts(&self, context: &mut ContactModificationContext<'_>) {
        self.kept_apart.modify_solver_contacts(context);
        self.grips_by_what_lies_there(context);
    }
}

impl Physics {
    pub(crate) fn says_how_it_grips(&self, entity: Entity) -> bool {
        self.surfaces
            .get(&entity)
            .is_some_and(|surfacing| surfacing.says_how_it_grips())
    }

    fn surface_of(&self, entity: Entity, at: DVec3) -> Option<Surface> {
        self.surfaces.get(&entity)?.surface_at(at)
    }

    pub(crate) fn stuff_at(&self, of: u128, at: DVec3) -> Option<Sounds> {
        let plain = stuff_of(of)?;

        let covered = owner(of)
            .and_then(|entity| self.surface_of(entity, at))
            .and_then(|surface| surface.sounds);

        Some(covered.unwrap_or(plain))
    }

    pub(crate) fn holds_a_wheel(&self, solid: ColliderHandle, at: DVec3) -> f64 {
        let Some(solid) = self
            .world
            .colliders
            .get(solid)
            .filter(|solid| solid.user_data & IS_A_SOLID != 0)
        else {
            return 1.0;
        };

        let friction = owner(solid.user_data)
            .and_then(|entity| self.surface_of(entity, at))
            .and_then(|surface| surface.friction)
            .map_or_else(|| solid.friction(), f64::from);

        friction / f64::from(Solid::said_or_not(None).friction)
    }
}

pub fn stuff_met(world: &World, entity: Entity, at: DVec3) -> Option<Sounds> {
    let covered = world
        .get_resource::<Physics>()?
        .surface_of(entity, at)
        .and_then(|surface| surface.sounds);

    covered.or_else(|| Solid::of(world, entity).map(|solid| Sounds::named(&solid.sounds_like)))
}
