use std::collections::BTreeSet;

use egui::{Align, Key, Rect, RichText, Role, ScrollArea, Sense, Ui, UiBuilder, pos2, vec2};
use laurus_script::{ME, Onward, Settable, Shown, Unfit};

use super::{is_escaped, name_in_code};
use crate::{
    aloud::{self, End, Laid, Thing},
    bench::Ask,
    commands::{Command, INTO_THE_CALL, OUT_OF_THE_CALL, RUNS_ON, TO_THE_NEXT_LINE},
    look::{self, Marked, ROW},
    scripts::stood::Stood,
};

pub const THE_CALLS: &str = "Calls that led here";
pub const WHAT_IS_HELD: &str = "What is held here";
pub const TYPED_ANEW: &str = "The new value of";
const ONLY_THE_INNERMOST: &str = "Only what the innermost call holds can be changed";
const JUST_CAME_BACK: &str = "Nothing can be changed as a call has just come back";
const CANNOT_BE_CHANGED: &str =
    "Only a number, a flag or a line of text that is shown whole and is no constant can be changed";
const CAN_BE_CHANGED: &str = "Enter or a click on the value changes it";
const SHARE_OF_WHY_IT_IS_REFUSED: f32 = 0.6;
const NARROWEST_FOR_BOTH_ACROSS: f32 = 440.0;
const LOWEST_FOR_ONE_OVER_THE_OTHER: f32 = ROW * 7.0;
const SHARE_OF_THE_CALLS: f32 = 0.4;
const MOST_SHARE_OF_THE_CALLS: f32 = 0.55;
const NARROWEST_CALLS: f32 = 132.0;
const SHARE_OF_A_NAME: f32 = 0.4;
const MOST_CALLS_AT_ONCE: usize = 4;
const GOES_ON_BY: [(Command, Onward); 4] = [
    (RUNS_ON, Onward::RunsOn),
    (TO_THE_NEXT_LINE, Onward::ToTheNextLine),
    (INTO_THE_CALL, Onward::IntoACall),
    (OUT_OF_THE_CALL, Onward::OutOfTheCall),
];

#[derive(Default)]
pub struct Standing {
    chosen: Vec<String>,
    turned: BTreeSet<Vec<String>>,
    edit: Option<Edit>,
}

struct Edit {
    path: Vec<String>,
    takes: Settable,
    was: String,
    typed: String,
    wrong: Option<Unfit>,
    takes_the_focus: bool,
}

impl Standing {
    pub const fn is_typed_anew(&self) -> bool {
        self.edit.is_some()
    }
}

