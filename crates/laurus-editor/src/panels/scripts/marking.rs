use egui::{Align, Key, Layout, Pos2, Rect, Response, RichText, Shape, Stroke, Ui, pos2};

use crate::{
    aloud,
    glyph::Icon,
    look,
    scripts::{
        marks::{Mark, Marked, Marks},
        tab::Tab,
    },
};

pub const ACROSS: f32 = 14.0;
pub const TAKES_THE_MARK_AWAY: &str = "Do not stop here any more";
pub const WHAT_IT_ASKS_FIRST: &str = "What must hold for the game to stop at the line";
const OF_A_MARK: f32 = 4.5;
const OF_WHAT_IT_ASKS: f32 = 1.5;
const AROUND_A_MARK: f32 = 6.5;
const AS_THICK: f32 = 1.5;
const ALWAYS: &str = "always";

#[derive(Default)]
pub struct Marking {
    draft: Option<Draft>,
    takes_the_focus: bool,
    not_any_more: Option<(u64, usize)>,
}

struct Draft {
    serial: u64,
    line: usize,
    asks: String,
}

pub struct Lines {
    pub each: Vec<(usize, Rect)>,
    pub margin: Rect,
    pub a_row: f32,
}

impl Lines {
    pub fn at(&self, pointer: Pos2) -> Option<usize> {
        self.each
            .iter()
            .find(|(_, rect)| rect.y_range().contains(pointer.y))
            .map(|(line, _)| *line)
    }

    pub fn middle_of(&self, line: Rect) -> f32 {
        line.top() + self.a_row * 0.5
    }
}

pub fn paints(ui: &Ui, lines: &Lines, tab: &Tab, (stands_at, is_the_last): (Option<usize>, bool)) {
    let paint = ui.painter();
    let pointed_at = ui
        .input(|input| input.pointer.hover_pos())
        .filter(|at| lines.margin.contains(*at) && ui.clip_rect().contains(*at))
        .and_then(|at| lines.at(at));

    for (line, rect) in &lines.each {
        let middle = pos2(
            lines.margin.left() + look::TIGHT + ACROSS * 0.5,
            lines.middle_of(*rect),
        );

        if let Some(mark) = tab.mark_at(*line) {
            paint.add(marked(mark, middle));
        } else if pointed_at == Some(*line) {
            paint.circle_filled(middle, OF_A_MARK, look::BORDER);
        }

        if stands_at == Some(*line) {
            let tone = if is_the_last { look::BRIGHT } else { look::DIM };

            if tab.mark_at(*line).is_some() {
                paint.circle_stroke(middle, AROUND_A_MARK, Stroke::new(AS_THICK, tone));
            } else {
                Icon::Play.paint(paint, middle, tone);
            }
        }
    }
}

fn marked(mark: &Mark, middle: Pos2) -> Shape {
    let tone = if mark.is_wrong().is_some() {
        look::WARNING
    } else {
        look::ACCENT
    };

    let mut shapes = vec![Shape::circle_filled(middle, OF_A_MARK, tone)];

    if mark.only_if().is_some() {
        shapes.push(Shape::circle_filled(middle, OF_WHAT_IT_ASKS, look::INPUT));
    }

    Shape::Vec(shapes)
}

pub fn hints(response: Response, lines: &Lines, tab: &Tab) {
    let Some(line) = response.hover_pos().and_then(|at| lines.at(at)) else {
        return;
    };

    let said = tab.mark_at(line).map_or_else(
        || "The game stops here once clicked (F9)".to_owned(),
        Mark::told,
    );

    response.on_hover_text_at_pointer(said);
}

impl Marking {
    pub fn heeds(&mut self, tab: &mut Tab, asked: Marks, line: usize) -> Marked {
        let marked = match asked {
            Marks::OrNot => tab.marks_or_not(line),
            Marks::AndAsks => tab.marks(line),
        };

        self.takes_the_focus = asked == Marks::AndAsks && matches!(marked, Marked::At(_));
        self.not_any_more = match marked {
            Marked::NotAnyMore(line) => Some((tab.serial, line)),
            _ => None,
        };

        marked
    }

