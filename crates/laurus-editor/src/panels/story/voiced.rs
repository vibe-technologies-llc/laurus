use egui::{Rect, Sense, Ui, pos2, vec2};
use laurus_runtime::Recording;

use crate::{
    bench::Bench,
    glyph::Icon,
    look,
    panels::{canvas::side::aside, levels},
};

pub const STOPS_THE_VOICE: &str = "Stop the voice";
const HIGH: f32 = 36.0;
const LEAST_WIDE: f32 = 60.0;

pub fn plays_the_voice_of(what: &str) -> String {
    format!("Play the voice of {what}")
}

fn is_as_loud_as(recording: &Recording, [begins, ends]: [f64; 2]) -> f32 {
    recording
        .envelope
        .as_ref()
        .filter(|envelope| envelope.loudest() > 0.0)
        .map_or(0.0, |envelope| {
            envelope.loudest_between(begins, ends) / envelope.loudest()
        })
}

fn strip(ui: &mut Ui, recording: &Recording, stands_at: Option<f64>) -> Option<f64> {
    let across = vec2(ui.available_width().max(LEAST_WIDE), HIGH);
    let (rect, response) = ui.allocate_exact_size(across, Sense::CLICK);
    let within = rect.shrink2(vec2(look::SMALL, look::TIGHT));

    let seconds_at = |x: f32| {
        let share = (x - within.left()) / within.width();

        f64::from(share.clamp(0.0, 1.0)) * recording.lasts
    };

    let paint = ui.painter_at(rect);

    paint.rect_filled(rect, look::ROUND, look::INPUT);
    levels::show(&paint, within, |between| {
        is_as_loud_as(recording, between.map(seconds_at))
    });

    if let Some(seconds) = stands_at {
        let share = (seconds / recording.lasts).clamp(0.0, 1.0) as f32;
        let x = within.left() + share * within.width();
        let line = Rect::from_min_max(pos2(x, rect.top()), pos2(x + look::RULE, rect.bottom()));

        paint.rect_filled(line, 0, look::ACCENT);
    }

    let response = response.on_hover_text("Press to hear it from there");

    response
        .clicked()
        .then(|| response.interact_pointer_pos())
        .flatten()
        .map(|at| seconds_at(at.x))
}

pub fn show(ui: &mut Ui, bench: &mut Bench, (what, voice): (&str, &str)) {
    if voice.is_empty() || bench.plays {
        return;
    }

    let Some(recording) = bench.recording_of_the_voice(voice).cloned() else {
        if bench.storying.voice.file == voice && bench.storying.voice.is_whole {
            aside(ui, "No sound is read from it");
        }

        return;
    };

    let stands_at = bench
        .storying
        .playing
        .as_ref()
        .map(|playing| playing.seconds);

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = look::GAP;

        let (icon, said) = if stands_at.is_some() {
            (Icon::Stop, STOPS_THE_VOICE.to_owned())
        } else {
            (Icon::Play, plays_the_voice_of(what))
        };

        let is_pressed = look::icon_button(ui, icon, &said)
            .on_hover_text(&said)
            .clicked();
        let asked_from = strip(ui, &recording, stands_at);

        if let Some(seconds) = asked_from {
            bench.says_the_line_from(seconds);
        } else if is_pressed && stands_at.is_some() {
            bench.storying.playing = None;
        } else if is_pressed {
            bench.says_the_line_from(0.0);
        }
    });

    aside(ui, &format!("{:.1} s long", recording.lasts));
}
