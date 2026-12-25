use std::path::PathBuf;

use egui::{
    Align, Color32, Layout, Modifiers, Rect, Response, Role, ScrollArea, Sense, TextFormat, Ui,
    text::LayoutJob, vec2,
};

use super::{is_escaped, replacement_field, toggles};
use crate::{
    aloud::{self, End, Laid, Shown, Thing},
    bench::{Ask, Bench},
    glyph::Icon,
    look::{self, Marked},
    scripts::{
        across::{Across, Asked, Bounds, InFile, Replacing, Searched, Stopped, ToReplace},
        finding::Words,
    },
};

pub const SEARCHES_ALL: &str = "Search all scripts";
pub const REPLACES_IN_ALL: &str = "Replace in all…";
pub const CLOSES_THE_SEARCH_IN_ALL: &str = "Close the search in all scripts";
pub const FOUND_IN_SCRIPTS: &str = "Found in scripts";
const WIDEST_NUMBER: f32 = 48.0;
const BEFORE_A_LINE: f32 = 8.0;

#[derive(Clone, PartialEq, Eq)]
struct AskedWhen {
    root: PathBuf,
    words: Words,
    tabs: Vec<(u64, u64)>,
    listing: u64,
    rewritten: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    File(usize),
    Match(usize, usize),
}

#[derive(Default)]
pub struct Everywhere {
    pub is_shown: bool,
    pub words: Words,
    pub with: String,
    focuses_the_search: bool,
    across: Across,
    asked_when: Option<AskedWhen>,
    rows: Vec<Row>,
    rows_of: u64,
    stands_on: Option<usize>,
    is_pressed: bool,
}

fn root_of(bench: &Bench) -> Option<PathBuf> {
    match &bench.project {
        Some(project) => Some(project.folder.clone()),
        None => bench
            .document
            .as_ref()
            .map(|document| document.path().with_file_name("")),
    }
}

fn counted(many: usize, one: &str, more: &str) -> String {
    if many == 1 {
        format!("1 {one}")
    } else {
        format!("{many} {more}")
    }
}

fn said_of(found: &Searched) -> String {
    let matches: usize = found.files.iter().map(|file| file.all).sum();

    let mut said = if matches == 0 {
        "No matches".to_owned()
    } else {
        format!(
            "{} in {}",
            counted(matches, "match", "matches"),
            counted(found.files.len(), "file", "files")
        )
    };

    if found.unread > 0 {
        said.push_str(&format!(
            ", {} not read",
            counted(found.unread, "file", "files")
        ));
    }

    match found.stopped {
        Some(Stopped::Matches(most)) => said.push_str(&format!(". Stopped at {most} matches")),
        Some(Stopped::Files(most)) => said.push_str(&format!(". Stopped at {most} files")),

        Some(Stopped::Bytes(most)) => {
            said.push_str(&format!(". Stopped at {} MiB read", most >> 20));
        }

        None => {}
    }

    said
}

fn said_of_the_file(file: &InFile) -> String {
    let only_read = if file.is_only_read { ", only read" } else { "" };

    format!(
        "{}, {}{only_read}",
        file.named,
        counted(file.all, "match", "matches")
    )
}

fn goes_into_the_list(ui: &mut Ui, field: &Response) -> bool {
    field.lost_focus() && ui.input(|input| input.key_pressed(egui::Key::Enter))
        || field.has_focus()
            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, egui::Key::ArrowDown))
}

impl Everywhere {
    pub fn opens(&mut self, picked: Option<&str>) {
        if let Some(picked) = picked
            && !picked.is_empty()
            && !picked.contains('\n')
        {
            self.words.sought = picked.to_owned();
        }

        self.is_shown = true;
        self.focuses_the_search = true;
    }

    fn closes(&mut self) {
        self.is_shown = false;
        self.across.gives_up();
        self.asked_when = None;
    }

    fn follows(&mut self, bench: &Bench) -> bool {
        let Some(root) = root_of(bench) else {
            return false;
        };
        let when = AskedWhen {
            root,
            words: self.words.clone(),
            tabs: bench.scripts.tabs.iter().map(|tab| tab.revised()).collect(),
            listing: bench.files.revision(),
            rewritten: bench.scripts.times_rewritten,
        };

        if self.asked_when.as_ref() != Some(&when) {
            let open = bench
                .scripts
                .tabs
                .iter()
                .map(|tab| (tab.path.clone(), tab.text.clone()))
                .collect();

            self.across.begins(Asked {
                root: when.root.clone(),
                words: when.words.clone(),
                open,
                bounds: Bounds::default(),
            });
            self.asked_when = Some(when);
        }

        self.across.hears();
        self.lays_out_rows();
        true
    }

