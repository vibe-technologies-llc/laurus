use bevy_ecs::{
    entity::{Entity, EntityHashSet},
    hierarchy::ChildOf,
    schedule::Schedule,
    system::SystemState,
    world::World,
};
use glam::{DVec3, Vec3};

use super::{Between, Moved, Standing, everything_stands, remembers_where_it_was, truly_standing};
use crate::{clock::Clock, elsewhere::Found, parts::Place};

const A_HAIR: f32 = 1e-4;
const MANY: [usize; 2] = [10, 10_000];
const CHANGES: usize = 3000;

struct Dice(u64);

impl Dice {
    fn under(&mut self, most: usize) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);

        (self.0 >> 33) as usize % most
    }

    fn place(&mut self) -> Place {
        Place {
            at: [self.under(9) as f64, self.under(5) as f64, 0.0],
            bearing: (self.under(4) * 90) as f32,
            scale: [0.5, 1.0, 2.0][self.under(3)],
            ..Place::default()
        }
    }
}

fn found_by(world: &mut World, state: &mut SystemState<Moved<'static, 'static>>) -> Found {
    state.get_mut(world).expect("queries and locals").found()
}

fn reference(world: &World, entity: Entity, share: f32) -> Standing {
    let mut above = vec![entity];

    while let Some(parent) = world
        .get::<ChildOf>(*above.last().expect("one"))
        .map(ChildOf::parent)
    {
        above.push(parent);
    }

    above.iter().rev().fold(Standing::default(), |under, one| {
        under.with_what_is_shown(
            world.get::<Place>(*one).expect("a place"),
            world.get::<Between>(*one),
            share,
        )
    })
}

fn set_up() -> (World, Schedule) {
    let mut schedule = Schedule::default();
    let mut world = World::new();

    schedule.add_systems(everything_stands);
    world.init_resource::<Clock>();

    (world, schedule)
}

fn at(at: [f64; 3]) -> Place {
    Place {
        at,
        ..Place::default()
    }
}

fn near(found: DVec3, wanted: [f64; 3]) -> bool {
    (found - DVec3::from(wanted)).length() < f64::from(A_HAIR)
}

#[test]
fn a_place_faces_north_turns_clockwise_and_looks_up() {
    let facing = |bearing, pitch| {
        let place = Place {
            bearing,
            pitch,
            ..Place::default()
        };

        place.turned() * Vec3::NEG_Z
    };

    assert!((facing(0.0, 0.0) - Vec3::NEG_Z).length() < A_HAIR);
    assert!((facing(90.0, 0.0) - Vec3::X).length() < A_HAIR);
    assert!((facing(180.0, 0.0) - Vec3::Z).length() < A_HAIR);
    assert!((facing(45.0, 90.0) - Vec3::Y).length() < A_HAIR);

    let leaning = Place {
        roll: 90.0,
        ..Place::default()
    };

    assert!((leaning.turned() * Vec3::Y - Vec3::X).length() < A_HAIR);
}

#[test]
fn a_place_turned_to_what_it_is_turned_by_is_where_it_was() {
    let place = Place {
        bearing: 130.0,
        pitch: -35.0,
        roll: 20.0,
        ..Place::default()
    };

    let again = Place::default().turned_to(place.turned());

    assert!((again.bearing - 130.0).abs() < 0.01, "{again:?}");
    assert!((again.pitch + 35.0).abs() < 0.01, "{again:?}");
    assert!((again.roll - 20.0).abs() < 0.01, "{again:?}");
}

