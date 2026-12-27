use std::{
    collections::BTreeSet,
    ffi::OsStr,
    path::{Component, Path, PathBuf},
    time::Duration,
};

use egui::{
    Align, Button, ComboBox, Context, DragValue, Frame, Id, Key, KeyboardShortcut, Layout, Modal,
    Modifiers, Response, RichText, ScrollArea, Sense, TextEdit, Ui, vec2,
};
use laurus_git::{Heavy, Id as CommitId, Lock, Spare, Tracks};
use laurus_platform::Event;
use laurus_runtime::{Namer, Processors, Rate, Sizes, Template};
use laurus_scene::{Id as EntityId, Project};

use crate::{
    aloud,
    bench::Ask,
    deleting::{Deleting, Goes, NamedBy},
    document::{Forgone, Grid, Kept},
    files::Kind,
    filming::{SIZES, ToFilm},
    following::{Following, Follows},
    glyph::Icon,
    hub::{CARD, TEMPLATES, by_its_end, from_home},
    keys::{OfTheProject, asks_for_a_key, group, room_of_a_label},
    lettering::listed_voices,
    look,
    making_files::Begun,
    memory::Standpoint,
    one_for_another::{ToReplace, names_it_too, said_of_what_changes},
    panels::{
        files::HOLDS_IT_WHOLE,
        findings::Row,
        free::sized,
        git::{name_of, track_of},
        locks::since,
    },
    project_settings::follows_the_focus,
    scripts::across::Replacing,
    unsaved::Left,
    versions::pattern_said,
};

const BUTTON: egui::Vec2 = vec2(72.0, look::SECTION);
const NUMBER: f32 = 96.0;
const ROOM_BESIDE_THE_SETTINGS: f32 = 4.0 * look::SECTION;
const LEAST_ROOM_FOR_THE_SETTINGS: f32 = 160.0;
const LARGEST_SHOWN: usize = 10;
const HEAVY_FILES_NAMED: usize = 8;
const CANNOT_BE_UNDONE: &str = "Discarding changes cannot be undone.";
const SHARE_OF_WHAT_NAMES_IT: f32 = 0.4;
const SHARE_OF_THE_LINES: f32 = 0.36;
pub const RENAMES_ELSEWHERE: &str = "Rename there too";
pub const LEAVES_ELSEWHERE: &str = "Leave them";
pub const COMMITS_WITH_LFS: &str = "Commit with Git LFS";
pub const FILMS: &str = "Film";
pub const FILMS_INTO: &str = "Into";
const SHARE_FOR_WHAT_IS_FORGONE: f32 = 0.4;
const SHARE_FOR_THE_BEGINNINGS: f32 = 0.45;
pub const MAKES_THE_EFFECT: &str = "Make the effect";
pub const COMMITS_WHOLE: &str = "Commit whole";
pub const FREES: &str = "Free them";
pub const DELETES: &str = "Delete";
pub const REPLACES_EVERYWHERE: &str = "Replace them";
pub const SHOWS_WHO_NAMES: &str = "Show them";
pub const NOTHING_NAMES_IT: &str =
    "Nothing names it, unless a script puts its name together as it runs.";
pub const TAKES_THE_LOCK: &str = "Take it";
pub const MENDS: &str = "Mend";
pub const THROWS_AWAY: &str = "Throw away";
pub const REMOVES_THE_BRANCH: &str = "Remove the branch";
pub const MESSAGE_OF_THE_COMMIT: &str = "Message of the commit";
const ROWS_OF_A_MENDED_MESSAGE: usize = 4;