    fn lays_out_rows(&mut self) {
        if self.rows_of == self.across.times_known {
            return;
        }

        self.rows = self
            .across
            .known
            .iter()
            .flat_map(|found| found.files.iter().enumerate())
            .flat_map(|(at, file)| {
                let within = (0..file.matches.len()).map(move |found| Row::Match(at, found));

                std::iter::once(Row::File(at)).chain(within)
            })
            .collect();
        self.rows_of = self.across.times_known;
        self.stands_on = self.stands_on.filter(|at| *at < self.rows.len());
    }

    fn replacing(&self) -> Option<Replacing> {
        let found = self.across.known.as_ref()?;
        let changed: Vec<&InFile> = found
            .files
            .iter()
            .filter(|file| !file.is_only_read)
            .collect();

        let is_of_these_words = self
            .asked_when
            .as_ref()
            .is_some_and(|asked| asked.words == self.words);

        if !is_of_these_words || self.across.is_awaited() || changed.is_empty() {
            return None;
        }

        Some(Replacing {
            words: self.words.clone(),
            with: self.with.clone(),
            matches: changed.iter().map(|file| file.all).sum(),
            files: changed
                .into_iter()
                .map(|file| ToReplace {
                    path: file.path.clone(),
                    named: file.named.clone(),
                    searched: file.searched.clone(),
                })
                .collect(),
            stopped: found.stopped,
        })
    }

