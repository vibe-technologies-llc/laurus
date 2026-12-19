use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use egui::{
    Align, Atom, Button, Context, DragValue, Frame, Grid, Id, Key, Layout, Modal, RichText,
    ScrollArea, TextEdit, Ui, vec2,
};
use laurus_platform::Event;
use laurus_scene::{Project, Windowed};

use crate::{
    bench::Ask,
    document::Kept,
    files::Kind,
    glyph::Icon,
    keys::{OfTheProject, asks_for_a_key},
    look,
    unsaved::Left,
};

#[derive(Clone, Debug, PartialEq)]
pub enum Dialog {
    Open {
        typed: String,
        scenes: Vec<PathBuf>,
        before: Vec<PathBuf>,
    },
    New {
        typed: String,
    },
    NewProject {
        typed: String,
    },
    SaveAs {
        typed: String,
    },
    OfTheProject(Box<OfTheProject>),
    Unsaved {
        then: Ask,
    },
    Left(Left),
}

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Never,
    Open(String),
    OpenThis(PathBuf),
    New(String),
    NewProject(String),
    SaveAs(String),
    TheProjectIs(Box<Project>),
    SaveThen(Ask),
    LoseThen(Ask),
    TakesUp(Kept),
    LeavesIt,
}

fn scenes_in(folder: &Path) -> Vec<PathBuf> {
    let files = crate::files::Files::within(&[folder]);

    files
        .of(Kind::Scene)
        .map(|found| folder.join(&found.file))
        .collect()
}

impl Dialog {
    pub fn to_open(scenes: &Path, before: &[PathBuf]) -> Self {
        Self::Open {
            typed: String::new(),
            scenes: scenes_in(scenes),
            before: before
                .iter()
                .filter(|path| path.exists())
                .cloned()
                .collect(),
        }
    }

    pub fn to_save(path: &Path) -> Self {
        Self::SaveAs {
            typed: path.display().to_string(),
        }
    }

    pub fn listens(&self) -> bool {
        matches!(self, Self::OfTheProject(of) if of.listening().is_some())
    }

    pub fn show(&mut self, context: &Context, events: &[Event]) -> Option<Answer> {
        let listened = self.listens();
        let widest = if matches!(self, Self::OfTheProject(_)) {
            look::WIDE_DIALOG
        } else {
            look::DIALOG
        };

        let style = context.global_style();
        let frame = Frame::window(&style);
        let width = (context.content_rect().width() - frame.total_margin().sum().x - look::INDENT)
            .clamp(0.0, widest);

        let modal = Modal::new(Id::unique("dialog"))
            .frame(frame)
            .backdrop_color(look::UNDER_ALL.gamma_multiply(0.68))
            .show(context, |ui| {
                ui.set_width(width);
                ui.spacing_mut().item_spacing.y = look::GAP;

                match self {
                    Self::Open {
                        typed,
                        scenes,
                        before,
                    } => to_open(ui, typed, scenes, before),

                    Self::New { typed } => {
                        named(ui, "New scene", "Create", "Scene name or file path", typed)
                            .map(Answer::New)
                    }

                    Self::NewProject { typed } => {
                        named(ui, "New project", "Create", "Project folder", typed)
                            .map(Answer::NewProject)
                    }

                    Self::SaveAs { typed } => {
                        named(ui, "Save scene as", "Save", "Scene file path", typed)
                            .map(Answer::SaveAs)
                    }

                    Self::OfTheProject(of) => of_the_project(ui, of),
                    Self::Unsaved { then } => unsaved(ui, then),
                    Self::Left(left) => not_saved_before(ui, left),
                }
            });

        if listened && let Self::OfTheProject(of) = self {
            of.hears(events);
        }

        let given_up = modal.should_close() && !listened && !matches!(self, Self::Left(_));

        modal.inner.or(given_up.then_some(Answer::Never))
    }
}

fn typed_path(ui: &mut Ui, hint: &'static str, typed: &mut String) -> bool {
    let response = ui.add(
        TextEdit::singleline(typed)
            .hint_text(hint)
            .desired_width(f32::INFINITY),
    );
    let entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));

    if !entered && ui.memory(|memory| memory.focused().is_none()) {
        response.request_focus();
    }

    entered
}

fn confirm(ui: &mut Ui, does: &str, enabled: bool) -> bool {
    let button = Button::new(does).min_size(vec2(look::SECTION * 3.0, look::SECTION));

    look::primary(ui, enabled, button).clicked()
}

fn named(
    ui: &mut Ui,
    title: &str,
    does: &str,
    hint: &'static str,
    typed: &mut String,
) -> Option<String> {
    ui.heading(title);
    ui.add_space(look::GAP);

    let entered = typed_path(ui, hint, typed);

    ui.add_space(look::PAD);

    let clicked = ui
        .with_layout(Layout::right_to_left(Align::Center), |ui| {
            confirm(ui, does, !typed.trim().is_empty())
        })
        .inner;

    ((entered || clicked) && !typed.trim().is_empty()).then(|| typed.trim().to_owned())
}

fn choices(ui: &mut Ui, heading: &str, sought: &str, paths: &[PathBuf]) -> Option<PathBuf> {
    let mut chosen = None;
    let shown: Vec<(&PathBuf, String)> = paths
        .iter()
        .map(|path| (path, path.display().to_string()))
        .filter(|(_, shown)| shown.to_lowercase().contains(sought))
        .collect();

    if !shown.is_empty() {
        ui.add_space(look::SMALL);
        ui.label(RichText::new(heading).small().color(look::QUIET));
    }

    for (path, shown) in shown {
        let button = Button::selectable(false, (Icon::Folder.atom(), shown.as_str(), Atom::grow()))
            .min_size(vec2(ui.available_width(), look::ROW))
            .truncate();

        if ui.add(button).on_hover_text(&shown).clicked() {
            chosen = Some(path.clone());
        }
    }

    chosen
}

