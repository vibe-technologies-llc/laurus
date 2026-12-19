use std::{
    path::{Path, PathBuf},
    time::Duration,
};

use egui::{
    Checkbox, Context, DragValue, Grid, Id, Key, Modal, RichText, ScrollArea, TextEdit, Ui,
};
use laurus_scene::{Project, Windowed};

use crate::{bench::Ask, files::Kind, look, unsaved::Left};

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
    OfTheProject(Box<Project>),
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
    TakesUp(String),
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

    pub fn show(&mut self, context: &Context) -> Option<Answer> {
        let modal = Modal::new(Id::unique("dialog")).show(context, |ui| {
            ui.set_width(380.0);

            match self {
                Self::Open {
                    typed,
                    scenes,
                    before,
                } => to_open(ui, typed, scenes, before),

                Self::New { typed } => named(
                    ui,
                    "A new scene",
                    "Make it",
                    "a name, or a path to its file",
                    typed,
                )
                .map(Answer::New),

                Self::NewProject { typed } => named(
                    ui,
                    "A new project",
                    "Make it",
                    "the folder it is made in",
                    typed,
                )
                .map(Answer::NewProject),

                Self::SaveAs { typed } => {
                    named(ui, "Save the scene as", "Save", "a path to its file", typed)
                        .map(Answer::SaveAs)
                }

                Self::OfTheProject(project) => of_the_project(ui, project),
                Self::Unsaved { then } => unsaved(ui, then),
                Self::Left(left) => not_saved_before(ui, left),
            }
        });

        let given_up = modal.should_close() && !matches!(self, Self::Left(_));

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

fn named(
    ui: &mut Ui,
    title: &str,
    does: &str,
    hint: &'static str,
    typed: &mut String,
) -> Option<String> {
    ui.heading(title);
    ui.add_space(6.0);

    let entered = typed_path(ui, hint, typed);

    ui.add_space(8.0);

    let clicked = ui
        .add_enabled(!typed.trim().is_empty(), egui::Button::new(does))
        .clicked();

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
        ui.add_space(4.0);
        ui.label(RichText::new(heading).small().color(look::QUIET));
    }

    for (path, shown) in shown {
        let button =
            egui::Button::selectable(false, shown).min_size(egui::vec2(ui.available_width(), 0.0));

        if ui.add(button).clicked() {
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
    ui.heading("Open a scene or a project");
    ui.add_space(6.0);

    let entered = typed_path(ui, "a name, or a path to a scene or a project", typed);

    ui.add_space(6.0);

    let chosen = ScrollArea::vertical()
        .max_height(360.0)
        .show(ui, |ui| {
            let sought = typed.to_lowercase();
            let before = choices(ui, "Opened before", &sought, before);
            let here = choices(ui, "Scenes here", &sought, scenes);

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

    if ui.add(Checkbox::new(&mut is_said, label)).changed() {
        *said = is_said.then_some(unsaid);
    }

    ui.horizontal(|ui| match said {
        Some(said) => edited(ui, said),

        None => {
            ui.label(RichText::new("as the engine has it").color(look::QUIET));
        }
    });
    ui.end_row();
}

fn of_the_project(ui: &mut Ui, project: &mut Project) -> Option<Answer> {
    ui.heading("The project");
    ui.add_space(6.0);

    Grid::new("of the project").num_columns(2).show(ui, |ui| {
        ui.label("Name");
        ui.add(TextEdit::singleline(&mut project.name).desired_width(f32::INFINITY));
        ui.end_row();

        ui.label("Opens");
        ui.label(project.opens.as_deref().unwrap_or("nothing yet"));
        ui.end_row();

        said_or_not(
            ui,
            "Window's size",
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

        ui.checkbox(&mut project.window.fills_the_screen, "Fills the screen");
        ui.label(RichText::new("until a player says otherwise").color(look::QUIET));
        ui.end_row();

        ui.checkbox(&mut project.flight, "One can fly about");
        ui.label(RichText::new("as while a scene is made").color(look::QUIET));
        ui.end_row();
    });

    ui.add_space(6.0);
    ui.label(
        RichText::new("What its game is played with is in project.toml, under bindings.")
            .small()
            .color(look::QUIET),
    );
    ui.add_space(8.0);

    ui.button("Save")
        .clicked()
        .then(|| Answer::TheProjectIs(Box::new(project.clone())))
}

fn unsaved(ui: &mut Ui, then: &Ask) -> Option<Answer> {
    ui.heading("The scene has changes that are not saved");
    ui.add_space(10.0);

    ui.horizontal(|ui| {
        if ui.button("Save them").clicked() {
            return Some(Answer::SaveThen(then.clone()));
        }

        if ui
            .button(RichText::new("Lose them").color(look::WRONG))
            .clicked()
        {
            return Some(Answer::LoseThen(then.clone()));
        }

        ui.button("Go on editing")
            .clicked()
            .then_some(Answer::Never)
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
    ui.heading("Work on this scene was never saved");
    ui.add_space(6.0);
    ui.label(format!(
        "The editor stopped {} ago with changes that are not in the file.",
        ago(left.ago)
    ));
    ui.add_space(10.0);

    ui.horizontal(|ui| {
        if ui.button("Take them up").clicked() {
            return Some(Answer::TakesUp(left.text.clone()));
        }

        ui.button(RichText::new("Lose them").color(look::WRONG))
            .clicked()
            .then_some(Answer::LeavesIt)
    })
    .inner
}
