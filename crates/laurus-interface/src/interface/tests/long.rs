use std::time::{Duration, Instant};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};

use super::{SIZE, ink};
use crate::{
    interface::Interface,
    parts::{Button, Panel, Scrolls, Words},
};

const FRAMES: usize = 200;
const LAYINGS_A_FRAME: u32 = 2;

fn list_of(rows: usize) -> (World, Entity, Vec<Entity>) {
    let mut world = World::new();

    let list = world
        .spawn((
            Panel {
                wide: Some(400.0),
                high: Some(600.0),
                gap: 4.0,
                ..Panel::default()
            },
            Scrolls::default(),
        ))
        .id();
    let rows = (0..rows)
        .map(|row| {
            world
                .spawn((
                    Panel {
                        rank: row as i32,
                        within: 6.0,
                        ..Panel::default()
                    },
                    Words {
                        says: format!("row number {row}"),
                        ..Words::default()
                    },
                    Button::default(),
                    ChildOf(list),
                ))
                .id()
        })
        .collect();

    (world, list, rows)
}

fn a_frame(interface: &mut Interface, world: &mut World) {
    for _ in 0..LAYINGS_A_FRAME {
        interface.lays_out(world, SIZE, &|_| None);
    }

    interface.draws(&ink);
}

fn timed(
    interface: &mut Interface,
    world: &mut World,
    mut changes: impl FnMut(&mut World, usize),
) -> Duration {
    let mut spent: Vec<Duration> = (0..FRAMES)
        .map(|frame| {
            changes(world, frame);

            let begun = Instant::now();

            a_frame(interface, world);

            begun.elapsed()
        })
        .collect();

    spent.sort_unstable();

    spent[FRAMES / 2]
}

#[test]
#[ignore = "it times long lists and prints what a frame of them costs"]
fn what_a_long_list_costs_a_frame() {
    for count in [50, 1_000, 10_000, 50_000] {
        let (mut world, list, rows) = list_of(count);
        let mut interface = Interface::default();

        a_frame(&mut interface, &mut world);

        let still = timed(&mut interface, &mut world, |_, _| {});
        let scrolled = timed(&mut interface, &mut world, |world, frame| {
            world.get_mut::<Scrolls>(list).expect("a list").at = 10.0 * (frame + 1) as f32;
        });
        let changed = timed(&mut interface, &mut world, |world, frame| {
            world.get_mut::<Words>(rows[3]).expect("a row").says = format!("changed {frame}");
        });

        println!("{count} rows: still {still:?}, scrolled {scrolled:?}, a row changed {changed:?}");
    }
}
