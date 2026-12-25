use std::sync::Arc;

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};

use super::{SIZE, ink, picture_drawn};
use crate::{
    drawn::{Drawn, Source},
    interface::{Heading, Interface, Way},
    laid::Rect,
    parts::{Button, Panel, Picture, Scrolls, Words},
    speech::{Speech, Tongue, Vocabulary},
};

const LEFT_TOP: &str = "top-left";

fn held(holds: &str, wide: Option<f32>) -> Panel {
    Panel {
        stands: LEFT_TOP.to_owned(),
        holds: holds.to_owned(),
        wide,
        gap: 10.0,
        ..Panel::default()
    }
}

fn of_size(wide: f32, high: f32) -> Panel {
    Panel {
        wide: Some(wide),
        high: Some(high),
        ..Panel::default()
    }
}

fn around(panel: Panel, children: Vec<Panel>) -> (World, Entity, Vec<Entity>) {
    let mut world = World::new();

    let above = world.spawn(panel).id();
    let children = children
        .into_iter()
        .enumerate()
        .map(|(rank, child)| {
            let child = Panel {
                rank: rank as i32,
                ..child
            };

            world.spawn((child, ChildOf(above))).id()
        })
        .collect();

    (world, above, children)
}

fn laid(world: &mut World) -> Interface {
    let mut interface = Interface::default();

    interface.lays_out(world, SIZE, &|_| None);

    interface
}

fn lies(interface: &Interface, of: Entity) -> Rect {
    interface.is_laid_in(of).expect("it is laid out")
}

fn places(interface: &Interface, of: &[Entity]) -> Vec<[f32; 2]> {
    of.iter().map(|of| lies(interface, *of).at).collect()
}

#[test]
fn rows_go_on_where_the_width_is_used_up_and_each_is_as_high_as_its_highest() {
    let children = [40.0, 60.0, 40.0, 30.0]
        .map(|high| of_size(100.0, high))
        .into();

    let (mut world, row, children) = around(held("wraps", Some(250.0)), children);
    let interface = laid(&mut world);

    assert_eq!(
        places(&interface, &children),
        [[0.0, 0.0], [110.0, 0.0], [0.0, 70.0], [110.0, 70.0]]
    );
    assert_eq!(lies(&interface, row).size, [250.0, 110.0]);
}

#[test]
fn a_child_wider_than_the_row_has_a_row_alone() {
    let children = [100.0, 300.0, 100.0].map(|wide| of_size(wide, 20.0)).into();

    let (mut world, _, children) = around(held("wraps", Some(150.0)), children);
    let interface = laid(&mut world);

    assert_eq!(
        places(&interface, &children),
        [[0.0, 0.0], [0.0, 30.0], [0.0, 60.0]]
    );
}

#[test]
fn rows_that_wrap_without_a_width_of_their_own_are_one_row() {
    let children = vec![of_size(500.0, 20.0); 5];

    let (mut world, row, children) = around(held("wraps", None), children);
    let interface = laid(&mut world);

    assert_eq!(lies(&interface, children[4]).at, [2040.0, 0.0]);
    assert_eq!(lies(&interface, row).size, [2540.0, 20.0]);
}

fn hung_from(world: &mut World, above: Entity, rank: i32, panel: Panel) -> Entity {
    world.spawn((Panel { rank, ..panel }, ChildOf(above))).id()
}

fn top(world: &mut World, panel: Panel) -> Entity {
    world.spawn(panel).id()
}

fn keys(world: &mut World, row: Entity, wide: f32, count: i32) -> Vec<Entity> {
    (0..count)
        .map(|rank| hung_from(world, row, rank, of_size(wide, 20.0)))
        .collect()
}

#[test]
fn rows_stretched_to_a_width_go_on_at_it_and_the_panel_around_is_as_high_as_they_come_to() {
    let mut world = World::new();

    let column = top(&mut world, held("down", Some(250.0)));
    let row = hung_from(&mut world, column, 0, held("wraps", None));
    let below = hung_from(&mut world, column, 1, of_size(30.0, 30.0));
    let children = keys(&mut world, row, 100.0, 3);

    let interface = laid(&mut world);

    assert_eq!(
        places(&interface, &children),
        [[0.0, 0.0], [110.0, 0.0], [0.0, 30.0]]
    );
    assert_eq!(lies(&interface, row).size, [250.0, 50.0]);
    assert_eq!(lies(&interface, below).at, [0.0, 60.0]);
    assert_eq!(lies(&interface, column).size, [250.0, 90.0]);
}

