use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};
use laurus_scene::{Id, Known, MadeFrom};

use super::ink;
use crate::{
    interface::{Interface, LeftOut},
    laid::Rect,
    parts::{Alternative, Button, Choice, Panel, Scrolls, Wears, Words},
};

const SIZE: [u32; 2] = [1280, 720];
const ROWS: usize = 300;
const LONG_ENOUGH_TO_FORGET_LINES: usize = 40;
const MOST_ROWS_IN_SIGHT: usize = 60;

fn words(says: &str) -> Words {
    Words {
        says: says.to_owned(),
        ..Words::default()
    }
}

fn row(world: &mut World, list: Entity, rank: usize) -> Entity {
    let panel = Panel {
        rank: rank as i32,
        ..Panel::default()
    };

    world
        .spawn((
            panel,
            words(&format!("row {rank}")),
            Button::default(),
            ChildOf(list),
        ))
        .id()
}

fn with_a_list(rows: usize) -> (World, Entity, Vec<Entity>) {
    let mut world = World::new();

    let panel = Panel {
        wide: Some(300.0),
        high: Some(400.0),
        ..Panel::default()
    };
    let list = world.spawn((panel, Scrolls::default())).id();
    let rows = (0..rows).map(|rank| row(&mut world, list, rank)).collect();

    (world, list, rows)
}

fn lays_out(interface: &mut Interface, world: &mut World) {
    interface.lays_out(world, SIZE, &|_| None);
}

fn lies(interface: &Interface, of: Entity) -> Option<Rect> {
    let block = interface.laid.block_of(of)?;

    Some(interface.laid.rects[block])
}

fn is_laid_as_anew(interface: &mut Interface, world: &mut World, size: [u32; 2]) {
    let mut anew = Interface {
        larger: interface.larger,
        ..Interface::default()
    };

    interface.lays_out(world, size, &|_| None);
    anew.lays_out(world, size, &|_| None);

    assert_eq!(interface.laid.shown, anew.laid.shown);
    assert_eq!(interface.laid.rects, anew.laid.rects);
    assert_eq!(interface.unworn, anew.unworn);
}

fn lines_remembered(interface: &Interface) -> usize {
    interface
        .pen
        .as_ref()
        .map_or(0, |pen| pen.faces.lines_remembered())
}

fn stands_still_until_lines_out_of_sight_are_forgotten(
    interface: &mut Interface,
    world: &mut World,
) {
    for _ in 0..LONG_ENOUGH_TO_FORGET_LINES {
        lays_out(interface, world);
        interface.draws(&ink);
    }

    assert!(lines_remembered(interface) < MOST_ROWS_IN_SIGHT);
}

#[test]
fn a_frame_in_which_nothing_changed_lays_out_nothing() {
    let (mut world, _, rows) = with_a_list(ROWS);
    let mut interface = Interface::default();

    lays_out(&mut interface, &mut world);

    let layings = interface.laid.layings();

    for _ in 0..3 {
        lays_out(&mut interface, &mut world);
        world.spawn_empty();
    }

    assert_eq!(interface.laid.layings(), layings);

    world.get_mut::<Words>(rows[3]).expect("a row").says = "another".to_owned();
    lays_out(&mut interface, &mut world);

    assert_eq!(interface.laid.layings(), layings + 1);
}

#[test]
fn a_list_that_is_scrolled_shapes_no_words_it_does_not_show() {
    let (mut world, list, rows) = with_a_list(ROWS);
    let mut interface = Interface::default();

    stands_still_until_lines_out_of_sight_are_forgotten(&mut interface, &mut world);

    let before = lies(&interface, rows[9]).expect("a row");

    world.get_mut::<Scrolls>(list).expect("a list").at = 60.0;
    lays_out(&mut interface, &mut world);

    let after = lies(&interface, rows[9]).expect("a row");

    assert!(lines_remembered(&interface) < MOST_ROWS_IN_SIGHT);
    assert!((before.at[1] - after.at[1] - 40.0).abs() < 0.01);
}

#[test]
fn a_row_that_changes_is_measured_alone_and_moves_those_after_it() {
    let (mut world, _, rows) = with_a_list(ROWS);
    let mut interface = Interface::default();

    stands_still_until_lines_out_of_sight_are_forgotten(&mut interface, &mut world);

    let before = [2, 9].map(|row| lies(&interface, rows[row]).expect("a row"));

    world.get_mut::<Words>(rows[5]).expect("a row").size = 60.0;
    lays_out(&mut interface, &mut world);

    let after = [2, 9].map(|row| lies(&interface, rows[row]).expect("a row"));

    assert!(lines_remembered(&interface) < MOST_ROWS_IN_SIGHT);
    assert_eq!(before[0], after[0]);
    assert!(before[1].at[1] < after[1].at[1]);

    is_laid_as_anew(&mut interface, &mut world, SIZE);
}

#[test]
fn a_row_that_comes_or_goes_measures_no_other_again() {
    let (mut world, list, rows) = with_a_list(ROWS);
    let mut interface = Interface::default();

    stands_still_until_lines_out_of_sight_are_forgotten(&mut interface, &mut world);

    world.despawn(rows[4]);
    row(&mut world, list, ROWS);
    lays_out(&mut interface, &mut world);

    assert!(lines_remembered(&interface) < MOST_ROWS_IN_SIGHT);

    is_laid_as_anew(&mut interface, &mut world, SIZE);
}

#[test]
fn an_interface_brought_to_another_world_keeps_nothing_of_the_one_it_was_in() {
    let (mut before, _, _) = with_a_list(ROWS);
    let (mut now, _, _) = with_a_list(3);
    let mut interface = Interface::default();

    lays_out(&mut interface, &mut before);
    is_laid_as_anew(&mut interface, &mut now, SIZE);

    assert_eq!(interface.laid.shown.len(), 4);
    assert_eq!(interface.buttons.len(), 3);
}

