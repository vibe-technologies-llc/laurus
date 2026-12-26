use std::{
    collections::{BTreeMap, BTreeSet},
    error::Error,
    fs::{self, Permissions},
    iter, mem,
    path::{Path, PathBuf},
    sync::Arc,
    time::SystemTime,
};

use egui::{Button, ComboBox, DragValue, Id, Label, Response, RichText, TextEdit, Ui};
use laurus_asset::files;
use laurus_runtime::{
    GroupLeftOut, MOST_OWN_GROUPS, NotShipped, Opened, SOUND_GROUPS, SoundGroups, file_is_there,
    is_runnable, manifest_of_a_package, may_be_shipped, seen_as_an_icon, seen_as_shared_values,
};
use laurus_scene::{
    About, Lighting, PackageRefused, Project, Release, Windowed, key_in_code, refusal_of_a_package,
    staying_within,
};

use crate::{
    dialog::labelled,
    files::{Files, Kind},
    glyph::Icon,
    keys::{group, room_of_a_label},
    look,
};

pub const NAME: &str = "Name";
pub const START_SCENE: &str = "Start scene";
pub const WINDOW_SIZE: &str = "Window size";
pub const FULL_SCREEN: &str = "Full screen";
pub const ICON: &str = "Icon";
pub const FRAME_RATE_LIMIT: &str = "Frame rate limit";
pub const LIGHTING: &str = "Lighting";
pub const ALLOW_FLIGHT: &str = "Allow flight";
pub const MEMORY_FOR_REGIONS: &str = "Memory for regions";
pub const WAITING_PANEL: &str = "Waiting panel";
pub const SHARED_VALUES: &str = "Shared values";
pub const FOLDER_OF_TESTS: &str = "Folder of tests";
pub const RELEASE: &str = "Release";
pub const TAKES_MODS: &str = "Takes mods";
pub const MAKING_AIDS: &str = "Making aids";
pub const PROGRAM: &str = "Program";
pub const PACKAGE: &str = "Package to build";
pub const ADDS_A_GROUP: &str = "Add a group";
pub const ADDS_A_KEY: &str = "Add a key";
pub const SUMMARY: &str = "Summary";
pub const DESCRIPTION: &str = "Description";
pub const MADE_BY: &str = "Made by";
pub const HOMEPAGE: &str = "Homepage";
pub const LICENCE: &str = "Licence";

pub const WORDS_FOR_A_SHOP: &str = "For a shop";

pub const AS_THE_GAME_STARTS: &str = "From the next time the game starts";
pub const AS_A_SCENE_OPENS: &str = "From the next scene opened";
pub const AS_IT_IS_EXPORTED: &str = "From the next export";

const NUMBER: f32 = 96.0;
const NARROWEST_FIELD: f32 = 80.0;
const WIDTH_OF_A_CHOICE: f32 = 96.0;
const WIDTH_OF_A_PICK: f32 = 72.0;
const MEMORY_WHEN_SAID: u32 = 4096;
const FRAMES_WHEN_SAID: f32 = 60.0;
const SIZE_WHEN_SAID: [u32; 2] = [1280, 720];
const DEEPEST_LOOKED_FOR_A_PROGRAM: usize = 4;
const MOST_LOOKED_AT_FOR_A_PROGRAM: usize = 4096;
const MOST_PROGRAMS_OFFERED: usize = 64;
const BUILT_BY_CARGO: &str = "target";
const ROWS_OF_A_DESCRIPTION: usize = 4;