pub const EXPORT_ANYWAY: &str = "Export anyway";
pub const AS_ONE_FILE_TOO: &str = "As one file too";
pub const THE_FILE: &str = "Replace";
pub const TAKES_ITS_PLACE: &str = "With";
pub const REPLACES: &str = "Replace it";
pub const NOTHING_IN_THE_SCENE_NAMES_IT: &str = "Nothing in the scene names it";
const NONE_CHOSEN: &str = "Choose a file…";
const SHARE_OF_THE_HEIGHT_FOR_FINDINGS: f32 = 0.4;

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
        template: Template,
        name: String,
        within: String,
    },
    NewMod(ToMod),
    WhereTheGameIs(Sought),
    PackTheMod {
        typed: String,
    },
    SaveAs {
        typed: String,
    },
    KeepPlace {
        typed: String,
        stands: Standpoint,
    },
    Export {
        typed: String,
        program: Option<String>,
        one_file: bool,
    },
    Exported {
        sizes: Box<Sizes>,
        runs_on: Option<Processors>,
    },
    ExportRefused(Box<RefusedExport>),
    Recording {
        typed: String,
    },
    Film(ToFilm),
    NewBranch {
        typed: String,
    },
    RenameClip {
        file: String,
        typed: String,
    },
    NewFile {
        of: Begun,
        within: Option<String>,
        typed: String,
    },
    Cut {
        across: f64,
        seen_from: f64,
        of: BTreeSet<EntityId>,
        only_these: bool,
    },
    OfTheProject(Box<OfTheProject>),
    Heavy {
        files: Vec<Heavy>,
        mends: Option<String>,
    },
    Mend {
        typed: String,
        files: usize,
    },
    ThrowAway {
        files: Vec<String>,
        unsaved: Vec<String>,
    },
    ForgetAside {
        id: CommitId,
        message: String,
    },
    Branches {
        branches: Vec<String>,
        current: Option<String>,
    },
    RenameBranch {
        from: String,
        typed: String,
    },
    RemoveBranch {
        name: String,
        commits: usize,
    },
    Spare(Spare),
    TakeALock(Box<Lock>),
    Delete(Deleting),
    AnEffectOf {
        of: EntityId,
        forgone: Vec<Forgone>,
    },
    Unsaved {
        then: Ask,
    },
    ScriptsUnsaved {
        files: Vec<PathBuf>,
        then: Ask,
    },
    ReplaceInAll(Box<Replacing>),
    HoldWholeToShape {
        file: String,
    },
    OneFileForAnother(Box<ToReplace>),
    Left(Left),
    NamedElsewhere {
        following: Following,
        then: Option<Box<Ask>>,
    },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefusedExport {
    pub into: PathBuf,
    pub why: String,
    pub found: Vec<String>,
    pub one_file: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Beginning {
    pub template: Template,
    pub name: String,
    pub folder: PathBuf,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ToMod {
    pub game: String,
    pub name: String,
    pub within: String,
    pub why_not: Option<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Sought {
    pub folder: PathBuf,
    pub then: PathBuf,
    pub of: String,
    pub game: String,
    pub why: Option<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Answer {
    Never,
    Open(String),
    OpenThis(PathBuf),
    New(String),
    NewProject(Beginning),
    NewMod {
        asked: ToMod,
        folder: PathBuf,
    },
    TheGameIs(Sought),
    PacksTheMod(String),
    SaveAs(String),
    KeepsAPlace {
        name: String,
        stands: Standpoint,
    },
    Export {
        folder: String,
        one_file: bool,
    },
    ExportAnyway {
        into: PathBuf,
        one_file: bool,
    },
    Records(String),
    Film(ToFilm),
    NewBranch(String),
    RenamesAClip {
        file: String,
        anew: String,
    },
    MakesAFile {
        of: Begun,
        within: Option<String>,
        named: String,
    },
    Cut {
        of: Option<BTreeSet<EntityId>>,
        grid: Grid,
    },
    CommitsTracking(Vec<Tracks>),
    Mends(String),
    MendsTracking {
        message: String,
        tracks: Vec<Tracks>,
    },
    ThrowsAway(Vec<String>),
    ForgetsAside(CommitId),
    AsksToRename(String),
    RenamesABranch {
        from: String,
        to: String,
    },
    RemovesABranch {
        name: String,
        may_lose: usize,
    },
    FreesLargeFiles,
    TakesTheLock(Box<Lock>),
    Deletes(Vec<Goes>),
    ShowsWhoNames(Deleting),
    PlaysAnEffectInstead(EntityId),
    TheProjectIs {
        before: Box<Project>,
        said: Box<Project>,
    },
    SaveThen(Ask),
    LoseThen(Ask),
    SaveScriptsThen {
        files: Vec<PathBuf>,
        then: Ask,
    },
    LoseScriptsThen {
        files: Vec<PathBuf>,
        then: Ask,
    },
    ReplacesInAll(Box<Replacing>),
    HoldsWhole(String),
    ReplacesAFile {
        of: String,
        by: String,
    },
    FollowsElsewhere {
        follows: Vec<Follows>,
        then: Option<Box<Ask>>,
    },
    StaysElsewhere {
        then: Option<Box<Ask>>,
    },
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
    pub fn to_open<'a>(scenes: &Path, before: impl IntoIterator<Item = &'a Path>) -> Self {
        Self::Open {
            typed: String::new(),
            scenes: scenes_in(scenes),
            before: before
                .into_iter()
                .filter(|path| path.exists())
                .map(Path::to_owned)
                .collect(),
        }
    }

    pub fn to_begin(template: Template, within: Option<&Path>) -> Self {
        Self::NewProject {
            template,
            name: String::new(),
            within: within
                .map(|within| within.display().to_string())
                .unwrap_or_default(),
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
        let widest = match self {
            Self::OfTheProject(_) | Self::NewProject { .. } => look::WIDE_DIALOG,

            Self::NewMod(_) | Self::WhereTheGameIs(_) | Self::Open { .. } => {
                look::DIALOG + look::MENU * 0.4
            }

            _ => look::DIALOG,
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

                    Self::New { typed } => named(
                        ui,
                        ("New scene", "Name it, or give the file it is to be kept in"),
                        "Create",
                        "Scene name or file path",
                        typed,
                        Answer::New,
                    ),

                    Self::NewProject {
                        template,
                        name,
                        within,
                    } => begins(ui, template, name, within),

                    Self::NewMod(asked) => begins_a_mod(ui, asked),
                    Self::WhereTheGameIs(sought) => asks_where_the_game_is(ui, sought),

                    Self::PackTheMod { typed } => named(
                        ui,
                        (
                            "Pack the mod",
                            "One file to give away. Whoever plays puts it into the game's folder added",
                        ),
                        "Pack",
                        "File to pack into",
                        typed,
                        Answer::PacksTheMod,
                    ),

                    Self::SaveAs { typed } => named(
                        ui,
                        ("Save scene as", "The scene goes on in the new file"),
                        "Save",
                        "Scene file path",
                        typed,
                        Answer::SaveAs,
                    ),

                    Self::KeepPlace { typed, stands } => named(
                        ui,
                        (
                            "Keep this place of the eye",
                            "It is kept on this machine, for this scene alone. A name already kept is moved here",
                        ),
                        "Keep",
                        "Name of the place",
                        typed,
                        |name| Answer::KeepsAPlace {
                            name,
                            stands: *stands,
                        },
                    ),

                    Self::Export {
                        typed,
                        program,
                        one_file,
                    } => exports(ui, typed, program.as_deref(), one_file),

                    Self::Exported { sizes, runs_on } => shipped(ui, sizes, runs_on.as_ref()),
                    Self::ExportRefused(refused) => not_exported(ui, refused),

                    Self::Recording { typed } => named(
                        ui,
                        (
                            "Save the recording",
                            "The frames held, as a trace Perfetto and chrome://tracing read",
                        ),
                        "Save",
                        "File to save into",
                        typed,
                        Answer::Records,
                    ),

                    Self::Film(asked) => films(ui, asked),

                    Self::NewBranch { typed } => named(
                        ui,
                        ("New branch", "It begins from the commit the project is on"),
                        "Create",
                        "Branch name",
                        typed,
                        Answer::NewBranch,
                    ),

                    Self::RenameClip { file, typed } => named(
                        ui,
                        (
                            "Rename the clip",
                            "What names it in this scene follows; scripts are left as they are",
                        ),
                        "Rename",
                        "Clip name",
                        typed,
                        |anew| Answer::RenamesAClip {
                            file: file.clone(),
                            anew,
                        },
                    ),

                    Self::NewFile { of, within, typed } => {
                        let (title, line, hint) = of.asked();

                        named(ui, (title, line), "Create", hint, typed, |name| {
                            Answer::MakesAFile {
                                of: *of,
                                within: within.clone(),
                                named: name,
                            }
                        })
                    }

                    Self::Cut {
                        across,
                        seen_from,
                        of,
                        only_these,
                    } => cuts(ui, [across, seen_from], of, only_these),

                    Self::OfTheProject(of) => of_the_project(ui, of),
                    Self::Heavy { files, mends } => heavy(ui, files, mends.as_deref()),
                    Self::Mend { typed, files } => mends(ui, typed, *files),
                    Self::ThrowAway { files, unsaved } => throws_away(ui, files, unsaved),
                    Self::ForgetAside { id, message } => forgets_aside(ui, *id, message),

                    Self::Branches { branches, current } => {
                        of_the_branches(ui, branches, current.as_deref())
                    }

                    Self::RenameBranch { from, typed } => named(
                        ui,
                        (
                            "Rename the branch",
                            "What it follows on the remote stays as it was",
                        ),
                        "Rename",
                        "Branch name",
                        typed,
                        |to| Answer::RenamesABranch {
                            from: from.clone(),
                            to,
                        },
                    ),

                    Self::RemoveBranch { name, commits } => removes_a_branch(ui, name, *commits),
                    Self::Spare(spare) => frees(ui, *spare),
                    Self::TakeALock(lock) => takes_a_lock(ui, lock),
                    Self::Delete(deleting) => deletes(ui, deleting),
                    Self::AnEffectOf { of, forgone } => an_effect_of(ui, of, forgone),
                    Self::Unsaved { then } => unsaved(ui, then),
                    Self::ScriptsUnsaved { files, then } => scripts_unsaved(ui, files, then),
                    Self::ReplaceInAll(replacing) => replaces_in_all(ui, replacing),
                    Self::HoldWholeToShape { file } => holds_whole_to_shape(ui, file),
                    Self::OneFileForAnother(asked) => one_for_another(ui, asked),
                    Self::Left(left) => not_saved_before(ui, left),

                    Self::NamedElsewhere { following, then } => {
                        named_elsewhere(ui, following, then.as_deref())
                    }
                }
            });

        if listened && let Self::OfTheProject(of) = self {
            of.hears(events);
        }

        let given_up = modal.should_close() && !listened && !matches!(self, Self::Left(_));

        modal.inner.or(given_up.then_some(Answer::Never))
    }
}

fn shipped(ui: &mut Ui, sizes: &Sizes, runs_on: Option<&Processors>) -> Option<Answer> {
    headed(
        ui,
        &format!("The export is {}", sized(sizes.whole())),
        "What takes the room",
    );

    if let Some(processors) = runs_on {
        let said = format!("Its program {}", processors.said());

        ui.add(egui::Label::new(RichText::new(said).color(look::QUIET)).wrap());
        ui.add_space(look::SMALL);
    }

    if let Some(since) = sizes.since() {
        ui.add(egui::Label::new(RichText::new(since.said()).color(look::QUIET)).wrap());
        ui.add_space(look::SMALL);
    }

    for (kind, bytes) in sizes.by_kind() {
        ui.label(format!("{}  {}", sized(bytes), kind.name()));
    }

    look::rule(ui);

    for file in sizes.largest(LARGEST_SHOWN) {
        let said = format!("{}  {}", sized(file.bytes), file.said());

        ui.add(egui::Label::new(RichText::new(&said).color(look::TEXT)).truncate())
            .on_hover_text(said);
    }

    answered(ui, |ui| confirm(ui, "Close", true).then_some(Answer::Never))
}

fn not_exported(ui: &mut Ui, refused: &RefusedExport) -> Option<Answer> {
    headed(ui, "Nothing was exported", &refused.why);

    let room = ui.ctx().content_rect().height() * SHARE_OF_THE_HEIGHT_FOR_FINDINGS;

    ScrollArea::vertical().max_height(room).show(ui, |ui| {
        for found in &refused.found {
            ui.add(egui::Label::new(RichText::new(found).color(look::TEXT)).wrap());
        }
    });

    answered(ui, |ui| {
        if confirm(ui, EXPORT_ANYWAY, true) {
            return Some(Answer::ExportAnyway {
                into: refused.into.clone(),
                one_file: refused.one_file,
            });
        }

        cancels(ui)
    })
}

fn headed(ui: &mut Ui, title: &str, line: &str) {
    ui.add(egui::Label::new(look::title(title).size(look::TITLE)).wrap());

    if !line.is_empty() {
        ui.add(egui::Label::new(RichText::new(line).color(look::QUIET)).wrap());
    }

    ui.add_space(look::PAD);
}

fn typed_path(ui: &mut Ui, hint: &'static str, typed: &mut String) -> bool {
    let response = ui.add(
        look::field(typed)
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
    let button = Button::new(does).min_size(BUTTON);

    look::primary(ui, enabled, button).clicked()
}

fn discards(ui: &mut Ui) -> bool {
    undoes(ui, "Discard")
}

fn undoes(ui: &mut Ui, does: &str) -> bool {
    let said = RichText::new(does).color(look::WRONG);

    ui.add(Button::new(said).min_size(BUTTON)).clicked()
}

fn cancels(ui: &mut Ui) -> Option<Answer> {
    look::flat(ui, |ui| ui.add(Button::new("Cancel").min_size(BUTTON)))
        .clicked()
        .then_some(Answer::Never)
}

fn answered(ui: &mut Ui, shows: impl FnOnce(&mut Ui) -> Option<Answer>) -> Option<Answer> {
    ui.add_space(look::SPACE);
    ui.with_layout(Layout::right_to_left(Align::Center), shows)
        .inner
}

fn named(
    ui: &mut Ui,
    (title, line): (&str, &str),
    does: &str,
    hint: &'static str,
    typed: &mut String,
    becomes: impl Fn(String) -> Answer,
) -> Option<Answer> {
    headed(ui, title, line);

    let entered = typed_path(ui, hint, typed);
    let is_said = !typed.trim().is_empty();
    let given = || becomes(typed.trim().to_owned());

    let answer = answered(ui, |ui| {
        if confirm(ui, does, is_said) {
            return Some(given());
        }

        cancels(ui)
    });

    answer.or_else(|| (entered && is_said).then(given))
}

fn exports(
    ui: &mut Ui,
    typed: &mut String,
    program: Option<&str>,
    one_file: &mut bool,
) -> Option<Answer> {
    let line = match program {
        Some(program) => {
            format!("Makes a folder that runs by itself, with all the game needs. {program}.")
        }

        None => "Makes a folder that runs by itself, with all the game needs".to_owned(),
    };

    headed(ui, "Export the project", &line);

    let entered = typed_path(ui, "Folder to export into", typed);

    look::checkbox(ui, one_file, AS_ONE_FILE_TOO)
        .on_hover_text("A .tar.gz beside the folder, with its sum, to hand on");

    let is_said = !typed.trim().is_empty();
    let given = || Answer::Export {
        folder: typed.trim().to_owned(),
        one_file: *one_file,
    };

    let answer = answered(ui, |ui| {
        if confirm(ui, "Export", is_said) {
            return Some(given());
        }

        cancels(ui)
    });

    answer.or_else(|| (entered && is_said).then(given))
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
        ui.label(look::eyebrow(heading));
    }

    for (path, shown) in shown {
        let icon = if path.is_dir() {
            Icon::Folder
        } else {
            Icon::Scene
        };
        let name = path
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_else(|| shown.clone());
        let folder = path.parent().map(from_home).unwrap_or_default();

        let offered = look::Offered {
            icon,
            title: &name,
            line: &by_its_end(ui, &folder, ui.available_width() - look::BAR),
            is_first: false,
        };

        if look::offer(ui, &offered).on_hover_text(&shown).clicked() {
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
    headed(ui, "Open scene or project", "");

    let entered = typed_path(ui, "Search scenes or enter a path", typed);

    ui.add_space(look::SMALL);

    let chosen = ScrollArea::vertical()
        .max_height(look::MENU.min(ui.ctx().content_rect().height() * 0.55))
        .show(ui, |ui| {
            let sought = typed.to_lowercase();

            ui.spacing_mut().item_spacing.y = look::TIGHT;

            let before = choices(ui, "Recent", &sought, before);
            let here = choices(ui, "Scenes", &sought, scenes);

            if ui.min_size().y == 0.0 {
                look::quiet(ui, "No matches. Enter opens what is typed as a path.");
            }

            before.or(here)
        })
        .inner
        .map(Answer::OpenThis);

    let is_said = !typed.trim().is_empty();
    let given = || Answer::Open(typed.trim().to_owned());

    let answer = answered(ui, |ui| {
        if confirm(ui, "Open", is_said) {
            return Some(given());
        }

        cancels(ui)
    });

    chosen
        .or(answer)
        .or_else(|| (entered && is_said).then(given))
}

fn metres(ui: &mut Ui, label: &str, hint: &str, held: &mut f64) {
    labelled(ui, label, |ui| {
        let unit = RichText::new(" m").color(look::DIM);
        let field = DragValue::new(held)
            .range(1.0..=100_000.0)
            .speed(1.0)
            .max_decimals(0)
            .suffix(unit);

        look::number(ui, NUMBER, field).on_hover_text(hint);
    });
}

fn cuts(
    ui: &mut Ui,
    [across, seen_from]: [&mut f64; 2],
    of: &BTreeSet<EntityId>,
    only_these: &mut bool,
) -> Option<Answer> {
    headed(
        ui,
        "Cut into regions",
        "Each region is kept in a file of its own and loaded only while one is near it",
    );

    if !of.is_empty() {
        look::checkbox(ui, only_these, "One region of what is selected")
            .on_hover_text("Unticked, the whole scene is cut by a grid");
    }

    if !*only_these {
        metres(
            ui,
            "Grid cell",
            "How wide a cell is. What is wider stays in the scene, as people, views and panels do",
            across,
        );
    }

    metres(
        ui,
        "Seen from",
        "How far from the nearest thing in it one stands when a region is loaded",
        seen_from,
    );

    answered(ui, |ui| {
        if confirm(ui, "Cut", true) {
            return Some(Answer::Cut {
                of: only_these.then(|| of.clone()),
                grid: Grid {
                    across: *across,
                    seen_from: *seen_from,
                },
            });
        }

        cancels(ui)
    })
}

fn folder_named(name: &str) -> Option<&str> {
    let name = name.trim();
    let is_one_folder = Path::new(name)
        .components()
        .eq([Component::Normal(OsStr::new(name))]);

    (is_one_folder && !name.is_empty()).then_some(name)
}

fn begins_from(ui: &mut Ui, template: &mut Template) {
    let across = ((ui.available_width() + look::PAD) / (CARD + look::PAD))
        .floor()
        .max(1.0);
    let card = ((ui.available_width() + look::PAD) / across - look::PAD).floor();
    let room = ui.ctx().content_rect().height() * SHARE_FOR_THE_BEGINNINGS;

    ScrollArea::vertical().max_height(room).show(ui, |ui| {
        ui.spacing_mut().item_spacing = vec2(look::PAD, look::PAD);

        for row in TEMPLATES.chunks(across as usize) {
            ui.horizontal_top(|ui| {
                for (this, name, said, icon) in row {
                    let chosen = template == this;
                    let shown = crate::hub::template(ui, (card, chosen), *icon, name, said);

                    if shown.clicked() {
                        *template = *this;
                    }
                }
            });
        }
    });
}

fn begins(
    ui: &mut Ui,
    template: &mut Template,
    name: &mut String,
    within: &mut String,
) -> Option<Answer> {
    headed(ui, "New project", "");

    let mut entered = false;

    begins_from(ui, template);
    ui.add_space(look::PAD);
    ui.spacing_mut().item_spacing.y = look::SMALL;

    labelled(ui, "Name", |ui| {
        entered |= typed_path(ui, "What the project is called", name);
    });
    labelled(ui, "Location", |ui| {
        let response = ui.add(
            look::field(within)
                .hint_text("Folder to make it in")
                .desired_width(f32::INFINITY),
        );

        entered |= response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    });

    let folder = folder_named(name)
        .zip(Some(within.trim()).filter(|within| !within.is_empty()))
        .map(|(name, within)| Path::new(within).join(name));

    labelled(ui, "", |ui| {
        let said = folder.as_ref().map_or_else(
            || "Name it and say where it goes".to_owned(),
            |folder| format!("Made in {}", folder.display()),
        );

        ui.add(egui::Label::new(RichText::new(said).small().color(look::DIM)).truncate());
    });

    let is_said = folder.is_some();
    let given = |folder| {
        Answer::NewProject(Beginning {
            template: *template,
            name: name.trim().to_owned(),
            folder,
        })
    };

    let answer = answered(ui, |ui| {
        if confirm(ui, "Create", is_said) {
            return folder.clone().map(given);
        }

        cancels(ui)
    });

    answer.or_else(|| folder.filter(|_| entered).map(given))
}

fn labelled_path(ui: &mut Ui, label: &str, hint: &str, typed: &mut String) -> bool {
    let mut entered = false;

    labelled(ui, label, |ui| {
        let response = ui.add(
            look::field(typed)
                .hint_text(hint)
                .desired_width(f32::INFINITY),
        );

        entered = response.lost_focus() && ui.input(|input| input.key_pressed(Key::Enter));
    });

    entered
}

fn says_why_not(ui: &mut Ui, why: Option<&str>) {
    if let Some(why) = why {
        ui.add(egui::Label::new(RichText::new(why).color(look::WARNING)).wrap());
        ui.add_space(look::PAD);
    }
}

fn begins_a_mod(ui: &mut Ui, asked: &mut ToMod) -> Option<Answer> {
    headed(
        ui,
        "Make a mod of a game",
        "The game has to be exported and take mods. Nothing is written into its folder",
    );
    says_why_not(ui, asked.why_not.as_deref());
    ui.spacing_mut().item_spacing.y = look::SMALL;

    let mut entered = false;

    labelled(ui, "Game", |ui| {
        entered |= typed_path(ui, "Folder the game is in", &mut asked.game);
    });
    entered |= labelled_path(ui, "Name", "What the mod is called", &mut asked.name);
    entered |= labelled_path(ui, "Location", "Folder to make it in", &mut asked.within);

    let within = asked.within.trim();
    let folder = folder_named(&asked.name)
        .filter(|_| !within.is_empty())
        .map(|name| Path::new(within).join(name));

    labelled(ui, "", |ui| {
        let said = folder.as_ref().map_or_else(
            || "Name it and say where it goes".to_owned(),
            |folder| format!("Made in {}", folder.display()),
        );

        ui.add(egui::Label::new(RichText::new(said).small().color(look::DIM)).truncate());
    });

    let folder = folder.filter(|_| !asked.game.trim().is_empty());
    let given = |folder| Answer::NewMod {
        asked: ToMod {
            why_not: None,
            ..asked.clone()
        },
        folder,
    };

    let answer = answered(ui, |ui| {
        if confirm(ui, "Create", folder.is_some()) {
            return folder.clone().map(given);
        }

        cancels(ui)
    });

    answer.or_else(|| folder.filter(|_| entered).map(given))
}

fn asks_where_the_game_is(ui: &mut Ui, sought: &mut Sought) -> Option<Answer> {
    headed(
        ui,
        &format!("Where is {}?", sought.of),
        "This is a mod of it, and is opened over the game",
    );
    says_why_not(ui, sought.why.as_deref());

    let entered = typed_path(ui, "Folder the game is in", &mut sought.game);
    let is_said = !sought.game.trim().is_empty();

    let answer = answered(ui, |ui| {
        if confirm(ui, "Open", is_said) {
            return Some(Answer::TheGameIs(sought.clone()));
        }

        cancels(ui)
    });

    answer.or_else(|| (entered && is_said).then(|| Answer::TheGameIs(sought.clone())))
}

fn films(ui: &mut Ui, asked: &mut ToFilm) -> Option<Answer> {
    headed(
        ui,
        "Film the cutscene",
        "Drawn picture by picture, each as clean as a still, with its sound",
    );
    ui.spacing_mut().item_spacing.y = look::SMALL;

    let mut entered = false;

    labelled(ui, FILMS_INTO, |ui| {
        entered = typed_path(
            ui,
            "A .webm, or a folder for pictures and sound",
            &mut asked.into,
        );
    });
    labelled(ui, "Size", |ui| {
        look::segments(ui, |ui| {
            for size in SIZES {
                let said = format!("{}p", size.height);

                look::choice(ui, &mut asked.size, size, said.as_str());
            }
        });
    });
    labelled(ui, "Pictures a second", |ui| {
        look::segments(ui, |ui| {
            for rate in Rate::ALL {
                look::choice(
                    ui,
                    &mut asked.rate,
                    rate,
                    rate.a_second().to_string().as_str(),
                );
            }
        });
    });
    labelled(ui, "HDR", |ui| {
        look::switch(ui, &mut asked.hdr, "HDR");
    });

    if Path::new(asked.into.trim()).is_file() {
        labelled(ui, "", |ui| {
            let said = RichText::new("Replaces the file that is there").small();

            ui.label(said.color(look::WARNING));
        });
    }

    let is_said = asked.is_said();

    let answer = answered(ui, |ui| {
        if confirm(ui, FILMS, is_said) {
            return Some(Answer::Film(asked.clone()));
        }

        cancels(ui)
    });

    answer.or_else(|| (entered && is_said).then(|| Answer::Film(asked.clone())))
}

pub fn labelled(ui: &mut Ui, label: &str, shows: impl FnOnce(&mut Ui)) -> Response {
    ui.horizontal(|ui| {
        let room = vec2(room_of_a_label(ui), look::CONTROL);
        let (within, labelled) = ui.allocate_exact_size(room, Sense::hover());

        look::name(ui, within, label, look::QUIET);
        ui.name_inputs(label, shows);

        labelled
    })
    .inner
}

fn of_the_project(ui: &mut Ui, of: &mut OfTheProject) -> Option<Answer> {
    headed(
        ui,
        "Project settings",
        "What every player of the game begins with",
    );

    let footer = Id::unique("foot of the project settings");
    let outside: [Id; 2] = ui.data(|data| data.get_temp(footer)).unwrap_or([footer; 2]);
    let room =
        (ui.ctx().content_rect().height() - ui.min_rect().height() - ROOM_BESIDE_THE_SETTINGS)
            .max(LEAST_ROOM_FOR_THE_SETTINGS);

    ScrollArea::vertical()
        .id_salt("settings of the project")
        .max_height(room)
        .auto_shrink([false, true])
        .show(ui, |ui| {
            ui.add_enabled_ui(of.listening().is_none(), |ui| {
                of.drafted.rows(ui, &mut of.project);
                ui.add_space(look::SPACE);
                group(ui, "Words and voices");
                of.lettering.rows(ui, &mut of.project);
                listed_voices(ui, &mut of.project.voices);
                ui.add_space(look::PAD);
                look::rule(ui);
                ui.add_space(look::SMALL);
                of.keys(ui);
            });
            follows_the_focus(ui, &outside);
        });

    if let Some(listening) = of.listening() {
        ui.add_space(look::SPACE);
        asks_for_a_key(ui, listening);

        return None;
    }

    look::rule(ui);

    let is_whole = !of.drafted.is_held();

    answered(ui, |ui| {
        let save = look::primary(ui, is_whole, Button::new("Save").min_size(BUTTON));
        let cancel = look::flat(ui, |ui| ui.add(Button::new("Cancel").min_size(BUTTON)));

        ui.data_mut(|data| data.insert_temp(footer, [save.id, cancel.id]));

        if save.clicked() {
            return Some(Answer::TheProjectIs {
                before: Box::new(of.before.clone()),
                said: Box::new(of.project.clone()),
            });
        }

        cancel.clicked().then_some(Answer::Never)
    })
}

fn heavy(ui: &mut Ui, files: &[Heavy], mends: Option<&str>) -> Option<Answer> {
    let tracks = track_of(files);
    let patterns: Vec<String> = tracks.iter().map(pattern_said).collect();

    let title = match files {
        [one] => format!("Commit {} of {}?", sized(one.bytes), name_of(&one.file)),
        _ => format!("Commit {} heavy files?", files.len()),
    };

    headed(
        ui,
        &title,
        "Git keeps every version of a file whole, for good, and most hosts refuse one over \
         100 MB. Git LFS keeps them beside the history.",
    );

    if files.len() > 1 {
        for file in files.iter().take(HEAVY_FILES_NAMED) {
            ui.add(
                egui::Label::new(
                    RichText::new(format!("{}  {}", name_of(&file.file), sized(file.bytes)))
                        .color(look::TEXT),
                )
                .truncate(),
            )
            .on_hover_text(&file.file);
        }
    }

    let commits = |tracks: Vec<Tracks>| match mends {
        Some(message) => Answer::MendsTracking {
            message: message.to_owned(),
            tracks,
        },
        None => Answer::CommitsTracking(tracks),
    };

    answered(ui, |ui| {
        let keeps =
            look::primary(ui, true, Button::new(COMMITS_WITH_LFS).min_size(BUTTON)).on_hover_text(
                format!("Track {} with Git LFS and commit", patterns.join(", ")),
            );

        if keeps.clicked() {
            return Some(commits(tracks));
        }

        if ui
            .add(Button::new(COMMITS_WHOLE).min_size(BUTTON))
            .on_hover_text("Commit it into git itself")
            .clicked()
        {
            return Some(commits(Vec::new()));
        }

        cancels(ui)
    })
}

fn counted(count: usize, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

fn mends(ui: &mut Ui, typed: &mut String, files: usize) -> Option<Answer> {
    let takes = match files {
        0 => "nothing more".to_owned(),
        files => counted(files, "ticked file", "ticked files"),
    };

    headed(
        ui,
        "Mend the last commit",
        &format!("It takes {takes} and the message below, and keeps its author and time"),
    );

    let response = ui.add(
        TextEdit::multiline(typed)
            .hint_text(MESSAGE_OF_THE_COMMIT)
            .return_key(KeyboardShortcut::new(Modifiers::SHIFT, Key::Enter))
            .desired_rows(ROWS_OF_A_MENDED_MESSAGE)
            .desired_width(f32::INFINITY),
    );

    look::named_as(
        ui,
        &response,
        egui::Role::MultilineTextInput,
        MESSAGE_OF_THE_COMMIT,
    );

    if ui.memory(|memory| memory.focused().is_none()) {
        response.request_focus();
    }

    let entered = response.has_focus()
        && ui.input(|input| input.key_pressed(Key::Enter) && !input.modifiers.shift);
    let given = || Answer::Mends(typed.trim().to_owned());

    let answer = answered(ui, |ui| {
        if confirm(ui, MENDS, true) {
            return Some(given());
        }

        cancels(ui)
    });

    answer.or_else(|| entered.then(given))
}

fn throws_away(ui: &mut Ui, files: &[String], unsaved: &[String]) -> Option<Answer> {
    let title = match files {
        [one] => format!("Throw away the changes of {}?", name_of(one)),
        _ => format!("Throw away the changes of {} files?", files.len()),
    };

    headed(
        ui,
        &title,
        "Each goes back to how the last commit has it, and what is not in git yet is deleted. \
         This cannot be undone.",
    );

    let room = ui.ctx().content_rect().height() * SHARE_OF_THE_HEIGHT_FOR_FINDINGS;

    ScrollArea::vertical().max_height(room).show(ui, |ui| {
        for file in files {
            ui.add(egui::Label::new(RichText::new(file).color(look::TEXT)).truncate())
                .on_hover_text(file);
        }
    });

    if !unsaved.is_empty() {
        ui.add_space(look::SMALL);

        let line = format!(
            "What is not saved of {} stays in the editor, and saving writes it again.",
            unsaved.join(", ")
        );

        ui.add(egui::Label::new(RichText::new(line).color(look::WARNING)).wrap());
    }

    answered(ui, |ui| {
        if undoes(ui, THROWS_AWAY) {
            return Some(Answer::ThrowsAway(files.to_vec()));
        }

        cancels(ui)
    })
}

fn forgets_aside(ui: &mut Ui, id: CommitId, message: &str) -> Option<Answer> {
    headed(
        ui,
        "Throw away what was put aside?",
        &format!("“{message}” is lost for good. This cannot be undone."),
    );

    answered(ui, |ui| {
        if undoes(ui, THROWS_AWAY) {
            return Some(Answer::ForgetsAside(id));
        }

        cancels(ui)
    })
}

fn of_the_branches(ui: &mut Ui, branches: &[String], current: Option<&str>) -> Option<Answer> {
    headed(ui, "Rename or remove a branch", "");

    let mut asked = None;
    let room = ui.ctx().content_rect().height() * SHARE_OF_THE_HEIGHT_FOR_FINDINGS;

    ScrollArea::vertical().max_height(room).show(ui, |ui| {
        for branch in branches {
            let is_on = current == Some(branch.as_str());

            ui.horizontal(|ui| {
                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    let removes = ui
                        .add_enabled(!is_on, Button::new("Remove").small())
                        .on_disabled_hover_text("The branch the project is on stays");

                    look::named(ui, &removes, &format!("Remove {branch}"));

                    let renames = ui.add(Button::new("Rename…").small());

                    look::named(ui, &renames, &format!("Rename {branch}"));

                    if removes.clicked() {
                        asked = Some(Answer::RemovesABranch {
                            name: branch.clone(),
                            may_lose: 0,
                        });
                    }

                    if renames.clicked() {
                        asked = Some(Answer::AsksToRename(branch.clone()));
                    }

                    let said = if is_on {
                        format!("{branch}, the one the project is on")
                    } else {
                        branch.clone()
                    };

                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(said).color(look::TEXT)).truncate());
                    });
                });
            });
        }
    });

    let cancelled = answered(ui, cancels);

    asked.or(cancelled)
}

