use std::time::Instant;

use egui::{RichText, ScrollArea, Ui};
use laurus_runtime::Late;

use crate::{aloud, glyph::Icon, look, profiling::Frames};

pub const LATE_FRAMES: &str = "Late frames";
const IS_NOT_HELD: &str = "the frame is no longer held";

fn said(late: &Late, now: Instant) -> String {
    let ago = now.saturating_duration_since(late.began).as_secs_f64();

    format!("{ago:.0} s ago: {late}")
}

pub fn show(ui: &mut Ui, late: &[Late], frames: &Frames) -> Option<Instant> {
    if late.is_empty() {
        look::nothing(
            ui,
            Icon::Lanes,
            "No late frame",
            "Frames that take much longer than usual are listed here while a game is played",
        );
        return None;
    }

    let now = Instant::now();
    let mut asked = None;

    ScrollArea::vertical()
        .id_salt(LATE_FRAMES)
        .auto_shrink(false)
        .show(ui, |ui| {
            aloud::scrolls(ui, LATE_FRAMES);

            for one in late.iter().rev() {
                let is_held = frames.number_begun_at(one.began).is_some();
                let colour = if is_held { look::TEXT } else { look::DIM };
                let row = ui.selectable_label(false, RichText::new(said(one, now)).color(colour));

                if !is_held {
                    row.clone().on_hover_text(IS_NOT_HELD);
                }

                if row.clicked() {
                    asked = Some(one.began);
                }
            }
        });

    asked
}
