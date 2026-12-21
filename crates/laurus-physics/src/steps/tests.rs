use bevy_ecs::{
    entity::{Entity, EntityHashSet},
    hierarchy::ChildOf,
    system::SystemState,
    world::World,
};
use laurus_scene::{Model, Place, Strewn};

use super::{Asked, Changes};
use crate::{
    fluids::Fluid,
    parts::Solid,
    physics::{InSolids, Physics},
};

const MANY: [usize; 2] = [10, 10_000];

fn at_rest_in(world: &mut World, many: usize) -> Vec<Entity> {
    world.init_resource::<Physics>();

    world
        .spawn_batch((0..many).map(|_| {
            (
                Place::default(),
                Solid::default(),
                Model::default(),
                InSolids::default(),
            )
        }))
        .collect()
}

fn asked(world: &mut World, state: &mut SystemState<Changes<'static, 'static>>) -> Asked {
    state.get_mut(world).expect("queries").asked()
}

fn only(entity: Entity) -> EntityHashSet {
    EntityHashSet::from_iter([entity])
}

#[test]
fn no_place_and_no_solid_is_looked_at_while_nothing_changes_however_many_there_are() {
    for many in MANY {
        let mut world = World::new();

        let mut state = SystemState::<Changes>::new(&mut world);

        let all = at_rest_in(&mut world, many);

        for entity in &all[1..] {
            world.entity_mut(*entity).insert(ChildOf(all[0]));
        }

        let first = asked(&mut world, &mut state);
        let at_rest = [asked(&mut world, &mut state), asked(&mut world, &mut state)];

        assert_eq!(first.moved.entities.len(), many);
        assert_eq!(first.to_be_built.entities.len(), many);

        for asked in at_rest {
            assert_eq!(asked.moved.looked_at, 0);
            assert_eq!(asked.to_be_built.looked_at, 0);
            assert!(asked.moved.entities.is_empty());
            assert!(asked.to_be_built.entities.is_empty());
        }
    }
}

#[test]
fn a_place_that_changes_is_put_elsewhere_and_a_solid_that_changes_is_to_be_built() {
    let mut world = World::new();

    let mut state = SystemState::<Changes>::new(&mut world);
    let all = at_rest_in(&mut world, 100);

    asked(&mut world, &mut state);

    world.get_mut::<Place>(all[1]).expect("a place").at[0] = 1.0;

    let put = asked(&mut world, &mut state);

    world.get_mut::<Solid>(all[2]).expect("a solid").size[0] = 3.0;

    let reshaped = asked(&mut world, &mut state);

    world.get_mut::<Model>(all[3]).expect("a model").nits = 2.0;

    let redressed = asked(&mut world, &mut state);

    world.entity_mut(all[4]).insert(Fluid::default());

    let wet = asked(&mut world, &mut state);

    world.entity_mut(all[5]).insert(ChildOf(all[0]));

    let hung = asked(&mut world, &mut state);

    assert_eq!(put.moved.entities, only(all[1]));
    assert!(put.to_be_built.entities.is_empty());
    assert!(reshaped.moved.entities.is_empty());
    assert_eq!(reshaped.to_be_built.entities, only(all[2]));
    assert_eq!(redressed.to_be_built.entities, only(all[3]));
    assert_eq!(wet.to_be_built.entities, only(all[4]));
    assert_eq!(hung.moved.entities, only(all[5]));
    assert_eq!(hung.to_be_built.entities, only(all[5]));
}

#[test]
fn what_is_not_in_solids_is_to_be_built_every_time_until_it_is_and_what_is_strewn_never() {
    let mut world = World::new();

    let mut state = SystemState::<Changes>::new(&mut world);

    at_rest_in(&mut world, 10);

    let lacking = world.spawn((Place::default(), Solid::default())).id();
    let strewn = world
        .spawn((Place::default(), Solid::default(), Strewn::default()))
        .id();

    asked(&mut world, &mut state);

    let again = [asked(&mut world, &mut state), asked(&mut world, &mut state)];

    for asked in &again {
        assert_eq!(asked.to_be_built.entities, only(lacking));
    }

    world.entity_mut(lacking).insert(InSolids::default());

    let built = asked(&mut world, &mut state);

    assert!(built.to_be_built.entities.is_empty());
    assert!(!built.to_be_built.entities.contains(&strewn));
}