fn to_open(
    ui: &mut Ui,
    typed: &mut String,
    scenes: &[PathBuf],
    before: &[PathBuf],
) -> Option<Answer> {
    ui.heading("Open scene or project");
    ui.add_space(look::GAP);

    let entered = typed_path(ui, "Search scenes or enter a path", typed);

    ui.add_space(look::GAP);

    let chosen = ScrollArea::vertical()
        .max_height(look::MENU.min(ui.ctx().content_rect().height() * 0.55))
        .show(ui, |ui| {
            let sought = typed.to_lowercase();

            ui.spacing_mut().item_spacing.y = look::TIGHT;

            let before = choices(ui, "Recent", &sought, before);
            let here = choices(ui, "Scenes", &sought, scenes);

            if ui.min_size().y == 0.0 {
                look::empty(
                    ui,
                    "No matching scenes",
                    "Enter a file or project path to open it",
                );
            }

            before.or(here)
        })
        .inner
        .map(Answer::OpenThis);

    chosen.or_else(|| {
        (entered && !typed.trim().is_empty()).then(|| Answer::Open(typed.trim().to_owned()))
    })
}

fn said_or_not<T: Copy>(
    ui: &mut Ui,
    label: &str,
    said: &mut Option<T>,
    unsaid: T,
    edited: impl FnOnce(&mut Ui, &mut T),
) {
    let mut is_said = said.is_some();

    if look::checkbox(ui, &mut is_said, label).changed() {
        *said = is_said.then_some(unsaid);
    }

    ui.horizontal(|ui| match said {
        Some(said) => edited(ui, said),

        None => {
            ui.label(RichText::new("Engine default").color(look::QUIET));
        }
    });
    ui.end_row();
}

fn of_the_project(ui: &mut Ui, of: &mut OfTheProject) -> Option<Answer> {
    ui.heading("Project settings");
    ui.add_space(look::GAP);

    ui.add_enabled_ui(of.listening().is_none(), |ui| {
        said_of_the_project(ui, &mut of.project);
        ui.add_space(look::GAP);
        ui.separator();
        of.keys(ui);
        ui.separator();
    });

    if let Some(listening) = of.listening() {
        asks_for_a_key(ui, listening);

        return None;
    }

    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        confirm(ui, "Save", true).then(|| Answer::TheProjectIs(Box::new(of.project.clone())))
    })
    .inner
}

fn said_of_the_project(ui: &mut Ui, project: &mut Project) {
    Grid::new("of the project").num_columns(2).show(ui, |ui| {
        ui.label("Name");
        ui.add(TextEdit::singleline(&mut project.name).desired_width(f32::INFINITY));
        ui.end_row();

        ui.label("Opens");
        ui.label(project.opens.as_deref().unwrap_or("nothing yet"));
        ui.end_row();

        said_or_not(
            ui,
            "Window size",
            &mut project.window.size,
            [1280, 720],
            |ui, size| {
                for (side, unit) in size.iter_mut().zip([" wide", " high"]) {
                    ui.add(DragValue::new(side).range(Windowed::SIDES).suffix(unit));
                }
            },
        );
        said_or_not(
            ui,
            "Most frames a second",
            &mut project.frames_a_second,
            60.0,
            |ui, frames| {
                ui.add(DragValue::new(frames).range(Project::FRAMES_A_SECOND));
            },
        );

        look::checkbox(ui, &mut project.window.fills_the_screen, "Full screen");
        ui.label(RichText::new("Initial window mode").color(look::QUIET));
        ui.end_row();

        look::checkbox(ui, &mut project.flight, "Allow flight");
        ui.label(RichText::new("Use the editor flight controls").color(look::QUIET));
        ui.end_row();
    });
}

fn unsaved(ui: &mut Ui, then: &Ask) -> Option<Answer> {
    ui.heading("Save changes to this scene?");
    ui.label(RichText::new("Discarding changes cannot be undone.").color(look::QUIET));
    ui.add_space(look::SPACE);

    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if confirm(ui, "Save", true) {
            return Some(Answer::SaveThen(then.clone()));
        }

        if ui
            .button(RichText::new("Discard").color(look::WRONG))
            .clicked()
        {
            return Some(Answer::LoseThen(then.clone()));
        }

        ui.button("Cancel").clicked().then_some(Answer::Never)
    })
    .inner
}

fn ago(ago: Duration) -> String {
    let minutes = ago.as_secs() / 60;

    match minutes {
        0 => "less than a minute".to_owned(),
        1 => "a minute".to_owned(),
        2..=119 => format!("{minutes} minutes"),
        120..=2879 => format!("{} hours", minutes / 60),
        _ => format!("{} days", minutes / (60 * 24)),
    }
}

fn not_saved_before(ui: &mut Ui, left: &Left) -> Option<Answer> {
    ui.heading("Recover unsaved changes?");
    ui.add_space(look::GAP);
    ui.label(format!(
        "The editor stopped {} ago with changes that are not in the file.",
        ago(left.ago)
    ));
    ui.add_space(look::SPACE);

    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
        if confirm(ui, "Recover", true) {
            return Some(Answer::TakesUp(left.kept.clone()));
        }

        ui.button(RichText::new("Discard").color(look::WRONG))
            .clicked()
            .then_some(Answer::LeavesIt)
    })
    .inner
}