    fn settles(&mut self, tabs: &mut [Tab]) {
        if let Some(Draft { serial, line, asks }) = self.draft.take()
            && let Some(mark) = tabs
                .iter_mut()
                .find(|tab| tab.serial == serial)
                .and_then(|tab| tab.mark_at_mut(line))
            && mark.only_if().unwrap_or_default() != asks.trim()
        {
            mark.asks(&asks);
        }
    }

    pub fn settles_what_was_left(&mut self, tabs: &mut [Tab], (front, line): (usize, usize)) {
        let here = tabs.get(front).map(|tab| (tab.serial, line));

        if self
            .draft
            .as_ref()
            .is_some_and(|draft| here != Some((draft.serial, draft.line)))
        {
            self.settles(tabs);
        }
    }

    pub fn says(&self, ui: &Ui, tab: &Tab, line: usize) {
        let said = match (tab.mark_at(line), self.not_any_more) {
            (Some(mark), _) => mark.told(),

            (None, Some(gone)) if gone == (tab.serial, line) => {
                format!("Line {line} is not stopped at any more")
            }

            _ => String::new(),
        };

        aloud::says(ui, "what is marked", &said);
    }

    pub fn asks(&mut self, ui: &mut Ui, tabs: &mut [Tab], (front, line): (usize, usize)) -> bool {
        let Some(tab) = tabs.get(front) else {
            return false;
        };
        let Some(mark) = tab.mark_at(line) else {
            return false;
        };
        let id = egui::Id::unique("what a mark asks").with(tab.serial);
        let is_wrong = mark.is_wrong().map(str::to_owned);

        let draft = self.draft.get_or_insert_with(|| Draft {
            serial: tab.serial,
            line,
            asks: mark.only_if().unwrap_or_default().to_owned(),
        });

        let mut is_taken_away = false;

        let field = look::head(ui, |ui| {
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                is_taken_away = look::icon_button(ui, Icon::Close, TAKES_THE_MARK_AWAY)
                    .on_hover_text(TAKES_THE_MARK_AWAY)
                    .clicked();

                ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                    ui.label(RichText::new(format!("Stops at {line} if")).color(look::QUIET));

                    let tone = if is_wrong.is_some() {
                        look::WARNING
                    } else {
                        look::TEXT
                    };
                    let field = ui.add(
                        look::field(&mut draft.asks)
                            .id(id)
                            .font(look::code(look::BODY))
                            .text_color(tone)
                            .hint_text(RichText::new(ALWAYS).color(look::DIM))
                            .desired_width(ui.available_width()),
                    );

                    look::named_as(ui, &field, egui::Role::TextInput, WHAT_IT_ASKS_FIRST);

                    field
                })
                .inner
            })
            .inner
        });

        if std::mem::take(&mut self.takes_the_focus) {
            field.request_focus();
        }

        let is_typed_in = field.has_focus();
        let is_given_up = field.lost_focus() && ui.input(|input| input.key_pressed(Key::Escape));

        if let Some(wrong) = &is_wrong {
            field.clone().on_hover_text(wrong);
        }

        if is_given_up {
            self.draft = None;
        } else if field.lost_focus() {
            self.settles(tabs);
        } else if !is_typed_in {
            self.draft = None;
        }

        if is_taken_away && let Some(tab) = tabs.get_mut(front) {
            self.draft = None;
            self.heeds(tab, Marks::OrNot, line);
        }

        is_typed_in
    }
}

pub fn band_of(lines: &Lines, whole: Rect, stands_at: Option<usize>) -> Shape {
    let band = lines
        .each
        .iter()
        .find(|(line, _)| Some(*line) == stands_at)
        .map(|(_, rect)| whole.with_min_y(rect.top()).with_max_y(rect.bottom()));

    band.map_or(Shape::Noop, |band| {
        Shape::rect_filled(band, 0.0, look::HOVERED)
    })
}
