use std::path::{Path, PathBuf};

use egui::{Context, Id, Key, Modal, RichText, ScrollArea, TextEdit, Ui};

use crate::{bench::Ask, files::Kind, look};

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
    Unsaved {
        then: Ask,
    },
}

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Never,
    Open(String),
    OpenThis(PathBuf),
    New(String),
    NewProject(String),
    SaveAs(String),
    SaveThen(Ask),
    LoseThen(Ask),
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

                Self::Unsaved { then } => unsaved(ui, then),
            }
        });

        let given_up = modal.should_close();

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
