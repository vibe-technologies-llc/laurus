use egui::{
    Align, Align2, Color32, DragValue, FontId, Id as Salt, Key, Mesh, Pos2, Rect, Response, Role,
    Sense, Shape, Stroke, StrokeKind, Ui, Vec2, lerp, pos2, vec2,
};
use laurus_core::steps::along;
use laurus_scene::{
    Id, Kind, Value,
    nodes::{EASED, MOST_STOPS, Node, STOPS, Sort},
};

use crate::{
    aloud::{self, End, Shown, Thing},
    bench::Bench,
    colour::Shades,
    glyph::Icon,
    look,
    panels::{
        canvas::side::title,
        inspector::noded::{NODE, Row},
    },
};

pub const ADDS_A_STOP: &str = "Add a stop";
pub const ADDS_A_STOP_HERE: &str = "Add a stop here";
pub const CURVE: &str = "The stops of the curve";
pub const COLOURS: &str = "The stops of the colours";

const CURVE_HIGH: f32 = 96.0;
const COLOURS_HIGH: f32 = 44.0;
const BESIDE: f32 = 7.0;
const A_STOP: f32 = 5.0;
const GRIP: f32 = 16.0;
const COLUMNS: usize = 64;
const NUDGED_ALONG: f64 = 0.02;
const NUDGED_UP: f64 = 0.05;
const SPARE_ABOVE: f64 = 0.15;
const DRAGGED_SPEED: f64 = 0.005;
const DECIMALS: usize = 3;
const FIGURES: i32 = 3;
const DECIMAL: f64 = 10.0;

type Stop = [f64; 4];

pub struct Anew {
    pub stops: Vec<Stop>,
    pub is_of_a_hand: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Spans {
    along: [f64; 2],
    up: [f64; 2],
}

#[derive(Clone, Copy)]
struct Strip {
    rect: Rect,
    spans: Spans,
    are_colours: bool,
}

struct Seen<'a> {
    stops: &'a [Stop],
    is_eased: bool,
    is_of_a_life: bool,
    chosen: Option<usize>,
}

fn rounded(number: f64, span: f64) -> f64 {
    if span <= 0.0 || !span.is_finite() {
        return number;
    }

    let digits = FIGURES - span.log10().ceil() as i32;

    if digits > 0 {
        let by = DECIMAL.powi(digits);

        (number * by).round() / by
    } else {
        number.round()
    }
}

fn value_at(stops: &[Stop], is_eased: bool, at: f64) -> [f64; 3] {
    value_at_whole(stops, is_eased, at).map(|part| rounded(part, 1.0))
}

fn in_order(stops: &mut [Stop]) {
    let mut least = f64::NEG_INFINITY;

    for stop in stops {
        stop[0] = stop[0].max(least);
        least = stop[0];
    }
}

fn may_lie(stops: &[Stop], place: usize, along: [f64; 2]) -> [f64; 2] {
    let least = place
        .checked_sub(1)
        .and_then(|before| stops.get(before))
        .map_or(along[0], |before| before[0]);
    let most = stops.get(place + 1).map_or(along[1], |after| after[0]);

    [least, most.max(least)]
}

fn stands_at_its_side(stops: &[Stop], spans: Spans, place: usize) -> f64 {
    let at = stops[place][0];

    match (stops.get(place + 1), place.checked_sub(1)) {
        (Some(after), _) => (at + after[0]) * 0.5,
        (None, _) if at < spans.along[1] => (at + spans.along[1]) * 0.5,
        (None, Some(before)) => (at + stops[before][0]) * 0.5,
        (None, None) => (at + spans.along[0]) * 0.5,
    }
}

fn in_the_widest_gap(stops: &[Stop], spans: Spans) -> f64 {
    let ats: Vec<f64> = std::iter::once(spans.along[0])
        .chain(stops.iter().map(|stop| stop[0]))
        .chain([spans.along[1]])
        .collect();

    ats.windows(2)
        .max_by(|one, other| (one[1] - one[0]).total_cmp(&(other[1] - other[0])))
        .map_or(spans.along[1], |gap| (gap[0] + gap[1]) * 0.5)
}

