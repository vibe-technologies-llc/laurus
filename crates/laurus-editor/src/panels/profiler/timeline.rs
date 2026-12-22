use egui::{
    Color32, CursorIcon, FontId, Rect, Response, Role, ScrollArea, Sense, StrokeKind, Tooltip, Ui,
    pos2,
    scroll_area::{DragScroll, ScrollSource},
    vec2,
};
use laurus_core::Doing;

use super::milliseconds;
use crate::{
    along::{POINTS_BETWEEN_TICKS, Scale, ZOOM_A_POINT_SCROLLED, held_within, zoomed},
    aloud::{self, Shown, Thing},
    look,
    profiling::{Frame, Laid, Lane, Row},
};

const RULER: f32 = 16.0;
const LABEL: f32 = 18.0;
const BAR: f32 = 16.0;
const PITCH: f32 = BAR + 1.0;
const PAST_THE_END: f64 = 1.02;
const LEAST_SECONDS_ACROSS: f64 = 1e-6;
const NARROWEST_NAMED: f32 = 28.0;
const NEAR_ENOUGH_TO_POINT_AT: f32 = 2.0;
const WIDTH_OF_A_NUMBER: f32 = 64.0;
const FILLED_WHOLLY_FROM_A_SHARE_OF: f64 = 0.25;
const ZOOMED_A_PRESS: f64 = 1.5;
const LANES: &str = "Steps of the frame";
const GOES_ON: f32 = 2.0;
const COSTLY: Color32 = Color32::from_rgb(98, 98, 98);

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Timeline {
    across: Option<[f64; 2]>,
    stood: Option<Stood>,
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct Stood {
    row: usize,
    span: usize,
    name: &'static str,
}

impl Stood {
    fn on(rows: &[Row], (row, span): (usize, usize)) -> Self {
        Self {
            row,
            span,
            name: rows[row].spans[span].name,
        }
    }

    fn within(self, rows: &[Row]) -> Option<(usize, usize)> {
        let spans = &rows.get(self.row)?.spans;

        if spans
            .get(self.span)
            .is_some_and(|span| span.name == self.name)
        {
            return Some((self.row, self.span));
        }

        spans
            .iter()
            .position(|span| span.name == self.name)
            .map(|span| (self.row, span))
    }
}

fn nearest_in(row: &Row, about: f64, is_there: impl Fn(&Laid) -> bool) -> Option<usize> {
    let away = |span: &Laid| (span.from - about).max(about - span.to).max(0.0);

    row.spans
        .iter()
        .enumerate()
        .filter(|(_, span)| is_there(span))
        .min_by(|(_, one), (_, other)| away(one).total_cmp(&away(other)))
        .map(|(at, _)| at)
}

fn beside(rows: &[Row], (at, stood): (usize, usize), right: bool) -> Option<(usize, usize)> {
    let row = &rows[at];
    let now = &row.spans[stood];

    let of_its_depth = row
        .spans
        .iter()
        .enumerate()
        .filter(|(_, span)| span.depth == now.depth);

    let found = if right {
        of_its_depth
            .filter(|(_, span)| span.from > now.from)
            .min_by(|(_, one), (_, other)| one.from.total_cmp(&other.from))
    } else {
        of_its_depth
            .filter(|(_, span)| span.from < now.from)
            .max_by(|(_, one), (_, other)| one.from.total_cmp(&other.from))
    };

    found.map(|(span, _)| (at, span))
}

fn over_or_under(rows: &[Row], (at, stood): (usize, usize), down: bool) -> Option<(usize, usize)> {
    let row = &rows[at];
    let now = &row.spans[stood];
    let middle = (now.from + now.to) * 0.5;

    if down {
        nearest_in(row, middle, |span| {
            span.depth == now.depth + 1 && span.from >= now.from && span.to <= now.to
        })
        .map(|span| (at, span))
        .or_else(|| {
            (at + 1..rows.len()).find_map(|at| {
                nearest_in(&rows[at], middle, |span| span.depth == 0).map(|span| (at, span))
            })
        })
    } else if let Some(over) = now.depth.checked_sub(1) {
        nearest_in(row, middle, |span| span.depth == over).map(|span| (at, span))
    } else {
        (0..at).rev().find_map(|at| {
            let deepest = rows[at].spans.iter().map(|span| {
                let is_about = span.from <= middle && middle <= span.to;

                if is_about { span.depth } else { 0 }
            });
            let deepest = deepest.max()?;

            nearest_in(&rows[at], middle, |span| span.depth == deepest).map(|span| (at, span))
        })
    }
}

fn whole(frame: &Frame, rows: &[Row]) -> [f64; 2] {
    let last = rows
        .iter()
        .filter(|row| row.lane == Lane::Card)
        .flat_map(|row| &row.spans)
        .map(|span| span.to)
        .fold(frame.took.as_secs_f64(), f64::max);

    [0.0, last.max(LEAST_SECONDS_ACROSS) * PAST_THE_END]
}

fn tick(seconds: f64, between: f64) -> String {
    if between >= 1e-3 {
        format!("{:.0} ms", seconds * 1e3)
    } else if between >= 1e-4 {
        format!("{:.1} ms", seconds * 1e3)
    } else if between >= 1e-5 {
        format!("{:.2} ms", seconds * 1e3)
    } else {
        format!("{:.1} µs", seconds * 1e6)
    }
}

fn told_of(row: &Row, span: &Laid, frame: f64) -> String {
    let waits = if span.doing == Doing::Waiting {
        ", waiting"
    } else {
        ""
    };
    let still = if span.is_running {
        ", still running when the frame ended"
    } else {
        ""
    };
    let own = if span.alone < span.took() {
        format!(", {} of it its own", milliseconds(span.alone))
    } else {
        String::new()
    };

    format!(
        "{}\n{}{waits}{still}{own}\n{:.1}% as long as the frame, {} after it began\n{}",
        look::spoken(span.name),
        milliseconds(span.took()),
        100.0 * span.took() / frame.max(f64::EPSILON),
        milliseconds(span.from),
        row.named
    )
}

impl Timeline {
    fn held_within(&mut self, across: [f64; 2], whole: [f64; 2]) {
        self.across = Some(held_within(across, whole, LEAST_SECONDS_ACROSS));
    }

    fn zoomed(&mut self, now: [f64; 2], whole: [f64; 2], about: (f64, f64)) {
        if let Some(across) = zoomed(now, whole, LEAST_SECONDS_ACROSS, about) {
            self.across = Some(across);
        }
    }

    fn moved(&mut self, now: [f64; 2], whole: [f64; 2], seconds: f64) {
        self.held_within(now.map(|end| end + seconds), whole);
    }

    fn spans(&mut self, span: &Laid, whole: [f64; 2]) {
        let margin = span.took().max(LEAST_SECONDS_ACROSS) * 0.05;

        self.held_within([span.from - margin, span.to + margin], whole);
    }

    #[cfg(test)]
    pub const fn across(&self) -> Option<[f64; 2]> {
        self.across
    }

    pub fn show(&mut self, ui: &mut Ui, frame: &Frame, rows: &[Row]) {
        let whole = whole(frame, rows);
        let across = self.across.unwrap_or(whole);

        let (ruler, _) = ui.allocate_exact_size(vec2(ui.available_width(), RULER), Sense::hover());
        let scale = Scale::of(across, ruler.with_max_x(ruler.right() - look::PAD));

        ruled(ui, ruler, scale, frame);

        let shown_in = ui.available_rect_before_wrap();

        ScrollArea::vertical()
            .id_salt("lanes")
            .auto_shrink(false)
            .scroll_source(ScrollSource {
                scroll_bar: true,
                drag: DragScroll::Never,
                mouse_wheel: false,
            })
            .show(ui, |ui| self.lanes(ui, frame, rows, (scale, shown_in)));

        let across_now = self.across.unwrap_or(whole);

        if across_now != across {
            ui.ctx().request_repaint();
        }
    }

    fn lanes(
        &mut self,
        ui: &mut Ui,
        frame: &Frame,
        rows: &[Row],
        (scale, shown_in): (Scale, Rect),
    ) {
        let high = rows
            .iter()
            .map(|row| LABEL + row.deep() as f32 * PITCH)
            .sum::<f32>()
            .max(shown_in.height());
        let (rect, response) =
            ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::CLICK | Sense::DRAG);
        let stop = aloud::stop(ui, rect, "stop", LANES);
        let pointer = ui
            .input(|input| input.pointer.hover_pos())
            .filter(|_| response.contains_pointer() || response.dragged());
        let mut pointed = None;
        let mut top = rect.top();
        let mut lanes = Vec::with_capacity(rows.len());

        past_the_frame(ui, rect, scale, frame);

        for row in rows {
            let label = Rect::from_min_size(pos2(rect.left(), top), vec2(rect.width(), LABEL));
            let lane = Rect::from_min_size(
                label.left_bottom(),
                vec2(rect.width(), row.deep() as f32 * PITCH),
            );

            labelled(ui, label, row);
            painted(ui, lane, row, (scale, frame.took.as_secs_f64()));

            if let Some(pointer) = pointer.filter(|pointer| lane.contains(*pointer)) {
                pointed = under(row, scale, lane, pointer).map(|span| (row, span, lane));
            }

            top = lane.bottom();
            lanes.push(lane);
        }

        if response.clicked() || response.drag_started() {
            aloud::is_pressed_into(&stop);
            self.stood = pointed.and_then(|(row, span, _)| {
                let at = rows.iter().position(|other| std::ptr::eq(other, row))?;
                let span = row
                    .spans
                    .iter()
                    .position(|other| std::ptr::eq(other, span))?;

                Some(Stood::on(rows, (at, span)))
            });
        }

        self.steps(ui, &stop, (frame, rows), (scale, &lanes));
        aloud::ring(ui, &stop, shown_in.intersect(ui.clip_rect()));

        if let Some((_, span, lane)) = pointed {
            ui.painter().rect_stroke(
                bar_of(span, scale, lane),
                1.0,
                look::hairline(ui.ctx(), look::BRIGHT),
                StrokeKind::Inside,
            );
        }

        self.handled(
            ui,
            &response,
            (frame, rows),
            scale,
            pointed.map(|(_, span, _)| *span),
        );

        if let Some((row, span, _)) = pointed.filter(|_| !response.dragged()) {
            response.on_hover_text_at_pointer(told_of(row, span, frame.took.as_secs_f64()));
        }
    }

    fn steps(
        &mut self,
        ui: &Ui,
        stop: &Response,
        (frame, rows): (&Frame, &[Row]),
        (scale, lanes): (Scale, &[Rect]),
    ) {
        let whole = whole(frame, rows);
        let took = frame.took.as_secs_f64();
        let stood = self.stood.and_then(|stood| stood.within(rows));

        let bar = |(row, span): (usize, usize)| bar_of(&rows[row].spans[span], scale, lanes[row]);
        let said = |(row, span): (usize, usize)| {
            told_of(&rows[row], &rows[row].spans[span], took).replace('\n', ", ")
        };
        let about = stood.into_iter().flat_map(|stood| {
            [
                Some(stood),
                beside(rows, stood, false),
                beside(rows, stood, true),
                over_or_under(rows, stood, false),
                over_or_under(rows, stood, true),
            ]
            .into_iter()
            .flatten()
        });

        let mut told: Vec<(usize, usize)> = about
            .chain(rows.iter().enumerate().flat_map(|(at, row)| {
                row.spans
                    .iter()
                    .enumerate()
                    .filter(|(_, span)| span.depth == 0)
                    .map(move |(span, _)| (at, span))
            }))
            .collect();

        told.sort_unstable();
        told.dedup();

        let asked = aloud::things(
            ui,
            stop,
            stood.as_ref(),
            told.into_iter().map(|at| Thing {
                of: at,
                shown: Shown::At(bar(at).intersect(stop.rect)),
                is: Role::Button,
                name: said(at),
                is_chosen: stood == Some(at),
            }),
        );

        aloud::stands_at(ui, stop, stood.map(bar));

        let pressed = aloud::pressed(ui, stop);
        let first = || {
            rows.iter()
                .position(|row| !row.spans.is_empty())
                .map(|row| (row, 0))
        };

        let goes = match stood {
            Some(stood) if pressed.goes.right != 0 => beside(rows, stood, pressed.goes.right > 0),

            Some(stood) if pressed.goes.down != 0 => {
                over_or_under(rows, stood, pressed.goes.down > 0)
            }

            None if pressed.goes.are_any() => first(),
            _ => None,
        };

        if let Some(to) = asked.or(goes) {
            let span = &rows[to.0].spans[to.1];
            let across = self.across.unwrap_or(whole);

            self.stood = Some(Stood::on(rows, to));
            ui.scroll_to_rect(bar(to), None);

            if span.to < across[0] || span.from > across[1] {
                let half = (across[1] - across[0]) * 0.5;

                self.held_within([span.from - half, span.from + half], whole);
            }
        }

        let stood = self.stood.and_then(|stood| stood.within(rows));

        if pressed.opens
            && let Some((row, span)) = stood
        {
            self.spans(&rows[row].spans[span], whole);
        }

        if pressed.goes_up || pressed.ends_at.is_some() {
            self.across = None;
        }

        if pressed.zooms != 0 {
            let now = self.across.unwrap_or(whole);
            let about = stood.map_or((now[0] + now[1]) * 0.5, |(row, span)| {
                rows[row].spans[span].from.clamp(now[0], now[1])
            });

            self.zoomed(now, whole, (about, ZOOMED_A_PRESS.powi(pressed.zooms)));
        }

        if let Some(stood) = stood.filter(|_| stop.has_focus()) {
            let bar = bar(stood);

            ui.painter().rect_stroke(
                bar,
                1.0,
                look::hairline(ui.ctx(), look::ACCENT),
                StrokeKind::Inside,
            );

            if aloud::is_by_keys(ui, stop) && ui.is_rect_visible(bar) {
                Tooltip::always_open(
                    ui.ctx().clone(),
                    ui.layer_id(),
                    stop.id,
                    bar.intersect(ui.clip_rect()),
                )
                .show(|ui| ui.label(told_of(&rows[stood.0], &rows[stood.0].spans[stood.1], took)));
            }
        }
    }

    fn handled(
        &mut self,
        ui: &Ui,
        response: &Response,
        (frame, rows): (&Frame, &[Row]),
        scale: Scale,
        pointed: Option<Laid>,
    ) {
        let whole = whole(frame, rows);
        let now = self.across.unwrap_or(whole);

        if response.double_clicked() {
            match pointed {
                Some(span) => self.spans(&span, whole),
                None => self.across = None,
            }

            return;
        }

        if response.dragged() {
            let by = response.drag_delta();

            ui.set_cursor_icon(CursorIcon::Grabbing);
            self.moved(now, whole, -f64::from(by.x) * scale.seconds_a_point);
            ui.scroll_with_delta(vec2(0.0, by.y));
        }

        if !response.contains_pointer() {
            return;
        }

        let (scrolled, pinched) =
            ui.input(|input| (input.smooth_scroll_delta(), input.zoom_delta()));

        let times = f64::from((scrolled.y * ZOOM_A_POINT_SCROLLED).exp() * pinched);

        if let Some(pointer) = ui.input(|input| input.pointer.hover_pos())
            && times != 1.0
        {
            self.zoomed(now, whole, (scale.seconds(pointer.x), times));
        } else if scrolled.x != 0.0 {
            self.moved(now, whole, -f64::from(scrolled.x) * scale.seconds_a_point);
        }
    }
}

