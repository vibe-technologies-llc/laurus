use egui::{
    Color32, Key, Pos2, Rect, Response, RichText, Sense, Shape, Stroke, StrokeKind, TextStyle,
    TextWrapMode, Ui, Vec2, WidgetText, vec2,
};
use laurus_runtime::Way;
use laurus_scene::Id;

use super::{Asked, Held, within};
use crate::{
    graphing::{ACROSS_A_GRID, Boxed, Chart, Opened},
    look,
};

const BOX: Vec2 = vec2(128.0, 40.0);
const MARGIN: f32 = 24.0;
const LEAST_ZOOM: f32 = 0.25;
const READABLE_ZOOM: f32 = 0.75;
const MOST_FITTED_ZOOM: f32 = 1.5;
const RESIZED_BY: f32 = 0.5;
const MOST_ZOOM: f32 = 2.0;
const SMALLEST_TYPE: f32 = 7.0;
const PORT: f32 = 5.0;
const WHOLLY_WITHIN: f32 = 0.5;
const NEAR_A_LINE: f32 = 6.0;
const APART: f32 = 10.0;
const ARROW: f32 = 8.0;
const LOOP: f32 = 10.0;
const WIDEST_CONDITION: f32 = 168.0;
const ZOOM_A_POINT_SCROLLED: f32 = 0.002;
const ENTRY: f32 = 14.0;
const STACKED: f32 = 4.0;
const SAID_UNDER: f32 = 4.0;
pub const ANY_STATE: &str = "Any state";

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Canvas {
    pan: Vec2,
    zoom: f32,
    fitted_in: Option<Vec2>,
    is_following: bool,
    shown_in: Rect,
}

pub struct Seen<'a> {
    pub chart: &'a Chart,
    pub graph: &'a str,
    pub current: Option<&'a str>,
    pub switching: Option<(&'a Way, f32)>,
    pub chosen: Option<&'a Id>,
}

struct Drawn<'a> {
    id: Option<&'a Id>,
    name: &'a str,
    rect: Rect,
}

struct Line<'a> {
    id: &'a Id,
    from: Pos2,
    to: Pos2,
    said: Option<Rect>,
    told: Option<Told>,
}

struct Told {
    said: String,
    size: f32,
    colour: Color32,
}

impl Default for Canvas {
    fn default() -> Self {
        Self {
            pan: Vec2::ZERO,
            zoom: 1.0,
            fitted_in: None,
            is_following: true,
            shown_in: Rect::ZERO,
        }
    }
}

impl Canvas {
    fn shown(&self, at: [f32; 2]) -> Pos2 {
        self.shown_in.min + self.pan + Vec2::from(at) * self.zoom
    }

    fn meant(&self, at: Pos2) -> [f32; 2] {
        ((at - self.shown_in.min - self.pan) / self.zoom).into()
    }

    pub fn middle(&self) -> [f32; 2] {
        self.meant(self.shown_in.center())
    }

    fn frames(&mut self, shown_in: Rect, bounds: Rect) {
        self.shown_in = shown_in;

        let is_resized = self
            .fitted_in
            .is_none_or(|size| (size - shown_in.size()).abs().max_elem() > RESIZED_BY);

        if is_resized && (self.is_following || self.fitted_in.is_none()) {
            self.fits(bounds);
        }
    }

    fn fits(&mut self, bounds: Rect) {
        let room = self.shown_in.size() - Vec2::splat(MARGIN * 2.0);
        let zoom = (room.x / bounds.width().max(1.0))
            .min(room.y / bounds.height().max(1.0))
            .clamp(READABLE_ZOOM, MOST_FITTED_ZOOM);

        let mut pan = self.shown_in.size() * 0.5 - bounds.center().to_vec2() * zoom;

        if bounds.width() * zoom > room.x {
            pan.x = MARGIN - bounds.min.x * zoom;
        }

        if bounds.height() * zoom > room.y {
            pan.y = MARGIN - bounds.min.y * zoom;
        }

        self.zoom = zoom;
        self.pan = pan;
        self.fitted_in = Some(self.shown_in.size());
        self.is_following = true;
    }