fn with_one_more(stops: &[Stop], at: f64, [one, other, third]: [f64; 3]) -> (Vec<Stop>, usize) {
    let place = stops.partition_point(|stop| stop[0] <= at);
    let mut stops = stops.to_vec();

    stops.insert(place, [rounded(at, 1.0), one, other, third]);
    (stops, place)
}

impl Spans {
    fn of(stops: &[Stop], is_of_a_life: bool) -> Self {
        let ats = stops.iter().map(|stop| stop[0]);
        let heights = || stops.iter().map(|stop| stop[1]);
        let least = heights().fold(0.0, f64::min);

        let most = heights().fold(least, f64::max);
        let most = if most > least { most } else { least + 1.0 };
        let spare = (most - least) * SPARE_ABOVE;

        Self {
            along: if is_of_a_life {
                [0.0, 1.0]
            } else {
                [ats.clone().fold(0.0, f64::min), ats.fold(1.0, f64::max)]
            },
            up: [
                if least < 0.0 { least - spare } else { least },
                most + spare,
            ],
        }
    }

    fn high(&self) -> f64 {
        self.up[1] - self.up[0]
    }

    fn long(&self) -> f64 {
        self.along[1] - self.along[0]
    }
}

impl Strip {
    fn across(&self, at: f64) -> f32 {
        let share = (at - self.spans.along[0]) / self.spans.long();

        lerp(self.rect.x_range(), share.clamp(0.0, 1.0) as f32)
    }

    fn high_at(&self, high: f64) -> f32 {
        let share = (high - self.spans.up[0]) / self.spans.high();

        lerp(self.rect.bottom()..=self.rect.top(), share as f32)
    }

    fn shown(&self, stop: &Stop) -> Pos2 {
        let y = if self.are_colours {
            self.rect.bottom()
        } else {
            self.high_at(stop[1])
                .clamp(self.rect.top(), self.rect.bottom())
        };

        pos2(self.across(stop[0]), y)
    }

    fn meant(&self, at: Pos2) -> (f64, f64) {
        let at = at.clamp(self.rect.min, self.rect.max);
        let across = f64::from((at.x - self.rect.left()) / self.rect.width());
        let up = f64::from((self.rect.bottom() - at.y) / self.rect.height());

        (
            rounded(self.spans.along[0] + across * self.spans.long(), 1.0),
            rounded(self.spans.up[0] + up * self.spans.high(), self.spans.high()),
        )
    }

    fn one_more(&self, seen: &Seen<'_>, at: f64, high: Option<f64>) -> (Vec<Stop>, usize) {
        let value = value_at(seen.stops, seen.is_eased, at);

        let value = match high.filter(|_| !self.are_colours) {
            Some(high) => [high, value[1], value[2]],
            None => value,
        };

        with_one_more(seen.stops, at, value)
    }

    fn moved(&self, stops: &[Stop], place: usize, to: (f64, Option<f64>)) -> Vec<Stop> {
        let [least, most] = may_lie(stops, place, self.spans.along);
        let mut stops = stops.to_vec();

        if let Some(stop) = stops.get_mut(place) {
            stop[0] = to.0.clamp(least, most);

            if let Some(high) = to.1.filter(|_| !self.are_colours) {
                stop[1] = high;
            }
        }

        stops
    }

    fn paints_the_curve(&self, ui: &Ui, seen: &Seen<'_>) {
        let painter = ui.painter_at(self.rect.expand(A_STOP));

        for share in [0.25, 0.5, 0.75] {
            painter.vline(
                lerp(self.rect.x_range(), share),
                self.rect.y_range(),
                look::hairline(ui.ctx(), look::BORDER),
            );
        }

        if self.spans.up[0] < 0.0 {
            painter.hline(
                self.rect.x_range(),
                self.high_at(0.0),
                look::hairline(ui.ctx(), look::BORDER),
            );
        }

        let mut line: Vec<f64> = (0..=COLUMNS)
            .map(|column| self.along_at(column))
            .chain(seen.stops.iter().map(|stop| stop[0]))
            .collect();

        line.sort_by(f64::total_cmp);

        painter.add(Shape::line(
            line.into_iter()
                .map(|at| {
                    let [high, ..] = value_at_whole(seen.stops, seen.is_eased, at);

                    pos2(self.across(at), self.high_at(high))
                })
                .collect(),
            Stroke::new(look::RULE, look::HOOK),
        ));

        self.says_how_high_it_goes(ui, seen);
    }