#[test]
fn what_belongs_to_another_stands_where_that_one_carries_it() {
    let (mut world, mut schedule) = set_up();

    let cart = world
        .spawn((
            Standing::default(),
            Place {
                bearing: 90.0,
                scale: 2.0,
                ..at([1e6, 0.0, 0.0])
            },
        ))
        .id();
    let wheel = world
        .spawn((Standing::default(), at([0.0, 1.0, -3.0]), ChildOf(cart)))
        .id();
    let bolt = world
        .spawn((Standing::default(), at([0.0, 0.5, 0.0]), ChildOf(wheel)))
        .id();

    schedule.run(&mut world);

    let stands = |world: &World, entity| *world.get::<Standing>(entity).expect("it stands");

    assert!(near(stands(&world, wheel).at, [1e6 + 6.0, 2.0, 0.0]));
    assert!(near(stands(&world, bolt).at, [1e6 + 6.0, 3.0, 0.0]));
    assert!((stands(&world, bolt).scale() - 2.0).abs() < A_HAIR);

    world.get_mut::<Place>(cart).expect("a place").at = [0.0; 3];
    world.get_mut::<Place>(wheel).expect("a place").at = [0.0, 0.0, -1.0];
    schedule.run(&mut world);

    assert!(near(stands(&world, bolt).at, [2.0, 1.0, 0.0]));

    world.entity_mut(wheel).remove::<ChildOf>();
    schedule.run(&mut world);

    assert!(near(stands(&world, bolt).at, [0.0, 0.5, -1.0]));
}

#[test]
fn what_has_not_moved_is_not_said_to_have() {
    let (mut world, mut schedule) = set_up();

    let still = world.spawn((Standing::default(), at([1.0, 2.0, 3.0]))).id();

    schedule.run(&mut world);

    let since = world.change_tick();

    world.increment_change_tick();
    schedule.run(&mut world);

    let stood = world
        .entity(still)
        .get_change_ticks::<Standing>()
        .expect("it stands")
        .changed;

    assert!(!stood.is_newer_than(since, world.change_tick()));
}

#[test]
fn what_moves_by_steps_stands_between_the_last_two_of_them() {
    let (mut world, mut schedule) = set_up();
    let mut step = Schedule::default();

    step.add_systems(remembers_where_it_was);

    let cart = world
        .spawn((at([0.0; 3]), Between::default(), Standing::default()))
        .id();
    let lamp = world
        .spawn((at([0.0, 1.0, 0.0]), Standing::default(), ChildOf(cart)))
        .id();

    let stood = |world: &mut World, schedule: &mut Schedule, share| {
        world.resource_mut::<Clock>().share_of_a_step = share;
        schedule.run(world);

        (
            world.get::<Standing>(cart).expect("it stands").at,
            world.get::<Standing>(lamp).expect("it stands").at,
        )
    };

    step.run(&mut world);
    world.get_mut::<Place>(cart).expect("it has a place").at = [4.0, 0.0, 0.0];

    let quarter = stood(&mut world, &mut schedule, 0.25);
    let half = stood(&mut world, &mut schedule, 0.5);

    assert!(near(quarter.0, [1.0, 0.0, 0.0]), "{quarter:?}");
    assert!(near(half.1, [2.0, 1.0, 0.0]), "{half:?}");

    step.run(&mut world);

    let rested = stood(&mut world, &mut schedule, 0.0);

    assert!(near(rested.0, [4.0, 0.0, 0.0]), "{rested:?}");
}

#[test]
fn what_no_longer_moves_by_steps_stands_where_it_is_and_not_on_the_way_there() {
    let (mut world, mut schedule) = set_up();

    let cart = world
        .spawn((at([0.0; 3]), Between::default(), Standing::default()))
        .id();
    let lamp = world
        .spawn((at([0.0, 1.0, 0.0]), Standing::default(), ChildOf(cart)))
        .id();

    world.resource_mut::<Clock>().share_of_a_step = 0.5;
    world.get_mut::<Place>(cart).expect("it has a place").at = [4.0, 0.0, 0.0];
    schedule.run(&mut world);

    let on_the_way = world.get::<Standing>(lamp).expect("it stands").at;

    world.entity_mut(cart).remove::<Between>();
    schedule.run(&mut world);

    let there = world.get::<Standing>(lamp).expect("it stands").at;

    assert!(near(on_the_way, [2.0, 1.0, 0.0]), "{on_the_way}");
    assert!(near(there, [4.0, 1.0, 0.0]), "{there}");
}