    fn zooms(&mut self, ui: &Ui) {
        let Some(pointer) = ui.input(|input| input.pointer.hover_pos()) else {
            return;
        };
        let scrolled = ui.input(|input| input.smooth_scroll_delta().y);

        self.zoomed_by(pointer, scrolled);
    }

    fn zoomed_by(&mut self, pointer: Pos2, scrolled: f32) {
        if scrolled == 0.0 || !self.shown_in.contains(pointer) {
            return;
        }

        let zoom =
            (self.zoom * (scrolled * ZOOM_A_POINT_SCROLLED).exp()).clamp(LEAST_ZOOM, MOST_ZOOM);
        let under = pointer - self.shown_in.min;

        self.pan = under - (under - self.pan) * (zoom / self.zoom);
        self.zoom = zoom;
        self.is_following = false;
    }

    fn box_at(&self, at: [f32; 2]) -> Rect {
        Rect::from_min_size(self.shown(at), BOX * self.zoom)
    }

    const fn type_of(&self, size: f32) -> Option<f32> {
        let sized = size * self.zoom;

        if sized < SMALLEST_TYPE {
            None
        } else {
            Some(sized)
        }
    }
}

pub fn words(ui: &Ui, rect: Rect, said: &str, size: f32, colour: Color32) {
    if !rect.is_positive() {
        return;
    }

    let galley = WidgetText::from(RichText::new(said).size(size)).into_galley(
        ui,
        Some(TextWrapMode::Truncate),
        rect.width(),
        TextStyle::Body,
    );
    let start = egui::Align2::LEFT_CENTER
        .align_size_within_rect(galley.size(), rect)
        .min;

    ui.painter_at(rect).galley(start, galley, colour);
}

pub fn width_of(ui: &Ui, said: &str, size: f32) -> f32 {
    WidgetText::from(RichText::new(said).size(size))
        .into_galley(
            ui,
            Some(TextWrapMode::Extend),
            f32::INFINITY,
            TextStyle::Body,
        )
        .size()
        .x
}

fn words_within(ui: &Ui, rect: Rect, clip: Rect, said: &str, size: f32, colour: Color32) {
    if clip.expand(WHOLLY_WITHIN).contains_rect(rect) {
        words(ui, rect, said, size, colour);
    }
}

fn tells(ui: &Ui, rect: Rect, clip: Rect, told: &Told) {
    ui.painter()
        .rect_filled(within(rect, clip), look::ROUND, look::PANEL);

    words_within(
        ui,
        rect.shrink2(vec2(look::SMALL, 0.0)),
        clip,
        &told.said,
        told.size,
        told.colour,
    );
}

fn edge_of(rect: Rect, through: Pos2, toward: Vec2) -> Pos2 {
    if !rect.contains(through) || toward == Vec2::ZERO {
        return through;
    }

    let leaves = |from: f32, least: f32, most: f32, by: f32| {
        if by > 0.0 {
            (most - from) / by
        } else if by < 0.0 {
            (least - from) / by
        } else {
            f32::INFINITY
        }
    };

    let along = leaves(through.x, rect.min.x, rect.max.x, toward.x)
        .min(leaves(through.y, rect.min.y, rect.max.y, toward.y));

    through + toward * along
}

fn ends(from: Rect, to: Rect, offset: f32) -> (Pos2, Pos2) {
    let along = (to.center() - from.center()).normalized();
    let across = along.rot90() * offset;

    (
        edge_of(from, from.center() + across, along),
        edge_of(to, to.center() + across, -along),
    )
}

fn arrow(ui: &Ui, clip: Rect, [from, to]: [Pos2; 2], stroke: Stroke) {
    let painter = ui.painter_at(clip);
    let along = (to - from).normalized();
    let across = along.rot90() * ARROW * 0.5;
    let back = to - along * ARROW;

    painter.line_segment([from, back], stroke);
    painter.add(Shape::convex_polygon(
        vec![to, back + across, back - across],
        stroke.color,
        Stroke::NONE,
    ));
}

