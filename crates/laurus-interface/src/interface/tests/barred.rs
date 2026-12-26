use std::time::Duration;

use bevy_ecs::{entity::Entity, world::World};

use super::{SIZE, button, ink};
use crate::{
    interface::Interface,
    laid::{Rect, Scrolled},
    parts::{ACROSS, Panel, Scrolls, Tick},
};

const MOST_ROWS: i32 = 10;

struct Listed {
    world: World,
    interface: Interface,
    list: Entity,
    rows: Vec<Entity>,
}

impl Listed {
    fn of(panel: Panel, scrolls: Scrolls) -> Self {
        let mut world = World::new();
        let mut interface = Interface::default();

        let list = world.spawn((panel, scrolls)).id();
        let rows = (0..MOST_ROWS)
            .map(|rank| button(&mut world, list, rank))
            .collect();

        interface.lays_out(&mut world, SIZE, &|_| None);

        Self {
            world,
            interface,
            list,
            rows,
        }
    }

    fn down() -> Self {
        Self::of(
            Panel {
                wide: Some(200.0),
                high: Some(100.0),
                ..Panel::default()
            },
            Scrolls::default(),
        )
    }

    fn with_room_beside_its_rows() -> Self {
        Self::of(Self::a_panel_wider_than_its_rows(), Scrolls::default())
    }

    fn a_panel_wider_than_its_rows() -> Panel {
        Panel {
            wide: Some(260.0),
            high: Some(100.0),
            gathers: "start".to_owned(),
            ..Panel::default()
        }
    }

    fn block(&self) -> usize {
        *self.interface.laid.scrolled.keys().next().expect("a list")
    }

    fn scrolled(&self) -> Scrolled {
        self.interface.laid.scrolled[&self.block()]
    }

    fn thumb(&self) -> Rect {
        let block = self.block();
        let thick = self.interface.laid.thick_of_a_bar(block, false);

        self.interface.laid.thumb_of(block, thick).expect("a thumb")
    }

    fn at(&self) -> f32 {
        self.world.get::<Scrolls>(self.list).expect("a list").at
    }

    fn lays_out(&mut self) {
        self.interface.lays_out(&mut self.world, SIZE, &|_| None);
    }

    fn presses_a_bar(&mut self, at: [f32; 2]) -> bool {
        self.interface.presses_a_bar(&mut self.world, at)
    }

    fn drags(&mut self, to: [f32; 2]) {
        assert_eq!(self.interface.drags(&mut self.world, to), None);

        self.lays_out();
    }

    fn lets_go(&mut self) {
        assert_eq!(self.interface.lets_go(&mut self.world), None);
    }
}

#[test]
fn the_bar_of_a_list_is_dragged_to_both_ends_and_no_further() {
    let mut listed = Listed::down();

    let Scrolled { inside, most, .. } = listed.scrolled();
    let [x, y] = listed.thumb().middle();

    assert!(listed.presses_a_bar([x, y]));
    assert!(listed.interface.is_dragged());
    assert_eq!(listed.at(), 0.0);

    listed.drags([x - 700.0, 5000.0]);

    assert_eq!(listed.at(), most);

    listed.drags([x, -5000.0]);

    assert_eq!(listed.at(), 0.0);

    let room = inside.size[1] - listed.thumb().size[1];

    listed.drags([x, y + room / 2.0]);

    assert!(
        (listed.at() - most / 2.0).abs() < 0.01,
        "half the way along the bar is half the way down the list: {}",
        listed.at()
    );

    listed.lets_go();

    assert!(!listed.interface.is_dragged());

    listed.drags([x, 5000.0]);

    assert!((listed.at() - most / 2.0).abs() < 0.01);
}

#[test]
fn a_press_beside_the_bar_goes_a_page_toward_it() {
    let mut listed = Listed::with_room_beside_its_rows();

    let Scrolled { inside, most, .. } = listed.scrolled();
    let x = inside.at[0] + inside.size[0] - 2.0;
    let [top, bottom] = [inside.at[1] + 2.0, inside.at[1] + inside.size[1] - 2.0];

    assert!(listed.presses_a_bar([x, bottom]));
    assert!(!listed.interface.is_dragged());

    listed.lets_go();
    listed.lays_out();

    assert_eq!(listed.at(), inside.size[1]);

    assert!(listed.presses_a_bar([x, top]));

    listed.lays_out();

    assert_eq!(listed.at(), 0.0);

    for _ in 0..MOST_ROWS {
        listed.presses_a_bar([x, bottom]);
        listed.lays_out();
    }

    assert_eq!(listed.at(), most);
}

