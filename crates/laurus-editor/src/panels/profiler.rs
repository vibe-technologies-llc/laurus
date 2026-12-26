use std::{
    path::PathBuf,
    time::{Duration, Instant},
};

use egui::{Align, Color32, Layout, RichText, TextStyle, Ui};
use laurus_render::Gpu;
use laurus_runtime::{FrameTold, Late, Stage};
use laurus_script::Hook;

use crate::{
    glyph::Icon,
    look,
    profiling::{
        Cost, Frame, Frames, Row, costliest,
        recording::{Finished, Recording, writes},
    },
};

mod costs;
mod held;
mod late;
mod scripts;
mod strip;
mod timeline;

use held::Held;
use scripts::ScriptRow;
#[cfg(test)]
pub use strip::{FRAMES_KEPT, PITCH};
use timeline::Timeline;

pub const STOPS_RECORDING: &str = "Stop recording frames";
pub const RECORDS: &str = "Go on recording frames";
pub const SAVES_THE_RECORDING: &str = "Save the recording to a file";
const FRAMES_THE_CARD_IS_WAITED_FOR: u8 = 8;
const A_FRAME_IS_SHOWN_FOR: Duration = Duration::from_millis(250);
const MEMORY_IS_COUNTED_EACH: Duration = Duration::from_millis(500);
const TABS_TAKE: f32 = 470.0;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum By {
    #[default]
    Timeline,
    Costs,
    Scripts,
    Memory,
    Late,
}

#[derive(Debug)]
struct Looked {
    number: u64,
    revision: u64,
    rows: Vec<Row>,
    costs: Vec<Cost>,
    scripts: Vec<ScriptRow>,
}

#[derive(Debug, Default)]
pub struct Profiler {
    pub is_shown: bool,
    is_stopped: bool,
    frames_still_waited: u8,
    by: By,
    frames: Frames,
    chosen: Option<u64>,
    followed: Option<u64>,
    looked: Option<Looked>,
    timeline: Timeline,
    held: Option<Held>,
    since_it_was_counted: Duration,
    late: Vec<Late>,
    recording: Recording,
    is_asked_to_save: bool,
    opens_script: Option<(String, Hook)>,
}

pub fn milliseconds(seconds: f64) -> String {
    format!("{:.2} ms", seconds * 1e3)
}

impl Profiler {
    pub const fn asks_for_spans(&self) -> bool {
        self.is_shown && (!self.is_stopped || self.frames_still_waited > 0)
    }

    pub fn hears(&mut self, told: Option<FrameTold>) {
        let Some(told) = told else {
            return;
        };

        if !self.is_stopped {
            self.frames.keeps(told);
            return;
        }

        self.frames.hears_of_the_card(&told.measured);
        self.frames_still_waited = if self.frames.waits_for_the_card() {
            self.frames_still_waited.saturating_sub(1)
        } else {
            0
        };
    }

    pub fn hears_of_late(&mut self, late: &[Late]) {
        if self.late != late {
            self.late = late.to_vec();
        }
    }

    pub const fn takes_the_wish_to_save(&mut self) -> bool {
        std::mem::replace(&mut self.is_asked_to_save, false)
    }

    pub fn takes_the_script_to_open(&mut self) -> Option<(String, Hook)> {
        self.opens_script.take()
    }

    pub fn saves_into(&mut self, into: PathBuf) -> crate::error::Result<()> {
        self.recording.begins(self.frames.copied(), into)
    }

    pub fn finishes_saving(&mut self) -> Option<Finished> {
        self.recording.finishes()
    }

    pub fn writes_into(&self, into: &std::path::Path) -> crate::error::Result<()> {
        writes(&self.frames.copied(), into)
    }

    fn goes_to(&mut self, began: Instant) {
        if let Some(number) = self.frames.number_begun_at(began) {
            self.chooses(number);
            self.by = By::Timeline;
        }
    }

    pub fn counts(&mut self, gpu: &Gpu, stage: Option<&Stage>, passed: Duration) {
        if !self.is_shown || self.by != By::Memory {
            self.held = None;
            return;
        }

        self.since_it_was_counted += passed;

        if self.held.is_none() || self.since_it_was_counted >= MEMORY_IS_COUNTED_EACH {
            self.since_it_was_counted = Duration::ZERO;
            self.held = Some(Held::counted(gpu, stage, self.frames.bytes() as u64));
        }
    }

    const fn stops(&mut self) {
        if !self.is_stopped {
            self.is_stopped = true;
            self.frames_still_waited = FRAMES_THE_CARD_IS_WAITED_FOR;
        }
    }

    const fn goes_on(&mut self) {
        self.is_stopped = false;
        self.chosen = None;
    }

    const fn chooses(&mut self, number: u64) {
        self.stops();
        self.chosen = Some(number);
    }

    fn steps(&mut self, by: isize) {
        let last = self.frames.len().saturating_sub(1);
        let place = self
            .shown()
            .and_then(|number| self.frames.place_of(number))
            .unwrap_or(last)
            .saturating_add_signed(by)
            .min(last);

        if let Some(frame) = self.frames.at(place) {
            self.chooses(frame.number);
        }
    }

    fn shown(&self) -> Option<u64> {
        self.chosen
            .or(self.followed)
            .filter(|number| self.frames.place_of(*number).is_some())
    }

    fn follows(&mut self) {
        if self.chosen.is_some() {
            return;
        }

        let Some(newest) = self.frames.newest() else {
            return;
        };
        let is_seen_long_enough = self
            .followed
            .and_then(|number| self.frames.at(self.frames.place_of(number)?))
            .is_none_or(|frame| {
                newest.began.saturating_duration_since(frame.began) >= A_FRAME_IS_SHOWN_FOR
            });

        if is_seen_long_enough || self.is_stopped {
            self.followed = Some(newest.number);
        }
    }