    fn says_how_high_it_goes(&self, ui: &Ui, seen: &Seen<'_>) {
        let ends = [seen.stops.first(), seen.stops.last()].map(|end| end.map_or(0.0, |end| end[1]));
        let highest = seen.stops.iter().map(|stop| stop[1]).fold(0.0, f64::max);
        let falls = ends[0] > ends[1];

        for (high, is_on_the_right, is_below) in
            [(highest, falls, false), (self.spans.up[0], !falls, true)]
        {
            let (x, side) = if is_on_the_right {
                (self.rect.right() - look::TIGHT, Align::Max)
            } else {
                (self.rect.left() + look::TIGHT, Align::Min)
            };
            let (y, upright) = if is_below {
                (self.rect.bottom(), Align::Max)
            } else {
                (self.rect.top(), Align::Min)
            };

            ui.painter().text(
                pos2(x, y),
                Align2([side, upright]),
                written(rounded(high, self.spans.high())),
                FontId::proportional(look::SMALL_TYPE),
                look::DIM,
            );
        }
    }

    fn paints_the_colours(&self, ui: &Ui, seen: &Seen<'_>, shades: &Shades) {
        let mut mesh = Mesh::default();

        for column in 0..=COLUMNS {
            let at = self.along_at(column);
            let colour = shades.drawn(value_at_whole(seen.stops, seen.is_eased, at));
            let x = self.across(at);
            let first = mesh.vertices.len() as u32;

            mesh.colored_vertex(pos2(x, self.rect.top()), colour);
            mesh.colored_vertex(pos2(x, self.rect.bottom()), colour);

            if column > 0 {
                mesh.add_triangle(first - 2, first - 1, first);
                mesh.add_triangle(first - 1, first, first + 1);
            }
        }

        ui.painter().add(mesh);
    }

    fn along_at(&self, column: usize) -> f64 {
        self.spans.along[0] + self.spans.long() * column as f64 / COLUMNS as f64
    }

    fn paints_a_stop(&self, ui: &Ui, at: Pos2, fill: Color32, is_marked: bool) {
        let edge = if is_marked {
            look::ACCENT
        } else {
            look::BRIGHT
        };

        if self.are_colours {
            let flag = Rect::from_center_size(at, vec2(A_STOP * 2.0, A_STOP * 2.4));

            ui.painter().rect(
                flag,
                look::TIGHT,
                fill,
                Stroke::new(look::RULE, edge),
                StrokeKind::Inside,
            );
        } else {
            ui.painter().circle(
                at,
                A_STOP,
                if is_marked { look::ACCENT } else { fill },
                Stroke::new(1.0, look::UNDER_ALL),
            );
        }
    }
}

fn value_at_whole(stops: &[Stop], is_eased: bool, at: f64) -> [f64; 3] {
    along(
        at as f32,
        is_eased,
        stops.iter().map(|stop| stop.map(|part| part as f32)),
    )
    .to_array()
    .map(f64::from)
}

fn written(number: f64) -> String {
    egui::emath::format_with_decimals_in_range(number, 0..=DECIMALS)
}

fn said_of(stop: &Stop, place: usize, are_colours: bool) -> String {
    let at = written(stop[0]);
    let named = format!("Stop {}", place + 1);

    if are_colours {
        let [red, green, blue] = [stop[1], stop[2], stop[3]].map(written);

        format!("{named} at {at}, red {red}, green {green}, blue {blue}")
    } else {
        format!("{named} at {at}, as high as {}", written(stop[1]))
    }
}