#[derive(Debug, thiserror::Error)]
enum Wrong {
    #[error("a release is numbers with dots between them, such as 1.2")]
    NoRelease,
    #[error(transparent)]
    Path(laurus_scene::Error),
    #[error(transparent)]
    File(laurus_runtime::Error),
    #[error(transparent)]
    Program(NotShipped),
    #[error("a package is a folder inside the project, not the project itself")]
    TheProjectItself,
    #[error("a project names a program or a package to build, not both")]
    BesideAProgram,
    #[error("{0}")]
    Group(GroupLeftOut),
    #[error("another group is called this")]
    NamedTwice,
    #[error("a key, or a beginning of keys ending in *, such as hud.*")]
    NoKey,
    #[error("this key is listed already")]
    ListedTwice,
    #[error("an address beginning with https:// or http://, without spaces")]
    NoAddress,
    #[error("it holds a sign that cannot be said here")]
    Unfit,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Of {
    Icon,
    Waiting,
    Values,
    Program,
    Package,
    Tests,
}

#[derive(Clone, Debug, PartialEq)]
struct Stamp {
    modified: Option<SystemTime>,
    length: u64,
    permissions: Permissions,
}

#[derive(Clone, Debug)]
struct Seen {
    typed: String,
    stamp: Option<Stamp>,
    wrong: Option<Arc<Wrong>>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct GroupRow {
    name: String,
    of: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
struct Choices {
    pictures: Vec<String>,
    scenes: Vec<String>,
    values: Vec<String>,
    programs: Vec<String>,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Drafted {
    folder: PathBuf,
    release: String,
    groups: Vec<GroupRow>,
    groups_before: BTreeMap<String, String>,
    keys: Vec<String>,
    files_before: BTreeMap<Of, String>,
    choices: Choices,
    seen: BTreeMap<Of, Seen>,
    is_held: bool,
}

struct FileRow<'a> {
    of: Of,
    label: &'static str,
    unsaid: &'static str,
    choices: &'a [String],
}

impl PartialEq for Seen {
    fn eq(&self, other: &Self) -> bool {
        self.typed == other.typed && self.stamp == other.stamp
    }
}

fn stamped(path: &Path) -> Option<Stamp> {
    let metadata = fs::metadata(path).ok()?;

    Some(Stamp {
        modified: metadata.modified().ok(),
        length: metadata.len(),
        permissions: metadata.permissions(),
    })
}

fn checked(folder: &Path, of: Of, typed: &str) -> Option<Wrong> {
    if let Err(source) = staying_within(typed.to_owned()) {
        return Some(Wrong::Path(source));
    }

    let path = folder.join(typed);

    let found = match of {
        Of::Icon => seen_as_an_icon(&path).map_err(Wrong::File),
        Of::Waiting => file_is_there(&path).map_err(Wrong::File),

        Of::Values => file_is_there(&path)
            .and_then(|()| seen_as_shared_values(&path))
            .map_err(Wrong::File),

        Of::Program => may_be_shipped(&path).map_err(Wrong::Program),

        Of::Package => manifest_of_a_package(&path)
            .map(drop)
            .map_err(Wrong::Program),

        Of::Tests => Ok(()),
    };

    found.err()
}

fn said_whole(wrong: &Wrong) -> String {
    let first: &(dyn Error + 'static) = wrong;
    let causes: Vec<String> = iter::successors(Some(first), |&cause| cause.source())
        .map(ToString::to_string)
        .collect();

    causes.join(": ")
}

fn programs_under(folder: &Path) -> Vec<String> {
    let mut found = Vec::new();
    let mut folders = vec![(folder.to_owned(), 0)];
    let mut looked = 0;

    while looked < MOST_LOOKED_AT_FOR_A_PROGRAM
        && found.len() < MOST_PROGRAMS_OFFERED
        && let Some((within, depth)) = folders.pop()
    {
        let Ok(entries) = fs::read_dir(&within) else {
            continue;
        };

        for entry in entries.flatten() {
            looked += 1;

            let name = entry.file_name();

            if name.as_encoded_bytes().starts_with(b".") || name == BUILT_BY_CARGO {
                continue;
            }

            let Ok(kind) = entry.file_type() else {
                continue;
            };
            let path = entry.path();

            if kind.is_dir() && depth < DEEPEST_LOOKED_FOR_A_PROGRAM {
                folders.push((path, depth + 1));
            } else if kind.is_file()
                && is_runnable(&path)
                && let Some(file) = path.strip_prefix(folder).ok().and_then(Path::to_str)
            {
                found.push(file.to_owned());
            }
        }
    }

    found.sort();
    found.truncate(MOST_PROGRAMS_OFFERED);
    found
}

pub fn saved(
    opened: &mut Opened,
    changes: impl FnOnce(&Opened, &mut Project),
) -> laurus_runtime::Result<()> {
    let mut project = opened.project.clone();

    changes(opened, &mut project);

    if project != opened.project {
        opened.project = project;
        opened.save()?;
    }

    Ok(())
}

fn said_under(ui: &mut Ui, wrong: &Wrong) {
    ui.horizontal(|ui| {
        ui.add_space(room_of_a_label(ui) + ui.spacing().item_spacing.x);
        ui.add(Label::new(RichText::new(said_whole(wrong)).color(look::WRONG)).wrap());
    });
}

fn heading(ui: &mut Ui, title: &str, takes_effect: Option<&str>) {
    ui.add_space(look::SPACE);
    group(ui, title);

    if let Some(when) = takes_effect {
        ui.label(RichText::new(when).small().color(look::DIM));
    }
}

fn typed_in(ui: &mut Ui, label: &str, unsaid: &str, typed: &mut String, room: f32) -> Response {
    let width = (ui.available_width() - room).max(NARROWEST_FIELD);
    let response = ui.add(look::field(typed).hint_text(unsaid).desired_width(width));

    response
        .accessible_name(label.to_owned())
        .on_hover_text(unsaid)
}

fn said_or_not<T: Copy>(
    ui: &mut Ui,
    label: &str,
    said: &mut Option<T>,
    unsaid: T,
    reads: &str,
    edited: impl FnOnce(&mut Ui, &mut T),
) {
    labelled(ui, label, |ui| {
        let mut is_said = said.is_some();

        if look::switch(ui, &mut is_said, label).changed() {
            *said = is_said.then_some(unsaid);
        }

        match said {
            Some(said) => edited(ui, said),

            None => {
                ui.label(RichText::new(reads).color(look::DIM));
            }
        }
    });
}

fn switched(ui: &mut Ui, label: &str, said: &mut bool, means: &str) {
    labelled(ui, label, |ui| {
        look::switch(ui, said, label);
        ui.label(RichText::new(means).color(look::DIM));
    });
}

impl Drafted {
    pub fn among(files: &Files, folder: &Path, project: &Project) -> Self {
        let within = |kind| {
            files
                .of(kind)
                .filter(|found| files::is_file(&folder.join(&found.file)))
                .map(|found| found.file.clone())
                .collect()
        };

        Self {
            folder: folder.to_owned(),
            release: project
                .release
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            groups: project
                .sound
                .groups
                .iter()
                .map(|(name, of)| GroupRow {
                    name: name.clone(),
                    of: of.clone(),
                })
                .collect(),
            groups_before: project.sound.groups.clone(),
            keys: project.keys_in_code.clone(),
            files_before: [
                (Of::Icon, &project.icon),
                (Of::Waiting, &project.waiting),
                (Of::Values, &project.values),
                (Of::Program, &project.program),
                (Of::Package, &project.program_package),
                (Of::Tests, &project.tests),
            ]
            .into_iter()
            .filter_map(|(of, said)| Some((of, said.clone()?)))
            .collect(),
            choices: Choices {
                pictures: within(Kind::Picture),
                scenes: within(Kind::Scene),
                values: within(Kind::Values),
                programs: programs_under(folder),
            },
            seen: BTreeMap::new(),
            is_held: false,
        }
    }

    pub const fn is_held(&self) -> bool {
        self.is_held
    }

    pub fn rows(&mut self, ui: &mut Ui, project: &mut Project) {
        self.is_held = false;
        ui.spacing_mut().item_spacing.y = look::SMALL;

        heading(ui, "The game", None);
        labelled(ui, NAME, |ui| {
            ui.add(look::field(&mut project.name).desired_width(f32::INFINITY));
        });
        labelled(ui, START_SCENE, |ui| {
            match &project.opens {
                Some(opens) => ui.label(opens),
                None => ui.label(RichText::new("None").color(look::DIM)),
            };
        });

        self.window(ui, project);
        self.play(ui, project);
        self.opening(ui, project);
        self.files(ui, project);
        self.export(ui, project);
        self.for_a_shop(ui, project);
        self.sound_groups(ui, project);
        self.keys_in_code(ui, project);
    }

    fn window(&mut self, ui: &mut Ui, project: &mut Project) {
        heading(ui, "Window", Some(AS_THE_GAME_STARTS));

        said_or_not(
            ui,
            WINDOW_SIZE,
            &mut project.window.size,
            SIZE_WHEN_SAID,
            "Default",
            |ui, size| {
                for (side, said) in size.iter_mut().zip([" wide", " high"]) {
                    let unit = RichText::new(said).color(look::DIM);

                    look::number(
                        ui,
                        NUMBER,
                        DragValue::new(side).range(Windowed::SIDES).suffix(unit),
                    )
                    .accessible_name(format!("Window{said}"));
                }
            },
        );
        switched(
            ui,
            FULL_SCREEN,
            &mut project.window.fills_the_screen,
            "When the game starts",
        );

        let choices = mem::take(&mut self.choices);

        self.file_row(
            ui,
            &FileRow {
                of: Of::Icon,
                label: ICON,
                unsaid: "Default: the engine's mark",
                choices: &choices.pictures,
            },
            &mut project.icon,
        );
        self.choices = choices;
    }

    fn play(&mut self, ui: &mut Ui, project: &mut Project) {
        heading(ui, "Play", None);

        said_or_not(
            ui,
            FRAME_RATE_LIMIT,
            &mut project.frames_a_second,
            FRAMES_WHEN_SAID,
            "Default",
            |ui, frames| {
                let unit = RichText::new(" fps").color(look::DIM);

                look::number(
                    ui,
                    NUMBER,
                    DragValue::new(frames)
                        .range(Project::FRAMES_A_SECOND)
                        .suffix(unit),
                )
                .accessible_name(FRAME_RATE_LIMIT);
            },
        );
        said_or_not(
            ui,
            LIGHTING,
            &mut project.lighting,
            Lighting::Rasterized,
            "Default: path traced",
            |ui, lighting| {
                look::segments(ui, |ui| {
                    look::choice(ui, lighting, Lighting::Traced, "Path traced");
                    look::choice(ui, lighting, Lighting::Rasterized, "Rasterized");
                });
            },
        );
        switched(
            ui,
            ALLOW_FLIGHT,
            &mut project.flight,
            "With the keys the editor flies by",
        );
        said_or_not(
            ui,
            MEMORY_FOR_REGIONS,
            &mut project.memory_for_regions,
            MEMORY_WHEN_SAID,
            "Default: what the card allows",
            |ui, megabytes| {
                let unit = RichText::new(" MB").color(look::DIM);

                look::number(
                    ui,
                    NUMBER,
                    DragValue::new(megabytes).range(1..=u32::MAX).suffix(unit),
                )
                .accessible_name(MEMORY_FOR_REGIONS);
            },
        );
    }

    fn opening(&mut self, ui: &mut Ui, project: &mut Project) {
        heading(ui, "Opening", Some(AS_A_SCENE_OPENS));

        let choices = mem::take(&mut self.choices);

        self.file_row(
            ui,
            &FileRow {
                of: Of::Waiting,
                label: WAITING_PANEL,
                unsaid: "Default: the engine's picture",
                choices: &choices.scenes,
            },
            &mut project.waiting,
        );
        self.choices = choices;
    }

    fn files(&mut self, ui: &mut Ui, project: &mut Project) {
        heading(ui, "Files", None);

        let choices = mem::take(&mut self.choices);

        self.file_row(
            ui,
            &FileRow {
                of: Of::Values,
                label: SHARED_VALUES,
                unsaid: "None",
                choices: &choices.values,
            },
            &mut project.values,
        );
        self.file_row(
            ui,
            &FileRow {
                of: Of::Tests,
                label: FOLDER_OF_TESTS,
                unsaid: "Default: tests",
                choices: &[],
            },
            &mut project.tests,
        );
        self.choices = choices;
    }

    fn export(&mut self, ui: &mut Ui, project: &mut Project) {
        heading(ui, "Export", Some(AS_IT_IS_EXPORTED));

        self.release_row(ui, project);
        switched(
            ui,
            TAKES_MODS,
            &mut project.takes_mods,
            "Others can make mods of the game",
        );
        switched(
            ui,
            MAKING_AIDS,
            &mut project.making_aids,
            "Console and sketches in an export",
        );

        let choices = mem::take(&mut self.choices);

        self.file_row(
            ui,
            &FileRow {
                of: Of::Program,
                label: PROGRAM,
                unsaid: "Default: laurus",
                choices: &choices.programs,
            },
            &mut project.program,
        );
        self.file_row(
            ui,
            &FileRow {
                of: Of::Package,
                label: PACKAGE,
                unsaid: "None",
                choices: &[],
            },
            &mut project.program_package,
        );
        self.choices = choices;

        let refused = project
            .program_package
            .as_deref()
            .and_then(|package| refusal_of_a_package(project.program.as_deref(), package));

        if let Some(refused) = refused {
            self.is_held = true;
            said_under(
                ui,
                &match refused {
                    PackageRefused::IsTheProjectItself => Wrong::TheProjectItself,
                    PackageRefused::BesideAProgram => Wrong::BesideAProgram,
                },
            );
        }
    }

    fn for_a_shop(&mut self, ui: &mut Ui, project: &mut Project) {
        heading(ui, WORDS_FOR_A_SHOP, Some(AS_IT_IS_EXPORTED));

        self.about_row(ui, About::Summary, SUMMARY, &mut project.summary);
        self.about_row(
            ui,
            About::Description,
            DESCRIPTION,
            &mut project.description,
        );
        self.about_row(ui, About::MadeBy, MADE_BY, &mut project.made_by);
        self.about_row(ui, About::Homepage, HOMEPAGE, &mut project.homepage);
        self.about_row(ui, About::Licence, LICENCE, &mut project.licence);
    }

    fn about_row(&mut self, ui: &mut Ui, about: About, label: &str, said: &mut Option<String>) {
        let mut typed = said.clone().unwrap_or_default();
        let mut is_edited = false;

        labelled(ui, label, |ui| {
            let field = if about == About::Description {
                TextEdit::multiline(&mut typed).desired_rows(ROWS_OF_A_DESCRIPTION)
            } else {
                look::field(&mut typed)
            };
            let response = ui.add(
                field
                    .hint_text("None")
                    .char_limit(about.longest())
                    .desired_width(f32::INFINITY),
            );

            is_edited = response.accessible_name(label.to_owned()).changed();
        });

        if is_edited {
            *said = (!typed.trim().is_empty()).then_some(typed);
        }

        if said.as_deref().is_some_and(|said| !about.takes(said)) {
            self.is_held = true;
            said_under(
                ui,
                &if about == About::Homepage {
                    Wrong::NoAddress
                } else {
                    Wrong::Unfit
                },
            );
        }
    }

    fn release_row(&mut self, ui: &mut Ui, project: &mut Project) {
        labelled(ui, RELEASE, |ui| {
            if typed_in(ui, RELEASE, "None", &mut self.release, 0.0).changed() {
                let typed = self.release.trim();

                project.release = Release::read(typed);
            }
        });

        let typed = self.release.trim();

        if !typed.is_empty() && Release::read(typed).is_none() {
            self.is_held = true;
            said_under(ui, &Wrong::NoRelease);
        }
    }

    fn file_row(&mut self, ui: &mut Ui, row: &FileRow<'_>, said: &mut Option<String>) {
        let mut typed = said.clone().unwrap_or_default();
        let mut picked = None;
        let mut is_left_out = false;

        labelled(ui, row.label, |ui| {
            let spacing = ui.spacing().item_spacing.x;
            let pick = if row.choices.is_empty() {
                0.0
            } else {
                WIDTH_OF_A_PICK + 2.0 * look::CONTROL + spacing
            };

            let room = pick + look::CONTROL + spacing;

            if typed_in(ui, row.label, row.unsaid, &mut typed, room).changed() {
                picked = Some(typed.clone());
            }

            if !row.choices.is_empty() {
                let named = format!("Choose {}", row.label.to_lowercase());

                ui.name_inputs(named, |ui| {
                    ComboBox::from_id_salt(row.label)
                        .icon(look::chevron)
                        .width(WIDTH_OF_A_PICK)
                        .selected_text(RichText::new("Choose").color(look::DIM))
                        .show_ui(ui, |ui| {
                            for file in row.choices {
                                let is_said = said.as_deref() == Some(file.as_str());

                                if look::toggle(ui, is_said, file.as_str()).clicked() {
                                    picked = Some(file.clone());
                                }
                            }
                        });
                });
            }

            if said.is_some() {
                let named = format!("Leave out the {}", row.label.to_lowercase());

                is_left_out = look::icon_button(ui, Icon::Remove, &named)
                    .on_hover_text(named)
                    .clicked();
            }
        });

        if let Some(picked) = picked {
            *said = (!picked.is_empty()).then_some(picked);
        }

        if is_left_out {
            *said = None;
        }

        if let Some(wrong) = self.wrong_with(row.of, said.as_deref()) {
            self.is_held |= self.files_before.get(&row.of) != said.as_ref();
            said_under(ui, &wrong);
        }
    }

    fn wrong_with(&mut self, of: Of, typed: Option<&str>) -> Option<Arc<Wrong>> {
        let Some(typed) = typed else {
            self.seen.remove(&of);

            return None;
        };
        let stamp = stamped(&self.folder.join(typed));

        let is_seen = self
            .seen
            .get(&of)
            .is_some_and(|seen| seen.typed == typed && seen.stamp == stamp);

        if !is_seen {
            let wrong = checked(&self.folder, of, typed).map(Arc::new);

            self.seen.insert(
                of,
                Seen {
                    typed: typed.to_owned(),
                    stamp,
                    wrong,
                },
            );
        }

        self.seen.get(&of).and_then(|seen| seen.wrong.clone())
    }

    fn sound_groups(&mut self, ui: &mut Ui, project: &mut Project) {
        heading(ui, "Sound groups", Some(AS_A_SCENE_OPENS));

        let mut is_edited = false;
        let mut taken_away = None;

        for at in 0..self.groups.len() {
            let (edited, is_removed) = group_row(ui, at, &mut self.groups[at]);

            is_edited |= edited;

            if is_removed {
                taken_away = Some(at);
            }

            if let Some(wrong) = self.wrong_with_group(at) {
                self.is_held |= self.is_changed_among_groups(at);
                said_under(ui, &wrong);
            }
        }

        if let Some(at) = taken_away {
            self.groups.remove(at);
            is_edited = true;
        }

        if self.groups.is_empty() {
            ui.label(RichText::new("None: only the five of the engine").color(look::DIM));
        }

        let has_room = self.groups.len() < MOST_OWN_GROUPS;
        let adds = ui
            .add_enabled(has_room, Button::new(ADDS_A_GROUP))
            .on_disabled_hover_text(format!("A project has at most {MOST_OWN_GROUPS}"));

        if adds.clicked() {
            self.groups.push(GroupRow {
                name: String::new(),
                of: SOUND_GROUPS[0].to_owned(),
            });
            is_edited = true;
        }

        if is_edited {
            project.sound.groups = self.groups_said();
        }
    }

    fn keys_in_code(&mut self, ui: &mut Ui, project: &mut Project) {
        heading(ui, "Words the game's code asks for", None);

        let mut is_edited = false;
        let mut taken_away = None;

        for at in 0..self.keys.len() {
            let (edited, is_removed) = key_row(ui, at, &mut self.keys[at]);

            is_edited |= edited;

            if is_removed {
                taken_away = Some(at);
            }

            if let Some(wrong) = self.wrong_with_key(at) {
                self.is_held = true;
                said_under(ui, &wrong);
            }
        }

        if let Some(at) = taken_away {
            self.keys.remove(at);
            is_edited = true;
        }

        if self.keys.is_empty() {
            ui.label(RichText::new("None: only what scenes and scripts ask for").color(look::DIM));
        }

        if ui.button(ADDS_A_KEY).clicked() {
            self.keys.push(String::new());
        }

        if is_edited {
            project.keys_in_code = self.keys_said();
        }
    }

    fn keys_said(&self) -> Vec<String> {
        let mut said = BTreeSet::new();

        self.keys
            .iter()
            .filter(|key| key_in_code(key).is_some() && said.insert(key.as_str()))
            .cloned()
            .collect()
    }

    fn wrong_with_key(&self, at: usize) -> Option<Wrong> {
        let key = &self.keys[at];

        if key_in_code(key).is_none() {
            return Some(Wrong::NoKey);
        }

        self.keys[..at].contains(key).then_some(Wrong::ListedTwice)
    }

    fn is_changed_among_groups(&self, at: usize) -> bool {
        let row = &self.groups[at];
        let is_named_twice = self.groups[..at].iter().any(|other| other.name == row.name);

        is_named_twice || self.groups_before.get(&row.name) != Some(&row.of)
    }

    fn groups_said(&self) -> BTreeMap<String, String> {
        self.groups
            .iter()
            .map(|row| (row.name.clone(), row.of.clone()))
            .collect()
    }

    fn wrong_with_group(&self, at: usize) -> Option<Wrong> {
        let row = &self.groups[at];

        if self.groups[..at].iter().any(|other| other.name == row.name) {
            return Some(Wrong::NamedTwice);
        }

        SoundGroups::of(&self.groups_said())
            .left_out()
            .iter()
            .find(|left_out| left_out.name() == row.name)
            .map(|left_out| Wrong::Group(left_out.clone()))
    }
}

fn group_row(ui: &mut Ui, at: usize, row: &mut GroupRow) -> (bool, bool) {
    let number = at + 1;
    let mut is_edited = false;
    let mut is_removed = false;

    labelled(ui, &format!("Group {number}"), |ui| {
        is_edited = typed_in(
            ui,
            &format!("Name of group {number}"),
            "Name",
            &mut row.name,
            WIDTH_OF_A_CHOICE + 3.0 * look::CONTROL,
        )
        .changed();

        ui.name_inputs(format!("Group {number} is of"), |ui| {
            let is_one = SOUND_GROUPS.contains(&row.of.as_str());
            let shown = RichText::new(look::spoken(&row.of)).color(if is_one {
                look::TEXT
            } else {
                look::WARNING
            });

            ComboBox::from_id_salt(("group", at))
                .icon(look::chevron)
                .width(WIDTH_OF_A_CHOICE)
                .selected_text(shown)
                .show_ui(ui, |ui| {
                    for of in SOUND_GROUPS {
                        if look::toggle(ui, row.of == of, look::spoken(of)).clicked() {
                            of.clone_into(&mut row.of);
                            is_edited = true;
                        }
                    }
                });
        });

        let named = format!("Remove group {number}");

        is_removed = look::icon_button(ui, Icon::Remove, &named)
            .on_hover_text(named)
            .clicked();
    });

    (is_edited, is_removed)
}

fn key_row(ui: &mut Ui, at: usize, key: &mut String) -> (bool, bool) {
    let number = at + 1;
    let mut is_edited = false;
    let mut is_removed = false;

    labelled(ui, &format!("Key {number}"), |ui| {
        is_edited = typed_in(
            ui,
            &format!("Key asked for {number}"),
            "hud.score or quest.*",
            key,
            2.0 * look::CONTROL,
        )
        .changed();

        let named = format!("Remove key {number}");

        is_removed = look::icon_button(ui, Icon::Remove, &named)
            .on_hover_text(named)
            .clicked();
    });

    (is_edited, is_removed)
}

pub fn follows_the_focus(ui: &mut Ui, outside: &[Id]) {
    let focused = ui.memory(|memory| memory.focused());
    let salt = ui.scope_id().with("focused");
    let before = ui.data(|data| data.get_temp::<Option<Id>>(salt)).flatten();

    if focused == before {
        return;
    }

    ui.data_mut(|data| data.insert_temp(salt, focused));

    if let Some(response) = focused
        .filter(|id| !outside.contains(id))
        .and_then(|id| ui.ctx().read_response(id))
        && response.layer_id == ui.layer_id()
        && !ui.clip_rect().contains_rect(response.rect)
    {
        ui.scroll_to_rect(response.rect, None);
    }
}

#[cfg(test)]
mod tests;