    fn looks_into(&mut self) {
        let revision = self.frames.revision();
        let Some(frame) = self
            .shown()
            .and_then(|number| self.frames.at(self.frames.place_of(number)?))
        else {
            self.looked = None;
            return;
        };

        let is_looked_into = self
            .looked
            .as_ref()
            .is_some_and(|looked| (looked.number, looked.revision) == (frame.number, revision));

        if !is_looked_into {
            let rows = frame.rows();

            self.looked = Some(Looked {
                number: frame.number,
                revision,
                costs: costliest(&rows),
                scripts: scripts::rows_of(&frame.scripts),
                rows,
            });
        }
    }

    #[cfg(test)]
    pub const fn across(&self) -> Option<[f64; 2]> {
        self.timeline.across()
    }

    #[cfg(test)]
    pub const fn held(&self) -> Option<&Held> {
        self.held.as_ref()
    }

    pub fn show(&mut self, ui: &mut Ui) {
        self.is_shown = true;
        self.follows();

        ui.spacing_mut().item_spacing.y = 0.0;

        let said = self.summary();
        let is_beside = ui.available_width() >= TABS_TAKE + width_of(ui, &said);

        look::head(ui, |ui| {
            ui.spacing_mut().item_spacing.x = look::TIGHT;

            let (icon, name) = if self.is_stopped {
                (Icon::Play, RECORDS)
            } else {
                (Icon::Pause, STOPS_RECORDING)
            };

            if look::icon_button(ui, icon, name)
                .on_hover_text(name)
                .clicked()
            {
                if self.is_stopped {
                    self.goes_on();
                } else {
                    self.stops();
                }
            }

            ui.add_space(look::SMALL);

            look::segments(ui, |ui| {
                for (by, name) in [
                    (By::Timeline, "Timeline"),
                    (By::Costs, "Costliest"),
                    (By::Scripts, "Scripts"),
                    (By::Memory, "Memory"),
                    (By::Late, "Late"),
                ] {
                    look::choice(ui, &mut self.by, by, name);
                }
            });

            ui.add_space(look::SMALL);

            let saves = ui
                .add_enabled(self.frames.len() > 0, egui::Button::new("Save…"))
                .on_hover_text(SAVES_THE_RECORDING);

            look::named_as(ui, &saves, egui::Role::Button, SAVES_THE_RECORDING);

            if saves.clicked() {
                self.is_asked_to_save = true;
            }

            if is_beside {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    ui.spacing_mut().item_spacing.x = look::SPACE;

                    for (said, colour) in said.iter().rev() {
                        ui.label(RichText::new(said).color(*colour));
                    }
                });
            }
        });

        if !is_beside && !said.is_empty() {
            look::head(ui, |ui| {
                ui.spacing_mut().item_spacing.x = look::SPACE;

                for (said, colour) in &said {
                    ui.label(RichText::new(said).color(*colour));
                }
            });
        }

        look::rule(ui);

        if self.by == By::Memory {
            held::show(ui, self.held.as_ref());
            return;
        }

        if self.by == By::Late {
            if let Some(began) = late::show(ui, &self.late, &self.frames) {
                self.goes_to(began);
            }

            return;
        }

        if self.frames.len() == 0 {
            look::nothing(
                ui,
                Icon::Lanes,
                "No frame recorded yet",
                "Frames are recorded while this pane is seen",
            );
            return;
        }

        if let Some(asked) = strip::show(ui, &self.frames, self.shown(), self.chosen.is_some()) {
            match asked {
                strip::Asked::ForFrame(number) => self.chooses(number),
                strip::Asked::ToStep(by) => self.steps(by),
            }
        }

        look::rule(ui);
        self.looks_into();

        let looked = self.looked.as_ref().and_then(|looked| {
            Some((
                looked,
                self.frames.at(self.frames.place_of(looked.number)?)?,
            ))
        });

        if let Some((looked, frame)) = looked {
            match self.by {
                By::Costs => costs::show(ui, &looked.costs, frame),

                By::Scripts => {
                    if let Some(asked) = scripts::show(ui, &looked.scripts, frame) {
                        self.opens_script = Some(asked);
                    }
                }

                By::Timeline | By::Memory | By::Late => self.timeline.show(ui, frame, &looked.rows),
            }
        }
    }

    fn summary(&self) -> Vec<(String, Color32)> {
        if self.by == By::Memory {
            return self.held.as_ref().map_or_else(Vec::new, Held::summary);
        }

        self.shown()
            .and_then(|number| self.frames.at(self.frames.place_of(number)?))
            .map_or_else(Vec::new, summary_of)
    }
}

fn width_of(ui: &Ui, said: &[(String, Color32)]) -> f32 {
    said.iter()
        .map(|(said, colour)| {
            let font = TextStyle::Body.resolve(ui.style());

            look::SPACE
                + ui.painter()
                    .layout_no_wrap(said.clone(), font, *colour)
                    .size()
                    .x
        })
        .sum()
}

fn summary_of(frame: &Frame) -> Vec<(String, Color32)> {
    let took = frame.took.as_secs_f64();
    let past = took - frame.meant_to_take.as_secs_f64();
    let mut said = vec![
        (format!("Frame {}", frame.number), look::QUIET),
        (milliseconds(took), look::TEXT),
    ];

    if frame.is_late() {
        said.push((format!("{} late", milliseconds(past)), look::WARNING));
    }

    if let Some(sound) = frame.sound {
        said.push((
            format!("Sound took {:.0}% of its time", sound * 100.0),
            look::QUIET,
        ));
    }

    said
}

#[cfg(test)]
mod tests;
