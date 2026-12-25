use std::time::Duration;

use egui::{
    DragValue, EventFilter, Key, Label, Layout, Rect, Response, RichText, Role, Sense, Ui,
    UiBuilder, accesskit::Live, pos2, vec2,
};

use crate::{
    aloud,
    bench::{Ask, Bench},
    commands::{
        BACK_TO_THE_RUN, Command, LAST_THAT_HAPPENED, NEXT_THAT_HAPPENED, STEP_BACK, STEP_ON,
        THROUGH_THE_GAMES_EYE,
    },
    glyph::Icon,
    look,
    looking_back::{RunKept, Sort, Whither, told, typed},
};

pub const TIME_KEPT: &str = "The run so far";
pub const MOMENT_SHOWN: &str = "Moment shown";
const ONLY_THE_HOSTS: &str =
    "Whoever joined stays where the game stands: only the host's run is kept";
const HIGH: f32 = 22.0;
const NUMBER: f32 = 76.0;
const MARK: f32 = 2.0;
const HAND: f32 = 2.0;
const POINTED_AT_WITHIN: f32 = 5.0;
const LEAST_WIDE: f32 = 240.0;
const BUTTONS_BEFORE: [Command; 2] = [LAST_THAT_HAPPENED, STEP_BACK];
const BUTTONS_AFTER: [Command; 2] = [STEP_ON, NEXT_THAT_HAPPENED];

#[derive(Default)]
pub struct Strip {
    high: f32,
    strayed: Option<String>,
}

#[derive(Clone, Copy)]
struct Scale {
    track: Rect,
    begins: f64,
    seconds: f64,
}

impl Scale {
    fn of(track: Rect, kept: &RunKept) -> Self {
        let [begins, ends] = [kept.between.start(), kept.between.end()].map(Duration::as_secs_f64);

        Self {
            track,
            begins,
            seconds: (ends - begins).max(f64::MIN_POSITIVE),
        }
    }

    fn shows(self, at: Duration) -> f32 {
        let share = ((at.as_secs_f64() - self.begins) / self.seconds).clamp(0.0, 1.0);

        self.track.left() + self.track.width() * share as f32
    }

    fn at(self, x: f32) -> Duration {
        let share = f64::from((x - self.track.left()) / self.track.width()).clamp(0.0, 1.0);

        Duration::from_secs_f64(self.begins + self.seconds * share)
    }

    fn lasts(self, points: f32) -> Duration {
        Duration::from_secs_f64(self.seconds * f64::from(points / self.track.width()))
    }
}

const fn tone(sort: Sort) -> egui::Color32 {
    match sort {
        Sort::Scene => look::SUCCESS,
        Sort::Failure => look::WRONG,
        Sort::Mark => look::WARNING,
    }
}

fn button(ui: &mut Ui, bench: &mut Bench, command: Command) {
    let is_possible = command.is_possible(bench);
    let response = ui
        .add_enabled_ui(is_possible, |ui| {
            look::icon_button(ui, command.icon, command.said)
        })
        .inner
        .on_hover_text(format!(
            "{} ({})\n{}",
            command.said, command.keys, command.says
        ));

    if response.clicked() {
        (command.does)(bench, ui.ctx());
    }
}

fn moment(ui: &mut Ui, kept: &RunKept) -> Option<Whither> {
    let shown = kept.shown().as_secs_f64();
    let between = kept.between.start().as_secs_f64()..=kept.between.end().as_secs_f64();
    let mut asked = shown;

    let field = DragValue::new(&mut asked)
        .range(between)
        .speed(0.02)
        .update_while_editing(false)
        .custom_formatter(|seconds, _| told(Duration::from_secs_f64(seconds.max(0.0))))
        .custom_parser(|text| typed(text).map(|at| at.as_secs_f64()));
    let response = look::number(ui, NUMBER, field)
        .on_hover_text("Drag, or type a moment as minutes and seconds");

    look::named(ui, &response, MOMENT_SHOWN);

    (asked != shown).then(|| Whither::At(Duration::from_secs_f64(asked.max(0.0))))
}

fn controls(ui: &mut Ui, bench: &mut Bench, kept: &RunKept) -> Option<Whither> {
    let mut asked = None;

    ui.horizontal(|ui| {
        ui.spacing_mut().item_spacing.x = look::TIGHT;

        for command in BUTTONS_BEFORE {
            button(ui, bench, command);
        }

        asked = moment(ui, kept);

        for command in BUTTONS_AFTER {
            button(ui, bench, command);
        }

        look::quiet(ui, &format!("of {}", told(*kept.between.end())));

        ui.with_layout(Layout::right_to_left(egui::Align::Center), |ui| {
            button(ui, bench, THROUGH_THE_GAMES_EYE);

            if kept.is_back || kept.heads_for.is_some() {
                BACK_TO_THE_RUN.offered_as(ui, bench, "Back to the run");
            }

            if kept.heads_for.is_some() {
                look::quiet(ui, "Going there…");
            }
        });
    });

    asked
}

