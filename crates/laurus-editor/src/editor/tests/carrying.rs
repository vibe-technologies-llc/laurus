use egui::vec2;
use egui_tiles::{Container, TileId};
use laurus_platform::{Key, Modifiers};

use super::{CONTROL, Driven, aloud::SHIFT};
use crate::{
    dock::{
        Pane,
        workspaces::{Docks, Workspace},
    },
    look,
};

const CONTROL_AND_SHIFT: Modifiers = Modifiers {
    shift: true,
    control: true,
    alt: false,
    logo: false,
};
const MOST_PANES_GONE_THROUGH: usize = 20;
const PRESSES_PAST_ANY_WINDOW: usize = 200;

impl Driven {
    fn goes_to_the_pane(&mut self, pane: Pane) {
        for _ in 0..MOST_PANES_GONE_THROUGH {
            self.press(Key::F6);

            if self.stands_on().starts_with(pane.title()) {
                return;
            }
        }

        panic!("{pane:?} is never gone to");
    }

    fn size_of(&mut self, pane: Pane) -> egui::Vec2 {
        let dock = self.editor.docks.dock(vec2(1.0, 1.0));
        let tile = dock.tiles.find_pane(&pane).expect("a pane");

        dock.tiles.rect(tile).expect("it is shown").size()
    }

    fn group_of(&mut self, pane: Pane) -> (TileId, Vec<Pane>) {
        let dock = self.editor.docks.dock(vec2(1.0, 1.0));
        let tile = dock.tiles.find_pane(&pane).expect("a pane");

        let around = dock.tiles.parent_of(tile).expect("a group");

        let Some(Container::Tabs(tabs)) = dock.tiles.get_container(around) else {
            panic!("{pane:?} is in no group");
        };
        let panes = tabs
            .children
            .iter()
            .filter_map(|child| dock.tiles.get_pane(child).copied())
            .collect();

        (around, panes)
    }
}

#[test]
fn the_edge_of_a_pane_goes_where_an_arrow_with_shift_points_and_neither_side_is_lost() {
    let Some(mut driven) = Driven::new("edges-by-keys") else {
        return;
    };

    driven.goes_to_the_pane(Pane::Entities);

    let [entities, view] = [Pane::Entities, Pane::View].map(|pane| driven.size_of(pane));
    let said = driven.stands_on();

    assert!(said.starts_with("Entities, alone, "), "{said}");

    driven.press_with(SHIFT, Key::ArrowRight);
    driven.press_with(SHIFT, Key::ArrowRight);
    driven.frame(&[]);

    let wider = driven.size_of(Pane::Entities);

    assert!((wider.x - entities.x - 2.0 * look::ROW).abs() < 2.0);
    assert!(driven.size_of(Pane::View).x < view.x);
    assert_eq!(
        driven.stands_on(),
        format!("Entities, alone, {:.0} wide, {:.0} high", wider.x, wider.y)
    );

    for _ in 0..PRESSES_PAST_ANY_WINDOW {
        driven.press_with(SHIFT, Key::ArrowLeft);
    }

    let least = driven.size_of(Pane::Entities).x;

    assert!(least > 0.0 && least < entities.x, "{least}");

    driven.goes_to_the_pane(Pane::Parts);

    let parts = driven.size_of(Pane::Parts);

    driven.press_with(SHIFT, Key::ArrowLeft);
    driven.frame(&[]);

    assert!(driven.size_of(Pane::Parts).x > parts.x);
}

#[test]
fn a_tab_is_carried_among_others_parted_from_them_and_put_in_its_place_by_keys() {
    let Some(mut driven) = Driven::new("tabs-by-keys") else {
        return;
    };

    driven.goes_to_the_pane(Pane::Files);

    let said = driven.stands_on();

    assert!(
        said.starts_with("Files, tab 1 of 5, before Packs, "),
        "{said}"
    );

    driven.press_with(CONTROL, Key::PageDown);
    driven.frame(&[]);

    assert_eq!(
        driven.group_of(Pane::Files).1[..2],
        [Pane::Packs, Pane::Files]
    );
    assert!(
        driven
            .stands_on()
            .starts_with("Files, tab 2 of 5, between Packs and Free assets, ")
    );

    driven.press_with(CONTROL, Key::PageUp);
    driven.press_with(CONTROL, Key::PageUp);

    assert_eq!(
        driven.group_of(Pane::Files).1[..2],
        [Pane::Files, Pane::Packs]
    );

    driven.press_with(CONTROL, Key::ArrowRight);
    driven.frame(&[]);

    assert_eq!(driven.group_of(Pane::Files).1, [Pane::Parts, Pane::Files]);
    assert!(
        driven
            .stands_on()
            .starts_with("Files, tab 2 of 2, after Inspector, ")
    );

    driven.press_with(CONTROL_AND_SHIFT, Key::ArrowDown);
    driven.frame(&[]);

    assert_eq!(driven.group_of(Pane::Files).1, [Pane::Files]);
    assert_eq!(driven.group_of(Pane::Parts).1, [Pane::Parts]);
    assert_eq!(driven.size_of(Pane::Files).x, driven.size_of(Pane::Parts).x);
    assert!(driven.stands_on().starts_with("Files, alone, "));

    let kept = driven.editor.docks.written();
    let mut again = Docks::read(Some(&kept), Some(Workspace::Build.word()));

    assert_eq!(again.written(), kept);
    assert!(
        again
            .dock(vec2(1.0, 1.0))
            .tiles
            .find_pane(&Pane::Files)
            .is_some()
    );
}

#[test]
fn nothing_is_carried_where_there_is_nothing_that_way() {
    let Some(mut driven) = Driven::new("nowhere-to-carry") else {
        return;
    };

    driven.goes_to_the_pane(Pane::Entities);

    let kept = driven.editor.docks.written();

    for held in [CONTROL, CONTROL_AND_SHIFT] {
        driven.press_with(held, Key::ArrowLeft);
        driven.press_with(held, Key::ArrowUp);
    }

    driven.press_with(CONTROL, Key::PageDown);

    assert_eq!(driven.editor.docks.written(), kept);
}