#[test]
fn rows_that_are_neither_stretched_nor_filling_stay_one_row() {
    let mut world = World::new();

    let column = top(
        &mut world,
        Panel {
            gathers: "start".to_owned(),
            ..held("down", Some(250.0))
        },
    );
    let row = hung_from(&mut world, column, 0, held("wraps", None));
    let children = keys(&mut world, row, 100.0, 3);

    let interface = laid(&mut world);

    assert_eq!(lies(&interface, children[2]).at, [220.0, 0.0]);
    assert_eq!(lies(&interface, row).size, [320.0, 20.0]);
}

#[test]
fn rows_that_fill_go_on_at_what_they_are_left_and_the_row_around_is_as_high_as_they_are() {
    let mut world = World::new();

    let across = top(&mut world, held("across", Some(360.0)));
    let beside = hung_from(&mut world, across, 0, of_size(100.0, 10.0));
    let row = hung_from(
        &mut world,
        across,
        1,
        Panel {
            fills: true,
            ..held("wraps", None)
        },
    );
    let children = keys(&mut world, row, 100.0, 4);

    let interface = laid(&mut world);

    assert_eq!(lies(&interface, beside).size, [100.0, 10.0]);
    assert_eq!(lies(&interface, row).size, [250.0, 50.0]);
    assert_eq!(lies(&interface, children[2]).at, [110.0, 30.0]);
    assert_eq!(lies(&interface, across).size, [360.0, 50.0]);
}

#[test]
fn two_fillers_that_share_a_row_without_a_width_are_as_high_as_at_their_shares() {
    let mut world = World::new();

    let above = top(&mut world, held("down", None));
    let across = hung_from(&mut world, above, 0, held("across", None));
    let filler = Panel {
        fills: true,
        ..held("wraps", None)
    };

    let short = hung_from(&mut world, across, 0, filler.clone());
    let long = hung_from(&mut world, across, 1, filler);
    let below = hung_from(&mut world, above, 1, of_size(10.0, 10.0));

    keys(&mut world, short, 40.0, 1);
    keys(&mut world, long, 100.0, 3);

    let interface = laid(&mut world);

    let high = lies(&interface, long).size[1];

    assert_eq!(
        lies(&interface, long).size[0],
        lies(&interface, short).size[0]
    );
    assert!(high > 20.0, "{high}");
    assert_eq!(lies(&interface, across).size[1], high);
    assert_eq!(lies(&interface, below).at[1], high + 10.0);
}

#[test]
fn rows_go_on_anew_in_the_same_layout_once_the_panel_around_them_is_narrower() {
    let mut world = World::new();

    let above = top(&mut world, held("down", None));
    let column = hung_from(&mut world, above, 0, held("down", None));
    let row = hung_from(&mut world, column, 0, held("wraps", None));
    let below = hung_from(&mut world, column, 1, of_size(30.0, 30.0));
    let children = keys(&mut world, row, 100.0, 3);
    let mut interface = laid(&mut world);

    assert_eq!(lies(&interface, children[2]).at, [220.0, 0.0]);
    assert_eq!(lies(&interface, below).at, [0.0, 30.0]);

    world.get_mut::<Panel>(column).expect("a panel").wide = Some(215.0);
    interface.lays_out(&mut world, SIZE, &|_| None);

    assert_eq!(lies(&interface, children[2]).at, [0.0, 30.0]);
    assert_eq!(lies(&interface, below).at, [0.0, 60.0]);
}

#[test]
fn rows_given_the_width_of_a_wider_sibling_leave_no_room_below_for_rows_they_do_not_have() {
    let mut world = World::new();

    let top_of_all = top(&mut world, held("across", None));
    let column = hung_from(&mut world, top_of_all, 0, held("down", None));
    let row = hung_from(&mut world, column, 0, held("wraps", None));
    let wider = hung_from(&mut world, column, 1, of_size(2500.0, 30.0));
    let children = keys(&mut world, row, 800.0, 3);

    let interface = laid(&mut world);

    assert_eq!(lies(&interface, children[2]).at, [1620.0, 0.0]);
    assert_eq!(lies(&interface, wider).at, [0.0, 30.0]);
    assert_eq!(lies(&interface, column).size, [2500.0, 60.0]);
}

