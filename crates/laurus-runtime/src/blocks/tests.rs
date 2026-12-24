use std::sync::Arc;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, schedule::Schedule, world::World};
use glam::DVec3;
use laurus_core::Filled;
use laurus_physics::{LaidForm, Solid, SolidByItself};
use laurus_scene::{Block, Place};

use super::{Shaped, blocks_are_known, blocks_take_shape};

struct Built {
    world: World,
    runs: Schedule,
}

fn block(sort: &str, size: [f64; 3]) -> Block {
    Block {
        sort: sort.to_owned(),
        size,
        ..Block::default()
    }
}

fn stands(at: [f64; 3], bearing: f32) -> Place {
    Place {
        at,
        bearing,
        ..Place::default()
    }
}

impl Built {
    fn new() -> Self {
        let mut world = World::new();
        let mut runs = Schedule::default();

        blocks_are_known(&mut world);
        runs.add_systems(blocks_take_shape);

        Self { world, runs }
    }

    fn wall(&mut self) -> Entity {
        self.world
            .spawn((block("box", [4.0, 3.0, 0.2]), Place::default()))
            .id()
    }

    fn doorway(&mut self, of: Entity, place: Place) -> Entity {
        self.world
            .spawn((block("doorway", [1.0, 2.0, 1.0]), place, ChildOf(of)))
            .id()
    }

    fn filled(&mut self, of: Entity) -> Vec<Filled> {
        self.runs.run(&mut self.world);

        self.world
            .get::<Shaped>(of)
            .and_then(|shaped| shaped.0.as_ref())
            .map(|shape| shape.filled())
            .unwrap_or_default()
    }

    fn is_open_at(&mut self, of: Entity, at: DVec3) -> bool {
        self.filled(of).into_iter().all(|filled| match filled {
            Filled::Box([least, most]) => at.cmplt(least).any() || at.cmpgt(most).any(),
            Filled::Wedge(_) => true,
        })
    }

    fn is_felt(&self, of: Entity) -> bool {
        self.world
            .get::<LaidForm>(of)
            .is_some_and(|LaidForm(form)| form.is_some())
    }
}

#[test]
fn a_doorway_below_a_box_is_cut_through_it_and_is_nothing_itself() {
    let mut built = Built::new();

    let wall = built.wall();
    let doorway = built.doorway(wall, stands([1.0, 0.0, 0.0], 0.0));

    assert!(built.is_open_at(wall, DVec3::new(1.0, 1.0, 0.0)));
    assert!(!built.is_open_at(wall, DVec3::new(-1.0, 1.0, 0.0)));
    assert!(built.filled(doorway).is_empty());
    assert!(built.is_felt(wall) && !built.is_felt(doorway));
}

#[test]
fn a_doorway_moved_let_go_or_made_otherwise_leaves_the_wall_whole_where_it_was() {
    let mut built = Built::new();

    let wall = built.wall();
    let doorway = built.doorway(wall, stands([1.0, 0.0, 0.0], 0.0));
    let [before, after] = [1.0, -1.0].map(|x| DVec3::new(x, 1.0, 0.0));

    assert!(built.is_open_at(wall, before));

    built.world.get_mut::<Place>(doorway).expect("a place").at[0] = -1.0;

    assert!(built.is_open_at(wall, after) && !built.is_open_at(wall, before));

    built.world.entity_mut(doorway).remove::<Block>();

    assert!(!built.is_open_at(wall, after));

    built
        .world
        .entity_mut(doorway)
        .insert(block("doorway", [1.0, 2.0, 1.0]));

    assert!(built.is_open_at(wall, after));

    built.world.despawn(doorway);

    assert!(!built.is_open_at(wall, after));
}

#[test]
fn a_doorway_goes_the_way_it_faces_and_a_raised_one_is_a_window() {
    let mut built = Built::new();

    let wall = built
        .world
        .spawn((block("box", [0.2, 3.0, 4.0]), Place::default()))
        .id();

    built.doorway(wall, stands([0.0, 0.9, 1.0], 95.0));

    assert!(built.is_open_at(wall, DVec3::new(0.0, 1.5, 1.0)));
    assert!(!built.is_open_at(wall, DVec3::new(0.0, 0.5, 1.0)));
    assert!(!built.is_open_at(wall, DVec3::new(0.0, 1.5, -1.0)));
}

#[test]
fn a_block_keeps_its_shape_while_nothing_of_it_changes_and_loses_all_with_the_part() {
    let mut built = Built::new();

    let wall = built.wall();

    built.runs.run(&mut built.world);

    let first = built.world.get::<Shaped>(wall).cloned();

    built
        .world
        .get_mut::<Block>(wall)
        .expect("a block")
        .material = "bricks.toml".to_owned();
    built.runs.run(&mut built.world);

    let second = built.world.get::<Shaped>(wall).cloned();
    let [first, second] = [first, second].map(|shaped| shaped.and_then(|shaped| shaped.0));

    assert!(Arc::ptr_eq(
        &first.expect("a shape"),
        &second.expect("a shape")
    ));

    built.world.entity_mut(wall).remove::<Block>();

    let left = built.world.entity(wall);

    assert!(!left.contains::<Shaped>());
    assert!(!left.contains::<SolidByItself>());
    assert!(!left.contains::<LaidForm>());
    assert!(!left.contains::<Solid>());
}