fn distance_to(point: Pos2, [from, to]: [Pos2; 2]) -> f32 {
    let along = to - from;
    let share = ((point - from).dot(along) / along.length_sq().max(f32::EPSILON)).clamp(0.0, 1.0);

    point.distance(from + along * share)
}

pub fn said_of(way: &Way) -> String {
    let mut said = Vec::new();

    if !way.when.is_empty() {
        said.push(way.when.clone());
    }

    if way.ended {
        said.push("at its end".to_owned());
    }

    if !way.marked.is_empty() {
        said.push(format!("at {}", way.marked));
    }

    said.join(", ")
}

fn plays_said(chart: &Chart, plays: &str) -> String {
    match chart.opens(plays) {
        Some(Opened::Graph(_)) => format!("graph {plays}"),
        Some(Opened::Space(_)) => format!("space {plays}"),
        Some(Opened::Repertoire(_)) => format!("repertoire {plays}"),
        None if plays.is_empty() => "plays nothing".to_owned(),
        None => plays.to_owned(),
    }
}

fn bounds_of(boxes: &[Boxed<'_>], any: Option<[f32; 2]>) -> Rect {
    boxes
        .iter()
        .map(|boxed| boxed.at)
        .chain(any)
        .map(|at| Rect::from_min_size(Pos2::from(at), BOX))
        .reduce(|one, other| one.union(other))
        .unwrap_or(Rect::from_min_size(Pos2::ZERO, BOX))
}

fn any_at(seen: &Seen<'_>, boxes: &[Boxed<'_>]) -> Option<[f32; 2]> {
    let has_any = seen
        .chart
        .ways_of(seen.graph)
        .any(|(_, way)| way.from.is_empty());
    let least = boxes
        .iter()
        .map(|boxed| boxed.at)
        .reduce(|one, other| [one[0].min(other[0]), one[1].min(other[1])])
        .unwrap_or_default();

    has_any.then_some([least[0] - ACROSS_A_GRID, least[1]])
}