fn ruled(ui: &Ui, ruler: Rect, scale: Scale, frame: &Frame) {
    let paint = ui.painter_at(ruler);
    let between = scale.seconds_between_ticks();
    let first = (scale.from / between).ceil() as i64;
    let last = (scale.seconds(ruler.right()) / between).floor() as i64;

    paint.rect_filled(ruler, 0.0, look::WINDOW);

    for at in first..=last {
        let seconds = at as f64 * between;
        let x = scale.at(seconds);
        let words = Rect::from_min_max(
            pos2(x + look::SMALL, ruler.top()),
            pos2(x + POINTS_BETWEEN_TICKS, ruler.bottom()),
        );

        paint.vline(x, ruler.y_range(), look::hairline(ui.ctx(), look::BORDER));

        if ruler.contains_rect(words) {
            look::said_in(
                ui,
                words,
                &tick(seconds, between),
                look::DIM,
                FontId::proportional(look::SMALL_TYPE),
            );
        }
    }

    let meant = frame.meant_to_take.as_secs_f64();

    if frame.is_late() {
        let past = Rect::from_x_y_ranges(
            scale.at(meant)..=scale.at(frame.took.as_secs_f64()),
            ruler.y_range(),
        );

        paint.rect_filled(
            past.with_min_y(ruler.bottom() - look::RULE),
            0.0,
            look::WARNING,
        );
    }
}

