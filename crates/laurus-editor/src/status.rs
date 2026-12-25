use std::time::Duration;

use egui::{Align, Button, Color32, Frame, Layout, Margin, Panel, RichText, Sense, Ui, vec2};
use laurus_render::Room;

use crate::{
    aloud,
    bench::{Ask, Bench},
    bringing::Copying,
    dock::{Pane, workspaces::Workspace},
    glyph::Icon,
    look,
    panels::{
        free::sized,
        messages::{icon, tone},
    },
};

const TRACK: egui::Vec2 = vec2(48.0, look::SMALL);
const A_DOT: f32 = TRACK.y / TRACK.x;

pub struct Told {
    pub fraction_of_a_second: f32,
    pub copies: Option<Copying>,
    pub brings: Option<String>,
    pub missing: usize,
    pub opens_for: Option<Duration>,
    pub room: Room,
}

fn counted(count: usize, one: &str, several: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { several })
}

fn how_far(ui: &mut Ui, said: &str, share: f32) {
    let (track, _) = ui.allocate_exact_size(TRACK, Sense::hover());
    let said = format!("{said}  {:.0}%", share * 100.0);

    look::share(ui, track, share.max(A_DOT));
    ui.add(egui::Label::new(RichText::new(said).small().color(look::QUIET)).truncate());
}

fn going_on(ui: &mut Ui, bench: &mut Bench, told: &Told) {
    let quiet = |said: String| RichText::new(said).small().color(look::QUIET);

    if let Some(opens_for) = told.opens_for {
        ui.label(quiet(format!("Opening {:.0} s", opens_for.as_secs_f32())));
    }

    if told.missing > 0 {
        let said = counted(told.missing, "missing model", "missing models");

        ui.label(RichText::new(said).small().color(look::WARNING));
    }

    if let Some(copying) = &told.copies {
        how_far(ui, &format!("Copying {}", copying.file), copying.share());
    } else if let Some(fetch) = bench.fetching.first() {
        how_far(ui, &format!("Fetching {}", fetch.named), fetch.share());
    } else if let Some(deed) = bench.versions.going {
        let step = bench
            .versions
            .steps()
            .pop()
            .map_or_else(String::new, |step| match step.of {
                Some(of) if step.is_of_bytes => {
                    format!("  {} of {}", sized(step.done as u64), sized(of as u64))
                }

                Some(of) => format!("  {} {} of {of}", step.name, step.done),
                None if step.done > 0 => format!("  {} {}", step.name, step.done),
                None => format!("  {}", step.name),
            });

        ui.add(egui::Spinner::new().size(look::BODY).color(look::QUIET));
        ui.add(egui::Label::new(quiet(format!("{}{step}", deed.going()))).truncate());
    } else if let Some(into) = bench.exporting.going_into() {
        ui.add(egui::Spinner::new().size(look::BODY).color(look::QUIET));
        ui.add(egui::Label::new(quiet(format!("Exporting into {}", into.display()))).truncate());
    } else if let Some(into) = bench.filming.going_into() {
        let named = into.file_name().unwrap_or_default().to_string_lossy();

        match bench.filming.share() {
            _ if bench.filming.is_stopping() => {
                ui.add(egui::Label::new(quiet(format!("Stopping {named}"))).truncate());
            }

            Some(share) => how_far(ui, &format!("Filming {named}"), share),

            None => {
                ui.add(egui::Spinner::new().size(look::BODY).color(look::QUIET));
                ui.add(egui::Label::new(quiet(format!("Filming {named}"))).truncate());
            }
        }
    } else if let Some(brings) = &told.brings {
        ui.add(egui::Spinner::new().size(look::BODY).color(look::QUIET));
        ui.add(egui::Label::new(quiet(format!("Loading {brings}"))).truncate());
    } else if let Some(last) = bench.messages.last()
        && leads(
            ui,
            Some((icon(last.level), tone(last.level))),
            &last.said,
            "The last message. A click shows them all",
        )
    {
        bench.asks.push(Ask::Show(Pane::Messages));
    }
}

fn leads(ui: &mut Ui, icon: Option<(Icon, Color32)>, said: &str, hint: &str) -> bool {
    look::flat(ui, |ui| {
        ui.spacing_mut().interact_size.y = look::CONTROL;
        ui.spacing_mut().button_padding = vec2(look::GAP, 0.0);

        let words = RichText::new(said).small().color(look::QUIET);
        let response = match icon {
            Some((icon, tone)) => ui.add(Button::new((icon.toned(tone), words)).truncate()),
            None => ui.add(Button::new(words)),
        };

        response.on_hover_text(hint).clicked()
    })
}