fn removes_a_branch(ui: &mut Ui, name: &str, commits: usize) -> Option<Answer> {
    headed(
        ui,
        &format!("Remove the branch {name}?"),
        &format!(
            "{} on no other branch would be lost. This cannot be undone.",
            counted(commits, "commit that is", "commits that are")
        ),
    );

    answered(ui, |ui| {
        if undoes(ui, REMOVES_THE_BRANCH) {
            return Some(Answer::RemovesABranch {
                name: name.to_owned(),
                may_lose: commits,
            });
        }

        cancels(ui)
    })
}

fn an_effect_of(ui: &mut Ui, of: &EntityId, forgone: &[Forgone]) -> Option<Answer> {
    headed(
        ui,
        &format!("Make an effect of the particles of {of}?"),
        "It lets go, flies and looks as they do, but for this:",
    );

    ScrollArea::vertical()
        .max_height(look::MENU.min(ui.ctx().content_rect().height() * SHARE_FOR_WHAT_IS_FORGONE))
        .show(ui, |ui| {
            for one in forgone {
                ui.add(egui::Label::new(RichText::new(one.to_string()).color(look::TEXT)).wrap());
            }
        });

    answered(ui, |ui| {
        if confirm(ui, MAKES_THE_EFFECT, true) {
            return Some(Answer::PlaysAnEffectInstead(of.clone()));
        }

        cancels(ui)
    })
}

