use egui::{
    Color32, CursorIcon, FontId, Painter, PointerButton, Pos2, Rect, Response, Sense, Shape,
    Stroke, StrokeKind, Ui, pos2, vec2,
};
use laurus_scene::{Id, Key, Keyed, Keys, Onward};

use super::{
    Held, NEAR_AN_EDGE, SMOOTHS, Timeline, icon_of, laying::adds, sets_a_key, stepping::spots,
    whole,
};
use crate::{
    along::Scale,
    aloud,
    bench::Bench,
    look,
    panels::{
        levels,
        tree::chosen_menu,
        viewport::{Sight, colour_around},
    },
    timing::{
        self, Bar, Edge, Ends, KeyOfALane, Played, Row, Track, begins_of, chosen_on_it, puts_a_key,
    },
};

pub const PITCH: f32 = 20.0;
const RINGING: f32 = 1.5;
const RUNNING_INTO: f32 = 2.5;
const INSET: f32 = 1.0;
const HALF_A_KEY: f32 = 5.0;
const HALF_A_CHOSEN_KEY: f32 = 6.0;
const NEAR_A_KEY: f32 = 7.0;
const WIDEST_PROMPT: f32 = 120.0;
const NARROWEST_NAMED: f32 = 20.0;
const ROOM_FOR_EDGES: f32 = 18.0;
const POINTS_BETWEEN_SAMPLES: f32 = 3.0;
const UNDER_A_CURVE: f32 = 4.0;
const TRACKS: &str = "Tracks of the cutscene";
const NO_KEYS: &str = "No keys yet";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Under<'a> {
    Bar(&'a Bar, Option<Edge>),
    Key(&'a Id, &'a Keys, usize),
    Row(&'a Row),
    Nothing,
}

#[derive(Clone, Debug, PartialEq)]
enum Menu {
    OfABar,
    OfAKey(Id, usize),
    ToAdd(f64),
}

pub fn placed(
    timeline: &timing::Timeline,
    from: Pos2,
    width: f32,
) -> impl Iterator<Item = (&Row, Rect)> {
    timeline.rows.iter().scan(from.y, move |top, row| {
        let high = f32::from(row.deep()) * PITCH;
        let rect = Rect::from_min_size(pos2(from.x, *top), vec2(width, high));

        *top += high;

        Some((row, rect))
    })
}

pub fn bar_in(bar: &Bar, scale: Scale, lane: Rect) -> Rect {
    let top = lane.top() + f32::from(bar.depth) * PITCH + INSET;
    let from = scale.at(bar.from);
    let to = if bar.ends == Ends::AtOnce {
        from + WIDEST_PROMPT
    } else {
        scale.at(bar.to).max(from + look::SMALL)
    };

    Rect::from_min_max(pos2(from, top), pos2(to, top + PITCH - 2.0 * INSET))
}

fn edge_at(bar: &Bar, rect: Rect, x: f32) -> Option<Edge> {
    let is_near = |edge: f32| (edge - x).abs() <= NEAR_AN_EDGE;

    if rect.width() < ROOM_FOR_EDGES {
        return None;
    }

    if bar.has_an_end_to_trim() && is_near(rect.right()) {
        Some(Edge::Ends)
    } else if bar.ends == Ends::ByItself && is_near(rect.left()) {
        Some(Edge::Begins)
    } else {
        None
    }
}

fn under<'a>(
    timeline: &'a timing::Timeline,
    scale: Scale,
    (rows, width): (Pos2, f32),
    pointer: Pos2,
) -> Under<'a> {
    let Some((row, lane)) =
        placed(timeline, rows, width).find(|(_, lane)| lane.y_range().contains(pointer.y))
    else {
        return Under::Nothing;
    };

    if let (Track::Lane(id), Ok(keys)) = (&row.track, &row.keys) {
        let near = keys
            .iter()
            .enumerate()
            .map(|(at, key)| (at, (scale.at(key.at) - pointer.x).abs()))
            .filter(|(_, away)| *away <= NEAR_A_KEY)
            .min_by(|(_, one), (_, other)| one.total_cmp(other));

        return near.map_or(Under::Row(row), |(key, _)| Under::Key(id, keys, key));
    }

    row.bars
        .iter()
        .rev()
        .find_map(|bar| {
            let rect = bar_in(bar, scale, lane);

            rect.contains(pointer)
                .then(|| Under::Bar(bar, edge_at(bar, rect, pointer.x)))
        })
        .unwrap_or(Under::Row(row))
}