enum Edited {
    Stays,
    LeftAsItWas,
    Sets(Onward),
    Refused(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Row {
    path: Vec<String>,
    pub name: String,
    pub says: String,
    is_open: Option<bool>,
    takes: Option<Settable>,
    hint: Option<&'static str>,
}

pub(super) struct Listed {
    pub salt: &'static str,
    pub named: &'static str,
    pub chosen: Option<usize>,
}

pub(super) struct Heard {
    pub goes_to: Option<usize>,
    pub is_clicked: bool,
    pub is_entered: bool,
    turns: Option<usize>,
    edits: Option<usize>,
}

impl Row {
    pub(super) fn plain(name: String, says: String, hint: &'static str) -> Self {
        Self {
            path: vec![name.clone()],
            name,
            says,
            is_open: None,
            takes: None,
            hint: Some(hint),
        }
    }

    fn told(&self) -> String {
        let is_open = match self.is_open {
            Some(true) => ", open",
            Some(false) => ", closed",
            None => "",
        };

        if self.says.is_empty() {
            format!("{}{is_open}", self.name)
        } else {
            format!("{}: {}{is_open}", self.name, self.says)
        }
    }
}

fn parted(rect: Rect, row: &Row) -> (Rect, Rect, f32) {
    let depth = row.path.len().saturating_sub(1) as f32;
    let inside = rect.shrink2(vec2(look::PAD, 0.0));

    let turns_at = inside.left() + depth * look::SPACE + look::ICON * 0.5;
    let begins = turns_at + look::ICON * 0.5 + look::TIGHT;
    let ends = (inside.left() + inside.width() * SHARE_OF_A_NAME).max(begins + look::SECTION);

    let names = inside.with_min_x(begins).with_max_x(ends);
    let says = inside.with_min_x(ends + look::GAP);

    (names, says, turns_at)
}

fn paint(ui: &Ui, rect: Rect, row: &Row, is_typed_over: bool) {
    let (names, says, turns_at) = parted(rect, row);

    if let Some(is_open) = row.is_open {
        look::turn(ui, pos2(turns_at, rect.center().y), look::QUIET, is_open);
    }

    name_in_code(ui, names, &row.name, look::TEXT);

    if says.is_positive() && !is_typed_over {
        name_in_code(ui, says, &row.says, look::QUIET);
    }
}

pub(super) fn listed(
    ui: &mut Ui,
    listed: &Listed,
    rows: &[Row],
    paints: impl Fn(&Ui, Rect, &Row),
    then: impl FnOnce(&mut Ui, &Laid, &egui::Response),
) -> Heard {
    let mut heard = Heard {
        goes_to: None,
        is_clicked: false,
        is_entered: false,
        turns: None,
        edits: None,
    };

    ScrollArea::vertical()
        .id_salt(listed.salt)
        .auto_shrink(false)
        .show(ui, |ui| {
            let across = ui.available_width();
            let (whole, _) =
                ui.allocate_exact_size(vec2(across, rows.len() as f32 * ROW), Sense::hover());

            let laid = Laid {
                first: Rect::from_min_size(whole.min, vec2(across, ROW)),
                columns: 1,
                across: 0.0,
                down: ROW,
            };
            let seen = ui.clip_rect();
            let stop = aloud::stop(ui, seen, listed.salt, listed.named);
            let stands_on = listed.chosen.unwrap_or(0);

            let shown: Vec<(usize, egui::Response)> = (0..rows.len())
                .filter(|at| seen.intersects(laid.at(*at)))
                .map(|at| {
                    let response = ui.interact(
                        laid.at(at),
                        ui.scope_id().with((listed.salt, at)),
                        Sense::CLICK,
                    );

                    (at, response)
                })
                .collect();

            for (at, response) in &shown {
                let row = &rows[*at];
                let marked = if listed.chosen == Some(*at) {
                    Marked::Chosen
                } else {
                    Marked::Not
                };

                look::named(ui, response, &row.told());
                look::band(ui, response, marked);
                paints(ui, laid.at(*at), row);

                if response.clicked() {
                    aloud::is_pressed_into(&stop);
                    heard.goes_to = Some(*at);
                    heard.is_clicked = true;
                    heard.turns = row.is_open.map(|_| *at);

                    let (_, says, _) = parted(laid.at(*at), row);
                    let is_on_the_value = response
                        .interact_pointer_pos()
                        .is_some_and(|pointer| pointer.x >= says.left());

                    if row.takes.is_some() && is_on_the_value {
                        heard.edits = Some(*at);
                    }
                }

                let hint = row.hint.map(|hint| format!("\n{hint}")).unwrap_or_default();

                response.clone().on_hover_text(format!(
                    "{}{hint}",
                    format!("{}\n{}", row.name, row.says).trim_end()
                ));
            }

            let asked = aloud::things(
                ui,
                &stop,
                Some(&stands_on),
                shown.iter().map(|(at, response)| Thing {
                    of: *at,
                    shown: aloud::Shown::As(response.clone()),
                    is: Role::Button,
                    name: rows[*at].told(),
                    is_chosen: listed.chosen == Some(*at),
                }),
            );
            let pressed = aloud::pressed(ui, &stop);
            let stood = rows.get(stands_on);
            let is_open = stood.and_then(|row| row.is_open);

            if pressed.opens && is_open.is_some()
                || pressed.goes.right > 0 && is_open == Some(false)
                || pressed.goes.right < 0 && is_open == Some(true)
            {
                heard.turns = Some(stands_on);
            }

            heard.is_entered = pressed.opens;

            if pressed.opens && stood.is_some_and(|row| row.takes.is_some()) {
                heard.edits = Some(stands_on);
            }

            let above = stood.and_then(|row| {
                let above = row.path.split_last()?.1;

                rows.iter().position(|row| row.path == above)
            });
            let along = pressed.goes.down + pressed.pages * laid.a_page(ui);

            let goes = match pressed.ends_at {
                Some(End::First) => aloud::after(rows.len(), Some(0), 0),
                Some(End::Last) => aloud::after(rows.len(), None, -1),
                None if along != 0 => aloud::after(rows.len(), listed.chosen, along),
                None if pressed.goes.right < 0 && is_open != Some(true) => above,

                None if pressed.goes.right > 0 && is_open == Some(true) => {
                    aloud::after(rows.len(), Some(stands_on), 1)
                }

                None => None,
            };

            if let Some(to) = asked.or(goes) {
                heard.goes_to = Some(to);
                ui.scroll_to_rect(laid.at(to), None);
            }

            aloud::stands_at(ui, &stop, Some(laid.at(stands_on)));
            aloud::ring(ui, &stop, laid.at(stands_on));
            then(ui, &laid, &stop);
        });

    heard
}

impl Standing {
    fn is_open(&self, path: &Vec<String>) -> bool {
        let is_open_at_first = path.as_slice() == [ME];

        self.turned.contains(path) != is_open_at_first
    }

    fn lays(&self, above: &[String], shown: &Shown, why_not: &'static str, rows: &mut Vec<Row>) {
        let mut path = above.to_vec();

        path.push(shown.name.clone());

        let holds_more = !shown.within.is_empty() || shown.left_out > 0;
        let is_open = holds_more.then(|| self.is_open(&path));

        rows.push(Row {
            path: path.clone(),
            name: shown.name.clone(),
            says: shown.says.clone(),
            is_open,
            takes: shown.takes.clone(),
            hint: shown
                .takes
                .as_ref()
                .map(|_| CAN_BE_CHANGED)
                .or_else(|| (path.len() == 1).then_some(why_not)),
        });

        if is_open != Some(true) {
            return;
        }

        for within in &shown.within {
            self.lays(&path, within, why_not, rows);
        }

        if shown.left_out > 0 {
            path.push(String::new());
            rows.push(Row {
                path,
                name: "…".to_owned(),
                says: format!("and {} more", shown.left_out),
                is_open: None,
                takes: None,
                hint: None,
            });
        }
    }

    fn rows(&self, stood: &Stood) -> Vec<Row> {
        let mut rows = Vec::new();
        let holds = stood
            .looked_at()
            .into_iter()
            .flat_map(|level| &level.holds)
            .filter(|shown| shown.name != ME);
        let why_not = match (stood.level, stood.still.is_lent) {
            (0, true) => CANNOT_BE_CHANGED,
            (0, false) => JUST_CAME_BACK,
            _ => ONLY_THE_INNERMOST,
        };

        for shown in holds.chain([&stood.still.me]) {
            self.lays(&[], shown, why_not, &mut rows);
        }

        rows
    }

    pub fn head(ui: &mut Ui, stood: &Stood, asks: &mut Vec<Ask>) {
        look::head(ui, |ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            for (command, onward) in GOES_ON_BY {
                let hint = match command.keys {
                    "" => format!("{}\nF5", command.said),
                    keys => format!("{}\n{keys}", command.said),
                };

                if look::icon_button(ui, command.icon, command.said)
                    .on_hover_text(hint)
                    .clicked()
                {
                    asks.push(Ask::GoOn(onward));
                }
            }

            ui.add_space(look::GAP);

            let words = ui.available_rect_before_wrap();
            let said = stood.said();

            look::name(ui, words, &said, look::TEXT);
            ui.allocate_rect(words, Sense::hover())
                .on_hover_text(stood.told());
            aloud::says(ui, "stands still", &stood.told());
        });
        look::rule(ui);
    }

    fn calls(&self, ui: &mut Ui, stood: &Stood, asks: &mut Vec<Ask>) {
        let rows: Vec<Row> = stood
            .still
            .levels
            .iter()
            .enumerate()
            .map(|(at, level)| Row {
                path: vec![at.to_string()],
                name: level.function.clone(),
                says: format!("{}:{}", level.file, level.line),
                is_open: None,
                takes: None,
                hint: None,
            })
            .collect();

        let heard = listed(
            ui,
            &Listed {
                salt: "calls",
                named: THE_CALLS,
                chosen: Some(stood.level),
            },
            &rows,
            paint_a_call,
            |_, _, _| {},
        );

        if let Some(level) = heard.goes_to {
            asks.push(Ask::LookAtTheCall(level));
        }
    }

    fn held(&mut self, ui: &mut Ui, stood: &Stood, asks: &mut Vec<Ask>) -> Option<String> {
        let rows = self.rows(stood);
        let chosen = rows.iter().position(|row| row.path == self.chosen);
        let typed_at = self.edit.as_ref().and_then(|edit| {
            rows.iter()
                .position(|row| row.path == edit.path && row.takes.as_ref() == Some(&edit.takes))
        });

        if typed_at.is_none() {
            self.edit = None;
        }

        let edit = &mut self.edit;
        let mut edited = Edited::Stays;

        let heard = listed(
            ui,
            &Listed {
                salt: "held",
                named: WHAT_IS_HELD,
                chosen,
            },
            &rows,
            |ui, rect, row| {
                paint(ui, rect, row, typed_at.is_some_and(|at| rows[at] == *row));
            },
            |ui, laid, stop| {
                if let Some((edit, at)) = edit.as_mut().zip(typed_at) {
                    let (_, says, _) = parted(laid.at(at), &rows[at]);

                    edited = typed_over(ui, says, edit, stop);
                }
            },
        );

        if let Some(row) = heard.goes_to.and_then(|at| rows.get(at)) {
            self.chosen.clone_from(&row.path);
        }

        if let Some(row) = heard.turns.and_then(|at| rows.get(at))
            && !self.turned.remove(&row.path)
        {
            self.turned.insert(row.path.clone());
        }

        let mut said = None;

        match edited {
            Edited::Stays => {}
            Edited::LeftAsItWas => self.edit = None,

            Edited::Sets(onward) => {
                asks.insert(0, Ask::GoOn(onward));
                self.edit = None;
            }

            Edited::Refused(why) => {
                said = Some(why);
                self.edit = None;
            }
        }

        if let Some(row) = heard.edits.and_then(|at| rows.get(at))
            && let Some(takes) = &row.takes
        {
            let was = match takes {
                Settable::Text(text) => text.clone(),
                Settable::Whole | Settable::Number | Settable::Flag => row.says.clone(),
            };

            self.edit = Some(Edit {
                path: row.path.clone(),
                takes: takes.clone(),
                typed: was.clone(),
                was,
                wrong: None,
                takes_the_focus: true,
            });
        }

        said
    }

    pub fn show(&mut self, ui: &mut Ui, stood: &Stood, asks: &mut Vec<Ask>) -> Option<String> {
        let whole = ui.available_rect_before_wrap();
        let hair = look::hair(ui.ctx());
        let is_wide = whole.width() >= NARROWEST_FOR_BOTH_ACROSS
            || whole.height() < LOWEST_FOR_ONE_OVER_THE_OTHER;

        let (calls_in, held_in) = if is_wide {
            let wide = (whole.width() * SHARE_OF_THE_CALLS)
                .max(NARROWEST_CALLS)
                .min(whole.width() * MOST_SHARE_OF_THE_CALLS);
            let calls_in = whole.with_max_x(whole.left() + wide);

            (calls_in, whole.with_min_x(calls_in.right() + hair))
        } else {
            let calls = stood.still.levels.len().clamp(1, MOST_CALLS_AT_ONCE) as f32;
            let high = ROW * (calls + 1.0);
            let calls_in = whole.with_max_y(whole.top() + high.min(whole.height() * 0.5));

            (calls_in, whole.with_min_y(calls_in.bottom() + hair))
        };

        ui.painter().rect_filled(
            if is_wide {
                Rect::from_x_y_ranges(calls_in.right()..=held_in.left(), whole.y_range())
            } else {
                Rect::from_x_y_ranges(whole.x_range(), calls_in.bottom()..=held_in.top())
            },
            0.0,
            look::LINE,
        );

        ui.scope_builder(UiBuilder::new().max_rect(calls_in), |ui| {
            ui.set_clip_rect(calls_in);
            headed(ui, THE_CALLS);
            self.calls(ui, stood, asks);
        });

        let said = ui
            .scope_builder(UiBuilder::new().max_rect(held_in), |ui| {
                ui.set_clip_rect(held_in);
                headed(ui, WHAT_IS_HELD);
                self.held(ui, stood, asks)
            })
            .inner;

        ui.allocate_rect(whole, Sense::hover());

        said
    }
}

fn typed_over(ui: &mut Ui, says: Rect, edit: &mut Edit, stop: &egui::Response) -> Edited {
    let name = edit.path.last().cloned().unwrap_or_default();
    let refused = edit.wrong.map(|wrong| wrong.to_string());

    let field_in = match &refused {
        Some(_) => says.with_max_x(says.right() - says.width() * SHARE_OF_WHY_IT_IS_REFUSED),
        None => says,
    };
    let tone = if refused.is_some() {
        look::WARNING
    } else {
        look::TEXT
    };

    let field = ui.put(
        field_in,
        look::field(&mut edit.typed)
            .id(egui::Id::unique("a value typed anew"))
            .font(look::code(look::BODY))
            .text_color(tone)
            .desired_width(field_in.width()),
    );

    look::named_as(ui, &field, Role::TextInput, &format!("{TYPED_ANEW} {name}"));

    if let Some(why) = &refused {
        look::name(
            ui,
            says.with_min_x(field_in.right() + look::GAP),
            why,
            look::WARNING,
        );
        aloud::says(ui, "a value is refused", why);
    }

    if std::mem::take(&mut edit.takes_the_focus) {
        field.request_focus();
    }

    if field.changed() {
        edit.wrong = None;
    }

    if is_escaped(ui, &field) {
        aloud::is_pressed_into(stop);

        return Edited::LeftAsItWas;
    }

    if !field.lost_focus() {
        return Edited::Stays;
    }

    let is_entered = ui.input(|input| input.key_pressed(Key::Enter));

    if edit.typed == edit.was {
        if is_entered {
            aloud::is_pressed_into(stop);
        }

        return Edited::LeftAsItWas;
    }

    match edit.takes.reads(&edit.typed) {
        Ok(to) => {
            if is_entered {
                aloud::is_pressed_into(stop);
            }

            Edited::Sets(Onward::Sets {
                name: name.into(),
                to,
            })
        }

        Err(unfit) if is_entered => {
            edit.wrong = Some(unfit);
            edit.takes_the_focus = true;

            Edited::Stays
        }

        Err(unfit) => Edited::Refused(format!("{name} stays as it was: {unfit}")),
    }
}

fn paint_a_call(ui: &Ui, rect: Rect, row: &Row) {
    let inside = rect.shrink2(vec2(look::PAD, 0.0));
    let names = inside.with_max_x(inside.center().x);

    let places = inside.with_min_x(names.right() + look::GAP);

    name_in_code(ui, names, &row.name, look::TEXT);
    look::name(ui, places, &row.says, look::DIM);
}

fn headed(ui: &mut Ui, said: &str) {
    ui.allocate_ui_with_layout(
        vec2(ui.available_width(), ROW),
        egui::Layout::left_to_right(Align::Center),
        |ui| {
            ui.set_min_height(ROW);
            ui.add_space(look::PAD);
            ui.label(
                RichText::new(said)
                    .size(look::SMALL_TYPE)
                    .family(look::strong())
                    .color(look::DIM),
            );
        },
    );
}