#[test]
fn rows_that_are_not_full_stand_where_it_is_said() {
    let lefts = |holds: &str, rows_stand: &str| {
        let above = Panel {
            rows_stand: rows_stand.to_owned(),
            columns: 2,
            ..held(holds, Some(250.0))
        };
        let children = vec![of_size(100.0, 40.0); 3];

        let (mut world, _, children) = around(above, children);
        let interface = laid(&mut world);

        places(&interface, &children)
            .iter()
            .map(|at| at[0])
            .collect::<Vec<_>>()
    };

    assert_eq!(lefts("wraps", "start"), [0.0, 110.0, 0.0]);
    assert_eq!(lefts("wraps", "middle"), [20.0, 130.0, 75.0]);
    assert_eq!(lefts("wraps", "end"), [40.0, 150.0, 150.0]);
    assert_eq!(lefts("grid", "start"), [0.0, 130.0, 0.0]);
    assert_eq!(lefts("grid", "middle"), [0.0, 130.0, 65.0]);
    assert_eq!(lefts("grid", "end"), [0.0, 130.0, 130.0]);
}

#[test]
fn what_gathers_moves_each_row_as_across_does() {
    let lower = |gathers: &str| {
        let row = Panel {
            gathers: gathers.to_owned(),
            ..held("wraps", Some(150.0))
        };
        let children = vec![
            of_size(40.0, 60.0),
            of_size(40.0, 20.0),
            Panel {
                wide: Some(40.0),
                ..Panel::default()
            },
            of_size(100.0, 30.0),
        ];

        let (mut world, _, children) = around(row, children);

        rects(&laid(&mut world), &children)
    };

    let stretched = lower("stretched");
    let ends = lower("end");

    assert_eq!(stretched[1], ([50.0, 0.0], [40.0, 20.0]));
    assert_eq!(stretched[2], ([100.0, 0.0], [40.0, 60.0]));
    assert_eq!(stretched[3], ([0.0, 70.0], [100.0, 30.0]));
    assert_eq!(ends[1], ([50.0, 40.0], [40.0, 20.0]));
}

type Pinned = ([f32; 2], [f32; 2]);

fn rects(interface: &Interface, of: &[Entity]) -> Vec<([f32; 2], [f32; 2])> {
    of.iter()
        .map(|of| {
            let rect = interface.is_laid_in(*of).unwrap_or_default();

            (rect.at, rect.size)
        })
        .collect()
}

#[test]
fn a_grid_has_equal_columns_over_its_width_and_rows_as_high_as_their_highest() {
    let grid = Panel {
        columns: 3,
        ..held("grid", Some(320.0))
    };
    let children = [40.0, 70.0, 40.0, 30.0]
        .map(|high| of_size(20.0, high))
        .into();

    let (mut world, grid, children) = around(grid, children);
    let interface = laid(&mut world);

    assert_eq!(
        places(&interface, &children),
        [[0.0, 0.0], [110.0, 0.0], [220.0, 0.0], [0.0, 80.0]]
    );
    assert_eq!(lies(&interface, grid).size, [320.0, 110.0]);
}

#[test]
fn without_a_width_the_widest_child_sets_every_column_of_a_grid() {
    let grid = Panel {
        columns: 2,
        ..held("grid", None)
    };
    let children = [30.0, 80.0, 50.0].map(|wide| of_size(wide, 20.0)).into();

    let (mut world, grid, children) = around(grid, children);
    let interface = laid(&mut world);

    assert_eq!(
        places(&interface, &children),
        [[0.0, 0.0], [90.0, 0.0], [0.0, 30.0]]
    );
    assert_eq!(lies(&interface, grid).size, [170.0, 50.0]);
}