pub fn graph(
    ui: &mut Ui,
    seen: &Seen<'_>,
    canvas: &mut Canvas,
    held: &mut Option<Held>,
) -> Vec<Asked> {
    let rect = ui.max_rect();
    let mut asked = Vec::new();

    let boxes = seen.chart.boxes(seen.graph);
    let any = any_at(seen, &boxes);

    canvas.frames(rect, bounds_of(&boxes, any));

    let background = ui.interact(rect, ui.scope_id().with("canvas"), Sense::click_and_drag());

    canvas.zooms(ui);

    let pointer = ui.input(|input| input.pointer.interact_pos());
    let drawn: Vec<Drawn<'_>> = boxes
        .iter()
        .map(|boxed| Drawn {
            id: Some(boxed.id),
            name: &boxed.state.name,
            rect: canvas.box_at(boxed.at),
        })
        .chain(any.map(|at| Drawn {
            id: None,
            name: "",
            rect: canvas.box_at(at),
        }))
        .collect();

    let lines = ways(ui, seen, canvas, &drawn, rect);

    for (boxed, shown) in boxes.iter().zip(&drawn) {
        asked.extend(state(ui, seen, canvas, boxed, shown.rect, &drawn, held));
    }

    if let Some(at) = any {
        any_state(ui, canvas, canvas.box_at(at), rect);
    }

    for line in &lines {
        if let (Some(said), Some(told)) = (line.said, &line.told) {
            tells(ui, said, rect, told);
        }
    }

    let ports: Vec<Response> = boxes
        .iter()
        .zip(&drawn)
        .map(|(boxed, shown)| port(ui, canvas, boxed, shown.rect, rect))
        .collect();

    for (boxed, port) in boxes.iter().zip(&ports) {
        if port.drag_started() {
            *held = Some(Held::Way {
                from: boxed.state.name.clone(),
            });
        }
    }

    if let Some(Held::Way { from }) = held.clone() {
        let start = drawn
            .iter()
            .find(|shown| shown.id.is_some() && shown.name == from)
            .map(|shown| shown.rect.right_center());

        if let (Some(start), Some(pointer)) = (start, pointer) {
            arrow(
                ui,
                rect,
                [start, pointer],
                Stroke::new(look::RULE, look::ACCENT),
            );
        }

        if ports.iter().all(|port| !port.dragged()) {
            let to = pointer.and_then(|pointer| {
                drawn
                    .iter()
                    .find(|shown| shown.id.is_some() && shown.rect.contains(pointer))
            });

            if let Some(to) = to {
                asked.push(Asked::DrawsAWay {
                    from,
                    to: to.name.to_owned(),
                });
            }

            *held = None;
        }
    }

    if background.clicked() {
        let near = pointer.and_then(|pointer| {
            lines.iter().find(|line| {
                line.said.is_some_and(|said| said.contains(pointer))
                    || distance_to(pointer, [line.from, line.to]) < NEAR_A_LINE
            })
        });

        asked.push(near.map_or(Asked::ChooseNothing, |line| Asked::Choose(line.id.clone())));
    }

    if background.drag_started()
        && let Some(from) = pointer
    {
        canvas.is_following = false;
        *held = Some(Held::Pans {
            pan: canvas.pan,
            from,
        });
    }

    if let (Some(Held::Pans { pan, from }), Some(pointer)) = (held.as_ref(), pointer) {
        canvas.pan = *pan + (pointer - *from);
    }

    if background.drag_stopped() && matches!(held, Some(Held::Pans { .. })) {
        *held = None;
    }

    if background.secondary_clicked()
        && let Some(at) = pointer
    {
        ui.data_mut(|data| data.insert_temp(ui.scope_id().with("menu at"), at));
    }

    background.context_menu(|ui| {
        let at = ui
            .data(|data| data.get_temp::<Pos2>(ui.scope_id().with("menu at")))
            .unwrap_or(rect.center());

        if ui.button("Make a state here").clicked() {
            asked.push(Asked::MakeAState(canvas.meant(at)));
        }

        look::submenu(ui, "Make a way from any state to", |ui| {
            for boxed in &boxes {
                if ui.button(&boxed.state.name).clicked() {
                    asked.push(Asked::DrawsAWay {
                        from: String::new(),
                        to: boxed.state.name.clone(),
                    });
                }
            }
        });
    });

    if seen
        .chosen
        .is_some_and(|chosen| lines.iter().any(|line| line.id == chosen))
        && ui.input(|input| input.key_pressed(Key::Delete))
        && background.hovered()
        && let Some(chosen) = seen.chosen
    {
        asked.push(Asked::DeletesAWay(chosen.clone()));
    }

    asked
}

fn ways<'a>(
    ui: &Ui,
    seen: &Seen<'a>,
    canvas: &Canvas,
    drawn: &[Drawn<'_>],
    clip: Rect,
) -> Vec<Line<'a>> {
    let rect_of = |name: &str| {
        drawn
            .iter()
            .find(|shown| shown.id.is_some() == !name.is_empty() && shown.name == name)
            .map(|shown| shown.rect)
    };
    let ways: Vec<&(Id, Way)> = seen.chart.ways_of(seen.graph).collect();
    let mut lines = Vec::new();

    for (id, way) in &ways {
        let (Some(from), Some(to)) = (rect_of(&way.from), rect_of(&way.to)) else {
            continue;
        };
        let alike: Vec<&Id> = ways
            .iter()
            .filter(|(_, other)| other.from == way.from && other.to == way.to)
            .map(|(id, _)| id)
            .collect();
        let nth = alike
            .iter()
            .position(|other| *other == id)
            .unwrap_or_default();
        let offset = APART * canvas.zoom * (nth as f32 + 0.5);
        let is_paired = ways.iter().any(|(other_id, other)| {
            other_id != id
                && ((other.from == way.from && other.to == way.to)
                    || (other.from == way.to && other.to == way.from))
        });

        let is_chosen = seen.chosen == Some(id);
        let switching = seen
            .switching
            .filter(|(switching, _)| *switching == way)
            .map(|(_, share)| share);

        let colour = if is_chosen {
            look::ACCENT
        } else if switching.is_some() {
            look::SUCCESS
        } else {
            look::DIM
        };
        let stroke = Stroke::new(look::RULE * canvas.zoom.clamp(0.5, 1.0), colour);

        let [start, end] = if from == to {
            let top = from.center_top();
            let round = LOOP * canvas.zoom;

            ui.painter_at(clip)
                .circle_stroke(top - vec2(0.0, round * 0.5), round, stroke);

            [top - vec2(round, round), top + vec2(round, -round)]
        } else {
            let (start, end) = ends(from, to, offset);

            arrow(ui, clip, [start, end], stroke);

            [start, end]
        };

        if let Some(share) = switching {
            let at = start.lerp(end, share.clamp(0.0, 1.0));

            ui.painter_at(clip)
                .circle_filled(at, PORT * canvas.zoom.max(0.5), look::SUCCESS);
        }

        let said = said_of(way);
        let mut told = None;

        let label = canvas
            .type_of(look::SMALL_TYPE)
            .filter(|_| !said.is_empty())
            .map(|size| {
                let widest = WIDEST_CONDITION * canvas.zoom;
                let galley = ui.painter().layout_no_wrap(
                    said.clone(),
                    egui::FontId::proportional(size),
                    colour,
                );

                let wide = galley.size().x.min(widest) + look::SMALL * 2.0;
                let high = size + look::SMALL;
                let aside = if is_paired {
                    (end - start).normalized().rot90() * (high * 0.5 + look::TIGHT)
                } else {
                    Vec2::ZERO
                };
                let middle = start.lerp(end, 0.5) + aside;

                told = Some(Told {
                    said: said.clone(),
                    size,
                    colour: if is_chosen { look::ACCENT } else { look::QUIET },
                });

                Rect::from_center_size(middle, vec2(wide, high))
            });

        lines.push(Line {
            id,
            from: start,
            to: end,
            said: label,
            told,
        });
    }

    lines
}

