use std::fs;

use egui::{Pos2, vec2};
use laurus_color::{ImageDescription, Primaries};
use laurus_platform::{Button, Key, Press};

use super::{Driven, button, id, moved};
use crate::{
    error::Error,
    look,
    panels::picker::{ACROSS, SHADES, SWATCH},
};

const WIDE: [f64; 3] = [0.012345, 0.876543, 0.1];
const SIGN: &str = "laurus = \"scene\"
version = 1

[entities.sign]
panel = { wide = 400.0, high = 60.0, opacity = 1.0, colour = [0.012345, 0.876543, 0.1] }

[entities.go]
button = {}

[entities.lit]
tick = {}

[entities.loud]
slider = {}

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";

impl Driven {
    fn with_a_sign(named: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::write(folder.join("scene.toml"), SIGN).expect("a scene");
        })?;

        driven.editor.choose("sign").expect("a sign");
        driven.frame(&[]);
        Some(driven)
    }

    fn colour(&self) -> [f64; 3] {
        let written = &self.document().scene().entities[&id("sign")].parts["panel"]["colour"];
        let parts = written.as_array().expect("three numbers").iter();

        parts
            .map(|part| part.as_float().expect("a number"))
            .collect::<Vec<_>>()
            .try_into()
            .expect("three numbers")
    }

    fn swatch_beside(&self, channels: &str) -> Pos2 {
        let (_, said) = self
            .editor
            .face
            .said
            .iter()
            .find(|(said, _)| said == channels)
            .expect("its channels");

        said.left_center() - vec2(look::GAP + SWATCH.x / 2.0, 0.0)
    }

    fn opens_the_picker(&mut self) -> Pos2 {
        let swatch = self.swatch_beside("0.01  0.88  0.10");

        self.click(swatch);

        for _ in 0..3 {
            self.frame(&[]);
        }

        assert!(self.is_picking());

        let (_, square) = self
            .editor
            .face
            .said
            .iter()
            .find(|(said, _)| said == SHADES)
            .expect("the square of its shades");

        square.left_top()
    }

    fn is_picking(&self) -> bool {
        self.said().iter().any(|said| said.contains("BT.709"))
    }
}

fn across_the_square(corner: Pos2, saturation: f32, value: f32) -> Pos2 {
    corner + vec2(saturation, (1.0 - value) * 0.75) * ACROSS
}

#[test]
fn a_colour_past_bt709_is_opened_read_and_closed_without_a_digit_of_it_changing() {
    let Some(mut driven) = Driven::with_a_sign("opened") else {
        return;
    };

    driven.display = ImageDescription {
        primaries: Primaries::DISPLAY_P3,
        ..ImageDescription::UNDESCRIBED
    };
    driven.frame(&[]);
    driven.opens_the_picker();

    assert!(
        driven
            .finds("Paler than it is: past this display")
            .is_some()
    );

    driven.click_on("0.0123");
    driven.press(Key::Tab);
    driven.press(Key::Tab);
    driven.press(Key::Enter);

    assert!(driven.is_picking());

    driven.press(Key::Escape);
    driven.frame(&[]);

    assert!(!driven.is_picking());
    assert_eq!(driven.colour(), WIDE);
    assert_eq!(driven.document().can_undo(), None);
    assert!(!driven.document().is_unsaved());
}

#[test]
fn a_drag_in_the_picker_is_one_deed_and_reaches_what_no_colour_of_bt709_is() {
    let Some(mut driven) = Driven::with_a_sign("picked") else {
        return;
    };

    let corner = driven.opens_the_picker();

    let [from, to] =
        [[0.2, 0.5], [0.98, 0.9]].map(|[across, up]| across_the_square(corner, across, up));

    driven.drag(from, to);

    let picked = driven.colour();

    assert!(picked[0] < 0.01 && picked[1] > 0.7, "{picked:?}");
    assert!(picked.iter().all(|part| (0.0..=1.0).contains(part)));
    assert!(driven.is_picking());

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.colour(), WIDE);
    assert_eq!(driven.document().can_undo(), None);

    driven.press_with_control(Key::KeyY);

    assert_eq!(driven.colour(), picked);
}