#[test]
fn what_fills_and_takes_a_share_in_a_grid_counts_within_its_cell() {
    let grid = Panel {
        columns: 2,
        ..held("grid", Some(210.0))
    };
    let children = vec![
        Panel {
            fills: true,
            ..Panel::default()
        },
        Panel {
            share: Some(0.5),
            high: Some(40.0),
            ..Panel::default()
        },
    ];

    let (mut world, _, children) = around(grid, children);
    let interface = laid(&mut world);

    assert_eq!(
        rects(&interface, &children),
        [([0.0, 0.0], [100.0, 40.0]), ([110.0, 0.0], [50.0, 40.0])]
    );
}

#[test]
fn room_to_the_left_and_right_may_be_said_by_itself() {
    let above = Panel {
        within: 10.0,
        within_across: Some(30.0),
        ..held("down", None)
    };
    let child = Panel {
        apart: 5.0,
        apart_across: Some(20.0),
        ..of_size(100.0, 40.0)
    };

    let (mut world, above, children) = around(above, vec![child]);
    let interface = laid(&mut world);

    assert_eq!(lies(&interface, children[0]).at, [50.0, 15.0]);
    assert_eq!(lies(&interface, children[0]).size, [100.0, 40.0]);
    assert_eq!(lies(&interface, above).size, [200.0, 70.0]);
}

#[test]
fn room_that_is_not_said_across_is_the_same_on_every_side() {
    let above = Panel {
        within: 10.0,
        ..held("down", None)
    };
    let child = Panel {
        apart: 5.0,
        ..of_size(100.0, 40.0)
    };

    let (mut world, above, children) = around(above, vec![child]);
    let interface = laid(&mut world);

    assert_eq!(lies(&interface, children[0]).at, [15.0, 15.0]);
    assert_eq!(lies(&interface, above).size, [130.0, 70.0]);
}

#[test]
fn rows_and_grids_that_scroll_go_downwards() {
    for holds in ["wraps", "grid"] {
        let above = Panel {
            columns: 2,
            high: Some(50.0),
            ..held(holds, Some(210.0))
        };
        let children = vec![of_size(100.0, 40.0); 6];

        let (mut world, above, children) = around(above, children);

        world.entity_mut(above).insert(Scrolls {
            at: 50.0,
            ..Scrolls::default()
        });

        let interface = laid(&mut world);

        assert_eq!(lies(&interface, children[2]).at, [0.0, 0.0], "{holds}");
        assert_eq!(lies(&interface, children[3]).at, [110.0, 0.0], "{holds}");
        assert_eq!(lies(&interface, children[4]).at, [0.0, 50.0], "{holds}");
        assert_eq!(lies(&interface, children[0]).size[1], 0.0, "{holds}");
    }
}

#[test]
fn from_right_to_left_rows_and_grids_are_turned_round() {
    for holds in ["wraps", "grid"] {
        let above = Panel {
            columns: 2,
            ..held(holds, Some(210.0))
        };
        let children = vec![of_size(100.0, 40.0); 3];

        let (mut world, _, children) = around(above, children);
        let words = Vocabulary::read("laurus = \"words\"\nversion = 1\nplay = \"x\"");
        let speech = Speech::of(
            vec![Tongue {
                language: "ar",
                of_the_game: vec![Arc::new(words.expect("words"))],
                of_the_engine: None,
            }],
            None,
            Default::default(),
        );

        world.insert_resource(speech.speaking(Some("ar")));

        let interface = laid(&mut world);
        let lefts: Vec<f32> = places(&interface, &children)
            .iter()
            .map(|at| at[0])
            .collect();

        assert_eq!(
            [lefts[0] - lefts[1], lefts[0] - lefts[2]],
            [110.0, 0.0],
            "{holds}"
        );
    }
}

#[test]
fn from_right_to_left_a_row_that_is_not_full_stands_at_the_other_side() {
    let above = Panel {
        rows_stand: "end".to_owned(),
        ..held("wraps", Some(250.0))
    };

    let (mut world, row, children) = around(above, vec![of_size(100.0, 40.0); 3]);
    let words = Vocabulary::read("laurus = \"words\"\nversion = 1\nplay = \"x\"");
    let speech = Speech::of(
        vec![Tongue {
            language: "ar",
            of_the_game: vec![Arc::new(words.expect("words"))],
            of_the_engine: None,
        }],
        None,
        Default::default(),
    );

    world.insert_resource(speech.speaking(Some("ar")));

    let interface = laid(&mut world);
    let from = lies(&interface, row).at[0];

    let lefts: Vec<f32> = places(&interface, &children)
        .iter()
        .map(|at| at[0] - from)
        .collect();

    assert_eq!(lefts, [110.0, 0.0, 0.0]);
}

