use std::{
    collections::VecDeque,
    path::{Path, PathBuf},
    sync::{
        Arc,
        mpsc::{Receiver, Sender, channel},
    },
    thread::Builder,
};

use egui::{
    Align, Button, Color32, ColorImage, CornerRadius, FontId, Label, Layout, Rect, Response,
    RichText, Sense, Ui,
    text::{LayoutJob, TextFormat, TextWrapping},
    vec2,
};
use laurus_asset::shown_in_srgb;
use laurus_runtime::{SAMPLES, Sample, Samples};
use tracing::warn;

use super::{
    album::image_of,
    card::{by_its_end, from_home, small},
    likeness::Likeness,
};
use crate::{
    bench::{Ask, Bench},
    error::{Error, Result},
    look,
};

pub const NAMED: &str = "Samples";
pub const SHOWS_FEWER: &str = "Show fewer";

const IN_NO_FOLDER: &str = "your home folder";
const READER: &str = "laurus-samples";
const ROWS_AT_FIRST: usize = 2;
const LINES_SAID: usize = 2;
const LINE: f32 = 16.0;
const LOOKED_FOR_IN: f32 = 72.0;

struct Told {
    sample: &'static str,
    likeness: Option<ColorImage>,
    missing: Vec<String>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Asks {
    ForAll,
    WhatIsMissing,
}

enum Reading {
    Nowhere,
    AtOnce(VecDeque<Told>),
    OnAThread {
        asks: Sender<Asks>,
        told: Receiver<Told>,
    },
}

struct Offered {
    sample: &'static Sample,
    likeness: Likeness,
    missing: Vec<String>,
}

pub struct Shelf {
    offered: Vec<Offered>,
    reading: Reading,
    sources: PathBuf,
    copied_into: Option<String>,
    shows_all: bool,
}

pub fn shows_all() -> String {
    format!("Show all {}", SAMPLES.len())
}

fn folder_of_all(files: &[String]) -> Option<&str> {
    let (around, _) = files.first()?.split_once('/')?;

    files
        .iter()
        .all(|file| {
            file.strip_prefix(around)
                .is_some_and(|rest| rest.starts_with('/'))
        })
        .then_some(around)
}

pub fn needs(missing: &[String]) -> Option<String> {
    let (first, others) = missing.split_first()?;

    Some(match (others.len(), folder_of_all(missing)) {
        (0, _) => format!("Needs {first}"),
        (_, Some(folder)) => format!("Needs {} files in {folder}", missing.len()),
        (others, None) => format!("Needs {first} and {others} more"),
    })
}

fn named_as_a_place(folder: &Path) -> String {
    let folder = from_home(folder);

    if folder.trim_end_matches('/') == "~" {
        IN_NO_FOLDER.to_owned()
    } else {
        folder
    }
}

fn told_of(
    samples: &Samples,
    sources: &Path,
    sample: &'static Sample,
    asks: Asks,
) -> std::result::Result<Told, laurus_runtime::Error> {
    let missing = samples.missing(sample, sources)?;

    let likeness = (asks == Asks::ForAll)
        .then(|| samples.picture_of(sample))
        .and_then(|read| {
            read.inspect_err(|error| warn!(sample = sample.name, %error, "no picture of a sample"))
                .ok()
        })
        .and_then(|webp| {
            shown_in_srgb(&webp)
                .inspect_err(|error| warn!(sample = sample.name, %error, "no picture of a sample"))
                .ok()
        })
        .map(|picture| image_of(&picture));

    Ok(Told {
        sample: sample.name,
        likeness,
        missing,
    })
}

fn told_of_all(samples: &Samples, sources: &Path, asks: Asks) -> impl Iterator<Item = Told> {
    SAMPLES.iter().filter_map(move |sample| {
        told_of(samples, sources, sample, asks)
            .inspect_err(|error| warn!(sample = sample.name, %error, "a sample could not be read"))
            .ok()
    })
}

impl Reading {
    fn started(samples: &Arc<Samples>, sources: &Path) -> Result<Self> {
        let (asks, asked) = channel::<Asks>();
        let (tells, told) = channel::<Told>();

        let samples = Arc::clone(samples);
        let sources = sources.to_owned();

        Builder::new()
            .name(READER.to_owned())
            .spawn(move || {
                for asks in asked {
                    for of_one in told_of_all(&samples, &sources, asks) {
                        if tells.send(of_one).is_err() {
                            return;
                        }
                    }
                }
            })
            .map_err(|source| Error::SamplesNotRead { source })?;

        asks.send(Asks::ForAll).ok();

        Ok(Self::OnAThread { asks, told })
    }

