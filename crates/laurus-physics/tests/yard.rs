use std::time::Duration;

use bevy_ecs::{
    bundle::Bundle,
    entity::Entity,
    hierarchy::ChildOf,
    schedule::{IntoScheduleConfigs, Schedule},
    world::World,
};
use glam::DVec3;
use laurus_physics::{
    Forms, Physics, Solid, Touches, bodies_move, bodies_take_their_places, fluids_push,
    joints_break, joints_hold, thickets_stand, walkers_walk,
};
use laurus_scene::{Clock, Place, remembers_where_it_was};

pub const A_SECOND: usize = 60;

pub struct Yard {
    pub world: World,
    step: Schedule,
}

pub fn at(at: [f64; 3]) -> Place {
    Place {
        at,
        ..Place::default()
    }
}

pub fn slab(size: [f64; 3]) -> Solid {
    Solid {
        size,
        ..Solid::default()
    }
}

impl Yard {
    pub fn empty() -> Self {
        let mut world = World::new();
        let mut step = Schedule::default();

        world.init_resource::<Physics>();
        world.init_resource::<Touches>();
        world.init_resource::<Forms>();
        world.insert_resource(Clock {
            passed: Duration::from_secs(1) / A_SECOND as u32,
            ..Clock::default()
        });
        step.add_systems(
            (
                remembers_where_it_was,
                bodies_take_their_places,
                thickets_stand,
                joints_hold,
                fluids_push,
                bodies_move,
                joints_break,
                walkers_walk,
            )
                .chain(),
        );

        Self { world, step }
    }

    pub fn with_ground() -> Self {
        let mut yard = Self::empty();

        yard.put((at([0.0, -0.5, 0.0]), slab([100.0, 1.0, 100.0])));
        yard
    }

    pub fn put(&mut self, thing: impl Bundle) -> Entity {
        self.world.spawn(thing).id()
    }

    pub fn put_in(&mut self, parent: Entity, thing: impl Bundle) -> Entity {
        self.world.spawn((thing, ChildOf(parent))).id()
    }

    pub fn steps(&mut self, steps: usize) {
        for _ in 0..steps {
            self.step.run(&mut self.world);
        }
    }

    pub fn at(&self, entity: Entity) -> DVec3 {
        DVec3::from(self.place(entity).at)
    }

    pub fn place(&self, entity: Entity) -> &Place {
        self.world.get::<Place>(entity).expect("it has a place")
    }
}
