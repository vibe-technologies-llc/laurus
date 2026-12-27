use std::path::PathBuf;

use egui::{Key, Modifiers, Rect, Ui, pos2, vec2};

use super::{
    name_in_code,
    standing::{Listed, Row, listed},
};
use crate::{
    bench::Ask,
    commands::LETS_ALL_MARKS_GO,
    glyph::Icon,
    look::{self, ROW},
    scripts::{
        Scripts,
        every_mark::{EveryMark, Lacks},
    },
};

pub const THE_MARKS: &str = "Marks";
pub const ALL_THE_MARKS: &str = "Every line the game stops at";
const MOST_ROWS_AT_ONCE: usize = 6;
const LETS_IT_GO: &str = "Delete or the cross lets it go";
const SHARE_OF_A_PLACE: f32 = 0.4;

#[derive(Default)]
pub struct Every {
    is_open: bool,
    chosen: Option<(PathBuf, usize)>,
}

fn said_of(mark: &EveryMark) -> String {
    let mut said = mark.says.clone();

    if let Some(condition) = &mark.only_if {
        said.push_str(&format!(", only if {condition}"));
    }

    match mark.lacks {
        Some(Lacks::TheFile) => said.push_str(", the file is gone"),
        Some(Lacks::AnythingThatRuns) => said.push_str(", nothing runs on the line"),
        None => {}
    }

    said
}

fn cross_in(rect: Rect) -> Rect {
    rect.with_min_x(rect.right() - look::CONTROL)
}

fn paint(ui: &Ui, rect: Rect, row: &Row, is_dim: bool) {
    let cross = cross_in(rect);
    let inside = rect.with_max_x(cross.left()).shrink2(vec2(look::PAD, 0.0));
    let places = inside.with_max_x(inside.left() + inside.width() * SHARE_OF_A_PLACE);

    let says = inside.with_min_x(places.right() + look::GAP);
    let tone = if is_dim { look::DIM } else { look::TEXT };

    name_in_code(ui, places, &row.name, tone);
    name_in_code(
        ui,
        says,
        &row.says,
        if is_dim { look::DIM } else { look::QUIET },
    );
    Icon::Close.paint(
        ui.painter(),
        pos2(cross.center().x, cross.center().y),
        look::QUIET,
    );
}

impl Every {
    pub fn high(&self, scripts: &Scripts) -> f32 {
        if !scripts.has_any_mark() {
            return 0.0;
        }

        let rows = if self.is_open {
            scripts.listing.each.len().min(MOST_ROWS_AT_ONCE)
        } else {
            0
        };

        look::CONTROL + look::SMALL * 2.0 + rows as f32 * ROW
    }

    pub fn show(&mut self, ui: &mut Ui, scripts: &Scripts, asks: &mut Vec<Ask>) -> bool {
        let marks = &scripts.listing.each;

        look::head(ui, |ui| {
            let said = format!("{THE_MARKS} ({})", marks.len());

            if look::toggle(ui, self.is_open, said)
                .on_hover_text(ALL_THE_MARKS)
                .clicked()
            {
                self.is_open = !self.is_open;
            }

            if self.is_open && ui.button(LETS_ALL_MARKS_GO.said).clicked() {
                asks.push(Ask::LetsAllMarksGo);
            }
        });

        if !self.is_open {
            return false;
        }

        let chosen = self.chosen.as_ref().and_then(|(path, line)| {
            marks
                .iter()
                .position(|mark| mark.path == *path && mark.line == *line)
        });
        let rows: Vec<Row> = marks
            .iter()
            .map(|mark| {
                Row::plain(
                    format!("{}:{}", mark.file, mark.line),
                    said_of(mark),
                    LETS_IT_GO,
                )
            })
            .collect();
        let mut let_go = None;
        let mut is_worked_in = false;

        let heard = listed(
            ui,
            &Listed {
                salt: "every mark",
                named: ALL_THE_MARKS,
                chosen,
            },
            &rows,
            |ui, rect, row| {
                let is_dim = rows
                    .iter()
                    .position(|other| other == row)
                    .is_some_and(|at| marks[at].lacks.is_some());

                paint(ui, rect, row, is_dim);
            },
            |ui, laid, stop| {
                let pointer = ui.input(|input| {
                    input
                        .pointer
                        .primary_clicked()
                        .then(|| input.pointer.interact_pos())
                        .flatten()
                });

                let_go = pointer
                    .filter(|at| ui.clip_rect().contains(*at))
                    .and_then(|at| {
                        (0..rows.len()).find(|row| cross_in(laid.at(*row)).contains(at))
                    });

                is_worked_in = stop.has_focus();

                if let_go.is_none()
                    && is_worked_in
                    && ui.input_mut(|input| input.consume_key(Modifiers::NONE, Key::Delete))
                {
                    let_go = chosen;
                }
            },
        );

        if let Some(mark) = heard.goes_to.and_then(|at| marks.get(at)) {
            self.chosen = Some((mark.path.clone(), mark.line));
        }

        let opens = heard
            .goes_to
            .filter(|_| heard.is_clicked)
            .or_else(|| heard.is_entered.then(|| chosen.unwrap_or(0)));

        if let Some(mark) = let_go.and_then(|at| marks.get(at)) {
            asks.push(Ask::LetsAMarkGo {
                path: mark.path.clone(),
                line: mark.line,
            });
        } else if let Some(mark) = opens.and_then(|at| marks.get(at)) {
            asks.push(Ask::OpenAMark {
                path: mark.path.clone(),
                line: mark.line,
            });
        }

        is_worked_in
    }
}