#[test]
fn rows_and_grids_grow_with_larger_words() {
    for holds in ["wraps", "grid"] {
        let above = Panel {
            columns: 2,
            high: Some(30.0),
            ..held(holds, Some(200.0))
        };
        let children = vec![Panel::default(); 4];

        let (mut world, above, children) = around(above, children);

        for child in &children {
            world.entity_mut(*child).insert(Words {
                says: "word".to_owned(),
                ..Words::default()
            });
        }

        let mut interface = laid(&mut world);

        let before = lies(&interface, above).size;
        let small = lies(&interface, children[0]).size;

        interface.writes_larger(2.0);
        interface.lays_out(&mut world, SIZE, &|_| None);

        assert!(lies(&interface, children[0]).size[1] > 1.5 * small[1]);
        assert!(lies(&interface, above).size[1] > before[1], "{holds}");
    }
}

fn buttons_in(panel: Panel, wides: &[f32]) -> (World, Interface, Vec<Entity>) {
    let children = wides.iter().map(|wide| of_size(*wide, 40.0)).collect();
    let (mut world, _, children) = around(panel, children);

    for child in &children {
        world.entity_mut(*child).insert(Button::default());
    }

    let interface = laid(&mut world);

    (world, interface, children)
}

fn goes(
    (world, interface, buttons): &mut (World, Interface, Vec<Entity>),
    from: usize,
    way: Way,
) -> usize {
    interface.stands_on(Some(buttons[from]));
    interface.moves(world, way);

    let over = interface.over().expect("a button");

    buttons
        .iter()
        .position(|button| *button == over)
        .expect("one of them")
}

#[test]
fn keys_go_through_a_grid_along_its_rows_and_down_to_the_nearest_in_the_next() {
    let grid = Panel {
        columns: 3,
        ..held("grid", None)
    };
    let mut grid = buttons_in(grid, &[50.0; 8]);

    for (from, way, to) in [
        (0, Way::Right, 1),
        (2, Way::Left, 1),
        (1, Way::Down, 4),
        (4, Way::Up, 1),
        (5, Way::Down, 7),
        (7, Way::Up, 4),
        (6, Way::Right, 7),
        (7, Way::Right, 5),
    ] {
        assert_eq!(goes(&mut grid, from, way), to, "{from} {way:?}");
    }
}

#[test]
fn keys_go_down_to_the_next_wrapped_row_even_where_a_farther_one_stands_straighter_below() {
    let mut rows = buttons_in(held("wraps", Some(220.0)), &[100.0, 100.0, 50.0, 200.0]);

    for (from, way, to) in [
        (1, Way::Down, 2),
        (2, Way::Down, 3),
        (3, Way::Up, 2),
        (0, Way::Right, 1),
    ] {
        assert_eq!(goes(&mut rows, from, way), to, "{from} {way:?}");
    }
}

fn corners_of_the_picture(drawn: &Drawn) -> Vec<Pinned> {
    drawn
        .runs
        .iter()
        .filter(|run| matches!(run.from, Source::Picture(_)))
        .flat_map(|run| {
            let indices = run.first_index..run.first_index + run.indices;

            indices.map(|index| {
                let corner = drawn.corners[drawn.indices[index as usize] as usize];

                (corner.at, corner.within)
            })
        })
        .collect()
}

fn covered_by(drawn: &Drawn, part: fn(&Pinned) -> [f32; 2]) -> [[f32; 2]; 2] {
    let all: Vec<[f32; 2]> = corners_of_the_picture(drawn).iter().map(part).collect();

    [f32::min, f32::max].map(|pick| {
        [0, 1].map(|axis| {
            all.iter()
                .map(|at| at[axis])
                .reduce(pick)
                .expect("a picture")
        })
    })
}

