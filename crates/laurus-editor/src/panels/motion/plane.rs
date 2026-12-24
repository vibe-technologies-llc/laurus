use egui::{Key, Pos2, Rect, Response, Role, Sense, Stroke, Ui, Vec2, pos2, vec2};
use laurus_runtime::triangles_between;
use laurus_scene::Id;

use super::Asked;
use crate::{
    aloud::{self, End, Shown, Steps, Thing},
    graphing::Chart,
    look,
    panels::canvas::{width_of, within, words},
};

const LEFT: f32 = 60.0;
const BELOW: f32 = 28.0;
const AROUND: f32 = 16.0;
const SPARE: f32 = 0.1;
const SAMPLE: f32 = 5.0;
const GRIP: f32 = 16.0;
const RING: f32 = 7.0;
const NAME_WIDE: f32 = 112.0;
const DIGITS: usize = 2;
const NUDGED_BY: f32 = 5.0;
const NAMED: &str = "Samples of the space";

pub struct Seen<'a> {
    pub chart: &'a Chart,
    pub space: &'a str,
    pub point: Option<[f32; 2]>,
    pub is_live: bool,
    pub chosen: Option<&'a Id>,
    pub clips: Vec<&'a str>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Held {
    Sample {
        id: Id,
        at: [f32; 2],
        from: Pos2,
        span: [[f32; 2]; 2],
    },
    Point,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Plane {
    rect: Rect,
    span: [[f32; 2]; 2],
    is_flat: bool,
}

struct Sample<'a> {
    id: &'a Id,
    clip: &'a str,
    at: [f32; 2],
    shown: Pos2,
    response: &'a Response,
}

impl Sample<'_> {
    fn named(&self, is_flat: bool) -> String {
        let [x, y] = self.at.map(written);

        if is_flat {
            format!("{} at {x}", self.clip)
        } else {
            format!("{} at {x} by {y}", self.clip)
        }
    }
}

impl Plane {
    fn shown(&self, [x, y]: [f32; 2]) -> Pos2 {
        let share = |figure: f32, [least, most]: [f32; 2]| (figure - least) / (most - least);

        pos2(
            self.rect.min.x + share(x, self.span[0]) * self.rect.width(),
            if self.is_flat {
                self.rect.center().y
            } else {
                self.rect.max.y - share(y, self.span[1]) * self.rect.height()
            },
        )
    }

    fn meant(&self, at: Pos2) -> [f32; 2] {
        let figure = |share: f32, [least, most]: [f32; 2]| least + share * (most - least);

        [
            figure((at.x - self.rect.min.x) / self.rect.width(), self.span[0]),
            if self.is_flat {
                0.0
            } else {
                figure((self.rect.max.y - at.y) / self.rect.height(), self.span[1])
            },
        ]
    }

    fn stepped(&self, [x, y]: [f32; 2], steps: Steps) -> [f32; 2] {
        let [along, across] = self.by(vec2(steps.right as f32, steps.down as f32) * NUDGED_BY);

        [x + along, y + across]
    }

    fn by(&self, moved: Vec2) -> [f32; 2] {
        [
            moved.x / self.rect.width() * (self.span[0][1] - self.span[0][0]),
            if self.is_flat {
                0.0
            } else {
                -moved.y / self.rect.height() * (self.span[1][1] - self.span[1][0])
            },
        ]
    }
}

fn label_beside(ui: &Ui, shown: Pos2, said: &str, rect: Rect) -> Rect {
    let wide = width_of(ui, said, look::SMALL_TYPE).min(NAME_WIDE);
    let apart = SAMPLE + look::SMALL;

    let right = Rect::from_min_size(shown + vec2(apart, -look::PAD), vec2(wide, look::ROW * 0.8));
    let fits_right = right.max.x <= rect.max.x || shown.x - apart - wide < rect.min.x;

    if fits_right {
        right
    } else {
        right.translate(vec2(-2.0 * apart - wide, 0.0))
    }
}

fn written(figure: f32) -> String {
    egui::emath::format_with_decimals_in_range(f64::from(figure), 0..=DIGITS)
}

fn spread(span: [[f32; 2]; 2]) -> [[f32; 2]; 2] {
    span.map(|[least, most]| {
        let spare = (most - least) * SPARE;

        [least - spare, most + spare]
    })
}