    fn head(&mut self, ui: &mut Ui, bench: &mut Bench) {
        let mut closes = false;

        look::head(ui, |ui| {
            let width = (ui.available_width() * 0.5).max(look::CONTROL);
            let field = look::named_search(ui, &mut self.words.sought, SEARCHES_ALL, width)
                .accessible_name(SEARCHES_ALL);

            if std::mem::take(&mut self.focuses_the_search) {
                field.request_focus();
            }

            closes |= is_escaped(ui, &field);

            if goes_into_the_list(ui, &field) && !self.rows.is_empty() {
                self.stands_on.get_or_insert(0);
                self.is_pressed = true;
            }

            toggles(ui, &mut self.words);

            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                closes |= look::icon_button(ui, Icon::Close, CLOSES_THE_SEARCH_IN_ALL).clicked();
            });
        });

        look::head(ui, |ui| {
            let width = (ui.available_width() * 0.5).max(look::CONTROL);
            let field = replacement_field(ui, &mut self.with, width);
            let replacing = self.replacing();
            let button = ui.add_enabled(replacing.is_some(), egui::Button::new(REPLACES_IN_ALL));

            closes |= is_escaped(ui, &field);

            if button.clicked()
                && let Some(replacing) = replacing
            {
                bench.asks.push(Ask::ReplaceInAll(Box::new(replacing)));
            }
        });

        let said = match &self.across.known {
            _ if self.words.sought.is_empty() => String::new(),
            Some(found) if !self.across.is_awaited() => said_of(found),
            _ => "Searching…".to_owned(),
        };

        look::quiet(ui, &said);

        if closes {
            self.closes();
        }
    }

    pub fn show(&mut self, ui: &mut Ui, bench: &mut Bench) {
        ui.spacing_mut().item_spacing.y = 0.0;

        let is_in_something = self.follows(bench);

        if self.across.is_awaited() {
            ui.ctx().request_repaint();
        }

        self.head(ui, bench);
        look::rule(ui);

        if !self.is_shown {
            return;
        }

        if !is_in_something {
            look::nothing(ui, Icon::Search, "Nothing is open to search", "");

            return;
        }

        self.lists(ui, bench);
    }

    fn lists(&mut self, ui: &mut Ui, bench: &mut Bench) {
        let rows = std::mem::take(&mut self.rows);
        let mut pressed = None;
        let mut closes = false;

        ScrollArea::vertical()
            .id_salt("found in scripts")
            .auto_shrink(false)
            .show_rows(ui, look::ROW, rows.len(), |ui, seen| {
                let first = ui
                    .max_rect()
                    .translate(vec2(0.0, -(seen.start as f32) * look::ROW));
                let laid = Laid {
                    first: first.with_max_y(first.top() + look::ROW),
                    columns: 1,
                    across: 0.0,
                    down: look::ROW,
                };

                closes |= self.steps(ui, &rows, (&laid, seen.start), &mut pressed);

                for at in seen {
                    let (rect, _) = ui
                        .allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::hover());
                    let response = ui.interact(
                        rect,
                        ui.make_persistent_id(("found in scripts", at)),
                        Sense::CLICK,
                    );
                    let marked = if self.stands_on == Some(at) {
                        Marked::Foremost
                    } else {
                        Marked::Not
                    };

                    look::named(ui, &response, &self.name_of(rows[at]));
                    look::band(ui, &response, marked);
                    self.paints(ui, rect, rows[at]);

                    if response.clicked() {
                        self.stands_on = Some(at);
                        pressed = Some(rows[at]);
                    }
                }
            });

        self.rows = rows;

        if let Some(row) = pressed {
            self.goes_to(row, bench);
        }

        if closes {
            self.closes();
        }
    }

    fn file(&self, at: usize) -> Option<&InFile> {
        self.across.known.as_ref()?.files.get(at)
    }

    fn name_of(&self, row: Row) -> String {
        match row {
            Row::File(at) => self.file(at).map(said_of_the_file).unwrap_or_default(),

            Row::Match(at, found) => self
                .file(at)
                .and_then(|file| {
                    let found = file.matches.get(found)?;

                    Some(format!(
                        "{} line {}, column {}: {}",
                        file.named, found.line, found.column, found.shown
                    ))
                })
                .unwrap_or_default(),
        }
    }

    fn paints(&self, ui: &Ui, rect: Rect, row: Row) {
        let within = rect.shrink2(vec2(look::PAD, 0.0));

        match row {
            Row::File(at) => {
                if let Some(file) = self.file(at) {
                    look::name(ui, within, &said_of_the_file(file), look::BRIGHT);
                }
            }

            Row::Match(at, found) => {
                let Some(found) = self.file(at).and_then(|file| file.matches.get(found)) else {
                    return;
                };
                let number = within.with_max_x(within.left() + WIDEST_NUMBER);
                let said = within.with_min_x(number.right() + BEFORE_A_LINE);

                look::name(ui, number, &found.line.to_string(), look::DIM);

                let plain = TextFormat {
                    font_id: look::code(look::BODY),
                    color: look::TEXT,
                    ..TextFormat::default()
                };
                let bright = TextFormat {
                    color: look::BRIGHT,
                    background: look::HOVERED,
                    ..plain.clone()
                };
                let mut job = LayoutJob::default();

                job.append(&found.shown[..found.bright.start], 0.0, plain.clone());
                job.append(&found.shown[found.bright.clone()], 0.0, bright);
                job.append(&found.shown[found.bright.end..], 0.0, plain);

                let galley = ui.fonts_mut(|fonts| fonts.layout_job(job));
                let start = egui::Align2::LEFT_CENTER
                    .align_size_within_rect(galley.size(), said)
                    .min;

                ui.painter_at(said).galley(start, galley, Color32::WHITE);
            }
        }
    }

    fn steps(
        &mut self,
        ui: &Ui,
        rows: &[Row],
        (laid, seen): (&Laid, usize),
        opened: &mut Option<Row>,
    ) -> bool {
        let within = ui.clip_rect();
        let stop: Response = aloud::stop(ui, within, "found in scripts", FOUND_IN_SCRIPTS);

        if std::mem::take(&mut self.is_pressed) {
            aloud::is_pressed_into(&stop);
        }

        aloud::ring(ui, &stop, within);

        let told = aloud::things(
            ui,
            &stop,
            self.stands_on.as_ref(),
            aloud::about(rows.len(), self.stands_on, seen).map(|at| Thing {
                of: at,
                shown: Shown::At(laid.at(at).intersect(within)),
                is: Role::Button,
                name: self.name_of(rows[at]),
                is_chosen: self.stands_on == Some(at),
            }),
        );

        aloud::stands_at(ui, &stop, self.stands_on.map(|at| laid.at(at)));

        let pressed = aloud::pressed(ui, &stop);
        let by = pressed.goes.down + pressed.pages * laid.a_page(ui);

        aloud::keeps_escape(ui, &stop);

        let goes = match pressed.ends_at {
            Some(End::First) => aloud::after(rows.len(), Some(0), 0),
            Some(End::Last) => aloud::after(rows.len(), None, -1),
            None if by != 0 => aloud::after(rows.len(), self.stands_on, by),
            None => None,
        };

        if let Some(to) = told.or(goes) {
            self.stands_on = Some(to);
            ui.scroll_to_rect(laid.at(to), None);
        }

        if pressed.opens
            && let Some(row) = self.stands_on.and_then(|at| rows.get(at))
        {
            *opened = Some(*row);
        }

        stop.has_focus()
            && ui.input_mut(|input| input.consume_key(Modifiers::NONE, egui::Key::Escape))
    }

    fn goes_to(&self, row: Row, bench: &mut Bench) {
        let (at, found) = match row {
            Row::File(at) => (at, 0),
            Row::Match(at, found) => (at, found),
        };
        let Some(file) = self.file(at) else {
            return;
        };

        let Some(found) = file.matches.get(found) else {
            return;
        };

        let opened = bench.scripts.opens(&file.path);

        if bench.tried(opened).is_none() {
            return;
        }

        if let Some(tab) = bench.scripts.front_mut() {
            let chosen = self
                .words
                .found_in(&tab.text, usize::MAX)
                .into_iter()
                .min_by_key(|span| span.start.abs_diff(found.at.start));
            let start = tab.text.floor_char_boundary(found.at.start);

            tab.selects = Some(chosen.unwrap_or(start..start));
        }
    }

    #[cfg(test)]
    pub fn found(&self) -> Option<&Searched> {
        self.across.known.as_ref()
    }

    #[cfg(test)]
    pub const fn is_awaited(&self) -> bool {
        self.across.is_awaited()
    }
}