fn stepped(ui: &Ui, response: &Response) -> Option<Whither> {
    if !response.has_focus() {
        return None;
    }

    ui.memory_mut(|memory| {
        memory.set_focus_lock_filter(
            response.id,
            EventFilter {
                horizontal_arrows: true,
                ..EventFilter::default()
            },
        );
    });

    ui.input(|input| {
        let with_shift = input.modifiers.shift;
        let asks = [
            (Key::ArrowLeft, false, Whither::AStepBack),
            (Key::ArrowRight, false, Whither::AStepOn),
            (Key::ArrowLeft, true, Whither::AFrameBack),
            (Key::ArrowRight, true, Whither::AFrameOn),
            (Key::PageUp, false, Whither::ToTheLastThatHappened),
            (Key::PageDown, false, Whither::ToTheNextThatHappened),
            (Key::Home, false, Whither::ToTheBeginning),
            (Key::End, false, Whither::ToTheRun),
        ];

        asks.into_iter()
            .find(|(key, shift, _)| *shift == with_shift && input.key_pressed(*key))
            .map(|(.., asked)| asked)
    })
}

fn track(ui: &mut Ui, kept: &RunKept) -> Option<Whither> {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), HIGH), Sense::click_and_drag());
    let scale = Scale::of(rect.shrink2(vec2(look::SMALL, 0.0)), kept);
    let paint = ui.painter();
    let shown = kept.shown();

    look::named_as(ui, &response, Role::Slider, TIME_KEPT);
    aloud::told(ui, &response, |node| {
        node.set_label(format!("{TIME_KEPT}: {}", kept.told()));
        node.set_live(Live::Polite);
    });

    paint.rect_filled(rect, look::ROUND, look::INPUT);
    paint.rect_filled(
        rect.with_max_x(scale.shows(shown)),
        look::ROUND,
        look::CHOSEN,
    );

    for mark in &kept.marks {
        let at = scale.shows(mark.at);

        paint.rect_filled(
            Rect::from_center_size(pos2(at, rect.center().y), vec2(MARK, HIGH * 0.6)),
            0.0,
            tone(mark.is),
        );
    }

    if kept.heads_for.is_some() {
        paint.vline(
            scale.shows(kept.stands),
            rect.y_range(),
            look::hairline(ui.ctx(), look::DIM),
        );
    }

    paint.rect_filled(
        Rect::from_center_size(pos2(scale.shows(shown), rect.center().y), vec2(HAND, HIGH)),
        0.0,
        look::ACCENT,
    );
    look::ring(ui, &response, rect);

    let held = response.is_pointer_button_down_on() || response.clicked();

    if held {
        response.request_focus();
    }

    let dragged = response
        .interact_pointer_pos()
        .filter(|_| held)
        .map(|pointer| {
            let at = scale.at(pointer.x);

            kept.mark_near(at, scale.lasts(MARK))
                .map_or(at, |mark| mark.at)
        })
        .filter(|at| *at != shown)
        .map(Whither::At);
    let asked = dragged.or_else(|| stepped(ui, &response));

    if let Some(pointer) = response.hover_pos() {
        let at = scale.at(pointer.x);
        let near = kept.mark_near(at, scale.lasts(POINTED_AT_WITHIN));

        response.on_hover_ui_at_pointer(|ui| match near {
            Some(mark) => {
                ui.horizontal(|ui| {
                    pictures(ui, mark.is.icon(), tone(mark.is));
                    ui.label(format!("{}  {}", told(mark.at), mark.says));
                });
            }

            None => {
                ui.label(told(at));
            }
        });
    }

    asked
}

fn pictures(ui: &mut Ui, icon: Icon, tone: egui::Color32) {
    let (rect, _) = ui.allocate_exact_size(vec2(look::ICON, look::ICON), Sense::hover());

    icon.paint(ui.painter(), rect.center(), tone);
}

fn warns(ui: &mut Ui, icon: Icon, said: &str, tone: egui::Color32) {
    ui.horizontal(|ui| {
        pictures(ui, icon, tone);
        ui.add(Label::new(RichText::new(said).color(tone)).truncate())
            .on_hover_text(said);
    });
}

impl Strip {
    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench, within: Rect) {
        let why_not = bench.looking_back.why_not();
        let kept = bench.looking_back.kept().cloned();

        if (kept.is_none() && why_not.is_none()) || within.width() < LEAST_WIDE {
            self.high = 0.0;
            self.strayed = None;

            return;
        }

        let laid = within.with_min_y((within.bottom() - self.high).max(within.top()));
        let mut asked = None;

        let shown = look::over_the_view(ui, "the run so far", laid, false, |ui| {
            let wide = ui.available_width();

            ui.scope_builder(
                UiBuilder::new().layout(Layout::top_down(egui::Align::Min)),
                |ui| {
                    ui.set_width(wide);
                    ui.spacing_mut().item_spacing.y = look::SMALL;

                    if let Some(why_not) = why_not {
                        look::quiet(ui, why_not);
                    }

                    let Some(kept) = &kept else {
                        return;
                    };

                    asked = controls(ui, bench, kept);
                    asked = track(ui, kept).or(asked);

                    if let Some(strayed) = &kept.strayed {
                        warns(ui, Icon::Warning, strayed, look::WARNING);
                    }

                    if kept.is_back && bench.seats.is_anyone_there() {
                        look::quiet(ui, ONLY_THE_HOSTS);
                    }
                },
            );
        });

        let high = shown.response.rect.height();

        if (high - self.high).abs() > look::RULE * 0.5 {
            self.high = high;
            ui.ctx().request_repaint();
        }

        let strayed = kept.and_then(|kept| kept.strayed);

        if let Some(said) = &strayed {
            aloud::says(ui, "strayed", said);
        }

        if strayed.is_some() && self.strayed != strayed {
            bench
                .messages
                .say(tracing::Level::WARN, strayed.clone().unwrap_or_default());
        }

        self.strayed = strayed;

        if let Some(whither) = asked {
            bench.asks.push(Ask::LookBack(whither));
        }
    }
}

#[cfg(test)]
mod tests;