fn past_the_frame(ui: &Ui, rect: Rect, scale: Scale, frame: &Frame) {
    let paint = ui.painter();
    let began = scale.at(0.0).clamp(rect.left(), rect.right());
    let ended = scale
        .at(frame.took.as_secs_f64())
        .clamp(rect.left(), rect.right());

    paint.rect_filled(rect.with_max_x(began), 0.0, look::WINDOW);
    paint.rect_filled(rect.with_min_x(ended), 0.0, look::WINDOW);

    let meant = scale.at(frame.meant_to_take.as_secs_f64());

    if frame.is_late() && rect.x_range().contains(meant) {
        paint.vline(
            meant,
            rect.y_range(),
            look::hairline(ui.ctx(), look::WARNING),
        );
    }
}

fn labelled(ui: &Ui, label: Rect, row: &Row) {
    let within = label.shrink2(vec2(look::PAD, 0.0));
    let works: f64 = row
        .spans
        .iter()
        .filter(|span| span.doing == Doing::Working)
        .map(|span| span.alone)
        .sum();
    let more = match (row.missed, row.is_on_the_clock) {
        (0, true) => String::new(),
        (0, false) => ", laid from where the frame began, since the card tells no time".to_owned(),
        (missed, _) => format!(", {missed} more than could be kept"),
    };

    look::name(
        ui,
        within.with_max_x(within.right() - WIDTH_OF_A_NUMBER),
        &format!("{}{more}", row.named),
        look::QUIET,
    );
    look::figure(ui, within, &milliseconds(works), look::DIM);
}

