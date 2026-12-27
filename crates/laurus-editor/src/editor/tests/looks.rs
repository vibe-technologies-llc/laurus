use std::fs;

use egui::Rect;
use laurus_platform::Size;

use super::{Driven, SIZE};
use crate::look;

const THINGS: &str = "laurus = \"scene\"
version = 1

[entities.lamp]
place.at = [0.0, 1.0, 0.0]
lamp.lumens = 500.0

[entities.other]
place.at = [2.0, 1.0, 0.0]
lamp = {}

[entities.sign]
panel = { wide = 400.0, high = 60.0 }

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const NEAR: f32 = 0.01;
const NARROWER: Size = Size {
    width: 1280,
    height: 720,
};
pub(super) const WINDOWS: [(Size, f32); 7] = [
    (NARROWER, 1.0),
    (NARROWER, 1.25),
    (NARROWER, 1.5),
    (NARROWER, 2.0),
    (SIZE, 1.25),
    (
        Size {
            width: 1920,
            height: 1080,
        },
        1.5,
    ),
    (
        Size {
            width: 2560,
            height: 1440,
        },
        2.0,
    ),
];

impl Driven {
    fn with_things(named: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::write(folder.join("scene.toml"), THINGS).expect("a scene");
        })?;

        driven.frame(&[]);
        Some(driven)
    }

    fn chooses(&mut self, named: &str) {
        self.editor.choose(named).expect("an entity");
        self.frame(&[]);
    }

    pub fn place_of(&self, text: &str) -> Rect {
        let said = &self.editor.face.said;
        let found = said.iter().rfind(|(said, _)| said == text);

        found.map_or_else(
            || panic!("{text} is not among {:?}", self.said()),
            |(_, within)| *within,
        )
    }

    fn place_after(&self, text: &str) -> Rect {
        let said = &self.editor.face.said;
        let at = said.iter().rposition(|(said, _)| said == text);

        at.and_then(|at| said.get(at + 1)).map_or_else(
            || panic!("nothing comes after {text} among {:?}", self.said()),
            |(_, within)| *within,
        )
    }

    pub fn columns_of(&self, label: &str) -> [f32; 2] {
        [self.place_of(label).left(), self.place_after(label).left()]
    }

    fn middles_of(&self, texts: &[&str]) -> Vec<f32> {
        texts
            .iter()
            .map(|text| self.place_of(text).center().y)
            .collect()
    }
}

fn apart(middles: &[f32], pitch: f32) -> bool {
    middles
        .windows(2)
        .all(|pair| (pair[1] - pair[0] - pitch).abs() < NEAR)
}

fn alike(one: [f32; 2], other: [f32; 2]) -> bool {
    (one[0] - other[0]).abs() < NEAR && (one[1] - other[1]).abs() < NEAR
}

#[test]
fn entities_stand_a_row_apart_and_properties_a_control_and_its_gap_apart() {
    let Some(mut driven) = Driven::with_things("rhythm") else {
        return;
    };

    let entities = driven.middles_of(&["lamp", "other", "sign", "view"]);

    driven.chooses("lamp");

    let properties = driven.middles_of(&[
        "Brightness",
        "Temperature",
        "Tint",
        "Colour of",
        "Source size",
    ]);
    let pitch = look::CONTROL + look::SMALL;

    assert!(apart(&entities, look::ROW), "{entities:?}");
    assert!(apart(&properties, pitch), "{properties:?}");
    assert!(!apart(&entities, pitch) && !apart(&properties, look::ROW));
}

#[test]
fn labels_and_values_begin_where_they_began_whichever_entity_is_chosen() {
    let Some(mut driven) = Driven::with_things("columns") else {
        return;
    };

    driven.chooses("lamp");

    let of_a_number = driven.columns_of("Brightness");
    let of_a_place = driven.columns_of("Position");

    driven.chooses("sign");

    let of_a_choice = driven.columns_of("Anchor");
    let of_what_is_left_unsaid = driven.columns_of("Share");

    driven.chooses("view");

    let of_another = driven.columns_of("Order");

    driven.frame_at(&[], NARROWER, 1.0);
    driven.frame_at(&[], NARROWER, 1.0);

    let in_a_narrower_window = driven.columns_of("Order");

    assert!(of_a_number[0] < of_a_number[1]);
    assert!(
        alike(of_a_number, of_a_place),
        "{of_a_place:?} {of_a_number:?}"
    );
    assert!(alike(of_a_number, of_a_choice), "{of_a_choice:?}");
    assert!(
        alike(of_a_number, of_what_is_left_unsaid),
        "{of_what_is_left_unsaid:?}"
    );
    assert!(alike(of_a_number, of_another), "{of_another:?}");
    assert!(!alike(of_a_number, in_a_narrower_window));
}

#[test]
fn nothing_said_is_cut_short_sideways_in_any_window_at_any_scale() {
    let Some(mut driven) = Driven::with_things("cut-short") else {
        return;
    };

    for chosen in ["lamp", "sign", "view"] {
        driven.chooses(chosen);

        for (size, scale) in WINDOWS {
            driven.frame_at(&[], size, scale);
            driven.frame_at(&[], size, scale);

            let cut_short = &driven.editor.face.cut_short;

            assert!(
                cut_short.is_empty(),
                "{cut_short:?} of {chosen} at {size:?} times {scale}"
            );
        }
    }
}

#[test]
fn a_window_too_narrow_for_what_is_said_cuts_it_short() {
    let Some(mut driven) = Driven::with_things("too-narrow") else {
        return;
    };

    let far_too_narrow = Size {
        width: 200,
        height: 720,
    };

    driven.frame_at(&[], far_too_narrow, 1.0);
    driven.frame_at(&[], far_too_narrow, 1.0);

    assert!(!driven.editor.face.cut_short.is_empty());
}

#[test]
fn a_menu_longer_than_the_window_is_scrolled_inside_it() {
    let Some(mut driven) = Driven::with_things("long-menu") else {
        return;
    };

    driven.chooses("lamp");
    driven.click_on("Add part");
    driven.frame(&[]);

    let lower_edge = SIZE.height as f32;
    let lowest = driven
        .editor
        .face
        .said
        .iter()
        .map(|(_, within)| within.bottom())
        .fold(0.0, f32::max);

    assert!(driven.finds("Body").is_some(), "{:?}", driven.said());
    assert!(driven.finds("Words").is_none());
    assert!(lowest < lower_edge, "{lowest}");
}
