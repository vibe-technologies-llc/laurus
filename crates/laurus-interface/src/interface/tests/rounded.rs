use std::{f32::consts::FRAC_1_SQRT_2, time::Duration};

use bevy_ecs::{entity::Entity, hierarchy::ChildOf, world::World};

use super::{SIZE, button, ink};
use crate::{
    drawn::Drawn,
    interface::{Interface, Stroke, Unpressable, Way},
    laid::Rect,
    parts::{Aside, Button, Field, Panel, Scrolls, Words},
};

const ROUND: f32 = 30.0;

const CORNERS: [[f32; 2]; 4] = [[-1.0, -1.0], [1.0, -1.0], [1.0, 1.0], [-1.0, 1.0]];

struct Page {
    world: World,
    interface: Interface,
}

impl Page {
    fn new() -> Self {
        Self {
            world: World::new(),
            interface: Interface::default(),
        }
    }

    fn list(&mut self, panel: Panel) -> Entity {
        self.world.spawn((panel, Scrolls::default())).id()
    }

    fn inner_list(&mut self, above: Entity, panel: Panel) -> Entity {
        let first = Panel { rank: -1, ..panel };

        self.world
            .spawn((first, Scrolls::default(), ChildOf(above)))
            .id()
    }

    fn rows(&mut self, above: Entity, many: i32) -> Vec<Entity> {
        (0..many)
            .map(|rank| {
                let row = button(&mut self.world, above, rank);

                self.world.get_mut::<Panel>(row).expect("a panel").opacity = 1.0;

                row
            })
            .collect()
    }

    fn small_button(&mut self, above: Entity, side: f32) -> Entity {
        let small = button(&mut self.world, above, 0);
        let mut panel = self.world.get_mut::<Panel>(small).expect("a panel");

        panel.wide = Some(side);
        panel.high = Some(side);
        self.world.get_mut::<Words>(small).expect("words").says = String::new();

        small
    }

    fn lays_out(&mut self) {
        self.interface.lays_out(&mut self.world, SIZE, &|_| None);
    }

    fn outline(&self, of: Entity) -> Rect {
        self.interface.is_laid_in(of).expect("it is laid out")
    }

    fn points_at(&mut self, at: [f32; 2]) -> Option<Entity> {
        self.interface.points_at(Some(at))
    }

    fn lies_at(&self, at: [f32; 2]) -> Vec<Entity> {
        self.interface
            .lies_at(at)
            .iter()
            .map(|one| one.of)
            .collect()
    }

    fn scrolled(&self, list: Entity) -> f32 {
        self.world.get::<Scrolls>(list).expect("a list").at
    }

    fn wheel(&mut self, at: [f32; 2]) -> bool {
        self.interface.scrolls(&mut self.world, at, 10.0)
    }
}

fn a_round_list(round: f32) -> Panel {
    Panel {
        wide: Some(200.0),
        high: Some(100.0),
        round,
        gathers: "start".to_owned(),
        ..Panel::default()
    }
}

fn a_list_of_rows(round: f32) -> (Page, Entity, Vec<Entity>) {
    let mut page = Page::new();

    let list = page.list(a_round_list(round));
    let rows = page.rows(list, 5);

    page.lays_out();

    (page, list, rows)
}

fn on_the_diagonal(outline: &Rect, round: f32, outward: [f32; 2], reach: f32) -> [f32; 2] {
    let middle = outline.middle();

    [0, 1].map(|axis| {
        let corner = middle[axis] + outward[axis] * (outline.size[axis] / 2.0 - round);

        corner + outward[axis] * reach * FRAC_1_SQRT_2
    })
}

fn near_the_corner(outline: &Rect, inward: f32) -> [f32; 2] {
    outline.at.map(|at| at + inward)
}

fn is_within_the_arcs(outline: &Rect, round: f32, at: [f32; 2]) -> bool {
    let [across, down] = [0, 1].map(|axis| {
        let low = outline.at[axis] + round;
        let high = outline.at[axis] + outline.size[axis] - round;

        (low - at[axis]).max(at[axis] - high).max(0.0)
    });

    across.hypot(down) <= round
}