    fn next(&mut self) -> Option<Told> {
        match self {
            Self::Nowhere => None,
            Self::AtOnce(told) => told.pop_front(),
            Self::OnAThread { told, .. } => told.try_recv().ok(),
        }
    }
}

impl Offered {
    fn opens(&self) -> bool {
        self.missing.is_empty()
    }

    fn told_aloud(&self) -> String {
        let Sample { called, shows, .. } = self.sample;

        match needs(&self.missing) {
            Some(needs) => format!("{called}, {needs}"),
            None => format!("{called}, {shows}"),
        }
    }

    fn lines(&self, ui: &Ui, sources: &Path, width: f32) -> (String, Color32) {
        match needs(&self.missing) {
            Some(needs) => {
                let looked_in = by_its_end(ui, &from_home(sources), width - LOOKED_FOR_IN);

                (format!("{needs}\nLooked for in {looked_in}"), look::WARNING)
            }

            None => (self.sample.shows.to_owned(), look::QUIET),
        }
    }

    fn hint(&self, sources: &Path) -> String {
        if self.opens() {
            return self.sample.shows.to_owned();
        }

        format!(
            "{}\n\nIt needs these, looked for in {}:\n{}",
            self.sample.shows,
            sources.display(),
            self.missing.join("\n")
        )
    }

    fn show(&mut self, ui: &mut Ui, sources: &Path, width: f32) -> Response {
        let pictured = (width * 9.0 / 16.0 / look::SMALL).round() * look::SMALL;
        let told = look::PAD + look::CONTROL + LINES_SAID as f32 * LINE + look::SPACE;

        let (rect, response) = ui.allocate_exact_size(vec2(width, pictured + told), Sense::click());

        if response.gained_focus() {
            response.scroll_to_me(None);
        }

        if !ui.is_rect_visible(rect) {
            look::named(ui, &response, &self.told_aloud());

            return response;
        }

        let fill = if response.is_pointer_button_down_on() {
            look::PRESSED
        } else if response.hovered() {
            look::HOVERED
        } else {
            look::RAISED
        };
        let (well, told) = rect.split_top_bottom_at_y(rect.top() + pictured);
        let round = CornerRadius {
            sw: 0,
            se: 0,
            ..look::FLOATS
        };
        let opens = self.opens();
        let named = format!("sample {}", self.sample.name);

        ui.painter().rect_filled(rect, look::FLOATS, fill);
        self.likeness.show(ui, (well, round), &named, ("", opens));

        let inner = told.shrink2(vec2(look::SPACE, look::PAD));
        let (name, said) = inner.split_top_bottom_at_y(inner.top() + look::CONTROL);

        look::named_in(
            ui,
            name,
            self.sample.called,
            if opens { look::TEXT } else { look::QUIET },
            look::medium(),
        );

        let (lines, colour) = self.lines(ui, sources, said.width());

        in_two_lines(ui, said, lines, colour);
        look::ring(ui, &response, rect);
        look::named(ui, &response, &self.told_aloud());

        response.on_hover_text(self.hint(sources))
    }
}

fn in_two_lines(ui: &Ui, within: Rect, said: String, colour: Color32) {
    let format = TextFormat {
        line_height: Some(LINE),
        ..TextFormat::simple(small(), colour)
    };
    let mut job = LayoutJob::single_section(said, format);

    job.wrap = TextWrapping {
        max_width: within.width(),
        max_rows: LINES_SAID,
        ..TextWrapping::default()
    };

    let galley = ui.painter().layout_job(job);

    ui.painter_at(within.expand2(vec2(0.0, look::PAD)))
        .galley(within.min, galley, colour);
}

impl Shelf {
    pub fn of(samples: &Arc<Samples>, copied_into: Option<&Path>, bench: &Bench) -> Self {
        let sources = bench.folders.sources.clone();
        let reading = if bench.answers_git_at_once {
            Reading::AtOnce(told_of_all(samples, &sources, Asks::ForAll).collect())
        } else {
            bench
                .tried(Reading::started(samples, &sources))
                .unwrap_or(Reading::Nowhere)
        };
        let offered = SAMPLES
            .iter()
            .map(|sample| Offered {
                sample,
                likeness: Likeness::Nothing,
                missing: Vec::new(),
            })
            .collect();

        Self {
            offered,
            reading,
            sources,
            copied_into: copied_into.map(named_as_a_place),
            shows_all: false,
        }
    }

