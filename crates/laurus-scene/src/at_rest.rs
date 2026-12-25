use bevy_ecs::{
    change_detection::Tick,
    component::Component,
    entity::Entity,
    query::{Or, With, Without},
    world::World,
};

#[derive(Clone, Copy, Debug, Component)]
pub struct OutOfPlay {
    pub since: Tick,
}

pub type EvenAtRest = Or<(With<OutOfPlay>, Without<OutOfPlay>)>;

pub fn rest_is_known(world: &mut World) {
    world.register_disabling_component::<OutOfPlay>();
}

pub fn is_out_of_play(world: &World, entity: Entity) -> bool {
    world.get::<OutOfPlay>(entity).is_some()
}