#[test]
fn larger_words_grow_a_panel_as_far_as_a_window_made_narrower_lets_them() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let holds = world
        .spawn((
            Panel {
                wide: Some(200.0),
                high: Some(200.0),
                holds: "across".to_owned(),
                ..Panel::default()
            },
            Scrolls::default(),
        ))
        .id();

    world.spawn((
        Panel {
            wide: Some(150.0),
            ..Panel::default()
        },
        words(&"unbroken".repeat(12)),
        ChildOf(holds),
    ));
    interface.writes_larger(3.0);

    for wide in [1920, 900, 700, 1920] {
        is_laid_as_anew(&mut interface, &mut world, [wide, 720]);
    }
}

#[test]
fn rows_that_turn_are_measured_again_once_they_are_given_a_width_or_no_longer() {
    let mut world = World::new();
    let mut interface = Interface::default();

    let above = world
        .spawn(Panel {
            wide: Some(300.0),
            ..Panel::default()
        })
        .id();
    let turns = world
        .spawn((
            Panel {
                holds: "wraps".to_owned(),
                ..Panel::default()
            },
            ChildOf(above),
        ))
        .id();

    for _ in 0..6 {
        world.spawn((Panel::default(), words("some words"), ChildOf(turns)));
    }

    for gathers in ["stretched", "start", "stretched", "end"] {
        world.get_mut::<Panel>(above).expect("a panel").gathers = gathers.to_owned();
        is_laid_as_anew(&mut interface, &mut world, SIZE);
    }
}

#[test]
fn what_lacks_its_style_is_named_anew_once_the_copy_it_is_in_is_another() {
    let mut world = World::new();
    let mut interface = Interface::default();
    let id = |text: &str| Id::new(text).expect("an id");

    let copy = world
        .spawn((
            id("copy"),
            Panel::default(),
            MadeFrom("one.prefab".to_owned()),
        ))
        .id();

    world.spawn((
        id("copy/wearing"),
        Panel::default(),
        Wears {
            style: "nowhere".to_owned(),
        },
        ChildOf(copy),
    ));
    lays_out(&mut interface, &mut world);

    let said = |interface: &mut Interface| -> Vec<String> {
        interface
            .take_what_is_newly_unworn()
            .iter()
            .map(ToString::to_string)
            .collect()
    };
    let first = said(&mut interface);

    world
        .entity_mut(copy)
        .insert(MadeFrom("other.prefab".to_owned()));
    lays_out(&mut interface, &mut world);

    let second = said(&mut interface);

    assert_eq!([first.len(), second.len()], [1, 1]);
    assert!(first[0].contains("one.prefab"));
    assert!(second[0].contains("other.prefab"));
}

#[test]
fn a_page_that_is_looked_into_is_shown_in_place_of_the_one_that_is_open() {
    let mut world = World::new();
    let mut interface = Interface::default();

    world.init_resource::<Known>();

    let tabs = world.spawn((Panel::default(), Choice::default())).id();
    let pages = [("first", 1), ("second", 2)].map(|(name, rank)| {
        let page = world
            .spawn((Id::new(name).expect("an id"), Panel::default()))
            .id();

        world.spawn((
            Panel {
                rank,
                ..Panel::default()
            },
            Button::default(),
            Alternative {
                opens: name.to_owned(),
                ..Alternative::default()
            },
            ChildOf(tabs),
        ));

        page
    });
    let open = |interface: &Interface| pages.map(|page| lies(interface, page).is_some());

    lays_out(&mut interface, &mut world);

    assert_eq!(open(&interface), [true, false]);

    interface.looks_into([pages[1]].into());
    lays_out(&mut interface, &mut world);

    assert_eq!(open(&interface), [false, true]);

    interface.looks_into([].into());
    lays_out(&mut interface, &mut world);

    assert_eq!(open(&interface), [true, false]);
}

#[test]
fn past_the_most_that_are_laid_out_the_last_rows_of_the_longest_list_are_left_out() {
    let (mut world, list, rows) = with_a_list(20);
    let mut interface = Interface::default();

    let menu = world.spawn(Panel::default()).id();
    let others: Vec<Entity> = (0..5).map(|rank| row(&mut world, menu, rank)).collect();
    let within = world
        .spawn((Panel::default(), words("within"), ChildOf(rows[19])))
        .id();

    interface.holds_at_most(&mut world, 20);
    lays_out(&mut interface, &mut world);

    let is_there = |interface: &Interface, of: &Entity| lies(interface, *of).is_some();

    assert_eq!(interface.laid.shown.len(), 20);
    assert!([list, menu].iter().all(|of| is_there(&interface, of)));
    assert!(others.iter().all(|of| is_there(&interface, of)));
    assert!(rows[..13].iter().all(|of| is_there(&interface, of)));
    assert!(!rows[13..].iter().any(|of| is_there(&interface, of)));
    assert!(!is_there(&interface, &within));
    assert_eq!(
        interface.take_what_is_newly_left_out(),
        Some(LeftOut {
            blocks: 8,
            most: 20
        })
    );

    row(&mut world, menu, 9);
    lays_out(&mut interface, &mut world);

    assert_eq!(interface.take_what_is_newly_left_out(), None);
    assert!(!is_there(&interface, &rows[12]));

    for gone in &rows[..10] {
        world.despawn(*gone);
    }

    lays_out(&mut interface, &mut world);

    assert!(rows[10..].iter().all(|of| is_there(&interface, of)));
    assert!(is_there(&interface, &within));
}