#[test]
fn a_place_is_found_back_from_where_a_thing_stands() {
    let mut world = World::new();

    let parent = Place {
        at: [3.0, 2.0, -1.0],
        bearing: 40.0,
        pitch: 20.0,
        scale: 2.0,
        ..Place::default()
    };
    let child = Place {
        at: [1.0, 0.5, 2.0],
        bearing: -70.0,
        roll: 15.0,
        scale: 0.5,
        ..Place::default()
    };

    let above = world.spawn(parent.clone()).id();
    let below = world.spawn((child.clone(), ChildOf(above))).id();

    let standing = truly_standing(
        below,
        |entity| world.get::<Place>(entity).cloned(),
        |entity| world.get::<ChildOf>(entity).map(ChildOf::parent),
    );
    let found = Standing::default().with(&parent).place_of(&standing);

    assert!(near(DVec3::from(found.at), child.at), "{found:?}");
    assert!((found.bearing - child.bearing).abs() < 1e-3, "{found:?}");
    assert!((found.pitch - child.pitch).abs() < 1e-3, "{found:?}");
    assert!((found.roll - child.roll).abs() < 1e-3, "{found:?}");
    assert!((found.scale - child.scale).abs() < A_HAIR, "{found:?}");
}

#[test]
fn nothing_is_looked_at_while_nothing_that_stands_changes_however_many_there_are() {
    for many in MANY {
        let mut world = World::new();

        let mut state = SystemState::<Moved>::new(&mut world);

        let all: Vec<Entity> = world
            .spawn_batch(
                (0..many).map(|_| (Standing::default(), Place::default(), Between::default())),
            )
            .collect();

        let first = found_by(&mut world, &mut state);
        let at_rest = [
            found_by(&mut world, &mut state),
            found_by(&mut world, &mut state),
        ];

        assert_eq!(first.entities.len(), many);
        assert!(first.looked_at >= many);
        assert_eq!(
            at_rest.iter().map(|found| found.looked_at).sum::<usize>(),
            0
        );
        assert!(at_rest.iter().all(|found| found.entities.is_empty()));

        world.get_mut::<Place>(all[0]).expect("a place").at[0] = 1.0;

        let moved = found_by(&mut world, &mut state);

        assert_eq!(moved.entities, EntityHashSet::from_iter([all[0]]));
        assert!(moved.looked_at >= many);
        assert!(moved.looked_at <= 2 * many + 1);
    }
}

#[test]
fn what_hangs_from_another_is_looked_at_only_while_something_is_hung() {
    for many in MANY {
        let mut world = World::new();

        let mut state = SystemState::<Moved>::new(&mut world);

        let top = world.spawn((Standing::default(), Place::default())).id();
        let loose = world.spawn((Standing::default(), Place::default())).id();

        world
            .spawn_batch((0..many).map(|_| (Standing::default(), Place::default(), ChildOf(top))))
            .count();

        let first = found_by(&mut world, &mut state);
        let at_rest = [
            found_by(&mut world, &mut state),
            found_by(&mut world, &mut state),
        ];

        assert!(first.looked_at >= many);
        assert_eq!(
            at_rest.iter().map(|found| found.looked_at).sum::<usize>(),
            0
        );
        assert!(at_rest.iter().all(|found| found.entities.is_empty()));

        world.entity_mut(loose).insert(ChildOf(top));

        let hung = found_by(&mut world, &mut state);
        let after = found_by(&mut world, &mut state);

        assert_eq!(hung.entities, EntityHashSet::from_iter([loose]));
        assert!(hung.looked_at >= many);
        assert_eq!(after.looked_at, 0);
        assert!(after.entities.is_empty());

        world.entity_mut(loose).remove::<ChildOf>();

        let let_go = found_by(&mut world, &mut state);

        assert_eq!(let_go.looked_at, 0);
    }
}

