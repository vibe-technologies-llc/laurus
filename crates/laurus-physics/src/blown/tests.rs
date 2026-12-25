use std::time::Duration;

use bevy_ecs::{
    entity::Entity,
    hierarchy::ChildOf,
    schedule::{IntoScheduleConfigs, Schedule},
    world::World,
};
use glam::DVec3;
use laurus_scene::{Clock, Place, Tide};

use super::{Air, Blown, lowest_and_highest_of_what_carries, winds_push};
use crate::{
    cloth::Blowing,
    form::Forms,
    parts::{Body, Solid},
    physics::{Embodied, Moving, Physics, Touches},
    steps::{bodies_are_told, bodies_move, bodies_take_their_places},
};

const A_SIXTIETH: Duration = Duration::from_nanos(16_666_667);

struct Field {
    world: World,
    step: Schedule,
}

impl Field {
    fn with_ground() -> Self {
        let mut world = World::new();
        let mut step = Schedule::default();

        world.init_resource::<Physics>();
        world.init_resource::<Touches>();
        world.init_resource::<Forms>();
        world.init_resource::<Tide>();
        world.init_resource::<Air>();
        world.insert_resource(Clock {
            passed: A_SIXTIETH,
            ..Clock::default()
        });
        step.add_systems(
            (
                bodies_take_their_places,
                winds_push,
                bodies_are_told,
                bodies_move,
            )
                .chain(),
        );
        world.spawn((
            at([0.0, -0.5, 0.0]),
            Solid {
                size: [4000.0, 1.0, 4000.0],
                ..Solid::default()
            },
        ));

        Self { world, step }
    }

    fn blows(&mut self, metres_a_second: f64) {
        self.world.resource_mut::<Air>().0.velocity = DVec3::X * metres_a_second;
    }

    fn puts(&mut self, size: [f64; 3], kilograms: f32) -> Entity {
        self.world
            .spawn((
                at([0.0, size[1] / 2.0, 0.0]),
                Solid {
                    size,
                    ..Solid::default()
                },
                Body {
                    kilograms: Some(kilograms),
                    blown: 1.0,
                    ..Body::default()
                },
                Blown {
                    share: 1.0,
                    ..Blown::default()
                },
            ))
            .id()
    }

    fn goes_on(&mut self, steps: usize) {
        for _ in 0..steps {
            self.step.run(&mut self.world);

            let Air(blowing) = &mut *self.world.resource_mut::<Air>();

            *blowing = Blowing::goes_on(*blowing, A_SIXTIETH.as_secs_f64());
        }
    }

    fn sleeps(&self, entity: Entity) -> bool {
        let body = self.world.get::<Embodied>(entity).expect("a body").body;

        self.world.resource::<Physics>().world.bodies[body].is_sleeping()
    }

    fn speed(&self, entity: Entity) -> f64 {
        let moving = self.world.get::<Moving>(entity).expect("it moves");

        f64::from(moving.velocity.length())
    }

    fn x(&self, entity: Entity) -> f64 {
        self.world.get::<Place>(entity).expect("a place").at[0]
    }
}

fn at(at: [f64; 3]) -> Place {
    Place {
        at,
        ..Place::default()
    }
}

#[test]
fn what_the_wind_cannot_move_sleeps_through_its_gusts_and_wakes_as_a_storm_rises() {
    let mut field = Field::with_ground();

    let stone = field.puts([0.5; 3], 100.0);

    field.blows(8.0);
    field.goes_on(200);

    let slept = (0..300).all(|_| {
        field.goes_on(1);
        field.sleeps(stone)
    });
    let lay = field.x(stone);

    field.blows(45.0);
    field.goes_on(2);

    let woke = !field.sleeps(stone);

    field.goes_on(60);

    assert!(slept);
    assert!(lay.abs() < 1e-3, "{lay}");
    assert!(woke);
}

#[test]
fn what_sleeps_in_a_calm_is_woken_and_moved_by_a_wind_and_left_asleep_by_none() {
    let mut field = Field::with_ground();

    let empty = field.puts([0.6, 0.4, 0.6], 2.0);

    field.goes_on(300);

    assert!(field.sleeps(empty));
    assert!(field.x(empty).abs() < 1e-3);

    field.blows(14.0);
    field.goes_on(60);

    assert!(field.x(empty) > 0.5, "{}", field.x(empty));
}

#[test]
fn however_light_a_thing_is_it_never_goes_faster_than_the_gusts_that_carry_it() {
    let mut field = Field::with_ground();

    let feather = field.puts([0.5; 3], 0.002);

    field.blows(10.0);

    let mut fastest = 0.0_f64;

    for _ in 0..240 {
        field.goes_on(1);
        fastest = fastest.max(field.speed(feather));
    }

    assert!((8.0..13.5).contains(&fastest), "{fastest}");
}

#[test]
fn a_board_catches_more_of_the_wind_across_it_than_along_it() {
    let went = [[0.1, 1.0, 2.0], [2.0, 1.0, 0.1]].map(|size| {
        let mut field = Field::with_ground();

        let board = field.puts(size, 1000.0);

        field.world.get_mut::<Body>(board).expect("a body").gravity = 0.0;
        field.blows(20.0);
        field.goes_on(20);
        field.speed(board)
    });

    assert!(went[0] > went[1] * 5.0, "{went:?}");
}

#[test]
fn what_carries_something_reaches_from_its_lowest_point_to_its_highest() {
    let mut field = Field::with_ground();

    let post = field.puts([0.5, 3.0, 0.5], 40.0);
    let hung = field.world.spawn((at([0.0, 1.0, 0.0]), ChildOf(post))).id();
    let loose = field.world.spawn(at([0.0, 1.0, 0.0])).id();

    field.goes_on(1);

    for borne in [post, hung] {
        let [lowest, highest] =
            lowest_and_highest_of_what_carries(&field.world, borne).expect("a post");

        assert!(lowest.abs() < 0.05 && (highest - 3.0).abs() < 0.05);
    }

    assert_eq!(
        lowest_and_highest_of_what_carries(&field.world, loose),
        None
    );
}