#[test]
fn a_row_is_pressed_up_to_the_arc_of_every_corner_and_not_past_it() {
    let (mut page, list, rows) = a_list_of_rows(ROUND);

    let outline = page.outline(list);

    let pressed = [rows[0], rows[0], rows[2], rows[2]];

    for (outward, row) in CORNERS.into_iter().zip(pressed) {
        let seen = on_the_diagonal(&outline, ROUND, outward, ROUND - 0.25);
        let cut = on_the_diagonal(&outline, ROUND, outward, ROUND + 0.25);

        assert_eq!(page.points_at(seen), Some(row), "{outward:?}");
        assert_eq!(page.points_at(cut), None, "{outward:?}");
        assert_eq!(
            page.interface.presses_by_the_second_button(cut),
            None,
            "{outward:?}"
        );
        assert_eq!(page.interface.presses(&mut page.world, cut, false), None);
        assert_eq!(page.interface.over(), None, "{outward:?}");
        assert_eq!(
            page.interface.presses(&mut page.world, seen, false),
            Some(row),
            "{outward:?}"
        );

        page.interface.lets_go(&mut page.world);
    }
}

#[test]
fn what_is_cut_away_does_not_lie_there_and_the_list_behind_it_does() {
    let (mut page, list, rows) = a_list_of_rows(ROUND);

    page.world.get_mut::<Panel>(list).expect("a panel").opacity = 0.5;
    page.lays_out();

    let outline = page.outline(list);

    assert_eq!(page.lies_at(near_the_corner(&outline, 2.0)), [list]);
    assert_eq!(
        page.lies_at(near_the_corner(&outline, 15.0)),
        [rows[0], list]
    );
}

#[test]
fn a_button_beneath_is_pointed_at_and_pressed_through_what_is_cut_away() {
    let mut page = Page::new();

    let beneath = page
        .world
        .spawn((
            Panel {
                wide: Some(200.0),
                high: Some(100.0),
                ..Panel::default()
            },
            Button::default(),
        ))
        .id();
    let list = page.list(Panel {
        rank: 1,
        opacity: 0.5,
        ..a_round_list(ROUND)
    });
    let rows = page.rows(list, 5);

    page.lays_out();

    let outline = page.outline(list);
    let cut = near_the_corner(&outline, 2.0);

    assert_eq!(page.outline(beneath), outline);
    assert_eq!(
        page.points_at(near_the_corner(&outline, 15.0)),
        Some(rows[0])
    );
    assert_eq!(page.points_at(cut), Some(beneath));
    assert_eq!(page.lies_at(cut), [list, beneath]);
    assert_eq!(
        page.interface.presses(&mut page.world, cut, false),
        Some(beneath)
    );
}

fn lists_within_one_another(
    [outer_round, inner_round]: [f32; 2],
    rows_after: i32,
) -> (Page, [Entity; 2], Entity) {
    let mut page = Page::new();

    let outer = page.list(a_round_list(outer_round));
    let inner = page.inner_list(
        outer,
        Panel {
            high: Some(80.0),
            ..a_round_list(inner_round)
        },
    );
    let rows = page.rows(inner, 5);

    page.rows(outer, rows_after);
    page.lays_out();

    (page, [outer, inner], rows[0])
}

#[test]
fn lists_within_one_another_each_cut_by_their_own_corner() {
    for [outer_round, inner_round] in [[40.0, 20.0], [20.0, 40.0]] {
        let (mut page, [outer, inner], row) =
            lists_within_one_another([outer_round, inner_round], 3);

        let outline = page.outline(outer);

        assert_eq!(page.outline(inner).at, outline.at);

        let cut_by_the_larger_alone = near_the_corner(&outline, 8.0);
        let cut_by_neither = near_the_corner(&outline, 14.0);

        assert_eq!(
            page.points_at(cut_by_the_larger_alone),
            None,
            "{outer_round}"
        );
        assert_eq!(page.points_at(cut_by_neither), Some(row), "{outer_round}");
    }
}