fn strip(
    ui: &mut Ui,
    seen: &Seen<'_>,
    (are_colours, shades): (bool, Option<&Shades>),
    bench: &mut Bench,
    id: &Id,
) -> Option<Anew> {
    let high = if are_colours {
        COLOURS_HIGH
    } else {
        CURVE_HIGH
    };
    let (whole, _) = ui.allocate_exact_size(vec2(ui.available_width(), high), Sense::hover());
    let rect = whole.shrink2(Vec2::splat(BESIDE));

    if !rect.is_positive() {
        return None;
    }

    let salt = Salt::unique("the strip of stops").with(id);
    let held = ui.data(|data| data.get_temp::<Spans>(salt));
    let strip = Strip {
        rect,
        spans: held.unwrap_or_else(|| Spans::of(seen.stops, seen.is_of_a_life)),
        are_colours,
    };

    let named = if are_colours { COLOURS } else { CURVE };
    let stop = aloud::stop(ui, whole, ("stops", id), named);
    let background = ui.interact(rect, salt.with("room"), Sense::CLICK);

    ui.painter().rect_filled(whole, look::ROUND, look::INPUT);

    match shades {
        Some(shades) if are_colours => strip.paints_the_colours(ui, seen, shades),
        _ if are_colours => {}
        _ => strip.paints_the_curve(ui, seen),
    }

    let pointer = ui.input(|input| input.pointer.interact_pos());
    let gives_up = ui.input(|input| input.key_pressed(Key::Escape));
    let mut anew = None;
    let mut is_dragged = false;
    let mut things = Vec::with_capacity(seen.stops.len());

    for (place, held) in seen.stops.iter().enumerate() {
        let at = strip.shown(held);
        let response = ui.interact(
            Rect::from_center_size(at, Vec2::splat(GRIP)).intersect(whole),
            salt.with(place),
            Sense::CLICK | Sense::DRAG,
        );
        let said = said_of(held, place, are_colours);
        let is_chosen = seen.chosen == Some(place);

        look::named(ui, &response, &said);
        strip.paints_a_stop(
            ui,
            at,
            match shades {
                Some(shades) if are_colours => shades.drawn([held[1], held[2], held[3]]),
                _ => look::TEXT,
            },
            is_chosen || response.hovered(),
        );

        if response.clicked() || response.drag_started() || response.secondary_clicked() {
            bench.noding.stop = Some((id.clone(), place));
            aloud::is_pressed_into(&stop);
        }

        if response.dragged() && !gives_up {
            is_dragged = true;

            if let Some(pointer) = pointer {
                let (to, high) = strip.meant(pointer);

                anew = Some(strip.moved(seen.stops, place, (to, Some(high))));
            }
        }

        response.context_menu(|ui| {
            if ui
                .add_enabled(seen.stops.len() > 1, egui::Button::new("Remove"))
                .clicked()
            {
                bench.noding.stop = Some((id.clone(), place));
                bench.removes_the_chosen_stop();
            }
        });

        things.push(Thing {
            of: place,
            shown: Shown::As(response.on_hover_text(&said)),
            is: Role::Button,
            name: said,
            is_chosen,
        });
    }

    ui.data_mut(|data| {
        if is_dragged {
            data.insert_temp(salt, strip.spans);
        } else {
            data.remove_temp::<Spans>(salt);
        }
    });

    if background.clicked() {
        aloud::is_pressed_into(&stop);
    }

    let told = aloud::things(ui, &stop, seen.chosen.as_ref(), things);

    if let Some(place) = told {
        bench.noding.stop = Some((id.clone(), place));
    }

    if let Some(stops) = anew {
        return Some(Anew {
            stops,
            is_of_a_hand: true,
        });
    }

    by_pointer(ui, seen, &strip, (&background, pointer), bench, id)
        .or_else(|| by_keys(ui, seen, &strip, &stop, bench, id))
}

fn by_pointer(
    ui: &Ui,
    seen: &Seen<'_>,
    strip: &Strip,
    (background, pointer): (&Response, Option<Pos2>),
    bench: &mut Bench,
    id: &Id,
) -> Option<Anew> {
    let menu_at = background.id.with("menu at");
    let mut adds_at = None;

    if background.double_clicked() {
        adds_at = pointer;
    }

    if background.secondary_clicked()
        && let Some(at) = pointer
    {
        ui.data_mut(|data| data.insert_temp(menu_at, at));
    }

    background.context_menu(|ui| {
        if ui
            .add_enabled(
                seen.stops.len() < MOST_STOPS,
                egui::Button::new(ADDS_A_STOP_HERE),
            )
            .clicked()
        {
            adds_at = ui.data(|data| data.get_temp::<Pos2>(menu_at));
        }
    });

    let (at, high) = strip.meant(adds_at.filter(|_| seen.stops.len() < MOST_STOPS)?);

    let (stops, place) = strip.one_more(seen, at, Some(high));

    bench.noding.stop = Some((id.clone(), place));

    Some(Anew {
        stops,
        is_of_a_hand: false,
    })
}