#[test]
fn a_thing_between_two_places_is_found_each_frame_until_a_step_catches_it_up() {
    let mut world = World::new();

    let mut state = SystemState::<Moved>::new(&mut world);

    let moving = world
        .spawn((Standing::default(), at([0.0; 3]), Between::default()))
        .id();

    world
        .spawn_batch((0..50).map(|_| (Standing::default(), at([0.0; 3]), Between::default())))
        .count();

    found_by(&mut world, &mut state);

    world.get_mut::<Place>(moving).expect("a place").at = [4.0, 0.0, 0.0];

    let moved = found_by(&mut world, &mut state);
    let frames = [
        found_by(&mut world, &mut state),
        found_by(&mut world, &mut state),
    ];

    assert!(moved.entities.contains(&moving));

    for frame in &frames {
        assert_eq!(frame.entities, EntityHashSet::from_iter([moving]));
        assert_eq!(frame.looked_at, 1);
    }

    let mut step = Schedule::default();

    step.add_systems(remembers_where_it_was);
    step.run(&mut world);

    let caught_up = found_by(&mut world, &mut state);
    let after = found_by(&mut world, &mut state);

    assert!(caught_up.entities.contains(&moving));
    assert!(after.entities.is_empty());
    assert_eq!(after.looked_at, 0);
}

#[test]
fn a_thing_that_comes_to_stand_is_found_once() {
    let mut world = World::new();

    let mut state = SystemState::<Moved>::new(&mut world);

    world
        .spawn_batch((0..50).map(|_| (Standing::default(), Place::default())))
        .count();
    found_by(&mut world, &mut state);

    let newcomer = world.spawn(Standing::default()).id();

    let comes = found_by(&mut world, &mut state);
    let after = found_by(&mut world, &mut state);

    assert_eq!(comes.entities, EntityHashSet::from_iter([newcomer]));
    assert!(after.entities.is_empty());
    assert_eq!(after.looked_at, 0);
}

#[test]
fn what_stands_is_what_a_full_pass_finds_after_every_change() {
    let (mut world, mut schedule) = set_up();
    let mut step = Schedule::default();
    let mut dice = Dice(5);
    let mut all: Vec<Entity> = Vec::new();

    step.add_systems(remembers_where_it_was);

    for change in 0..CHANGES {
        let share = [0.0, 0.25, 0.5, 1.0][dice.under(4)];

        match dice.under(8) {
            0 | 1 => {
                let place = dice.place();
                let one = if dice.under(2) == 0 {
                    world.spawn((Standing::default(), place)).id()
                } else {
                    world
                        .spawn((Standing::default(), place, Between::default()))
                        .id()
                };

                if !all.is_empty() && dice.under(2) == 0 {
                    let parent = all[dice.under(all.len())];

                    world.entity_mut(one).insert(ChildOf(parent));
                }

                all.push(one);
            }

            2 | 3 if !all.is_empty() => {
                let one = all[dice.under(all.len())];
                let place = dice.place();

                *world.get_mut::<Place>(one).expect("a place") = place;
            }

            4 if all.len() > 1 => {
                let at = 1 + dice.under(all.len() - 1);
                let parent = all[dice.under(at)];

                world.entity_mut(all[at]).insert(ChildOf(parent));
            }

            5 if !all.is_empty() => {
                world
                    .entity_mut(all[dice.under(all.len())])
                    .remove::<ChildOf>();
            }

            6 => step.run(&mut world),

            _ => {}
        }

        world.resource_mut::<Clock>().share_of_a_step = share;
        schedule.run(&mut world);

        for one in &all {
            let wanted = reference(&world, *one, share);
            let stands = *world.get::<Standing>(*one).expect("it stands");

            assert!(
                near(stands.at, wanted.at.to_array()),
                "{change}: {stands:?} {wanted:?}"
            );
            assert!((stands.scale() - wanted.scale()).abs() < A_HAIR, "{change}");
        }
    }
}