fn shown_alone(picture: Picture, size: [u32; 2]) -> (Rect, Drawn) {
    let mut world = World::new();
    let mut interface = Interface::default();

    let of = world
        .spawn((
            held("down", None),
            Picture {
                file: "sheet.png".to_owned(),
                ..picture
            },
        ))
        .id();

    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.give_picture("sheet.png", size);
    interface.lays_out(&mut world, SIZE, &|_| None);
    interface.draws(&ink);

    (lies(&interface, of), interface.drawn().clone())
}

#[test]
fn a_picture_out_of_a_sheet_is_as_large_as_a_frame_and_shows_that_frame() {
    let of_the_sheet = |frame| Picture {
        columns: 4,
        rows: 2,
        times: 2.0,
        frame,
        ..Picture::default()
    };

    let (rect, drawn) = shown_alone(of_the_sheet(5), [100, 80]);
    let [from, to] = covered_by(&drawn, |corner| corner.1);

    assert_eq!(rect.size, [50.0, 80.0]);
    assert!((from[0] - 0.25).abs() < 0.01 && (to[0] - 0.5).abs() < 0.01);
    assert!((from[1] - 0.5).abs() < 0.01 && (to[1] - 1.0).abs() < 0.01);
    assert!(from[0] > 0.25 && to[0] < 0.5);
}

#[test]
fn a_frame_past_the_last_is_not_drawn_and_keeps_its_room() {
    let (rect, drawn) = shown_alone(
        Picture {
            columns: 2,
            rows: 2,
            frame: 4,
            ..Picture::default()
        },
        [100, 100],
    );

    assert_eq!(rect.size, [50.0, 50.0]);
    assert!(corners_of_the_picture(&drawn).is_empty());
}

#[test]
fn a_frame_is_cut_in_nine_by_its_own_edge() {
    let (_, drawn) = shown_alone(
        Picture {
            columns: 2,
            edge: 10.0,
            frame: 1,
            ..Picture::default()
        },
        [100, 50],
    );
    let inside: Vec<f32> = corners_of_the_picture(&drawn)
        .iter()
        .map(|corner| corner.1[0])
        .collect();

    assert!(inside.iter().all(|across| (0.5..=1.0).contains(across)));
    assert!(inside.iter().any(|across| (across - 0.599).abs() < 0.01));
}

#[test]
fn a_picture_is_turned_clockwise_about_its_middle_and_keeps_the_room_of_one_upright() {
    let turned = |turned| Picture {
        turned,
        keeps_its_shape: false,
        ..Picture::default()
    };

    let (upright, drawn) = shown_alone(turned(0.0), [100, 40]);
    let (quarter, on_its_side) = shown_alone(turned(90.0), [100, 40]);

    assert_eq!(upright, quarter);
    assert_eq!(
        covered_by(&drawn, |corner| corner.0),
        [[0.0, 0.0], [100.0, 40.0]]
    );

    let [from, to] = covered_by(&on_its_side, |corner| corner.0);

    assert!((from[0] - 30.0).abs() < 1e-3 && (to[0] - 70.0).abs() < 1e-3);
    assert!((from[1] + 30.0).abs() < 1e-3 && (to[1] - 70.0).abs() < 1e-3);

    let top_left = corners_of_the_picture(&on_its_side)
        .into_iter()
        .find(|corner| corner.1 == [0.0, 0.0])
        .expect("a corner")
        .0;

    assert!((top_left[0] - 70.0).abs() < 1e-3 && (top_left[1] + 30.0).abs() < 1e-3);
}

#[test]
fn a_whole_turn_either_way_is_drawn_as_no_turn() {
    let drawn = |turned| {
        picture_drawn(Picture {
            turned,
            ..Picture::default()
        })
    };

    assert_eq!(drawn(360.0), drawn(0.0));
    assert_eq!(drawn(-360.0), drawn(0.0));
    assert_eq!(drawn(f32::NAN), drawn(0.0));
}

#[test]
fn a_turn_is_added_to_the_way_a_picture_points() {
    let picture = Picture {
        points: true,
        turned: 90.0,
        ..Picture::default()
    };

    let Heading::Toward(toward) = Heading::of(&picture, Some([1.0, 0.0])) else {
        panic!("turned");
    };

    assert!(toward[0].abs() < 1e-6 && (toward[1] - 1.0).abs() < 1e-6);
    assert!(matches!(Heading::of(&picture, None), Heading::Nowhere));
}
