use std::fs;

use egui::{Pos2, Rect, Vec2, pos2, vec2};
use glam::{DVec3, Vec3};
use laurus_platform::{Key, Size};
use laurus_runtime::Pointed;

use super::{Driven, SIZE, id};
use crate::look;

const A_MENU: &str = "laurus = \"scene\"
version = 1

[entities.lamp]
place.at = [0.0, 1.0, 0.0]
lamp.lumens = 500.0

[entities.hud]
panel = { fills = true, holds = \"over\" }

[entities.menu]
parent = \"hud\"
panel = { wide = 600.0, high = 400.0, opacity = 0.9, within = 100.0, stands = \"middle\" }

[entities.go-on]
parent = \"menu\"
panel = { high = 200.0, opacity = 1.0 }
words = { says = \"Go on\", stands = \"middle\" }
button = {}

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const A_LABEL: &str = "laurus = \"scene\"
version = 1

[entities.tag]
place.at = [0.0, 1.0, 0.0]
label = {}
panel = { wide = 200.0, high = 100.0, opacity = 1.0 }

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";

const A_CHILD_WITHOUT_A_PLACE: &str = "laurus = \"scene\"
version = 1

[entities.stands]
place.at = [0.0, 0.0, 0.0]
lamp.lumens = 500.0

[entities.hangs]
parent = \"stands\"
lamp.lumens = 500.0

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";

impl Driven {
    pub(super) fn with_a_scene(named: &str, text: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::write(folder.join("scene.toml"), text).expect("a scene");
        })?;

        driven.frame(&[]);
        Some(driven)
    }

    fn middle(&self) -> Pos2 {
        self.editor.panels.viewport.shown_in.center()
    }

    pub(super) fn foremost(&self) -> Option<&str> {
        self.editor.bench.foremost.as_ref().map(|id| id.as_str())
    }

    fn rect_of(&self, word: &str, scale: f32) -> Rect {
        let there = self.stage.panel_of(&id(word)).expect("it is laid out");
        let corner = (self.editor.panels.viewport.shown_in.min.to_vec2() * scale).round();

        Rect::from_min_size(
            (Vec2::from(there.at) + corner).to_pos2(),
            Vec2::from(there.size),
        )
    }

    pub(super) fn is_outlined(&self, rect: Rect) -> bool {
        let overlay = self.editor.face.overlay().expect("it is drawn");
        let accent = look::ACCENT.to_normalized_gamma_f32();

        [
            rect.left_top(),
            rect.right_top(),
            rect.left_bottom(),
            rect.right_bottom(),
        ]
        .into_iter()
        .all(|at| {
            overlay.corners.iter().any(|corner| {
                let [x, y] = corner.at;

                pos2(x, y).distance(at) < 6.0
                    && corner
                        .colour
                        .iter()
                        .zip(accent)
                        .all(|(part, meant)| (part - meant).abs() < 0.02)
            })
        })
    }
}

#[test]
fn a_click_on_a_panel_chooses_the_innermost_and_each_more_the_one_around_it() {
    let Some(mut driven) = Driven::with_a_scene("panels-click", A_MENU) else {
        return;
    };

    let at = driven.middle();

    driven.click(at);

    assert_eq!(driven.foremost(), Some("go-on"));

    driven.click(at);

    assert_eq!(driven.foremost(), Some("menu"));

    driven.click(at + vec2(1.0, 1.0));

    assert_eq!(driven.foremost(), Some("hud"));

    driven.click(at);

    assert_eq!(driven.foremost(), Some("lamp"));

    driven.click(at);

    assert_eq!(driven.foremost(), Some("go-on"));
}

#[test]
fn a_click_somewhere_else_or_after_something_else_was_chosen_begins_with_the_innermost_again() {
    let Some(mut driven) = Driven::with_a_scene("panels-anew", A_MENU) else {
        return;
    };

    let at = driven.middle();

    driven.click(at);
    driven.click(at + vec2(30.0, 0.0));

    assert_eq!(driven.foremost(), Some("go-on"));

    driven.editor.choose("lamp").expect("a lamp");
    driven.click(at + vec2(30.0, 0.0));

    assert_eq!(driven.foremost(), Some("go-on"));
}

#[test]
fn where_only_a_panel_nobody_sees_lies_the_world_is_asked() {
    let Some(mut driven) = Driven::with_a_scene("panels-unseen", A_MENU) else {
        return;
    };

    let shown_in = driven.editor.panels.viewport.shown_in;

    driven.click(shown_in.min + vec2(30.0, 90.0));

    assert_eq!(driven.foremost(), None);
    assert_eq!(driven.frame(&[]).asks_what_is_at, Some([30, 90]));
}

#[test]
fn a_chosen_panel_is_outlined_by_its_rectangle_at_every_scale() {
    for scale in [1.0, 1.5] {
        let Some(mut driven) = Driven::with_a_scene("panels-outline", A_MENU) else {
            return;
        };
        let size = Size {
            width: (SIZE.width as f32 * scale) as u32,
            height: (SIZE.height as f32 * scale) as u32,
        };

        driven.frame_at(&[], size, scale);
        driven.frame_at(&[], size, scale);

        let rect = driven.rect_of("menu", scale);

        assert!(!driven.is_outlined(rect));

        driven.editor.choose("menu").expect("a menu");
        driven.frame_at(&[], size, scale);

        assert!(driven.is_outlined(rect), "{scale} {rect}");
    }
}

#[test]
fn an_interface_that_is_hidden_takes_no_click_and_has_no_outline() {
    let Some(mut driven) = Driven::with_a_scene("panels-hidden", A_MENU) else {
        return;
    };

    let rect = driven.rect_of("menu", 1.0);

    driven.editor.bench.hides_the_interface = true;
    driven.frame(&[]);
    driven.click(driven.middle());

    assert_eq!(driven.foremost(), Some("lamp"));

    driven.editor.choose("menu").expect("a menu");
    driven.frame(&[]);

    assert!(!driven.is_outlined(rect));
}

#[test]
fn a_label_is_chosen_unless_the_world_hides_it() {
    let Some(mut driven) = Driven::with_a_scene("panels-label", A_LABEL) else {
        return;
    };

    let at = driven.middle();
    let wall = |metres_ahead| {
        Some(Some(Pointed {
            id: id("view"),
            metres_ahead,
            facing: Vec3::Z,
            slot: None,
        }))
    };

    driven.click(at);

    assert_eq!(driven.foremost(), None);
    assert!(driven.frame(&[]).asks_what_is_at.is_some());

    driven.found = wall(2.0);
    driven.frame(&[]);

    assert_eq!(driven.foremost(), Some("view"));

    driven.click(at);
    driven.found = wall(9.0);
    driven.frame(&[]);

    assert_eq!(driven.foremost(), Some("tag"));

    driven.press(Key::Escape);
    driven.editor.bench.choose_nothing();
    driven.click(at);
    driven.found = Some(None);
    driven.frame(&[]);

    assert_eq!(driven.foremost(), Some("tag"));

    let standing = driven.stage.standing_of(&id("tag")).expect("it stands");

    assert_eq!(standing.at, DVec3::new(0.0, 1.0, 0.0));
}

#[test]
fn what_stands_on_the_screen_alone_is_not_moved_through_the_world() {
    let Some(mut driven) = Driven::with_a_scene("panels-handles", A_MENU) else {
        return;
    };

    driven.editor.choose("menu").expect("a menu");
    driven.frame(&[]);

    let origin = driven.shown(DVec3::ZERO);

    driven.drag(origin + vec2(60.0, 0.0), origin + vec2(160.0, 0.0));

    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_child_without_a_place_has_no_handles_while_one_with_a_place_has() {
    let Some(mut driven) = Driven::with_a_scene("panels-no-place", A_CHILD_WITHOUT_A_PLACE) else {
        return;
    };

    let origin = driven.shown(DVec3::ZERO);

    driven.editor.choose("hangs").expect("a child");
    driven.frame(&[]);
    driven.drag(origin + vec2(60.0, 0.0), origin + vec2(160.0, 0.0));

    assert_eq!(driven.foremost(), Some("hangs"));
    assert_eq!(driven.document().can_undo(), None);

    driven.editor.choose("stands").expect("a lamp");
    driven.frame(&[]);
    driven.drag(origin + vec2(60.0, 0.0), origin + vec2(160.0, 0.0));

    assert!(driven.document().can_undo().is_some());
}
