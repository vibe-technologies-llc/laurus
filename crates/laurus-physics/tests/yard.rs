use std::time::Duration;

use bevy_ecs::{
    bundle::Bundle,
    entity::Entity,
    hierarchy::ChildOf,
    schedule::{IntoScheduleConfigs, Schedule},
    world::World,
};
use glam::{DVec3, Vec3};
use laurus_physics::{
    Air, Basins, Doing, Forms, Physics, Rapids, Rivers, Shores, Solid, Stirs, Touches, Walker,
    Walking, basins_are_sounded, boats_sail, bodies_are_told, bodies_move,
    bodies_take_their_places, fluids_push, joints_break, joints_hold, limbs_follow, limbs_hold,
    loads_are_weighed, pieces_lean_on_walkers, rapids_are_sounded, rivers_are_laid,
    shores_are_sounded, soft_ones_give, thickets_stand, vehicles_drive, walkers_walk, water_runs,
    waters_are_stirred, what_slept_finds_what_it_lay_on, what_slept_sleeps_on, winds_push,
};
use laurus_scene::{Clock, Known, Place, Tide, remembers_where_it_was};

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
        world.init_resource::<Stirs>();
        world.init_resource::<Shores>();
        world.init_resource::<Rivers>();
        world.init_resource::<Rapids>();
        world.init_resource::<Air>();
        world.init_resource::<Basins>();
        world.init_resource::<Known>();
        world.insert_resource(Clock {
            passed: Duration::from_secs(1) / A_SECOND as u32,
            ..Clock::default()
        });
        world.init_resource::<Tide>();
        step.add_systems(
            (
                remembers_where_it_was,
                bodies_take_their_places,
                thickets_stand,
                shores_are_sounded,
                (rivers_are_laid, rapids_are_sounded).chain(),
                (basins_are_sounded, water_runs).chain(),
                joints_hold,
                limbs_hold,
                what_slept_finds_what_it_lay_on,
                (fluids_push, winds_push).chain(),
                vehicles_drive,
                boats_sail,
                (
                    what_slept_sleeps_on,
                    bodies_are_told,
                    soft_ones_give,
                    bodies_move,
                )
                    .chain(),
                limbs_follow,
                joints_break,
                pieces_lean_on_walkers,
                walkers_walk,
                loads_are_weighed,
                waters_are_stirred,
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

            let mut clock = self.world.resource_mut::<Clock>();

            clock.steps += 1;

            let clock = *clock;

            self.world
                .resource_mut::<Tide>()
                .follows(&clock, clock.passed);
        }
    }

    pub fn walks(&mut self, walker: Entity, wanted: [f32; 3], steps: usize) {
        for _ in 0..steps {
            if let Some(mut walking) = self.world.get_mut::<Walking>(walker) {
                walking.wanted = Vec3::from(wanted);
            }

            self.steps(1);
        }
    }

    pub fn leaps(&mut self, walker: Entity, metres: f32) {
        self.world
            .get_mut::<Walking>(walker)
            .expect("it walks")
            .leaps = (2.0 * 9.81 * metres).sqrt();
    }

    pub fn crouches(&mut self, walker: Entity, crouches: bool) {
        self.world
            .get_mut::<Walker>(walker)
            .expect("it walks")
            .crouches = crouches;
    }

    pub fn does(&self, walker: Entity) -> Doing {
        self.world.get::<Walking>(walker).expect("it walks").does()
    }

    pub fn goes(&self, walker: Entity) -> DVec3 {
        self.world.get::<Walking>(walker).expect("it walks").goes()
    }

    pub fn is_low(&self, walker: Entity) -> bool {
        self.world.get::<Walker>(walker).expect("it walks").is_low
    }

    pub fn at(&self, entity: Entity) -> DVec3 {
        DVec3::from(self.place(entity).at)
    }

    pub fn place(&self, entity: Entity) -> &Place {
        self.world.get::<Place>(entity).expect("it has a place")
    }
}