fn frees(ui: &mut Ui, spare: Spare) -> Option<Answer> {
    let title = match spare.files {
        1 => format!("Free 1 large file, {}?", sized(spare.bytes)),
        files => format!("Free {files} large files, {}?", sized(spare.bytes)),
    };

    headed(
        ui,
        &title,
        "No branch, stash or recent commit here needs them. Those that older commits need are \
         fetched again when one goes back to them; those that were never committed are gone for \
         good.",
    );

    let stays = match spare.kept_for_the_remote {
        0 => None,
        1 => Some("1 more stays, since the remote does not have it.".to_owned()),
        count => Some(format!(
            "{count} more stay, since the remote does not have them."
        )),
    };

    if let Some(stays) = stays {
        look::quiet(ui, &stays);
    }

    answered(ui, |ui| {
        if confirm(ui, FREES, true) {
            return Some(Answer::FreesLargeFiles);
        }

        cancels(ui)
    })
}

fn takes_a_lock(ui: &mut Ui, lock: &Lock) -> Option<Answer> {
    headed(
        ui,
        &format!("Take the lock from {}?", lock.owner),
        &format!(
            "{} is working on {}{}. If both of you change it, only one of the two can be kept: \
             ask first.",
            lock.owner,
            lock.file,
            since(lock)
        ),
    );

    answered(ui, |ui| {
        if undoes(ui, TAKES_THE_LOCK) {
            return Some(Answer::TakesTheLock(Box::new(lock.clone())));
        }

        cancels(ui)
    })
}

