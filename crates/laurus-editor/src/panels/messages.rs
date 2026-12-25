use std::time::Duration;

use egui::{Align, Label, Layout, RichText, ScrollArea, Sense, Ui, vec2};
use tracing::Level;

use crate::{
    aloud,
    bench::Ask,
    glyph::Icon,
    log::{Message, Messages},
    look::{self, Marked},
    looking_back::told,
};

pub const CLEARS: &str = "Clear the messages";
pub const COPIES: &str = "Copy this message";
pub const OPENS_THE_SCRIPT: &str = "Open the script where it says";
const ROOM_FOR_ONE_ROW: f32 = 480.0;
const SEARCH: f32 = 220.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Sort {
    Failures,
    Warnings,
    Notices,
}

#[derive(Default)]
pub struct Told {
    hidden: [bool; Sort::ALL.len()],
    sought: String,
}

impl Sort {
    const ALL: [Self; 3] = [Self::Failures, Self::Warnings, Self::Notices];

    const fn of(level: Level) -> Self {
        match level {
            Level::ERROR => Self::Failures,
            Level::WARN => Self::Warnings,
            _ => Self::Notices,
        }
    }

    const fn title(self) -> &'static str {
        match self {
            Self::Failures => "Errors",
            Self::Warnings => "Warnings",
            Self::Notices => "Notices",
        }
    }

    const fn icon(self) -> Icon {
        match self {
            Self::Failures => Icon::Failure,
            Self::Warnings => Icon::Warning,
            Self::Notices => Icon::Notice,
        }
    }
}

pub fn tone(level: Level) -> egui::Color32 {
    match level {
        Level::ERROR => look::WRONG,
        Level::WARN => look::WARNING,
        Level::INFO => look::QUIET,
        _ => look::DIM,
    }
}

pub const fn icon(level: Level) -> Icon {
    Sort::of(level).icon()
}

impl Told {
    fn sorts(&mut self, ui: &mut Ui, counts: [usize; Sort::ALL.len()]) {
        look::segments(ui, |ui| {
            for sort in Sort::ALL {
                let hidden = &mut self.hidden[sort as usize];
                let said = counts[sort as usize].to_string();
                let does = if *hidden { "Show" } else { "Hide" };

                let response = look::toggle(ui, !*hidden, (sort.icon().atom(), said));

                look::named(ui, &response, sort.title());

                if response
                    .on_hover_text(format!("{does} {}", sort.title().to_lowercase()))
                    .clicked()
                {
                    *hidden = !*hidden;
                }
            }
        });
    }

    fn head(&mut self, ui: &mut Ui, messages: &Messages, is_empty: bool) {
        let is_wide = ui.available_width() >= ROOM_FOR_ONE_ROW;
        let counts = messages.looked_over(|kept| {
            let mut counts = [0; Sort::ALL.len()];

            for message in kept {
                counts[Sort::of(message.level) as usize] += 1;
            }

            counts
        });

        look::head(ui, |ui| {
            self.sorts(ui, counts);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.add_enabled_ui(!is_empty, |ui| {
                    if look::icon_button(ui, Icon::Delete, CLEARS)
                        .on_hover_text(CLEARS)
                        .clicked()
                    {
                        messages.clear();
                    }
                });

                if is_wide {
                    look::search(ui, &mut self.sought, SEARCH);
                }
            });
        });

        if !is_wide {
            look::head(ui, |ui| {
                let width = ui.available_width();

                look::search(ui, &mut self.sought, width);
            });
        }

        look::rule(ui);
    }

    pub fn show(
        &mut self,
        ui: &mut Ui,
        messages: &Messages,
        until: Option<Duration>,
        asks: &mut Vec<Ask>,
    ) {
        let is_empty = messages.count() == 0;
        let sought = self.sought.trim().to_lowercase();

        ui.spacing_mut().item_spacing.y = 0.0;
        self.head(ui, messages, is_empty);

        if is_empty {
            look::nothing(
                ui,
                Icon::Messages,
                "Nothing to tell",
                "What fails, what is missing and what scripts print is told here",
            );
            return;
        }

        if let Some(until) = until {
            let later = messages.looked_over(|kept| {
                kept.iter()
                    .filter(|message| is_after(message, until))
                    .count()
            });

            look::quiet(ui, &said_of_the_later(later, until));
        }

        let shown: Vec<usize> = messages.looked_over(|kept| {
            let is_shown = |message: &Message| {
                let is_sought = sought.is_empty() || message.said.to_lowercase().contains(&sought);

                let is_yet_to_come = until.is_some_and(|until| is_after(message, until));

                is_sought && !is_yet_to_come && !self.hidden[Sort::of(message.level) as usize]
            };

            kept.iter()
                .enumerate()
                .filter(|(_, message)| is_shown(message))
                .map(|(at, _)| at)
                .collect()
        });

        if shown.is_empty() {
            look::nothing(
                ui,
                Icon::Search,
                "No message like that",
                "Show another kind of them, or look for fewer letters",
            );
            return;
        }

        ScrollArea::vertical()
            .auto_shrink(false)
            .stick_to_bottom(true)
            .show_rows(ui, look::ROW, shown.len(), |ui, rows| {
                for at in &shown[rows] {
                    for message in messages.among(*at..*at + 1) {
                        ui.push_id(at, |ui| row(ui, &message, asks));
                    }
                }
            });
    }
}

