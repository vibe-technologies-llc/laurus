use std::fs;

use egui::Pos2;
use glam::DVec3;
use laurus_platform::{Button, Event, Key, Modifiers, Press};
use laurus_scene::{FlatShape, corners_of};

use super::{CONTROL, Driven, button, id, moved};
use crate::handles::Tool;

const HILL: &str = "0 0, 2 0, 2 2, 0 2";
const STANDS_AT: [f64; 2] = [1.0, -1.0];
const NEAR_ENOUGH: f32 = 0.02;
const SHIFT: Modifiers = Modifiers {
    control: false,
    shift: true,
    alt: false,
    logo: false,
};

const FLAT_SHAPES: &str = "laurus = \"scene\"
version = 1

[flat]
high = 8.0

[entities.hill]
place.at = [1.0, -1.0, 0.0]
shape = { form = \"polygon\", points = \"0 0, 2 0, 2 2, 0 2\" }

[entities.lamp]
place.at = [-3.0, 0.0, 0.5]
lamp = {}

[entities.view]
place.at = [0.0, 0.0, 0.0]
view = {}
";

impl Driven {
    fn over_a_hill(named: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::write(folder.join("scene.toml"), FLAT_SHAPES).expect("a scene");
        })?;

        driven.editor.choose("hill").expect("a shape");
        driven.editor.bench.tool = Tool::Shape;
        driven.frame(&[]);
        Some(driven)
    }

    fn over_the_hill(&self, [across, up]: [f64; 2]) -> Pos2 {
        self.shown(DVec3::new(STANDS_AT[0] + across, STANDS_AT[1] + up, 0.0))
    }

    fn pulls(&mut self, from: [f64; 2], to: [f64; 2], held: Modifiers) {
        self.frame(&[
            moved(self.over_the_hill(from)),
            Event::Modified(Modifiers::default()),
        ]);
        self.frame(&[Event::Modified(held)]);
        self.frame(&[button(Button::Left, Press::Pressed)]);

        if from != to {
            self.frame(&[moved(self.over_the_hill(to))]);
        }

        self.frame(&[button(Button::Left, Press::Released)]);
        self.frame(&[Event::Modified(Modifiers::default())]);
    }

    fn points(&self) -> String {
        self.document().scene().entities[&id("hill")]
            .part::<FlatShape>()
            .expect("a shape")
            .points
    }

    fn are_its_corners(&self, wanted: &[[f32; 2]]) {
        let corners = corners_of(&self.points()).expect("corners");

        assert_eq!(corners.len(), wanted.len(), "{corners:?}");

        for (corner, wanted) in corners.iter().zip(wanted) {
            assert!(
                corner.distance((*wanted).into()) < NEAR_ENOUGH,
                "{corners:?}"
            );
        }
    }
}

#[test]
fn a_corner_of_a_shape_is_dragged_added_and_taken_out_each_as_one_deed() {
    let Some(mut driven) = Driven::over_a_hill("corners-dragged") else {
        return;
    };

    driven.pulls([2.0, 2.0], [2.0, 2.0], Modifiers::default());

    assert_eq!(driven.points(), HILL);
    assert_eq!(driven.document().can_undo(), None);

    driven.pulls([2.0, 2.0], [2.5, 2.3], Modifiers::default());

    driven.are_its_corners(&[[0.0, 0.0], [2.0, 0.0], [2.5, 2.3], [0.0, 2.0]]);

    assert_eq!(driven.document().can_undo(), Some("move a corner"));

    driven.pulls([1.0, 0.0], [1.1, -0.6], CONTROL);

    driven.are_its_corners(&[[0.0, 0.0], [1.0, -0.5], [2.0, 0.0], [2.5, 2.3], [0.0, 2.0]]);

    assert_eq!(driven.document().can_undo(), Some("add a corner"));

    driven.pulls([2.5, 2.3], [2.5, 2.3], SHIFT);

    driven.are_its_corners(&[[0.0, 0.0], [1.0, -0.5], [2.0, 0.0], [0.0, 2.0]]);

    assert_eq!(driven.document().can_undo(), Some("take out a corner"));

    for _ in 0..3 {
        driven.press_with_control(Key::KeyZ);
    }

    assert_eq!(driven.points(), HILL);
}

#[test]
fn escape_gives_a_corner_back_and_a_click_beside_the_shape_still_chooses() {
    let Some(mut driven) = Driven::over_a_hill("corners-given-back") else {
        return;
    };

    driven.frame(&[moved(driven.over_the_hill([0.0, 2.0]))]);
    driven.frame(&[button(Button::Left, Press::Pressed)]);
    driven.frame(&[moved(driven.over_the_hill([0.5, 1.5]))]);

    driven.are_its_corners(&[[0.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.5, 1.5]]);

    driven.press(Key::Escape);
    driven.frame(&[button(Button::Left, Press::Released)]);

    assert_eq!(driven.points(), HILL);
    assert_eq!(driven.document().can_redo(), None);

    driven.pulls([-1.0, -0.8], [-1.0, -0.8], SHIFT);

    driven.are_its_corners(&[[0.0, 0.0], [-1.0, -0.8], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]);

    driven.click(driven.shown(DVec3::new(-3.0, 0.0, 0.5)));

    assert_eq!(driven.editor.bench.foremost, Some(id("lamp")));
}

#[test]
fn a_held_shape_has_none_of_its_corners_pulled() {
    let Some(mut driven) = Driven::over_a_hill("corners-held") else {
        return;
    };
    let before = driven.points();

    driven
        .editor
        .bench
        .kept_back
        .turns_held(&[id("hill")].into());
    driven.pulls([2.0, 2.0], [3.0, 2.5], Modifiers::default());

    assert_eq!(driven.points(), before);
    assert_eq!(driven.document().can_undo(), None);
}
