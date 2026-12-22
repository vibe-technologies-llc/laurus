use egui::{Rect, Sense, Ui, UiBuilder, vec2};
use laurus_asset::Likeness;
use laurus_runtime::Matches;

use crate::{look, panels::canvas::side::row};

pub const NOTHING_CHOSEN: &str = "Play it, or try its values, to see what it chooses";
pub const THE_ONE_LEFT: &str = "The one left";
const IN_ALL: &str = "In all";
const LABEL_SHARE: f32 = 0.3;
const WIDEST_LABEL: f32 = 88.0;
const FIGURE_WIDE: f32 = 52.0;
const BAR: f32 = 4.0;
const LEAST_OF_A_BAR: f32 = 0.05;

pub struct Seen<'a> {
    pub matches: Option<&'a Matches>,
    pub lasts: Option<f32>,
}

fn costs_of(likeness: &Likeness) -> [(&'static str, f32); 6] {
    [
        ("Way ahead", likeness.way),
        ("Facing", likeness.faces),
        ("Hips", likeness.hips),
        ("Stance", likeness.feet),
        ("Steps", likeness.steps),
        ("Marks", likeness.drawn),
    ]
}

fn bar(ui: &Ui, track: Rect, share: f32, colour: egui::Color32) {
    if track.is_positive() {
        let filled = track.with_max_x(track.left() + track.width() * share.clamp(0.0, 1.0));

        ui.painter().rect_filled(track, 1.0, look::INPUT);
        ui.painter().rect_filled(filled, 1.0, colour);
    }
}

fn room(ui: &mut Ui) -> (Rect, Rect) {
    let (rect, _) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::CONTROL), Sense::hover());
    let (bars, figure) = rect.split_left_right_at_x((rect.right() - FIGURE_WIDE).max(rect.left()));

    (bars.with_max_x(bars.right() - look::SMALL), figure)
}

fn figure(costs: f32) -> String {
    if costs.is_finite() {
        format!("{:.2}", costs + 0.0)
    } else {
        "never".to_owned()
    }
}

pub fn matched(ui: &mut Ui, seen: &Seen<'_>) {
    let whole = ui.max_rect().shrink2(vec2(look::PAD, look::SMALL));
    let ui = &mut ui.new_child(UiBuilder::new().max_rect(whole));

    ui.spacing_mut().item_spacing.y = look::TIGHT;

    let Some(matches) = seen.matches else {
        ui.add(
            egui::Label::new(egui::RichText::new(NOTHING_CHOSEN).color(look::DIM))
                .wrap_mode(egui::TextWrapMode::Wrap),
        );

        return;
    };
    let wide = (ui.available_width() * LABEL_SHARE).min(WIDEST_LABEL);

    row(ui, "Plays", wide, |ui| {
        ui.add(
            egui::Label::new(egui::RichText::new(&matches.clip).color(look::SUCCESS)).truncate(),
        )
        .on_hover_text(&matches.clip);
    });
    row(ui, "At", wide, |ui| {
        let (bars, said) = room(ui);
        let track = Rect::from_center_size(bars.center(), vec2(bars.width(), BAR));

        if let Some(lasts) = seen.lasts.filter(|lasts| *lasts > 0.0) {
            look::share(ui, track, matches.seconds / lasts);
        }

        look::figure(ui, said, &format!("{:.2} s", matches.seconds), look::TEXT);
    });

    look::rule(ui);

    let chosen = costs_of(&matches.why.chosen);
    let left = matches.why.left.as_ref().map(costs_of);

    let most = chosen
        .iter()
        .chain(left.iter().flatten())
        .map(|(_, costs)| *costs)
        .filter(|costs| costs.is_finite())
        .fold(LEAST_OF_A_BAR, f32::max);

    for (at, (label, costs)) in chosen.into_iter().enumerate() {
        let was = left.map(|left| left[at].1);

        if label == "Marks" && costs == 0.0 && was.is_none_or(|was| was == 0.0) {
            continue;
        }

        row(ui, label, wide, |ui| {
            let (bars, said) = room(ui);
            let track = Rect::from_center_size(bars.center(), vec2(bars.width(), BAR));

            if let Some(was) = was {
                bar(
                    ui,
                    track.translate(vec2(0.0, BAR * 0.75)),
                    was / most,
                    look::BORDER,
                );
                bar(
                    ui,
                    track.translate(vec2(0.0, -BAR * 0.75)),
                    costs / most,
                    look::SUCCESS,
                );
            } else {
                bar(ui, track, costs / most, look::SUCCESS);
            }

            look::figure(ui, said, &figure(costs), look::TEXT);
        });
    }

    let in_all = [
        (IN_ALL, Some(matches.why.chosen), look::TEXT),
        (THE_ONE_LEFT, matches.why.left, look::DIM),
    ];

    for (label, likeness, colour) in in_all {
        if let Some(likeness) = likeness {
            row(ui, label, wide, |ui| {
                let (_, said) = room(ui);

                look::figure(ui, said, &figure(likeness.whole()), colour);
            });
        }
    }
}