#[test]
fn the_wheel_over_what_is_cut_away_moves_what_lies_behind() {
    let mut page = Page::new();

    let beneath = page.list(Panel {
        high: Some(100.0),
        ..a_round_list(0.0)
    });
    let outer = page.list(Panel {
        rank: 1,
        ..a_round_list(40.0)
    });
    let inner = page.inner_list(
        outer,
        Panel {
            high: Some(80.0),
            ..a_round_list(0.0)
        },
    );

    page.rows(beneath, 5);
    page.rows(inner, 5);
    page.lays_out();

    let outline = page.outline(outer);
    let scrolled = |page: &Page| [page.scrolled(beneath), page.scrolled(inner)];

    assert_eq!(page.outline(beneath), outline);
    assert!(page.wheel(near_the_corner(&outline, 14.0)));
    assert_eq!(scrolled(&page), [0.0, 10.0]);

    assert!(page.wheel(near_the_corner(&outline, 8.0)));
    assert_eq!(scrolled(&page), [10.0, 10.0]);
}

#[test]
fn a_hint_does_not_come_to_a_pointer_that_rests_on_what_is_cut_away() {
    let (mut page, list, rows) = a_list_of_rows(ROUND);

    let hint = page
        .world
        .spawn((
            Panel {
                wide: Some(50.0),
                high: Some(20.0),
                ..Panel::default()
            },
            Aside {
                comes: "pointed-at".to_owned(),
                after: 0.0,
                ..Aside::default()
            },
            ChildOf(rows[0]),
        ))
        .id();

    page.lays_out();

    let outline = page.outline(list);

    for (inward, comes) in [(2.0, false), (15.0, true)] {
        page.points_at(near_the_corner(&outline, inward));
        page.interface.time_passes(Duration::from_secs(1));
        page.lays_out();

        assert_eq!(page.interface.is_laid_in(hint).is_some(), comes, "{inward}");
    }
}

#[test]
fn a_paste_where_a_field_is_cut_away_goes_into_nothing() {
    let mut page = Page::new();

    let list = page.list(a_round_list(ROUND));
    let field = page.rows(list, 1)[0];

    page.world.entity_mut(field).insert(Field::default());
    page.world.get_mut::<Panel>(field).expect("a panel").rank = -1;
    page.world.get_mut::<Words>(field).expect("words").says = String::new();
    page.rows(list, 4);
    page.lays_out();

    let outline = page.outline(list);
    let pastes = |page: &mut Page, inward| {
        let at = near_the_corner(&outline, inward);

        page.interface.types(
            &mut page.world,
            Stroke::PastesAt {
                at,
                says: "pasted".to_owned(),
            },
        );

        page.world.get::<Words>(field).expect("words").says.clone()
    };

    assert!(
        !page
            .interface
            .is_over_a_field(&page.world, near_the_corner(&outline, 2.0))
    );
    assert_eq!(pastes(&mut page, 2.0), "");
    assert_eq!(page.interface.typed_in(), None);
    assert_eq!(pastes(&mut page, 15.0), "pasted");
}

#[test]
fn a_panel_that_keeps_to_itself_is_not_over_what_is_cut_away_of_it() {
    let mut page = Page::new();

    let list = page.list(a_round_list(ROUND));
    let holder = page
        .world
        .spawn((
            Panel {
                wide: Some(200.0),
                high: Some(40.0),
                keeps_to_itself: true,
                ..Panel::default()
            },
            ChildOf(list),
        ))
        .id();

    button(&mut page.world, holder, 0);
    page.lays_out();

    let outline = page.outline(list);

    assert!(page.interface.keeps_from(near_the_corner(&outline, 2.0)));
    assert!(
        !page
            .interface
            .keeps_from([outline.at[0] + 195.0, outline.at[1] + 20.0])
    );
}