fn unsaved(ui: &mut Ui, then: &Ask) -> Option<Answer> {
    headed(ui, "Save changes to this scene?", CANNOT_BE_UNDONE);

    answered(ui, |ui| {
        if confirm(ui, "Save", true) {
            return Some(Answer::SaveThen(then.clone()));
        }

        if discards(ui) {
            return Some(Answer::LoseThen(then.clone()));
        }

        cancels(ui)
    })
}

fn scripts_unsaved(ui: &mut Ui, files: &[PathBuf], then: &Ask) -> Option<Answer> {
    let name = |path: &PathBuf| {
        path.file_name().map_or_else(
            || path.display().to_string(),
            |name| name.to_string_lossy().into_owned(),
        )
    };

    let title = match files {
        [one] => format!("Save changes to {}?", name(one)),
        _ => format!("Save changes to {} scripts?", files.len()),
    };

    headed(ui, &title, CANNOT_BE_UNDONE);

    if files.len() > 1 {
        for file in files {
            ui.add(egui::Label::new(RichText::new(name(file)).color(look::TEXT)).truncate())
                .on_hover_text(file.display().to_string());
        }
    }

    answered(ui, |ui| {
        if confirm(ui, "Save", true) {
            return Some(Answer::SaveScriptsThen {
                files: files.to_vec(),
                then: then.clone(),
            });
        }

        if discards(ui) {
            return Some(Answer::LoseScriptsThen {
                files: files.to_vec(),
                then: then.clone(),
            });
        }

        cancels(ui)
    })
}