    pub fn looks_again(&self) {
        if let Reading::OnAThread { asks, .. } = &self.reading {
            asks.send(Asks::WhatIsMissing).ok();
        }
    }

    fn hears(&mut self) {
        while let Some(told) = self.reading.next() {
            let Some(offered) = self
                .offered
                .iter_mut()
                .find(|offered| offered.sample.name == told.sample)
            else {
                continue;
            };

            offered.missing = told.missing;

            if told.likeness.is_some() {
                offered.likeness = Likeness::of(told.likeness);
            }
        }
    }

    fn head(&mut self, ui: &mut Ui, has_more: bool) {
        ui.add_space(look::SECTION);
        ui.horizontal(|ui| {
            ui.label(look::title(NAMED).size(look::HEADING));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                let said = if self.shows_all {
                    SHOWS_FEWER.to_owned()
                } else {
                    shows_all()
                };

                if has_more && ui.add(Button::new(said)).clicked() {
                    self.shows_all = !self.shows_all;
                }

                if let Some(folder) = &self.copied_into {
                    let said = format!("Each opens as a copy of your own in {folder}");
                    let said = RichText::new(said)
                        .font(FontId::proportional(look::SMALL_TYPE))
                        .color(look::DIM);

                    ui.add(Label::new(said).truncate());
                }
            });
        });
        ui.add_space(look::PAD);
    }

    pub fn show(&mut self, ui: &mut Ui, (across, width): (usize, f32), asks: &mut Vec<Ask>) {
        self.hears();

        let at_first = across * ROWS_AT_FIRST;

        self.head(ui, self.offered.len() > at_first);

        let shown = if self.shows_all {
            self.offered.len()
        } else {
            at_first.min(self.offered.len())
        };

        for row in self.offered[..shown].chunks_mut(across) {
            ui.horizontal_top(|ui| {
                for offered in row {
                    if offered.show(ui, &self.sources, width).clicked() {
                        asks.push(Ask::CopySample(offered.sample));
                    }
                }
            });
            ui.add_space(look::SPACE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::needs;

    #[test]
    fn what_a_sample_needs_is_told_in_a_line_however_much_it_is() {
        let told = |missing: &[&str]| {
            let missing: Vec<String> = missing.iter().map(|file| (*file).to_owned()).collect();

            needs(&missing)
        };

        assert_eq!(told(&[]), None);
        assert_eq!(told(&["a/b.glb"]).as_deref(), Some("Needs a/b.glb"));
        assert_eq!(
            told(&["a/b.glb", "a/c/d.glb"]).as_deref(),
            Some("Needs 2 files in a")
        );
        assert_eq!(
            told(&["a/b.glb", "ab/c.glb", "d.glb"]).as_deref(),
            Some("Needs a/b.glb and 2 more")
        );
    }
}