#[test]
fn a_small_button_in_a_corner_is_given_a_place_that_is_pressed() {
    for (side, rank) in [(24.0, 0), (15.0, 1)] {
        for gathers in ["start", "end"] {
            let mut page = Page::new();

            let list = page.list(a_round_list(50.0));
            let row = page
                .world
                .spawn((
                    Panel {
                        holds: "across".to_owned(),
                        gathers: gathers.to_owned(),
                        high: Some(side),
                        rank,
                        ..Panel::default()
                    },
                    ChildOf(list),
                ))
                .id();
            let small = page.small_button(row, side);

            page.lays_out();

            let [placed, outline] = [small, list].map(|of| page.outline(of));

            for at in [
                page.interface.place_to_press(small),
                page.interface.place_in_sight(small),
            ] {
                let at = at.expect("a part of it is seen");

                assert!(placed.holds(at), "{side} {gathers} {at:?}");
                assert!(
                    is_within_the_arcs(&outline, 50.0, at),
                    "{side} {gathers} {at:?}"
                );
                assert_eq!(page.points_at(at), Some(small), "{side} {gathers} {at:?}");
            }

            assert_eq!(outline.size, [200.0, 100.0]);
        }
    }
}

#[test]
fn a_button_wholly_in_what_is_cut_away_has_no_place_and_the_keys_still_reach_it() {
    let mut page = Page::new();

    let list = page.list(a_round_list(50.0));
    let small = page.small_button(list, 12.0);

    page.lays_out();

    let out = Err(Unpressable::OutOfItsPanel);

    assert_eq!(page.interface.place_to_press(small), out);
    assert_eq!(page.interface.place_in_sight(small), out);

    page.interface.moves(&mut page.world, Way::Down);

    assert_eq!(page.interface.over(), Some(small));
    assert_eq!(page.interface.chooses(&mut page.world), Some(small));
}

#[test]
fn a_place_is_cut_by_the_corners_of_every_list_it_scrolls_in() {
    for [outer_round, inner_round] in [[50.0, 20.0], [20.0, 40.0]] {
        let mut page = Page::new();

        let outer = page.list(a_round_list(outer_round));
        let inner = page.inner_list(
            outer,
            Panel {
                high: Some(80.0),
                ..a_round_list(inner_round)
            },
        );
        let small = page.small_button(inner, 20.0);

        page.lays_out();

        let at = page
            .interface
            .place_to_press(small)
            .expect("a part of it is seen");

        let outline = page.outline(outer);

        for round in [outer_round, inner_round] {
            assert!(is_within_the_arcs(&outline, round, at), "{round} {at:?}");
        }

        assert_eq!(page.points_at(at), Some(small), "{outer_round} {at:?}");
    }
}

#[test]
fn the_bar_of_an_inner_list_is_not_pressed_where_the_outer_corner_cuts_it_away() {
    let (mut page, [outer, inner], _) = lists_within_one_another([40.0, 20.0], 0);

    let outline = page.outline(outer);

    let along_the_right = |inward: [f32; 2]| {
        [
            outline.at[0] + outline.size[0] - inward[0],
            outline.at[1] + inward[1],
        ]
    };

    assert_eq!(page.outline(inner).size[0], outline.size[0]);
    assert!(
        !page
            .interface
            .presses_a_bar(&mut page.world, along_the_right([3.0, 3.0]))
    );
    assert!(
        page.interface
            .presses_a_bar(&mut page.world, along_the_right([3.0, 25.0]))
    );
}

#[test]
fn the_bar_takes_a_press_where_the_row_under_it_is_cut_away() {
    let (mut page, list, _) = a_list_of_rows(ROUND);

    let outline = page.outline(list);
    let beside_the_bar = |down: f32| [outline.at[0] + outline.size[0] - 15.0, outline.at[1] + down];

    assert!(
        !page
            .interface
            .presses_a_bar(&mut page.world, beside_the_bar(20.0))
    );
    assert!(
        page.interface
            .presses_a_bar(&mut page.world, beside_the_bar(2.0))
    );
}