fn by_keys(
    ui: &Ui,
    seen: &Seen<'_>,
    strip: &Strip,
    stop: &Response,
    bench: &mut Bench,
    id: &Id,
) -> Option<Anew> {
    let count = seen.stops.len();

    aloud::stands_at(
        ui,
        stop,
        seen.chosen
            .and_then(|place| seen.stops.get(place))
            .map(|stop| Rect::from_center_size(strip.shown(stop), Vec2::splat(GRIP))),
    );
    aloud::ring(ui, stop, stop.rect);
    bench.noding.stops_are_worked_on |= stop.has_focus();

    let pressed = aloud::pressed(ui, stop);
    let goes_to = match pressed.ends_at {
        Some(End::First) => Some(0),
        Some(End::Last) => count.checked_sub(1),

        None if pressed.goes.are_any() => {
            aloud::after(count, seen.chosen, pressed.goes.right - pressed.goes.down)
        }

        None => None,
    };

    if let Some(place) = goes_to {
        bench.noding.stop = Some((id.clone(), place));
    }

    if pressed.moves.are_any()
        && let Some(place) = seen.chosen
        && let Some(stop) = seen.stops.get(place)
    {
        let along = f64::from(pressed.moves.right) * NUDGED_ALONG * strip.spans.long();
        let up = -f64::from(pressed.moves.down) * NUDGED_UP * strip.spans.high();

        let to = (
            rounded(stop[0] + along, 1.0),
            Some(rounded(stop[1] + up, strip.spans.high())),
        );

        return Some(Anew {
            stops: strip.moved(seen.stops, place, to),
            is_of_a_hand: true,
        });
    }

    if pressed.opens && count < MOST_STOPS {
        let at = match seen.chosen {
            Some(place) => stands_at_its_side(seen.stops, strip.spans, place),
            None => in_the_widest_gap(seen.stops, strip.spans),
        };
        let (stops, place) = strip.one_more(seen, at, None);

        bench.noding.stop = Some((id.clone(), place));

        return Some(Anew {
            stops,
            is_of_a_hand: false,
        });
    }

    None
}