fn measured(ui: &mut Ui, bench: &mut Bench, told: &Told) {
    let gibibytes = |bytes: u64| bytes as f64 / f64::from(1 << 30);
    let gpu = format!(
        "GPU {:.1} / {:.1} GiB",
        gibibytes(told.room.used),
        gibibytes(told.room.most)
    );

    if leads(ui, None, &gpu, "Graphics memory in use by all applications") {
        bench.asks.push(Ask::Show(Pane::Profiler));
    }

    if told.fraction_of_a_second > 0.0 {
        let frame = format!("{:.1} ms", told.fraction_of_a_second * 1e3);

        if leads(
            ui,
            None,
            &frame,
            "Average frame time. A click shows where it goes",
        ) {
            bench.asks.push(Ask::TurnTo(Workspace::Measure));
        }
    }
}

fn branch(ui: &mut Ui, bench: &mut Bench) {
    let Some(look) = &bench.versions.look else {
        return;
    };
    let Some(on) = look.head.branch() else {
        return;
    };

    let said = match look.changes.len() {
        0 => on.to_owned(),
        changes => format!("{on}  {changes} changed"),
    };

    if leads(
        ui,
        Some((Icon::Branch, look::QUIET)),
        &said,
        "The branch the project is on. A click shows what changed",
    ) {
        bench.asks.push(Ask::Show(Pane::Git));
    }
}

pub fn status(ui: &mut Ui, bench: &mut Bench, told: &Told, is_in_the_game: bool, metrics: bool) {
    const ROOM_FOR_WHAT_IS_MEASURED: f32 = 560.0;
    const ROOM_FOR_THE_BRANCH: f32 = 860.0;

    let frame = Frame::new()
        .fill(look::UNDER_ALL)
        .inner_margin(Margin::symmetric(look::PAD as i8, 0));

    Panel::bottom("status")
        .exact_size(look::STATUS)
        .frame(frame)
        .show_separator_line(false)
        .show(ui, |ui| {
            if let Some(last) = bench.messages.last() {
                aloud::says(ui, "last message", &last.said);
            }

            ui.horizontal_centered(|ui| {
                let quiet = |said: String| RichText::new(said).small().color(look::QUIET);
                let wide = ui.available_width();

                ui.spacing_mut().item_spacing.x = look::SPACE;

                if bench.plays {
                    let (does, tone, said) = if bench.looking_back.is_back() {
                        (
                            "An earlier moment",
                            look::WARNING,
                            "F7 and F8 go a step back and on, Ctrl+Shift+F8 goes back to the run",
                        )
                    } else if bench.scripts.stood.is_some() {
                        (
                            "Stands still",
                            look::ACCENT,
                            "F5 runs on, Esc stops the game",
                        )
                    } else if bench.is_held {
                        (
                            "Held still",
                            look::ACCENT,
                            "Ctrl+F5 lets it go, Ctrl+Shift+F5 leads it on a step",
                        )
                    } else if is_in_the_game && bench.is_the_console_open {
                        (
                            "Playing",
                            look::SUCCESS,
                            "Esc closes the console, and then releases the pointer",
                        )
                    } else if is_in_the_game {
                        ("Playing", look::SUCCESS, "Esc releases the pointer")
                    } else {
                        (
                            "Playing",
                            look::SUCCESS,
                            "Click the view or press Enter in it to take control",
                        )
                    };

                    ui.label(
                        RichText::new(does)
                            .small()
                            .family(look::medium())
                            .color(tone),
                    );
                    ui.label(quiet(said.to_owned()));
                } else if wide > ROOM_FOR_THE_BRANCH {
                    branch(ui, bench);
                }

                if let Some(document) = &bench.document {
                    ui.label(quiet(counted(
                        document.scene().entities.len(),
                        "entity",
                        "entities",
                    )));
                }

                if bench.chosen.len() > 1 {
                    ui.label(quiet(format!("{} selected", bench.chosen.len())));
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = look::SMALL;

                    if wide > ROOM_FOR_WHAT_IS_MEASURED && metrics {
                        measured(ui, bench, told);
                        ui.add_space(look::PAD);
                    }

                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        going_on(ui, bench, told);
                    });
                });
            });
        });
}