#[test]
fn only_what_scrolls_in_a_list_is_cut_by_round_corners() {
    let mut page = Page::new();

    let panel = page
        .world
        .spawn(Panel {
            round: ROUND,
            ..a_round_list(ROUND)
        })
        .id();
    let chosen = button(&mut page.world, panel, 0);

    page.world.get_mut::<Panel>(chosen).expect("a panel").round = 20.0;
    page.lays_out();

    let at = near_the_corner(&page.outline(chosen), 0.5);

    assert_eq!(page.outline(panel).at, page.outline(chosen).at);
    assert_eq!(page.points_at(at), Some(chosen));
}

#[test]
fn a_list_with_square_corners_is_pressed_to_its_very_corner() {
    let (mut page, list, rows) = a_list_of_rows(0.0);

    let outline = page.outline(list);

    assert_eq!(
        page.points_at(near_the_corner(&outline, 0.25)),
        Some(rows[0])
    );
    assert_eq!(
        page.interface.place_to_press(rows[0]),
        Ok(page.outline(rows[0]).middle())
    );
}

fn how_much_is_drawn_at(drawn: &Drawn, at: [f32; 2]) -> f32 {
    drawn
        .indices
        .as_chunks::<3>()
        .0
        .iter()
        .filter_map(|triangle| {
            let [one, two, three] = triangle.map(|index| drawn.corners[index as usize]);

            let across = |from: [f32; 2], to: [f32; 2], at: [f32; 2]| {
                (to[0] - from[0]) * (at[1] - from[1]) - (to[1] - from[1]) * (at[0] - from[0])
            };
            let whole = across(one.at, two.at, three.at);

            let shares = [
                across(two.at, three.at, at) / whole,
                across(three.at, one.at, at) / whole,
                across(one.at, two.at, at) / whole,
            ];
            let is_within = whole != 0.0 && shares.iter().all(|share| *share >= -1e-4);

            is_within.then(|| {
                shares
                    .iter()
                    .zip([one, two, three])
                    .map(|(share, corner)| share * corner.colour[3])
                    .sum()
            })
        })
        .fold(0.0, f32::max)
}

#[test]
fn what_is_drawn_more_than_half_is_what_is_pointed_at_around_every_corner() {
    let (mut page, list, _) = a_list_of_rows(ROUND);

    let outline = page.outline(list);

    page.interface.draws(&ink);

    let drawn = page.interface.drawn().clone();
    let mut counted = [0, 0];

    for outward in CORNERS {
        let middle = on_the_diagonal(&outline, ROUND, outward, 0.0);

        for across in 0..60 {
            for down in 0..60 {
                let steps = [across, down];
                let past = [0, 1].map(|axis| (steps[axis] as f32 + 0.5) * ROUND / 60.0);
                let at = [0, 1].map(|axis| middle[axis] + outward[axis] * past[axis]);

                if (past[0].hypot(past[1]) - ROUND).abs() < 0.25 {
                    continue;
                }

                let is_drawn = how_much_is_drawn_at(&drawn, at) > 0.5;

                assert_eq!(page.points_at(at).is_some(), is_drawn, "{at:?}");

                counted[usize::from(is_drawn)] += 1;
            }
        }
    }

    assert!(counted.iter().all(|many| *many > 500), "{counted:?}");
}

#[test]
fn the_wheel_moves_the_innermost_of_lists_that_both_scroll() {
    let (mut page, [outer, inner], _) = lists_within_one_another([0.0, 0.0], 3);

    let outline = page.outline(outer);

    assert!(page.wheel(near_the_corner(&outline, 14.0)));
    assert_eq!([page.scrolled(outer), page.scrolled(inner)], [0.0, 10.0]);

    let past_the_inner = [outline.at[0] + 14.0, outline.at[1] + 95.0];

    assert!(page.wheel(past_the_inner));
    assert_eq!([page.scrolled(outer), page.scrolled(inner)], [10.0, 10.0]);
}