#[test]
fn a_button_under_the_bar_of_a_list_keeps_its_press_but_under_the_bar_as_it_is_drawn() {
    let mut listed = Listed::down();

    let Scrolled { inside, .. } = listed.scrolled();
    let thumb = listed.thumb();
    let right = inside.at[0] + inside.size[0];

    let [beside_the_thumb, under_the_thumb] =
        [right - 20.0, right - 2.0].map(|x| [x, thumb.middle()[1]]);
    let below_the_thumb = [right - 2.0, inside.at[1] + inside.size[1] - 2.0];

    assert!(!listed.presses_a_bar(beside_the_thumb));
    assert!(!listed.presses_a_bar(below_the_thumb));
    assert!(listed.presses_a_bar(under_the_thumb));
}

#[test]
fn the_bar_takes_a_press_well_beside_it_where_no_button_lies() {
    let mut listed = Listed::with_room_beside_its_rows();

    let Scrolled { inside, .. } = listed.scrolled();
    let thumb = listed.thumb();
    let middle = thumb.middle()[1];

    assert!(thumb.size[0] < 24.0);
    assert!(!listed.presses_a_bar([inside.at[0] + inside.size[0] - 25.0, middle]));
    assert!(listed.presses_a_bar([inside.at[0] + inside.size[0] - 23.0, middle]));
    assert!(listed.interface.is_dragged());
}

#[test]
fn a_bar_that_is_not_seen_is_not_dragged() {
    let mut listed = Listed::of(
        Listed::a_panel_wider_than_its_rows(),
        Scrolls {
            opacity: 0.0,
            ..Scrolls::default()
        },
    );

    let at = listed.thumb().middle();

    assert!(!listed.presses_a_bar(at));
}

#[test]
fn the_bar_of_a_list_that_goes_across_is_dragged_across() {
    let mut listed = Listed::of(
        Panel {
            wide: Some(300.0),
            high: Some(80.0),
            holds: ACROSS.to_owned(),
            ..Panel::default()
        },
        Scrolls::default(),
    );

    let Scrolled { along, most, .. } = listed.scrolled();
    let [x, y] = listed.thumb().middle();

    assert_eq!(along, 0);
    assert!(listed.presses_a_bar([x, y]));

    listed.drags([5000.0, y - 300.0]);

    assert_eq!(listed.at(), most);
}

#[test]
fn a_second_press_soon_after_the_first_is_a_double_press_and_a_third_is_not() {
    let mut listed = Listed::down();

    let row = listed.rows[0];
    let at = listed.interface.is_laid_in(row).expect("a row").middle();

    let presses = |listed: &mut Listed| {
        assert_eq!(
            listed.interface.presses(&mut listed.world, at, false),
            Some(row)
        );

        listed.lets_go();

        listed.interface.is_pressed_twice(row)
    };

    assert!(!presses(&mut listed));
    assert!(presses(&mut listed));
    assert!(!presses(&mut listed));

    listed.interface.time_passes(Duration::from_secs(1));

    assert!(!presses(&mut listed));
}

#[test]
fn the_second_button_finds_a_button_and_does_nothing_to_it() {
    let mut listed = Listed::down();

    let row = listed.rows[1];

    listed.world.entity_mut(row).insert(Tick::default());
    listed.lays_out();

    let at = listed.interface.is_laid_in(row).expect("a row").middle();
    let found = listed.interface.presses_by_the_second_button(at);
    let beside = listed.interface.presses_by_the_second_button([1.0, 1.0]);

    assert_eq!(found, Some(row));
    assert_eq!(beside, None);
    assert!(!listed.world.get::<Tick>(row).expect("a tick").is_ticked);
    assert_eq!(listed.interface.over(), None);
}

#[test]
fn what_scrolls_in_a_panel_with_round_corners_is_cut_by_them() {
    let round = 30.0;
    let mut listed = Listed::of(
        Panel {
            wide: Some(200.0),
            high: Some(100.0),
            round,
            ..Panel::default()
        },
        Scrolls::default(),
    );

    for row in listed.rows.clone() {
        listed.world.get_mut::<Panel>(row).expect("a panel").opacity = 1.0;
    }

    listed.lays_out();
    listed.interface.draws(&ink);

    let outline = listed.interface.is_laid_in(listed.list).expect("the list");
    let outside = |at: [f32; 2]| {
        let [x, y] = [0, 1].map(|axis| {
            let low = outline.at[axis].round() + round;
            let high = (outline.at[axis] + outline.size[axis]).round() - round;

            (low - at[axis]).max(at[axis] - high).max(0.0)
        });

        x.hypot(y) - round
    };
    let drawn = listed.interface.drawn();

    let farthest = drawn
        .corners
        .iter()
        .map(|corner| outside(corner.at))
        .fold(f32::MIN, f32::max);

    assert!(!drawn.corners.is_empty());
    assert!(farthest <= 0.501, "{farthest}");
}