pub fn plane(ui: &mut Ui, seen: &Seen<'_>, held: &mut Option<Held>) -> Vec<Asked> {
    let whole = ui.max_rect();
    let mut asked = Vec::new();

    let is_flat = seen
        .chart
        .space(seen.space)
        .is_some_and(|space| space.y.is_empty());
    let span = match held {
        Some(Held::Sample { span, .. }) => *span,
        _ => spread(seen.chart.span_of(seen.space)),
    };
    let rect = Rect::from_min_max(
        whole.min + vec2(LEFT, AROUND),
        whole.max - vec2(AROUND, BELOW),
    );

    if !rect.is_positive() {
        return asked;
    }

    let plane = Plane {
        rect,
        span,
        is_flat,
    };
    let stop = aloud::stop(ui, rect, "samples", NAMED);
    let background = ui.interact(
        rect,
        ui.scope_id().with("plane"),
        Sense::CLICK | Sense::DRAG,
    );

    axes(ui, seen, &plane, whole);

    let gaits: Vec<_> = seen.chart.gaits_of(seen.space).collect();
    let places: Vec<[f32; 2]> = gaits
        .iter()
        .map(|(_, gait)| [gait.x, if is_flat { 0.0 } else { gait.y }])
        .collect();
    let edge = look::hairline(ui.ctx(), look::BORDER);
    let painter = ui.painter_at(rect.expand(SAMPLE));

    if is_flat {
        let mut along: Vec<Pos2> = places.iter().map(|at| plane.shown(*at)).collect();

        along.sort_by(|one, other| one.x.total_cmp(&other.x));

        for pair in along.windows(2) {
            painter.line_segment([pair[0], pair[1]], edge);
        }
    } else {
        for triangle in triangles_between(&places) {
            let [one, two, three] = triangle.map(|corner| plane.shown(places[corner]));

            painter.line_segment([one, two], edge);
            painter.line_segment([two, three], edge);
            painter.line_segment([three, one], edge);
        }
    }

    let pointer = ui.input(|input| input.pointer.interact_pos());
    let mut drawn = Vec::with_capacity(gaits.len());

    for ((id, gait), at) in gaits.iter().zip(&places) {
        let shown = plane.shown(*at);
        let response = ui.interact(
            within(
                Rect::from_center_size(shown, Vec2::splat(GRIP)),
                rect.expand(SAMPLE),
            ),
            ui.scope_id().with(("sample", id)),
            Sense::CLICK | Sense::DRAG,
        );
        let is_chosen = seen.chosen == Some(id);

        look::named(ui, &response, &gait.clip);

        let fill = if is_chosen {
            look::ACCENT
        } else if response.hovered() || response.dragged() {
            look::BRIGHT
        } else {
            look::TEXT
        };

        painter.circle_filled(shown, SAMPLE, fill);

        let label = label_beside(ui, shown, &gait.clip, rect);

        words(
            ui,
            within(label, rect),
            &gait.clip,
            look::SMALL_TYPE,
            if is_chosen { look::ACCENT } else { look::QUIET },
        );

        if response.clicked() {
            asked.push(Asked::Chooses(id.clone()));
        }

        if response.drag_started()
            && let Some(from) = response.interact_pointer_pos()
        {
            *held = Some(Held::Sample {
                id: id.clone(),
                at: [gait.x, gait.y],
                from,
                span,
            });
            asked.push(Asked::Chooses(id.clone()));
        }

        if let Some(Held::Sample {
            id: held_id,
            at,
            from,
            ..
        }) = held.as_ref()
            && held_id == id
        {
            if ui.input(|input| input.key_pressed(Key::Escape)) {
                asked.push(Asked::GivesUp);
                *held = None;
            } else if let Some(pointer) = pointer {
                let [x, y] = plane.by(pointer - *from);

                asked.push(Asked::MovesASample(id.clone(), [at[0] + x, at[1] + y]));
            }
        }

        if response.drag_stopped() && matches!(held, Some(Held::Sample { .. })) {
            *held = None;
        }

        response.context_menu(|ui| {
            if ui.button("Remove").clicked() {
                asked.push(Asked::RemovesASample(id.clone()));
            }
        });

        drawn.push(response);
    }

    let is_pressed = |response: &Response| response.clicked() || response.drag_started();

    if drawn.iter().any(is_pressed) || is_pressed(&background) {
        aloud::is_pressed_into(&stop);
    }

    let samples: Vec<Sample<'_>> = gaits
        .iter()
        .zip(&drawn)
        .map(|((id, gait), response)| Sample {
            id,
            clip: &gait.clip,
            at: [gait.x, gait.y],
            shown: plane.shown([gait.x, gait.y]),
            response,
        })
        .collect();

    aloud::ring(ui, &stop, rect);
    goes_by_keys(ui, &stop, (seen, &plane), &samples, &mut asked);

    if let Some(point) = seen.point {
        let shown = plane.shown(point);
        let colour = if seen.is_live {
            look::SUCCESS
        } else {
            look::QUIET
        };

        if rect.expand(RING).contains(shown) {
            painter.circle_stroke(shown, RING, Stroke::new(look::RULE, colour));
            painter.circle_filled(shown, look::RULE, colour);
        }
    }

    if (background.clicked() || background.drag_started()) && pointer.is_some() {
        *held = Some(Held::Point);
    }

    if let (Some(Held::Point), Some(pointer)) = (held.as_ref(), pointer) {
        asked.push(Asked::PointsAt(
            plane.meant(pointer.clamp(rect.min, rect.max)),
        ));

        if !ui.input(|input| input.pointer.primary_down()) {
            *held = None;
        }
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

        look::submenu(ui, "Add a sample here", |ui| {
            for clip in &seen.clips {
                if ui.button(*clip).clicked() {
                    asked.push(Asked::AddsASample((*clip).to_owned(), plane.meant(at)));
                }
            }
        });
    });

    asked
}