pub fn show(
    ui: &mut Ui,
    bench: &mut Bench,
    (id, node): (&Id, &Node),
    are_colours: bool,
) -> Option<Anew> {
    let held = node.stops();
    let is_of_a_life = matches!(node.is, Sort::LifeCurve | Sort::LifeColours);
    let chosen = bench
        .noding
        .stop_chosen_of(id)
        .filter(|at| *at < held.len());

    let seen = Seen {
        stops: &held,
        is_eased: node.flag(EASED),
        is_of_a_life,
        chosen,
    };
    let shades = Shades::on(&bench.display);
    let mut goes = None;

    title(ui, "Stops");

    let drawn = strip(ui, &seen, (are_colours, shades.as_ref()), bench, id);
    let mut stops = held.clone();
    let spans = Spans::of(&held, is_of_a_life);

    for (at, stop) in stops.iter_mut().enumerate() {
        ui.push_id(("stop", at), |ui| {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = look::SMALL;

                let wide = (ui.available_width() - look::CONTROL - 2.0 * look::SMALL) * 0.5;
                let named = format!("Stop {}", at + 1);
                let [least, most] = may_lie(&held, at, spans.along);

                let range = if is_of_a_life {
                    least..=most
                } else {
                    f64::NEG_INFINITY..=f64::INFINITY
                };

                look::number(
                    ui,
                    wide,
                    DragValue::new(&mut stop[0])
                        .speed(DRAGGED_SPEED)
                        .range(range)
                        .clamp_existing_to_range(false)
                        .max_decimals(DECIMALS),
                )
                .accessible_name(format!("{named} lies at"))
                .on_hover_text("Where it lies");

                ui.scope(|ui| {
                    ui.set_max_width(wide);

                    if are_colours {
                        let row = Row {
                            part: NODE,
                            name: STOPS,
                            said: &format!("{named} colour"),
                            kind: Kind::Colour,
                            usual: None,
                            is_whole: false,
                        };
                        let colour = Value::Three([stop[1], stop[2], stop[3]]);

                        if let Some(Value::Three([red, green, blue])) = row.show(ui, &colour, bench)
                        {
                            *stop = [stop[0], red, green, blue];
                        }
                    } else {
                        look::number(
                            ui,
                            wide,
                            DragValue::new(&mut stop[1])
                                .speed(DRAGGED_SPEED * spans.high())
                                .max_decimals(DECIMALS),
                        )
                        .accessible_name(format!("{named} is as high as"))
                        .on_hover_text("How high it is there");
                    }
                });

                if held.len() > 1
                    && look::icon_button(ui, Icon::Remove, &format!("Remove stop {}", at + 1))
                        .clicked()
                {
                    goes = Some(at);
                }
            });
        });
    }

    if let Some(at) = goes {
        stops.remove(at);

        return Some(Anew {
            stops,
            is_of_a_hand: false,
        });
    }

    if held.len() < MOST_STOPS && ui.button(ADDS_A_STOP).clicked() {
        let at = in_the_widest_gap(&held, spans);
        let value = value_at(&held, seen.is_eased, at);

        let (stops, place) = with_one_more(&held, at, value);

        bench.noding.stop = Some((id.clone(), place));

        return Some(Anew {
            stops,
            is_of_a_hand: false,
        });
    }

    if stops != held {
        in_order(&mut stops);

        return Some(Anew {
            stops,
            is_of_a_hand: true,
        });
    }

    drawn
}

#[cfg(test)]
mod tests {
    use super::*;

    const RISES: [Stop; 3] = [
        [0.0, 0.0, 0.0, 0.0],
        [0.5, 400.0, 0.0, 0.0],
        [1.0, 100.0, 0.0, 0.0],
    ];

    fn strip_of(stops: &[Stop]) -> Strip {
        Strip {
            rect: Rect::from_min_size(Pos2::ZERO, vec2(200.0, 100.0)),
            spans: Spans::of(stops, true),
            are_colours: false,
        }
    }

    #[test]
    fn a_stop_is_shown_where_its_place_on_the_strip_is_read_back() {
        let strip = strip_of(&RISES);

        for stop in &RISES {
            let (at, high) = strip.meant(strip.shown(stop));

            assert!((at - stop[0]).abs() < 1e-3);
            assert!((high - stop[1]).abs() <= 1.0, "{high}");
        }
    }

    #[test]
    fn a_stop_never_goes_past_those_beside_it() {
        let strip = strip_of(&RISES);

        assert_eq!(strip.moved(&RISES, 1, (2.0, None))[1][0], 1.0);
        assert_eq!(strip.moved(&RISES, 2, (0.2, None))[2][0], 0.5);
        assert_eq!(strip.moved(&RISES, 0, (-1.0, None))[0][0], 0.0);
    }

    #[test]
    fn a_stop_added_lies_on_the_line_as_it_ran() {
        let spans = Spans::of(&RISES, true);
        let at = in_the_widest_gap(&RISES, spans);
        let (stops, place) = with_one_more(&RISES, at, value_at(&RISES, false, at));

        assert_eq!((at, place), (0.75, 2));
        assert_eq!(stops[2][1], 250.0);

        for at in [0.1, 0.6, 0.8, 0.95] {
            let [before, ..] = value_at_whole(&RISES, false, at);
            let [after, ..] = value_at_whole(&stops, false, at);

            assert!((before - after).abs() < 1e-3);
        }
    }

    #[test]
    fn where_a_stop_is_led_is_said_in_no_more_figures_than_can_be_told_apart() {
        assert_eq!(rounded(1234.567, 9000.0), 1235.0);
        assert_eq!(rounded(0.123_456, 0.3), 0.123);
        assert_eq!(rounded(0.000_123_456, 0.000_9), 0.000_123);
    }
}
