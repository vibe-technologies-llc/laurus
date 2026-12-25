use bevy_ecs::{entity::Entity, world::World};
use glam::{DVec3, Vec3};

use super::{
    parts::Mind,
    states::{Senses, Taken},
    thinking::{Minds, aim_of, eyes_of, is_done, sense, senses_of, standing, states_of},
    watched::Named,
};
use crate::navigation::feet_of;

#[derive(Clone, Debug, PartialEq)]
pub struct Minded {
    pub mind: Mind,
    pub senses: Senses,
    pub took: Option<Taken>,
    pub eyes: DVec3,
    pub feet: DVec3,
    pub ahead: DVec3,
    pub watched: Option<DVec3>,
    pub goes_to: Option<DVec3>,
}

pub fn minded(world: &World, entity: Entity) -> Option<Minded> {
    let mind = world.get::<Mind>(entity)?.clone();
    let states = states_of(world, entity);
    let named = Named::sought(world, [mind.watches_all.as_str()]);

    let sight = sense(world, entity, &mind, &named);
    let hears = mind.heard_at.is_some() && mind.unheard == 0.0;

    let intent = states.intent(&mind.state);
    let aim = intent.and_then(|intent| aim_of(world, entity, &mind, intent, &sight));
    let done = intent.is_some_and(|intent| is_done(world, entity, &mind, intent, aim));

    Some(Minded {
        senses: senses_of(world, entity, &sight, hears, done, false),
        took: world.resource::<Minds>().took(entity).cloned(),
        eyes: eyes_of(world, entity),
        feet: feet_of(world, entity),
        ahead: (standing(world, entity).turned * Vec3::NEG_Z).as_dvec3(),
        watched: sight.watched.map(|watched| eyes_of(world, watched)),
        goes_to: aim,
        mind,
    })
}