fn bar_of(span: &Laid, scale: Scale, lane: Rect) -> Rect {
    let from = scale.at(span.from).max(lane.left() - 1.0);
    let to = scale.at(span.to).min(lane.right() + 1.0);
    let top = lane.top() + f32::from(span.depth) * PITCH;

    Rect::from_min_max(pos2(from, top), pos2(to.max(from + 1.0), top + BAR))
}

fn under(row: &Row, scale: Scale, lane: Rect, pointer: egui::Pos2) -> Option<&Laid> {
    let away = |span: &Laid| {
        let bar = bar_of(span, scale, lane);

        (bar.left() - pointer.x)
            .max(pointer.x - bar.right())
            .max(0.0)
    };

    row.spans
        .iter()
        .filter(|span| bar_of(span, scale, lane).y_range().contains(pointer.y))
        .map(|span| (away(span), span))
        .filter(|(away, _)| *away <= NEAR_ENOUGH_TO_POINT_AT)
        .min_by(|(one, _), (other, _)| one.total_cmp(other))
        .map(|(_, span)| span)
}

fn painted(ui: &Ui, lane: Rect, row: &Row, (scale, frame): (Scale, f64)) {
    let paint = ui.painter();
    let mut drawn_to = vec![f32::NEG_INFINITY; row.deep()];

    if !ui.is_rect_visible(lane) {
        return;
    }

    for span in &row.spans {
        let bar = bar_of(span, scale, lane);
        let drawn_to = &mut drawn_to[usize::from(span.depth)];

        if bar.right() < lane.left() || bar.left() > lane.right() || bar.right() <= *drawn_to {
            continue;
        }

        *drawn_to = bar.right();

        let costs = (span.alone / (frame * FILLED_WHOLLY_FROM_A_SHARE_OF)).min(1.0) as f32;
        let (fill, colour) = match span.doing {
            Doing::Working => (look::CHOSEN.lerp_to_gamma(COSTLY, costs), look::TEXT),
            Doing::Waiting => (look::INPUT, look::DIM),
        };
        let has_an_edge = bar.width() > look::SMALL;
        let bar = if has_an_edge {
            bar.with_max_x(bar.right() - look::hair(ui.ctx()))
        } else {
            bar
        };

        paint.rect_filled(bar, if has_an_edge { 1.0 } else { 0.0 }, fill);

        if span.is_running {
            paint.rect_filled(
                bar.with_min_x(bar.right() - GOES_ON.min(bar.width())),
                0.0,
                look::ACCENT,
            );
        }

        let words = bar.intersect(lane).shrink2(vec2(look::SMALL, 0.0));

        if words.width() >= NARROWEST_NAMED {
            look::said_in(
                ui,
                words,
                &look::spoken(span.name),
                colour,
                FontId::proportional(look::SMALL_TYPE),
            );
        }
    }
}

#[cfg(test)]
mod tests;