#[test]
fn a_hue_is_kept_while_a_colour_is_dragged_through_grey_and_black() {
    let Some(mut driven) = Driven::with_a_sign("through-black") else {
        return;
    };

    let corner = driven.opens_the_picker();
    let at = |across, up| across_the_square(corner, across, up);

    driven.drag(at(0.9, 0.9), at(-0.1, -0.1));

    assert_eq!(driven.colour(), [0.0; 3]);

    driven.drag(at(0.1, 0.1), at(0.9, 0.9));

    let [red, green, blue] = driven.colour();

    assert!(green > 0.7 && red < 0.05 && blue < 0.2, "{green}");
}

#[test]
fn escape_takes_a_drag_in_the_picker_back_first_and_closes_it_after() {
    let Some(mut driven) = Driven::with_a_sign("taken-back") else {
        return;
    };

    let corner = driven.opens_the_picker();

    driven.frame(&[moved(across_the_square(corner, 0.2, 0.5))]);
    driven.frame(&[button(Button::Left, Press::Pressed)]);
    driven.frame(&[moved(across_the_square(corner, 0.6, 0.6))]);

    assert_ne!(driven.colour(), WIDE);

    driven.press(Key::Escape);
    driven.frame(&[moved(across_the_square(corner, 0.8, 0.8))]);
    driven.frame(&[button(Button::Left, Press::Released)]);

    assert!(driven.is_picking());
    assert_eq!(driven.colour(), WIDE);
    assert_eq!(driven.document().can_undo(), None);
    assert_eq!(driven.document().can_redo(), None);

    driven.press(Key::Escape);
    driven.frame(&[]);

    assert!(!driven.is_picking());
}

#[test]
fn a_number_typed_in_the_picker_is_taken_at_tab_and_enter_and_given_up_at_escape() {
    let Some(mut driven) = Driven::with_a_sign("typed") else {
        return;
    };

    driven.opens_the_picker();
    driven.writes_over("0.0123", "0.5");

    assert_eq!(driven.colour(), WIDE);

    driven.press(Key::Tab);

    assert_eq!(driven.colour(), [0.5, WIDE[1], WIDE[2]]);

    driven.press_with_control(Key::KeyA);
    driven.types("7");
    driven.press(Key::Enter);

    assert_eq!(driven.colour(), [0.5, 1.0, WIDE[2]]);

    driven.writes_over("0.1", "0.9");
    driven.press(Key::Escape);

    assert!(driven.is_picking());
    assert_eq!(driven.colour(), [0.5, 1.0, WIDE[2]]);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.colour(), [0.5, WIDE[1], WIDE[2]]);
}

#[test]
fn buttons_ticks_and_sliders_say_how_much_they_shine_and_only_a_colour_is_picked() {
    let Some(mut driven) = Driven::with_a_sign("says-it-shines") else {
        return;
    };

    for named in ["loud", "lit", "go"] {
        driven.editor.choose(named).expect("an entity");
        driven.frame(&[]);

        assert!(driven.finds("Brightness").is_some(), "{named}");
    }

    assert!(matches!(
        driven.editor.picks("button.shines"),
        Err(Error::NoSuchColour { word }) if word == "button.shines"
    ));
    assert!(driven.editor.picks("words.colour").is_err());

    driven.editor.picks("button.over").expect("a colour");

    for _ in 0..3 {
        driven.frame(&[]);
    }

    assert!(driven.is_picking());
}

#[test]
fn a_colour_field_is_one_control_that_opens_its_picker_from_anywhere_along_it() {
    let Some(mut driven) = Driven::with_a_sign("one-field") else {
        return;
    };

    let channels = driven
        .finds("0.01  0.88  0.10")
        .expect("the channels in the field");
    let swatch = driven.swatch_beside("0.01  0.88  0.10");

    assert!(!driven.is_picking());

    driven.click(channels + vec2(SWATCH.x, 0.0));

    for _ in 0..3 {
        driven.frame(&[]);
    }

    assert!(driven.is_picking());
    assert!((swatch.y - channels.y).abs() < 1.0);
    assert_eq!(driven.colour(), WIDE);
}
