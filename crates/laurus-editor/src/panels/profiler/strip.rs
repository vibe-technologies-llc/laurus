use egui::{EventFilter, Key, Rect, Role, ScrollArea, Sense, Ui, accesskit::Live, pos2, vec2};

use super::milliseconds;
use crate::{
    aloud, look,
    profiling::{Frame, Frames},
};

pub const FRAMES_KEPT: &str = "Frames kept";
const HIGHEST: f32 = 40.0;
const LOWEST: f32 = 20.0;
const PART_OF_THE_ROOM: f32 = 0.25;
pub const PITCH: f32 = 4.0;
const BAR: f32 = 3.0;
const LEAST_TIMES_SHOWN: f64 = 2.0;
const MOST_TIMES_SHOWN: f64 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Asked {
    ForFrame(u64),
    ToStep(isize),
}

fn seconds_high(frames: &Frames) -> f64 {
    let (meant, longest) = frames
        .iter()
        .fold((0.0_f64, 0.0_f64), |(meant, longest), frame| {
            (
                meant.max(frame.meant_to_take.as_secs_f64()),
                longest.max(frame.took.as_secs_f64()),
            )
        });

    longest.clamp(meant * LEAST_TIMES_SHOWN, meant * MOST_TIMES_SHOWN)
}

fn told_of(frame: &Frame) -> String {
    let took = frame.took.as_secs_f64();
    let meant = frame.meant_to_take.as_secs_f64();

    let late = if frame.is_late() {
        format!(", {} late", milliseconds(took - meant))
    } else {
        String::new()
    };

    format!("Frame {}\n{}{late}", frame.number, milliseconds(took))
}

fn column(rect: Rect, place: usize) -> Rect {
    Rect::from_min_size(
        pos2(rect.left() + place as f32 * PITCH, rect.top()),
        vec2(PITCH, rect.height()),
    )
}

pub fn show(ui: &mut Ui, frames: &Frames, shown: Option<u64>, is_chosen: bool) -> Option<Asked> {
    let high = (ui.available_height() * PART_OF_THE_ROOM)
        .clamp(LOWEST, HIGHEST)
        .round();

    ScrollArea::horizontal()
        .id_salt(FRAMES_KEPT)
        .auto_shrink(false)
        .max_height(high)
        .min_scrolled_height(high)
        .stick_to_right(true)
        .show(ui, |ui| bars(ui, frames, (shown, is_chosen), high))
        .inner
}

fn bars(
    ui: &mut Ui,
    frames: &Frames,
    (shown, is_chosen): (Option<u64>, bool),
    room: f32,
) -> Option<Asked> {
    let wide = (frames.len() as f32 * PITCH).max(ui.available_width());
    let (rect, response) = ui.allocate_exact_size(vec2(wide, room), Sense::click_and_drag());
    let shown_at = shown.and_then(|number| frames.place_of(number));
    let seconds = seconds_high(frames);
    let seen = ui.clip_rect();
    let paint = ui.painter();
    let high = |of: f64| ((of / seconds).min(1.0) as f32 * (room - look::SMALL)).max(1.0);

    look::named_as(ui, &response, Role::Slider, FRAMES_KEPT);

    if let Some(frame) = shown_at.and_then(|at| frames.at(at)) {
        aloud::told(ui, &response, |node| {
            node.set_label(format!(
                "{FRAMES_KEPT}: {}",
                told_of(frame).replace('\n', ", ")
            ));

            if is_chosen {
                node.set_live(Live::Polite);
            }
        });
    }

    paint.rect_filled(rect, 0.0, look::INPUT);

    if let Some(at) = shown_at {
        paint.rect_filled(column(rect, at), 0.0, look::CHOSEN);
    }

    let first = ((seen.left() - rect.left()) / PITCH).max(0.0) as usize;
    let many = (seen.width() / PITCH) as usize + 2;

    for (at, frame) in frames.iter().enumerate().skip(first).take(many) {
        let within = column(rect, at);
        let bar = Rect::from_min_max(
            pos2(
                within.left(),
                rect.bottom() - high(frame.took.as_secs_f64()),
            ),
            pos2(within.left() + BAR, rect.bottom()),
        );
        let meant = rect.bottom() - high(frame.meant_to_take.as_secs_f64());
        let colour = match (frame.is_late(), shown_at == Some(at)) {
            (true, _) => look::WARNING,
            (false, true) => look::BRIGHT,
            (false, false) => look::DIM,
        };

        paint.rect_filled(bar, 0.0, colour);
        paint.hline(
            within.x_range(),
            meant,
            look::hairline(ui.ctx(), look::BORDER),
        );
    }

    if let Some(at) = shown_at.filter(|_| is_chosen) {
        paint.rect_filled(
            column(rect, at).with_max_y(rect.top() + look::RULE),
            0.0,
            look::ACCENT,
        );
    }

    look::ring(ui, &response, rect.intersect(seen));

    let at = |x: f32| {
        let place = ((x - rect.left()) / PITCH).max(0.0) as usize;

        frames.at(place)
    };
    let held = response.is_pointer_button_down_on() || response.clicked();

    let asked = response
        .interact_pointer_pos()
        .filter(|_| held)
        .and_then(|pointer| at(pointer.x))
        .map(|frame| Asked::ForFrame(frame.number));

    if held {
        response.request_focus();
    }

    let stepped = response.has_focus().then(|| steps(ui, &response)).flatten();

    if let (Some(by), Some(place)) = (stepped, shown_at) {
        let next = place.saturating_add_signed(by).min(frames.len() - 1);

        ui.scroll_to_rect(column(rect, next), None);
    }

    let pointed = ui
        .input(|input| input.pointer.hover_pos())
        .and_then(|pointer| at(pointer.x));

    if let Some(frame) = pointed {
        response.on_hover_text_at_pointer(told_of(frame));
    }

    asked.or(stepped.map(Asked::ToStep))
}

fn steps(ui: &Ui, response: &egui::Response) -> Option<isize> {
    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            response.id,
            EventFilter {
                horizontal_arrows: true,
                ..EventFilter::default()
            },
        );
    });

    let pressed = |key| ui.input(|input| input.num_presses(key)) as isize;
    let by = pressed(Key::ArrowRight) - pressed(Key::ArrowLeft);

    (by != 0).then_some(by)
}