fn goes_by_keys(
    ui: &Ui,
    stop: &Response,
    (seen, plane): (&Seen<'_>, &Plane),
    samples: &[Sample<'_>],
    asked: &mut Vec<Asked>,
) {
    let now = samples
        .iter()
        .position(|sample| seen.chosen == Some(sample.id));
    let stood = now.map(|now| &samples[now]);

    let told = aloud::things(
        ui,
        stop,
        now.as_ref(),
        samples.iter().enumerate().map(|(at, sample)| Thing {
            of: at,
            shown: Shown::As(sample.response.clone()),
            is: Role::Button,
            name: sample.named(plane.is_flat),
            is_chosen: now == Some(at),
        }),
    );

    aloud::stands_at(
        ui,
        stop,
        Some(stood.map_or(plane.rect, |sample| sample.response.rect)),
    );

    let pressed = aloud::pressed(ui, stop);
    let goes = match (pressed.ends_at, stood) {
        (Some(End::First), _) => aloud::after(samples.len(), Some(0), 0),
        (Some(End::Last), _) => aloud::after(samples.len(), None, -1),

        (None, None) if pressed.goes.are_any() || pressed.pages != 0 => {
            aloud::after(samples.len(), None, 1)
        }

        (None, Some(stood)) if pressed.goes.are_any() => aloud::toward(
            stood.shown,
            pressed.goes,
            samples
                .iter()
                .enumerate()
                .map(|(at, sample)| (at, sample.shown)),
        ),

        (None, Some(_)) if pressed.pages != 0 => aloud::after(samples.len(), now, pressed.pages),
        (None, _) => None,
    };

    if let Some(to) = told.or(goes) {
        asked.push(Asked::Chooses(samples[to].id.clone()));
    }

    if pressed.moves.are_any()
        && let Some(sample) = stood
    {
        asked.push(Asked::MovesASample(
            sample.id.clone(),
            plane.stepped(sample.at, pressed.moves),
        ));
    }

    if pressed.adds.are_any() {
        let from = seen
            .point
            .unwrap_or_else(|| plane.meant(plane.rect.center()));

        asked.push(Asked::PointsAt(plane.stepped(from, pressed.adds)));
    }
}

fn axes(ui: &Ui, seen: &Seen<'_>, plane: &Plane, whole: Rect) {
    let rect = plane.rect;
    let painter = ui.painter();
    let [x, y] = seen
        .chart
        .space(seen.space)
        .map_or(["along", "across"], |space| {
            [space.x.as_str(), space.y.as_str()]
        });

    painter.rect_filled(rect, 0.0, look::INPUT);

    if plane.is_flat {
        painter.hline(
            rect.x_range(),
            rect.center().y,
            look::hairline(ui.ctx(), look::LINE),
        );
    }

    let [[x_least, x_most], [y_least, y_most]] = plane.span;
    let under = Rect::from_min_max(pos2(rect.min.x, rect.max.y), pos2(rect.max.x, whole.max.y));
    let third = under.width() / 3.0;

    words(
        ui,
        within(under.with_max_x(under.min.x + third), whole),
        &written(x_least),
        look::SMALL_TYPE,
        look::DIM,
    );

    let named = Rect::from_center_size(under.center(), vec2(third, under.height()));
    let name_wide = ui
        .painter()
        .layout_no_wrap(
            x.to_owned(),
            egui::FontId::proportional(look::SMALL_TYPE),
            look::QUIET,
        )
        .size()
        .x
        .min(third);

    words(
        ui,
        within(
            Rect::from_center_size(named.center(), vec2(name_wide, named.height())),
            whole,
        ),
        x,
        look::SMALL_TYPE,
        look::QUIET,
    );

    let most_wide = ui
        .painter()
        .layout_no_wrap(
            written(x_most),
            egui::FontId::proportional(look::SMALL_TYPE),
            look::DIM,
        )
        .size()
        .x
        .min(third);

    words(
        ui,
        within(under.with_min_x(under.max.x - most_wide), whole),
        &written(x_most),
        look::SMALL_TYPE,
        look::DIM,
    );

    if plane.is_flat {
        return;
    }

    let left = Rect::from_min_max(
        pos2(whole.min.x + look::SMALL, rect.min.y),
        pos2(rect.min.x - look::SMALL, rect.max.y),
    );
    let row = look::ROW * 0.8;

    words(
        ui,
        within(left.with_max_y(left.min.y + row), whole),
        &written(y_most),
        look::SMALL_TYPE,
        look::DIM,
    );
    words(
        ui,
        within(left.with_min_y(left.max.y - row), whole),
        &written(y_least),
        look::SMALL_TYPE,
        look::DIM,
    );
    words(
        ui,
        within(
            Rect::from_center_size(left.center(), vec2(left.width(), row)),
            whole,
        ),
        y,
        look::SMALL_TYPE,
        look::QUIET,
    );
}