fn holds_whole_to_shape(ui: &mut Ui, file: &str) -> Option<Answer> {
    headed(
        ui,
        &format!("Change {file} whole?"),
        "It is the game's. The mod holds a whole copy of it, and what you shape or paint from \
         then on is written there.",
    );

    answered(ui, |ui| {
        if confirm(ui, HOLDS_IT_WHOLE, true) {
            return Some(Answer::HoldsWhole(file.to_owned()));
        }

        cancels(ui)
    })
}

fn replaces_in_all(ui: &mut Ui, replacing: &Replacing) -> Option<Answer> {
    let counted = |many: usize, one: &str, more: &str| {
        if many == 1 {
            format!("1 {one}")
        } else {
            format!("{many} {more}")
        }
    };
    let matches = counted(replacing.matches, "match", "matches");
    let files = counted(replacing.files.len(), "file", "files");

    let mut line = format!(
        "{matches} of “{}” become “{}”. Files open here are changed in their tabs and left \
         unsaved, each one step of undo. The others are written now and cannot be undone.",
        replacing.words.sought, replacing.with
    );

    if replacing.stopped.is_some() {
        line.push_str(" The search stopped early, so only the files it listed are changed.");
    }

    headed(ui, &format!("Replace in {files}?"), &line);

    answered(ui, |ui| {
        if confirm(ui, REPLACES_EVERYWHERE, true) {
            return Some(Answer::ReplacesInAll(Box::new(replacing.clone())));
        }

        cancels(ui)
    })
}