impl Timeline {
    pub(super) fn tracks(
        &mut self,
        ui: &mut Ui,
        bench: &mut Bench,
        timeline: &timing::Timeline,
        (scale, labels, shown_in): (Scale, f32, Rect),
        sight: Option<&Sight<'_>>,
    ) {
        let high = timeline
            .rows
            .iter()
            .map(|row| f32::from(row.deep()) * PITCH)
            .sum::<f32>()
            .max(shown_in.height());
        let (all, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
        let (said_in, drawn_in) = all.split_left_right_at_x(all.left() + labels);
        let rows = (drawn_in.min, drawn_in.width());

        let stop = aloud::stop(ui, drawn_in, "stop", TRACKS);
        let named = ui.interact(said_in, ui.scope_id().with("names"), Sense::CLICK);
        let drawn = ui.interact(
            drawn_in,
            ui.scope_id().with("drawn"),
            Sense::CLICK | Sense::DRAG,
        );
        let pointer = ui.input(|input| input.pointer.interact_pos());

        let pointed = pointer
            .filter(|_| drawn.contains_pointer() && self.held.is_none())
            .map_or(Under::Nothing, |at| under(timeline, scale, rows, at));

        if drawn.clicked() || drawn.drag_started() {
            aloud::is_pressed_into(&stop);
        }

        self.is_gone_through |= stop.has_focus();
        past_the_end(ui, drawn_in, scale, timeline.lasts);

        for (row, within) in placed(timeline, said_in.min, said_in.width()) {
            labelled(ui, bench, (row, within), &named);
        }

        for (row, lane) in placed(timeline, rows.0, rows.1) {
            if ui.is_rect_visible(lane) {
                painted(ui, bench, (row, lane), scale, &pointed);
            }

            look::rule_under(ui, lane.with_min_x(all.left()));
        }

        ui.painter().vline(
            drawn_in.left(),
            all.y_range(),
            look::hairline(ui.ctx(), look::UNDER_ALL),
        );

        if timeline.rows.is_empty() {
            look::said_in(
                ui,
                Rect::from_min_size(drawn_in.min, vec2(drawn_in.width(), look::SECTION))
                    .shrink2(vec2(look::PAD, 0.0)),
                "Nothing on it yet. Add a shot, an act, a line or a lane with +",
                look::DIM,
                FontId::proportional(look::BODY),
            );
        }

        if named.clicked()
            && let Some(at) = named.interact_pointer_pos()
            && let Some((row, _)) = placed(timeline, said_in.min, said_in.width())
                .find(|(_, rect)| rect.y_range().contains(at.y))
        {
            chooses_a_row(bench, row);
        }

        if named.contains_pointer() {
            let scrolled = ui.input(|input| input.smooth_scroll_delta().y);

            ui.scroll_with_delta(vec2(0.0, scrolled));
        }

        if let Some(at) = pointer {
            if self.held.is_none() {
                shows_the_cursor(ui, &pointed);
            }

            self.takes_a_press(ui, bench, timeline, &drawn, (pointed, scale, at));

            if drawn.contains_pointer() && self.held.is_none() {
                self.zooms(ui, scale, whole(timeline), at.x);
            }
        }

        if let Some(Held::Pans) = self.held {
            let by = ui.input(|input| input.pointer.delta().y);

            ui.set_cursor_icon(CursorIcon::Grabbing);
            ui.scroll_with_delta(vec2(0.0, by));
        }

        self.menus(ui, bench, timeline, &drawn, (pointed, scale), sight);
        self.steps(
            ui,
            bench,
            &stop,
            timeline,
            &spots(timeline, scale, drawn_in),
        );
        aloud::ring(ui, &stop, shown_in.intersect(drawn_in));

        if let Some(told) = told_of(&pointed).filter(|_| !drawn.dragged()) {
            drawn.on_hover_text_at_pointer(told);
        }
    }

    fn takes_a_press(
        &mut self,
        ui: &Ui,
        bench: &mut Bench,
        timeline: &timing::Timeline,
        drawn: &Response,
        (pointed, scale, at): (Under<'_>, Scale, Pos2),
    ) {
        let (pressed, adds) = ui.input(|input| {
            (
                input.pointer.primary_pressed(),
                input.modifiers.command || input.modifiers.shift,
            )
        });
        let seconds = scale.seconds(at.x);

        if drawn.double_clicked() {
            self.held = None;

            match pointed {
                Under::Row(Row {
                    track: Track::Lane(lane),
                    keys: Ok(_),
                    ..
                }) => {
                    let to = self.settled(ui, timeline, (seconds, scale), |_, _| false);

                    sets_a_key(bench, timeline, lane, to.clamp(0.0, timeline.lasts));
                }

                Under::Row(_) | Under::Nothing => self.across = None,
                Under::Bar(..) | Under::Key(..) => {}
            }

            return;
        }

        if drawn.clicked()
            && !adds
            && let Under::Bar(bar, _) = pointed
        {
            bench.choose(&bar.id, false);
        }

        if !pressed || !drawn.is_pointer_button_down_on() {
            return;
        }

        self.held = Some(match pointed {
            Under::Bar(bar, edge) => {
                if adds || !bench.chosen.contains(&bar.id) {
                    bench.choose(&bar.id, adds);
                }

                match edge {
                    Some(edge) => Held::Edge {
                        bar: bar.clone(),
                        edge,
                        from: seconds,
                    },

                    None => Held::Bars {
                        grabbed: bar.from,
                        from: seconds,
                        stood: bench.document.as_ref().map_or_else(Vec::new, |document| {
                            begins_of(document, chosen_on_it(timeline, &bench.chosen))
                        }),
                    },
                }
            }

            Under::Key(lane, keys, key) => {
                let at = keys.get(key).map_or(seconds, |key| key.at);

                bench.chooses_a_key(KeyOfALane::new(lane, at));

                Held::Key {
                    lane: lane.clone(),
                    keys: keys.clone(),
                    key,
                    from: seconds,
                }
            }

            Under::Row(_) | Under::Nothing => Held::Pans,
        });
    }

    fn menus(
        &self,
        ui: &Ui,
        bench: &mut Bench,
        timeline: &timing::Timeline,
        drawn: &Response,
        (pointed, scale): (Under<'_>, Scale),
        sight: Option<&Sight<'_>>,
    ) {
        let kept = ui.scope_id().with("menu of");

        if ui.input(|input| input.pointer.button_pressed(PointerButton::Secondary))
            && drawn.contains_pointer()
            && let Some(at) = ui.input(|input| input.pointer.interact_pos())
        {
            let menu = match pointed {
                Under::Bar(bar, _) => {
                    if !bench.chosen.contains(&bar.id) {
                        bench.choose(&bar.id, false);
                    }

                    Menu::OfABar
                }

                Under::Key(lane, keys, key) => {
                    let at = keys.get(key).map_or(0.0, |key| key.at);

                    bench.chooses_a_key(KeyOfALane::new(lane, at));

                    Menu::OfAKey(lane.clone(), key)
                }

                Under::Row(_) | Under::Nothing => {
                    Menu::ToAdd(scale.seconds(at.x).clamp(0.0, timeline.lasts))
                }
            };

            ui.data_mut(|data| data.insert_temp(kept, menu));
        }

        drawn.context_menu(|ui| {
            ui.set_min_width(150.0);

            match ui.data(|data| data.get_temp::<Menu>(kept)) {
                Some(Menu::OfABar) => chosen_menu(ui, bench),
                Some(Menu::OfAKey(lane, key)) => key_menu(ui, bench, timeline, &lane, key),

                Some(Menu::ToAdd(at)) => {
                    if let Some(add) = adds(ui, bench, timeline, sight) {
                        add.does(bench, timeline, at);
                    }
                }

                None => {}
            }
        });
    }
}

fn key_menu(ui: &mut Ui, bench: &mut Bench, timeline: &timing::Timeline, lane: &Id, key: usize) {
    let Some(keys) = timeline.keys_of(lane) else {
        return;
    };
    let Some(held) = keys.get(key) else {
        return;
    };

    for way in held.goes.ways() {
        if ui
            .selectable_label(held.goes == way, said_of_a_way(way))
            .clicked()
            && let Some(document) = &mut bench.document
        {
            puts_a_key(
                document,
                lane,
                keys,
                Key {
                    goes: way,
                    ..held.clone()
                },
                None,
            );
        }
    }

    if ui.button(SMOOTHS).clicked() {
        bench.smooths_the_chosen_key();
    }

    ui.separator();

    if ui
        .add(egui::Button::new("Remove key").shortcut_text("Del"))
        .clicked()
    {
        bench.removes_the_chosen_key();
    }
}

pub fn said_of_a_way(way: Onward) -> &'static str {
    match way.name() {
        "hold" => "Hold until the next",
        "in" => "Ease in",
        "out" => "Ease out",
        "in-out" => "Ease in and out",
        "bend" => "Bend",
        _ => "Straight to the next",
    }
}

fn chooses_a_row(bench: &mut Bench, row: &Row) {
    let of = match &row.track {
        Track::Lane(lane) => Some(lane.clone()),
        Track::Acts(of) | Track::Cues(of) => Id::new(of),
        Track::Shots | Track::Lines | Track::Prompts => None,
    };
    let is_there = of.filter(|id| {
        bench
            .document
            .as_ref()
            .is_some_and(|document| document.scene().entities.contains_key(id))
    });

    if let Some(id) = is_there {
        bench.choose(&id, false);
        bench.scrolls_to_the_foremost = true;
    }
}

fn shows_the_cursor(ui: &Ui, pointed: &Under<'_>) {
    let icon = match pointed {
        Under::Bar(_, Some(_)) => CursorIcon::ResizeHorizontal,
        Under::Bar(_, None) | Under::Key(..) => CursorIcon::Grab,
        Under::Row(_) | Under::Nothing => return,
    };

    ui.set_cursor_icon(icon);
}

fn valued(is: &Keyed) -> String {
    let said = |number: f64| egui::emath::format_with_decimals_in_range(number, 0..=3);

    match is {
        Keyed::Flag(flag) => flag.to_string(),
        Keyed::Number(number) => said(*number),
        Keyed::Three(three) => three.map(said).join(", "),
        Keyed::Text(text) if text.is_empty() => "nothing".to_owned(),
        Keyed::Text(text) => text.to_string(),
    }
}

pub fn told_of(pointed: &Under<'_>) -> Option<String> {
    match pointed {
        Under::Bar(bar, _) => Some(match bar.ends {
            Ends::AtOnce => format!("{}\nat {}", bar.named, super::told(bar.from)),
            _ => format!(
                "{}\n{} to {}{}",
                bar.named,
                super::told(bar.from),
                super::told(bar.to),
                said_of_its_ringing(bar)
            ),
        }),

        Under::Key(_, keys, key) => keys.get(*key).map(|key| {
            format!(
                "{}\nat {}, {}",
                valued(&key.is),
                super::told(key.at),
                said_of_a_way(key.goes).to_lowercase()
            )
        }),

        Under::Row(row) => row.keys.as_ref().err().map(ToString::to_string),
        Under::Nothing => None,
    }
}

fn said_of_its_ringing(bar: &Bar) -> String {
    let Some(rings) = &bar.rings else {
        return String::new();
    };

    let past = if rings.past > 0.0 {
        format!("\nrings {:.1} s past its cue", rings.past)
    } else {
        String::new()
    };
    let into = rings
        .runs_into
        .as_ref()
        .map(|next| format!("\nruns into {next}"))
        .unwrap_or_default();

    format!("{past}{into}")
}

fn rung(ui: &Ui, row: &Row, lane: Rect, scale: Scale) {
    let paint = ui.painter().with_clip_rect(lane.intersect(ui.clip_rect()));

    for bar in &row.bars {
        let Some(rings) = &bar.rings else {
            continue;
        };
        let rect = bar_in(bar, scale, lane);

        let (from, colour, width) = match rings.runs_into {
            Some(_) => (rect.left(), look::WARNING, RUNNING_INTO),
            None => (rect.right(), look::DIM, RINGING),
        };

        paint.hline(
            from..=scale.at(rings.until),
            rect.bottom() - width * 0.5,
            Stroke::new(width, colour),
        );
    }
}

pub fn past_the_end(ui: &Ui, rect: Rect, scale: Scale, lasts: f64) {
    let clamped = |at: f64| scale.at(at).clamp(rect.left(), rect.right());

    for past in [
        rect.with_max_x(clamped(0.0)),
        rect.with_min_x(clamped(lasts)),
    ] {
        ui.painter().rect_filled(past, 0.0, look::WINDOW);
    }
}

fn labelled(ui: &Ui, bench: &Bench, (row, within): (&Row, Rect), named: &Response) {
    let is_chosen = match &row.track {
        Track::Lane(lane) => bench.chosen.contains(lane),
        _ => false,
    };
    let is_pointed = named.hover_pos().is_some_and(|at| within.contains(at));

    if is_chosen {
        ui.painter().rect_filled(within, 0.0, look::CHOSEN);
    } else if is_pointed {
        ui.painter().rect_filled(within, 0.0, look::RAISED);
    }

    let first = within.with_max_y(within.top() + PITCH);
    let icon_at = pos2(
        first.left() + look::PAD + look::ICON * 0.5,
        first.center().y,
    );

    let words = first
        .with_min_x(icon_at.x + look::ICON * 0.5 + look::GAP)
        .with_max_x(first.right() - look::SMALL);

    icon_of(&row.track).paint(ui.painter(), icon_at, look::DIM);

    let is_cut_short = look::name(
        ui,
        words,
        &row.named,
        if is_chosen { look::TEXT } else { look::QUIET },
    );

    if is_cut_short && is_pointed {
        named.clone().on_hover_text(&row.named);
    }
}

fn painted(ui: &Ui, bench: &Bench, (row, lane): (&Row, Rect), scale: Scale, pointed: &Under<'_>) {
    for bar in &row.bars {
        let is_pointed = matches!(pointed, Under::Bar(under, _) if under.id == bar.id);

        if bar.ends == Ends::AtOnce {
            told_at(ui, bench, bar, (bar_in(bar, scale, lane), lane), is_pointed);
        } else {
            drawn(
                ui,
                bench,
                bar,
                (bar_in(bar, scale, lane), lane),
                scale,
                is_pointed,
            );
        }
    }

    rung(ui, row, lane, scale);

    let Track::Lane(id) = &row.track else {
        return;
    };

    match &row.keys {
        Ok(keys) if keys.count() > 0 => keyed(ui, bench, (id, keys), lane, scale, pointed),

        said => {
            let (words, colour) = match said {
                Ok(_) => (NO_KEYS.to_owned(), look::DIM),
                Err(why) => (why.to_string(), look::WARNING),
            };

            look::said_in(
                ui,
                lane.shrink2(vec2(look::PAD, 0.0)),
                &words,
                colour,
                FontId::proportional(look::SMALL_TYPE),
            );
        }
    }
}

fn fill_of(bench: &Bench, id: &Id, is_pointed: bool) -> Color32 {
    if is_pointed || bench.chosen.contains(id) {
        look::BORDER
    } else {
        look::CHOSEN
    }
}

fn loud(paint: &Painter, (rect, lane): (Rect, Rect), (from, scale): (f64, Scale), plays: &Played) {
    let seen = rect.intersect(lane).shrink2(vec2(0.0, INSET));

    levels::show(paint, seen, |[begins, ends]| {
        let [begins, ends] = [begins, ends].map(|x| (scale.seconds(x) - from).max(0.0));

        plays.is_as_loud_as(begins, ends)
    });
}

fn drawn(
    ui: &Ui,
    bench: &Bench,
    bar: &Bar,
    (rect, lane): (Rect, Rect),
    scale: Scale,
    is_pointed: bool,
) {
    let hair = look::hair(ui.ctx());
    let clip = lane.expand2(vec2(0.0, INSET));
    let paint = ui.painter().with_clip_rect(clip.intersect(ui.clip_rect()));
    let rect = rect.with_max_x((rect.right() - hair).max(rect.left() + hair));

    if !rect.intersects(lane) {
        return;
    }

    let fill = fill_of(bench, &bar.id, is_pointed);

    paint.rect_filled(rect, look::ROUND, fill);

    if let Some(plays) = &bar.plays {
        loud(&paint, (rect, lane), (bar.from, scale), plays);
    }

    let eased = scale.at(bar.from + bar.eases_over).min(rect.right());

    if eased - rect.left() > look::SMALL {
        paint.line_segment(
            [rect.left_bottom(), pos2(eased, rect.top())],
            look::hairline(ui.ctx(), look::DIM.gamma_multiply(0.6)),
        );
    }

    if bench.chosen.contains(&bar.id) {
        paint.rect_stroke(
            rect,
            look::ROUND,
            Stroke::new(1.0, colour_around(bench, &bar.id)),
            StrokeKind::Inside,
        );
    }

    let words = rect.intersect(lane).shrink2(vec2(look::GAP, 0.0));

    if words.width() >= NARROWEST_NAMED {
        let font = FontId::proportional(look::SMALL_TYPE);

        if bar.plays.is_some() {
            let said = paint.layout_no_wrap(bar.named.clone(), font.clone(), look::TEXT);
            let behind = words
                .with_max_x((words.left() + said.size().x).min(words.right()))
                .expand2(vec2(look::SMALL, -INSET));

            paint.rect_filled(behind, look::NESTED, fill);
        }

        look::said_in(ui, words, &bar.named, look::TEXT, font);
    }
}

fn told_at(ui: &Ui, bench: &Bench, bar: &Bar, (rect, lane): (Rect, Rect), is_pointed: bool) {
    let paint = ui.painter().with_clip_rect(lane.intersect(ui.clip_rect()));
    let is_chosen = bench.chosen.contains(&bar.id);
    let colour = match (is_chosen, is_pointed) {
        (true, _) => colour_around(bench, &bar.id),
        (false, true) => look::BRIGHT,
        (false, false) => look::QUIET,
    };
    let flag = vec![
        rect.left_top(),
        pos2(rect.left() + look::PAD, rect.top() + look::SMALL),
        pos2(rect.left(), rect.top() + look::PAD),
    ];

    paint.vline(
        rect.left(),
        rect.y_range(),
        look::hairline(ui.ctx(), colour),
    );
    paint.add(Shape::convex_polygon(flag, colour, Stroke::NONE));

    let words = rect
        .with_min_x(rect.left() + look::PAD + look::SMALL)
        .intersect(lane);

    if rect.left() >= lane.left() && words.width() >= NARROWEST_NAMED {
        look::said_in(
            ui,
            words,
            &bar.named,
            look::QUIET,
            FontId::proportional(look::SMALL_TYPE),
        );
    }
}

fn heights_of(keys: &Keys) -> Option<[f64; 2]> {
    let mut reach: Option<[f64; 2]> = None;

    for key in keys.iter() {
        let Keyed::Number(number) = key.is else {
            return None;
        };

        reach = Some(reach.map_or([number; 2], |[least, most]| {
            [least.min(number), most.max(number)]
        }));
    }

    reach.filter(|[least, most]| most > least)
}

fn curve(ui: &Ui, keys: &Keys, lane: Rect, scale: Scale) {
    let (Some(first), Some(last)) = (keys.get(0), keys.get(keys.count() - 1)) else {
        return;
    };
    let paint = ui.painter().with_clip_rect(lane.intersect(ui.clip_rect()));
    let stroke = look::hairline(ui.ctx(), look::BORDER);
    let middle = lane.center().y;
    let from = scale.at(first.at).max(lane.left());
    let to = scale.at(last.at).min(lane.right());

    let Some([least, most]) = heights_of(keys) else {
        paint.hline(from..=to, middle, stroke);

        return;
    };
    let within = lane.shrink2(vec2(0.0, UNDER_A_CURVE));
    let samples = ((to - from) / POINTS_BETWEEN_SAMPLES).max(0.0) as usize;

    let along: Vec<Pos2> = (0..=samples)
        .map(|sample| (from + sample as f32 * POINTS_BETWEEN_SAMPLES).min(to))
        .chain([to])
        .filter_map(|x| {
            let Some(Keyed::Number(number)) = keys.at(scale.seconds(x)) else {
                return None;
            };
            let share = ((number - least) / (most - least)) as f32;

            Some(pos2(x, within.bottom() - share * within.height()))
        })
        .collect();

    paint.add(Shape::line(along, stroke));
}

fn keyed(
    ui: &Ui,
    bench: &Bench,
    (lane, keys): (&Id, &Keys),
    within: Rect,
    scale: Scale,
    pointed: &Under<'_>,
) {
    let paint = ui
        .painter()
        .with_clip_rect(within.intersect(ui.clip_rect()));
    let chosen = bench
        .key
        .as_ref()
        .filter(|key| key.lane == *lane)
        .and_then(|key| key.within(keys));

    curve(ui, keys, within, scale);

    for (at, key) in keys.iter().enumerate() {
        let is_pointed = matches!(
            pointed,
            Under::Key(of, _, under) if **of == *lane && *under == at
        );
        let middle = pos2(scale.at(key.at), within.center().y);

        diamond(&paint, within, middle, (chosen == Some(at), is_pointed));
    }
}

pub fn diamond(paint: &Painter, within: Rect, middle: Pos2, (is_chosen, is_pointed): (bool, bool)) {
    let (half, colour) = match (is_chosen, is_pointed) {
        (true, _) => (HALF_A_CHOSEN_KEY, look::ACCENT),
        (false, true) => (HALF_A_CHOSEN_KEY, look::BRIGHT),
        (false, false) => (HALF_A_KEY, look::QUIET),
    };

    if !within.expand(half).contains(middle) {
        return;
    }

    let corners = vec![
        middle - vec2(0.0, half),
        middle + vec2(half, 0.0),
        middle + vec2(0.0, half),
        middle - vec2(half, 0.0),
    ];

    paint.add(Shape::convex_polygon(
        corners,
        colour,
        look::hairline(paint.ctx(), look::PANEL),
    ));
}