fn state(
    ui: &mut Ui,
    seen: &Seen<'_>,
    canvas: &Canvas,
    boxed: &Boxed<'_>,
    rect: Rect,
    drawn: &[Drawn<'_>],
    held: &mut Option<Held>,
) -> Vec<Asked> {
    let clip = canvas.shown_in;
    let mut asked = Vec::new();
    let id = boxed.id;

    let seen_of_it = within(rect, clip);
    let response = ui.interact(
        seen_of_it,
        ui.scope_id().with(("state", id)),
        Sense::click_and_drag(),
    );

    look::named(ui, &response, &boxed.state.name);

    let is_chosen = seen.chosen == Some(id);
    let is_current = seen.current == Some(boxed.state.name.as_str());
    let opens = seen.chart.opens(&boxed.state.plays);
    let painter = ui.painter_at(clip);

    let fill = if is_chosen {
        look::CHOSEN
    } else if response.hovered() {
        look::HOVERED
    } else {
        look::RAISED
    };

    if matches!(opens, Some(Opened::Graph(_))) {
        let behind = rect.translate(Vec2::splat(STACKED * canvas.zoom));

        painter.rect(
            behind,
            look::ROUND,
            look::PRESSED,
            look::hairline(ui.ctx(), look::BORDER),
            StrokeKind::Inside,
        );
    }

    painter.rect_filled(rect, look::ROUND, fill);

    let edge = if is_chosen {
        Some(Stroke::new(look::RULE, look::ACCENT))
    } else if is_current {
        Some(Stroke::new(look::RULE, look::SUCCESS))
    } else {
        None
    };

    if let Some(edge) = edge {
        painter.rect_stroke(rect, look::ROUND, edge, StrokeKind::Inside);
    }

    if is_current && is_chosen {
        painter.rect_stroke(
            rect.shrink(look::RULE * 1.5),
            look::ROUND,
            Stroke::new(look::RULE * 0.5, look::SUCCESS),
            StrokeKind::Inside,
        );
    }

    if seen.chart.entry(seen.graph) == Some(id) {
        let left = rect.left_center();
        let begins = left - vec2(ENTRY * canvas.zoom, 0.0);

        painter.circle_filled(begins, 3.0 * canvas.zoom.max(0.5), look::QUIET);
        painter.line_segment([begins, left], Stroke::new(look::RULE * 0.5, look::QUIET));
    }

    let inner = rect.shrink2(vec2(look::PAD * canvas.zoom, look::SMALL * canvas.zoom));
    let [above, below] = [
        inner.with_max_y(inner.center().y),
        inner.with_min_y(inner.center().y),
    ];

    if let Some(size) = canvas.type_of(look::BODY) {
        words_within(
            ui,
            above.translate(vec2(0.0, SAID_UNDER * canvas.zoom * 0.25)),
            clip,
            &boxed.state.name,
            size,
            if is_chosen { look::BRIGHT } else { look::TEXT },
        );
    }

    if let Some(size) = canvas.type_of(look::SMALL_TYPE) {
        words_within(
            ui,
            below,
            clip,
            &plays_said(seen.chart, &boxed.state.plays),
            size,
            look::DIM,
        );
    }

    if response.clicked() {
        asked.push(Asked::Choose(id.clone()));
    }

    if response.double_clicked()
        && let Some(opens) = &opens
    {
        asked.push(Asked::Open(opens.clone()));
    }

    if response.drag_started()
        && let Some(from) = response.interact_pointer_pos()
    {
        *held = Some(Held::State {
            id: id.clone(),
            at: boxed.at,
            from,
        });
        asked.push(Asked::Choose(id.clone()));
    }

    if let Some(Held::State {
        id: held_id,
        at,
        from,
    }) = held.as_ref()
        && held_id == id
    {
        if ui.input(|input| input.key_pressed(Key::Escape)) {
            asked.push(Asked::GivesUp);
            *held = None;
        } else if let Some(pointer) = ui.input(|input| input.pointer.interact_pos()) {
            let by = (pointer - *from) / canvas.zoom;

            asked.push(Asked::Moves(id.clone(), [at[0] + by.x, at[1] + by.y]));
        }
    }

    if response.drag_stopped() && matches!(held, Some(Held::State { .. })) {
        *held = None;
    }

    response.context_menu(|ui| {
        if let Some(opens) = &opens
            && ui.button("Open").clicked()
        {
            asked.push(Asked::Open(opens.clone()));
        }

        if ui.button("Begin here").clicked() {
            asked.push(Asked::Begins(id.clone()));
        }

        look::submenu(ui, "Make a way to", |ui| {
            for other in drawn.iter().filter(|other| other.id.is_some()) {
                if ui.button(other.name).clicked() {
                    asked.push(Asked::DrawsAWay {
                        from: boxed.state.name.clone(),
                        to: other.name.to_owned(),
                    });
                }
            }
        });

        if ui.button("Delete").clicked() {
            asked.push(Asked::Deletes(id.clone()));
        }
    });

    asked
}

fn any_state(ui: &Ui, canvas: &Canvas, rect: Rect, clip: Rect) {
    let painter = ui.painter_at(clip);

    painter.rect(
        rect,
        look::ROUND,
        Color32::TRANSPARENT,
        look::hairline(ui.ctx(), look::BORDER),
        StrokeKind::Inside,
    );

    if let Some(size) = canvas.type_of(look::BODY) {
        words_within(
            ui,
            rect.shrink2(vec2(look::PAD * canvas.zoom, 0.0)),
            clip,
            ANY_STATE,
            size,
            look::QUIET,
        );
    }
}

fn port(ui: &mut Ui, canvas: &Canvas, boxed: &Boxed<'_>, rect: Rect, clip: Rect) -> Response {
    let at = rect.right_center();
    let round = PORT * canvas.zoom.max(0.6);

    let grip = Rect::from_center_size(at, Vec2::splat(round * 3.0));

    let response = ui.interact(
        within(grip, clip),
        ui.scope_id().with(("port", boxed.id)),
        Sense::drag(),
    );
    let colour = if response.hovered() || response.dragged() {
        look::ACCENT
    } else {
        look::BORDER
    };

    if clip.contains(at) {
        ui.painter_at(clip).circle(
            at,
            round,
            look::PANEL,
            Stroke::new(look::RULE * 0.5, colour),
        );
    }

    response
        .on_hover_cursor(egui::CursorIcon::Crosshair)
        .on_hover_text("Draw a way from here to another state")
}

#[cfg(test)]
mod tests;