fn one_for_another(ui: &mut Ui, asked: &mut ToReplace) -> Option<Answer> {
    headed(
        ui,
        "Replace a file in the scene",
        "What names the one in the open scene names the other after, as one deed. No other file is written",
    );

    let of = asked.of.as_ref().map(|(file, _)| file.as_str());
    let named = asked.named.iter().map(|(file, _)| file.as_str());

    if let Some(picked) = picks(ui, THE_FILE, of, named)
        && let Some((file, kind)) = asked.named.iter().find(|(file, _)| *file == picked)
    {
        let (file, kind) = (file.clone(), *kind);

        asked.chooses(&file, kind);
    }

    let others = asked.found.as_ref().map_or(&[][..], |found| &found.others);

    if let Some(by) = picks(
        ui,
        TAKES_ITS_PLACE,
        asked.by.as_deref(),
        others.iter().map(String::as_str),
    ) {
        asked.by = Some(by);
    }

    says_what_would_change(ui, asked);

    let chosen = asked.of.as_ref().zip(asked.by.as_ref());
    let is_named = asked
        .found
        .as_ref()
        .is_some_and(|found| found.would.fields > 0);

    answered(ui, |ui| {
        if confirm(ui, REPLACES, chosen.is_some() && is_named)
            && let Some(((of, _), by)) = chosen
        {
            return Some(Answer::ReplacesAFile {
                of: of.clone(),
                by: by.clone(),
            });
        }

        cancels(ui)
    })
}

fn picks<'a>(
    ui: &mut Ui,
    label: &str,
    chosen: Option<&str>,
    among: impl Iterator<Item = &'a str>,
) -> Option<String> {
    let mut picked = None;
    let named = ui.label(label);

    ComboBox::from_id_salt(label)
        .selected_text(chosen.unwrap_or(NONE_CHOSEN))
        .width(ui.available_width())
        .show_ui(ui, |ui| {
            for file in among {
                if ui.selectable_label(chosen == Some(file), file).clicked() {
                    picked = Some(file.to_owned());
                }
            }
        })
        .response
        .labelled_by(named.id);

    picked
}

