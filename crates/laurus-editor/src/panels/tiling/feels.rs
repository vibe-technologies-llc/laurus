use egui::{Color32, Painter, Pos2, Rect, RichText, Shape, Stroke, Ui, pos2, vec2};
use laurus_scene::{Feel, Feels, Kinds, Weave};

use super::Asked;
use crate::{
    document::Hand,
    look,
    tiling::{Says, Tiling},
};

pub const SAYS: &str = "say how tiles feel";
const USUAL: [&[Feel]; 5] = [
    &[Feel::Whole, Feel::Open, Feel::Platform, Feel::Ladder],
    &[
        Feel::Slope([0.0, 1.0]),
        Feel::Slope([0.0, 0.5]),
        Feel::Slope([0.5, 1.0]),
    ],
    &[
        Feel::Slope([1.0, 0.0]),
        Feel::Slope([1.0, 0.5]),
        Feel::Slope([0.5, 0.0]),
    ],
    &[
        Feel::Ceiling([1.0, 0.0]),
        Feel::Ceiling([1.0, 0.5]),
        Feel::Ceiling([0.5, 0.0]),
    ],
    &[
        Feel::Ceiling([0.0, 1.0]),
        Feel::Ceiling([0.0, 0.5]),
        Feel::Ceiling([0.5, 1.0]),
    ],
];
const HIGH_OF_A_PLATFORM: f32 = 0.22;
const RAILS: [f32; 2] = [0.28, 0.72];
const RUNGS: [f32; 3] = [0.2, 0.5, 0.8];
const ACROSS_WHAT_IS_OPEN: f32 = 3.0;
const FILLED: f32 = 0.45;
const UNDER_A_LINE: f32 = 0.7;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Drawn {
    Beside,
    Over,
}

pub fn said(feel: Feel) -> String {
    match feel {
        Feel::Open => "open".to_owned(),
        Feel::Whole => "whole".to_owned(),
        Feel::Platform => "a platform".to_owned(),
        Feel::Ladder => "a ladder".to_owned(),

        Feel::Slope([left, right]) => {
            format!("a slope from {left} at its left to {right} at its right")
        }

        Feel::Ceiling([left, right]) => {
            format!("a ceiling down by {left} at its left and {right} at its right")
        }
    }
}

const fn meant(feel: Feel) -> &'static str {
    match feel {
        Feel::Open => "nothing is felt there",
        Feel::Whole => "solid all over",
        Feel::Platform => "stood on, and leapt through from below",
        Feel::Ladder => "climbed",
        Feel::Slope(_) => "solid below its line",
        Feel::Ceiling(_) => "solid above its line",
    }
}

pub fn row(ui: &mut Ui, tiling: &mut Tiling, weave: Weave) {
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing.x = look::TIGHT;
        ui.label(RichText::new("Feels").color(look::QUIET))
            .on_hover_text("What the tiles you click are to the touch. Heights between these are written in the inspector");

        for feels in USUAL {
            ui.add_space(look::GAP);

            for feel in feels
                .iter()
                .filter(|feel| weave.is_square() || feel.is_for_every_grid())
            {
                let is_chosen = tiling.feel == *feel;
                let name = format!("Lay {}", said(*feel));

                let chip = look::painted_in(ui, &name, is_chosen, |painter, rect, colour| {
                    let within = Rect::from_center_size(rect.center(), vec2(look::ICON, look::ICON));

                    painter.rect_stroke(
                        within,
                        0.0,
                        look::hairline(painter.ctx(), colour.gamma_multiply(0.4)),
                        egui::StrokeKind::Outside,
                    );
                    shape(
                        painter,
                        within,
                        *feel,
                        colour.gamma_multiply(FILLED),
                        Stroke::new(1.5, colour),
                    );
                })
                .on_hover_text(format!("{feel}: {}", meant(*feel)));

                if chip.clicked() {
                    tiling.feel = *feel;
                }
            }
        }
    });
}

fn shape(painter: &Painter, rect: Rect, feel: Feel, fill: Color32, line: Stroke) {
    let at = |x: f64, y: f64| {
        pos2(
            rect.left() + x as f32 * rect.width(),
            rect.top() + y as f32 * rect.height(),
        )
    };
    let solid = |corners: [Pos2; 4]| {
        let mut seen: Vec<Pos2> = Vec::with_capacity(corners.len());

        for corner in corners {
            if !seen.contains(&corner) {
                seen.push(corner);
            }
        }

        if seen.len() > 2 {
            painter.add(Shape::convex_polygon(seen, fill, Stroke::NONE));
        }
    };
    let along = |from: Pos2, to: Pos2| {
        painter.line_segment([from, to], line);
    };

    match feel {
        Feel::Open => {}

        Feel::Whole => {
            painter.rect_filled(rect, 0.0, fill);
        }

        Feel::Platform => {
            let high = f64::from(HIGH_OF_A_PLATFORM);

            solid([at(0.0, 0.0), at(1.0, 0.0), at(1.0, high), at(0.0, high)]);
            along(at(0.0, 0.0), at(1.0, 0.0));
        }

        Feel::Ladder => {
            let [left, right] = RAILS.map(f64::from);

            for rail in [left, right] {
                along(at(rail, 0.0), at(rail, 1.0));
            }

            for rung in RUNGS.map(f64::from) {
                along(at(left, rung), at(right, rung));
            }
        }

        Feel::Slope([left, right]) => {
            let [left, right] = [at(0.0, 1.0 - left), at(1.0, 1.0 - right)];

            solid([at(0.0, 1.0), at(1.0, 1.0), right, left]);
            along(left, right);
        }

        Feel::Ceiling([left, right]) => {
            let [left, right] = [at(0.0, left), at(1.0, right)];

            solid([at(0.0, 0.0), at(1.0, 0.0), right, left]);
            along(left, right);
        }
    }
}

pub fn paint(painter: &Painter, rect: Rect, feel: Feel, drawn: Drawn) {
    let within = rect.shrink(look::RULE);
    let under = Stroke::new(
        look::RULE + 2.0,
        look::UNDER_ALL.gamma_multiply(UNDER_A_LINE),
    );

    match drawn {
        Drawn::Over => {
            shape(
                painter,
                within,
                feel,
                look::ACCENT.gamma_multiply(FILLED),
                Stroke::new(look::RULE, look::ACCENT),
            );
        }

        Drawn::Beside if feel == Feel::Whole => {}

        Drawn::Beside if feel == Feel::Open => {
            let at = within.right_bottom() - vec2(ACROSS_WHAT_IS_OPEN, ACROSS_WHAT_IS_OPEN);

            for stroke in [under, Stroke::new(1.5, look::BRIGHT)] {
                painter.circle_stroke(at, ACROSS_WHAT_IS_OPEN, stroke);
            }
        }

        Drawn::Beside => {
            for stroke in [under, Stroke::new(1.5, look::BRIGHT)] {
                shape(painter, within, feel, Color32::TRANSPARENT, stroke);
            }
        }
    }
}

pub fn lays(
    laying: &mut Option<Hand>,
    (feels, kinds): (&Feels, &Kinds),
    feel: Feel,
    tile: Option<u32>,
    (pressed, hand): (bool, Hand),
) -> Option<Asked> {
    let tile = tile?;

    if pressed {
        *laying = Some(hand);
    }

    let hand = (*laying)?;

    if feels.of_tile(tile) == feel {
        return None;
    }

    Some(Asked {
        deed: SAYS,
        hand: Some(hand),
        says: feels.felt_as(kinds, tile, feel).map(Says::Feels),
    })
}