fn is_after(message: &Message, until: Duration) -> bool {
    message.at.is_some_and(|at| at >= until)
}

fn said_of_the_later(later: usize, until: Duration) -> String {
    let until = told(until);

    match later {
        0 => format!("As it was at {until}"),
        1 => format!("As it was at {until}: 1 later message is left out"),
        _ => format!("As it was at {until}: {later} later messages are left out"),
    }
}

fn row(ui: &mut Ui, message: &Message, asks: &mut Vec<Ask>) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::hover());
    let is_pointed_at = ui.rect_contains_pointer(rect);

    aloud::line(ui, &response, &message.said);

    if is_pointed_at {
        look::band(ui, &response, Marked::Not);
    }

    let within = rect.shrink2(vec2(look::SPACE, 0.0));
    let copies = egui::Rect::from_center_size(
        within.right_center() - vec2(look::CONTROL * 0.5 - look::PAD, 0.0),
        vec2(look::CONTROL, look::ROW),
    );

    icon(message.level).paint(
        ui.painter(),
        within.left_center() + vec2(look::ICON * 0.5, 0.0),
        tone(message.level),
    );

    let opens = message
        .spot
        .as_ref()
        .map(|spot| (spot, copies.translate(vec2(-copies.width(), 0.0))));
    let ends_at = opens.as_ref().map_or(copies, |(_, opens)| *opens).left();

    let mut words = within
        .with_min_x(within.left() + look::ICON + look::PAD)
        .with_max_x(ends_at - look::SMALL);

    if message.times > 1 {
        let times = format!("×{}", message.times);

        look::figure(ui, words, &times, look::DIM);
        words.max.x -= look::SECTION + look::PAD;
    }

    let said = RichText::new(message.said.replace('\n', " "));

    ui.scope_builder(
        egui::UiBuilder::new()
            .max_rect(words)
            .layout(Layout::left_to_right(Align::Center)),
        |ui| ui.add(Label::new(said).selectable(true).truncate()),
    )
    .inner
    .on_hover_text(&message.said);

    if look::icon_seen_when(ui, copies, (Icon::Copy, COPIES), is_pointed_at)
        .on_hover_text(COPIES)
        .clicked()
    {
        ui.ctx().copy_text(message.said.clone());
    }

    if let Some((spot, opens)) = opens
        && look::icon_seen_when(ui, opens, (Icon::Script, OPENS_THE_SCRIPT), is_pointed_at)
            .on_hover_text(OPENS_THE_SCRIPT)
            .clicked()
    {
        asks.push(Ask::GoToLine {
            path: spot.path.clone(),
            line: spot.line,
        });
    }
}