fn says_what_would_change(ui: &mut Ui, asked: &ToReplace) {
    let Some(((of, _), found)) = asked.of.as_ref().zip(asked.found.as_ref()) else {
        return;
    };
    let would = &found.would;

    let (said, tone) = match would.fields {
        0 => (NOTHING_IN_THE_SCENE_NAMES_IT.to_owned(), look::QUIET),
        _ => (
            format!("It would change {}", said_of_what_changes(would)),
            look::TEXT,
        ),
    };

    ui.add(egui::Label::new(RichText::new(said).color(tone)).wrap());

    if would.prefabs > 0 {
        let said = names_it_too(would.prefabs, of);

        ui.add(egui::Label::new(RichText::new(said).color(look::WARNING)).wrap());
    }
}

fn deletes(ui: &mut Ui, deleting: &Deleting) -> Option<Answer> {
    let along = match deleting.along.len() {
        0 => "",
        1 => " The clips made of it go along.",
        _ => " The clips made of them go along.",
    };

    headed(
        ui,
        &format!("Delete {}?", deleting.called()),
        &format!("It goes into the trash, and undo puts it back.{along}"),
    );

    let namers = match &deleting.named_by {
        NamedBy::These(namers) => namers.as_slice(),
        NamedBy::Awaited | NamedBy::NobodyKnows => &[],
    };
    let (said, tone) = match &deleting.named_by {
        NamedBy::Awaited => ("Looking for what names it…".to_owned(), look::QUIET),

        NamedBy::NobodyKnows => (
            "What names it could not be worked out; the Findings pane says why".to_owned(),
            look::WARNING,
        ),

        NamedBy::These(namers) => match namers.len() {
            0 => (NOTHING_NAMES_IT.to_owned(), look::QUIET),
            1 => (
                "Named in 1 place, which would miss it:".to_owned(),
                look::WARNING,
            ),
            places => (
                format!("Named in {places} places, which would miss it:"),
                look::WARNING,
            ),
        },
    };

    ui.add(egui::Label::new(RichText::new(said).color(tone)).wrap());

    if !namers.is_empty() {
        let room = ui.ctx().content_rect().height() * SHARE_OF_WHAT_NAMES_IT;

        ui.scope(|ui| {
            ui.spacing_mut().item_spacing.y = 0.0;

            ScrollArea::vertical().max_height(room).show_rows(
                ui,
                look::ROW,
                namers.len(),
                |ui, seen| {
                    for namer in &namers[seen] {
                        names_it(ui, namer);
                    }
                },
            );
        });
    }

    let is_known = deleting.named_by != NamedBy::Awaited;

    answered(ui, |ui| {
        let deletes = ui.add_enabled_ui(is_known, |ui| undoes(ui, DELETES)).inner;

        if deletes {
            return Some(Answer::Deletes(deleting.all().cloned().collect()));
        }

        let shows = !namers.is_empty()
            && ui
                .add(Button::new(SHOWS_WHO_NAMES).min_size(BUTTON))
                .on_hover_text("Lists them in the Findings pane, and deletes nothing yet")
                .clicked();

        if shows {
            return Some(Answer::ShowsWhoNames(deleting.clone()));
        }

        cancels(ui)
    })
}

fn names_it(ui: &mut Ui, namer: &Namer) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::hover());
    let said = namer.to_string();

    Row::of_who_names(namer).paints(ui, rect);
    aloud::line(ui, &response, &said);
    response.on_hover_text(said);
}

fn named_elsewhere(ui: &mut Ui, following: &Following, then: Option<&Ask>) -> Option<Answer> {
    let title = match following.called.as_slice() {
        [[from, to]] => format!("Rename {from} to {to} elsewhere too?"),
        called => format!("Change {} IDs elsewhere too?", called.len()),
    };

    headed(
        ui,
        &title,
        "The scene is saved. These place it, and still use the old ID.",
    );

    let room = ui.ctx().content_rect().height() * SHARE_OF_WHAT_NAMES_IT;

    ScrollArea::vertical().max_height(room).show(ui, |ui| {
        ui.spacing_mut().item_spacing.y = 0.0;

        for follows in &following.follows {
            follows_row(ui, follows);
        }

        for left in &following.left {
            let said = format!("{} stays as it is: {}", left.named, left.why);

            ui.add(egui::Label::new(RichText::new(&said).color(look::WARNING)).truncate())
                .on_hover_text(said);
        }
    });

    answered(ui, |ui| {
        if confirm(ui, RENAMES_ELSEWHERE, true) {
            return Some(Answer::FollowsElsewhere {
                follows: following.follows.clone(),
                then: then.cloned().map(Box::new),
            });
        }

        ui.add(Button::new(LEAVES_ELSEWHERE).min_size(BUTTON))
            .on_hover_text(
                "What they say of it is kept, and does nothing until something is called so again",
            )
            .clicked()
            .then(|| Answer::StaysElsewhere {
                then: then.cloned().map(Box::new),
            })
    })
}

fn follows_row(ui: &mut Ui, follows: &Follows) {
    let (rect, response) =
        ui.allocate_exact_size(vec2(ui.available_width(), look::ROW), Sense::hover());
    let lines = match follows.lines {
        1 => "1 line".to_owned(),
        lines => format!("{lines} lines"),
    };
    let detail = if follows.is_laid_out_anew {
        format!("{lines}, laid out anew")
    } else {
        lines
    };

    let details_from = rect.right() - rect.width() * SHARE_OF_THE_LINES;

    look::name(
        ui,
        rect.with_max_x(details_from - look::GAP),
        &follows.named,
        look::TEXT,
    );
    look::name(ui, rect.with_min_x(details_from), &detail, look::DIM);

    let is_laid_out_anew = if follows.is_laid_out_anew {
        "\nWritten as the editor writes a scene: a comment or a layout of its own goes"
    } else {
        ""
    };

    response.on_hover_text(format!("{}{is_laid_out_anew}", follows.path.display()));
}

pub fn ago(ago: Duration) -> String {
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
    let line = format!(
        "The editor stopped {} ago with changes that are not in the file.",
        ago(left.ago)
    );

    headed(ui, "Recover unsaved changes?", &line);

    answered(ui, |ui| {
        if confirm(ui, "Recover", true) {
            return Some(Answer::TakesUp(left.kept.clone()));
        }

        discards(ui).then_some(Answer::LeavesIt)
    })
}
