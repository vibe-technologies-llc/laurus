use std::{
    collections::BTreeSet,
    iter, mem,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant, SystemTime},
};

use egui::{Key as Pressed, Pos2, Shape, Ui, UiBuilder, vec2};
use laurus_core::span;
use laurus_git::{TakenBack, Tracks};
use laurus_platform::{Cursor, Event, Key, Placed, Position, Press, Size, Steer, Trees};
use laurus_render::{Account, Area, Effort, Glance, Gpu, Lit, Overlay, View};
use laurus_runtime::{
    Around, Beside, Crashes, Desk, During, Exported, Folders, Game, Language, Layout, Lookout,
    Makes, OnShow, Opened, Overheard, Overseer, Oversight, Sample, Samples, Shipping, Snapshot,
    Stage, TestsChosen, Watched, Where, Wish, Wrapped, begin_a_scene, grading_of,
    is_asked_of_what_is_played, is_made_over_a_game, scene_asked_for,
    settings::{Change as Adjust, NetworkChosen},
};
use laurus_scene::{Id, Kind, Place, Project, Standing, Written, name_of_a_made_clip};
use laurus_script::Onward;
use tracing::Level;

use crate::{
    aloud,
    asked::Stands,
    bar::bar,
    bench::{Ask, Bench, Offered},
    bringing::{Dropped, NotTaken, refused},
    camera::{as_a_view_of, rounded, stood_and_seen},
    deeds::Deeds,
    deleting::NamedBy,
    dialog::{Answer, Beginning, Dialog, RefusedExport},
    dock::{
        Pane, Panels, Room, Shown, Wanted, absent, places, sheets, views_alone,
        workspaces::{Docks, Workspace, simplified},
    },
    document::{Document, Kept},
    dragging::Refused,
    error::{Error, Result},
    exporting::Made,
    face::{Face, pixels_of},
    figuring::is_a_figure,
    files::Kind as FileKind,
    filing::PROJECT,
    filming::ToFilm,
    following::{Following, Follows},
    handles::Tool,
    hub::{Album, Hub, Portrayed},
    keys::OfTheProject,
    lettering::Lettering,
    log::Messages,
    look,
    looking_back::{Whither, frame_for},
    memory::{Memory, Standpoint, Vantage},
    palette::Palette,
    panels::{
        graph::shown_as,
        guided::begins_a_stroke,
        seats,
        spoken::said_of_the_voices_lacking,
        viewport::{Sight, pointed_out},
    },
    passed::Passed,
    placed::{GoesInto, Stood},
    places::Places,
    played::{Under, asked_of_it, told_under_the_view},
    portraying::Portraying,
    profiling::recording,
    project_settings::{Drafted, saved},
    samples::shipped_with_the_editor,
    scripts::{across::Replacing, tab::copied_into},
    settings::Settings,
    shaping::Wielded,
    shortcuts::shortcuts,
    status::{Told, status},
    storying::Read,
    together::{Frame, Joined, Together, says_what_was_not_led},
    unsaved::{Left, Unsaved},
    versions::{Done, refuses_what_wants_a_lock},
    views::{Facing, Split},
};

mod modding;

const RECORDING_AT_FIRST: &str = "recording.json";
const SEEN_BY_THE_GAME_NOTHING_IS_FRAMED: &str =
    "The game's own eye is looked through, so nothing is framed until the game is held";
const SEEN_BY_THE_GAME_NO_PLACE: &str =
    "The game's own eye is looked through, so no place is kept or gone to until the game is held";
const ACROSS_A_CELL_AT_FIRST: f64 = 100.0;
const SEEN_FROM_AT_FIRST: f64 = 150.0;
const SHARE_OF_THE_LAST_FRAME: f32 = 0.05;
const ONE_FRAME_IN_FOR_A_VIEW_NOT_WORKED_IN: u32 = 3;
const FRAMES_UNTIL_A_STILL_VIEW_RESTS: u32 = 32;
const GIVES_THE_KEYS_TO_THE_NEXT: Key = Key::F4;

fn refused_export(
    into: &Path,
    one_file: bool,
    error: &laurus_runtime::Error,
) -> Option<RefusedExport> {
    let (why, found) = match error {
        laurus_runtime::Error::ExportOfTheBroken { found } => (
            format!(
                "What is broken in the project is {}, as the Findings pane says it",
                found.len()
            ),
            found.iter().map(ToString::to_string).collect(),
        ),

        laurus_runtime::Error::ProgramNotReleased { path, profile } => (
            format!(
                "{} was built by the {profile} profile, without release's optimisation",
                path.display()
            ),
            Vec::new(),
        ),

        _ => return None,
    };

    Some(RefusedExport {
        into: into.to_owned(),
        why,
        found,
        one_file,
    })
}

fn said_of_what_is_handed_on(exported: &Exported) -> Vec<(Level, String)> {
    let mut said = Vec::new();

    if let Some(processors) = &exported.runs_on {
        let level = if processors.is_past_the_baseline() {
            Level::WARN
        } else {
            Level::INFO
        };

        said.push((level, format!("Its program {}", processors.said())));
    }

    if !exported.shop_lacks.is_empty() {
        let lacks: Vec<&str> = exported
            .shop_lacks
            .iter()
            .map(|wanted| wanted.said())
            .collect();

        said.push((
            Level::WARN,
            format!(
                "Nothing was written for a shop: the project says no {}",
                lacks.join(" and no ")
            ),
        ));
    }

    if let Some(one_file) = &exported.one_file {
        said.push((
            Level::INFO,
            format!(
                "One file of it, {} MB, is at {}",
                one_file.bytes >> 20,
                one_file.path.display()
            ),
        ));
    }

    if let Some(program) = &exported.puts_itself_in_the_menu {
        said.push((
            Level::INFO,
            format!(
                "Whoever has it puts it in their menu by running {} --install-entry",
                program.file_name().unwrap_or_default().display()
            ),
        ));
    }

    said
}

fn program_said(project: &Path) -> Option<String> {
    let opened = Opened::at(project).ok()?;

    match (&opened.project.program, &opened.project.program_package) {
        (Some(file), _) => Some(format!("Packs the program {file}")),
        (None, Some(package)) => Some(format!(
            "Builds the package {package} with cargo, then packs the program it makes"
        )),
        (None, None) => None,
    }
}

pub struct Editor {
    face: Face,
    pub(crate) docks: Docks,
    palette: Palette,
    deeds: Deeds,
    places: Places,
    panels: Panels,
    bench: Bench,
    memory: Memory,
    settings: Settings,
    unsaved: Unsaved,
    stands: Option<View>,
    dialog: Option<Dialog>,
    opening: Option<PathBuf>,
    to_open: Option<PathBuf>,
    leaves: bool,
    is_in_the_game: bool,
    was_in_the_game_as_it_stood: bool,
    was_in_the_game_as_it_was_held: bool,
    together: Together,
    holds_shift: bool,
    holds_control: bool,
    overheard: Overheard,
    stood_before_the_game: Option<View>,
    passed: Passed,
    seconds_a_frame: f32,
    brings_up: Option<Pane>,
    after_saving: Option<Ask>,
    following: Option<Following>,
    steers: Option<Steer>,
    hub: Option<Hub>,
    samples: Arc<Samples>,
    album: Album,
    snaps: bool,
    looks_through_the_game: bool,
    portraying: Option<Portraying<Ask>>,
    snapshot_of: Option<Portrayed>,
    closes: bool,
    looked_at_the_mod: Option<Instant>,
}

impl Editor {
    pub fn new(messages: Messages, folders: Folders) -> Self {
        Self {
            face: Face::default(),
            docks: Docks::default(),
            palette: Palette::default(),
            deeds: Deeds::default(),
            places: Places::default(),
            panels: Panels::default(),
            bench: Bench::new(messages, folders),
            memory: Memory::default(),
            settings: Settings::default(),
            unsaved: Unsaved::default(),
            stands: None,
            dialog: None,
            opening: None,
            to_open: None,
            leaves: false,
            is_in_the_game: false,
            was_in_the_game_as_it_stood: false,
            was_in_the_game_as_it_was_held: false,
            together: Together::default(),
            holds_shift: false,
            holds_control: false,
            overheard: Overheard::default(),
            stood_before_the_game: None,
            passed: Passed::default(),
            seconds_a_frame: 0.0,
            brings_up: None,
            after_saving: None,
            following: None,
            steers: None,
            hub: None,
            samples: shipped_with_the_editor(),
            album: Album::default(),
            snaps: false,
            looks_through_the_game: false,
            portraying: None,
            snapshot_of: None,
            closes: false,
            looked_at_the_mod: None,
        }
    }

    pub fn remembering(mut self) -> Self {
        self.memory = self
            .bench
            .tried(Memory::within(&self.bench.folders.settings))
            .unwrap_or_default();
        self.unsaved = Unsaved::within(&self.bench.folders.settings);
        self.album = Album::within(&self.bench.folders.settings);
        self.bench
            .scripts
            .is_marked_with(self.memory.marks().iter().cloned());

        self.panels.nodes.plays_over_the_canvas = self.memory.effects_play_over_the_canvas;
        self.bench.steps = self.memory.steps;
        self.bench.turns_to_surfaces = self.memory.turns_to_surfaces;

        if let Some(arranged) = self.memory.arranged() {
            self.docks = Docks::read(Some(&arranged.workspaces), arranged.now.as_deref())
                .with_the_views(&arranged.views)
                .with_the_narrowed(&arranged.narrowed);
        }

        self
    }

    pub fn recalling(mut self) -> Self {
        self.memory = self
            .bench
            .tried(Memory::within(&self.bench.folders.settings))
            .unwrap_or_default()
            .kept_nowhere();
        self.album = Album::within(&self.bench.folders.settings);

        self
    }

    pub fn opens(&mut self, path: &Path) {
        self.remembers();
        self.together.everyone_leaves();
        self.bench.puts_away();
        self.panels.viewport.forgets(&mut self.bench);
        self.opening = Some(path.to_owned());
        self.is_in_the_game = false;
        self.hub = None;
    }

    fn remembers(&mut self) {
        if let Some(document) = &self.bench.document
            && let Some(view) = self.stands
        {
            self.memory.stands(
                document.path(),
                (view.position, view.toward),
                self.panels.viewport.views_stood(&view, &self.bench),
            );
        }

        self.memory.effects_play_over_the_canvas = self.panels.nodes.plays_over_the_canvas;
        self.memory.steps = self.bench.steps;
        self.memory.turns_to_surfaces = self.bench.turns_to_surfaces;
        self.memory.is_arranged(&self.docks);

        self.memory.is_marked(self.bench.scripts.marks_as_saved());

        self.bench.tried(self.memory.keep());
    }

    pub fn scene_to_open(&self, asked_for: &Path) -> Result<PathBuf> {
        let last = Opened::is_at(asked_for)
            .then(|| self.memory.last_within(asked_for))
            .flatten();

        match last {
            Some(scene) => Ok(scene.to_owned()),
            None => scene_asked_for(asked_for).map_err(|source| Error::Runtime {
                source: Box::new(source),
            }),
        }
    }

    pub fn is_picturing(&self) -> bool {
        self.panels.files.is_picturing()
            || self.panels.nodes.is_picturing()
            || self.panels.nodes.is_shown && self.bench.is_looking_at_code()
            || self.panels.timeline.is_reading()
            || self.panels.story.is_shown && self.bench.storying.voice.is_awaited
            || self.is_fetching()
            || self.bench.checking.is_awaited()
            || self.bench.testing.is_awaited()
            || self.bench.tooling.is_awaited()
    }

    pub fn is_joined_by_everyone_asked(&self) -> bool {
        !self.together.is_awaited()
    }

    pub fn waits_for_all_that_whoever_joined_sees(&mut self, gpu: &Gpu) -> Result<()> {
        self.together.waits_for_all_they_see(gpu)
    }

    pub fn is_fetching(&self) -> bool {
        self.panels.free.is_waiting() || self.bench.fetching.first().is_some()
    }

    pub const fn answers_git_at_once(&mut self) {
        self.bench.answers_git_at_once = true;
    }

    pub const fn speaks(&mut self, language: Option<Language>) {
        self.bench.speaking.looked_at_in = language;
    }

    pub const fn is_voiced(&mut self, language: Option<Language>) {
        self.bench.speaking.voiced_in = language;
    }

    pub fn shows(&mut self, shown: Option<OnShow>) {
        self.bench.shows.reveals = shown.and_then(OnShow::reveal).map(|reveal| reveal.aspect);
        self.bench.shows.where_one_walks = shown == Some(OnShow::Navigation);
        self.bench.shows.what_is_felt = shown == Some(OnShow::Solids);
    }

    pub const fn brings_up(&mut self, pane: Option<Pane>) {
        self.brings_up = pane;
    }

    pub const fn turns_to(&mut self, workspace: Option<Workspace>) {
        if let Some(workspace) = workspace {
            self.docks.turns_to(workspace);
        }
    }

    pub const fn splits(&mut self, split: Option<Split>) {
        if let Some(split) = split {
            self.docks.views().split = split;
        }
    }

    pub fn looks_for(&mut self, typed: Option<&str>) {
        if let Some(typed) = typed {
            self.palette.opens(&self.bench);
            self.palette.types(typed);
        }
    }

    pub fn is_asked_first(&mut self, stands: &Stands) {
        if stands.plays {
            self.bench.asks.push(Ask::Play);
        }

        self.bench
            .asks
            .extend(iter::repeat_n(Ask::OneMoreJoins, stands.joined));

        if stands.project {
            self.bench.asks.push(Ask::OfTheProject);
        }
    }

    pub fn stopped_before(&mut self, ago: Duration) -> Result<()> {
        if let Some(document) = &self.bench.document {
            let kept = Kept {
                text: document.put_into_text()()?,
                pictures: document.changed_pictures(),
                clips: document.changed_clips(),
                materials: document.changed_materials(),
                effects: document.changed_effects(),
                shared: document.changed_shared_values(),
                stories: document.changed_stories(),
                casts: document.changed_casts(),
                rules: document.changed_rules(),
                figures: document.changed_figures(),
                prefabs: document.changed_prefabs(),
                called: document.called_since_it_was_saved().to_vec(),
            };

            self.dialog = Some(Dialog::Left(Left { kept, ago }));
        }

        Ok(())
    }

    pub const fn holds_a_brush(&mut self, wielded: Option<Wielded>) {
        match wielded {
            Some(Wielded::Ground(sculpt)) => self.bench.shaping.does = sculpt,
            Some(Wielded::Tiles(lay)) => self.bench.tiling.does = lay,
            None => return,
        }

        self.bench.tool = Tool::Shape;
    }

    pub fn take_what_to_open(&mut self) -> Option<PathBuf> {
        self.to_open.take()
    }

    pub const fn leaves(&self) -> bool {
        self.leaves
    }

    pub const fn takes_the_wish_to_close(&mut self) -> bool {
        mem::replace(&mut self.closes, false)
    }

    pub fn keeps_the_snapshot(&mut self, snapshot: Snapshot) {
        let Some(portrayed) = self.snapshot_of.take() else {
            return;
        };

        let kept = self.album.keeps(&portrayed, snapshot);

        self.bench.tried(kept);
        self.hub = None;
    }

    fn waits_to_be_pictured(&mut self, then: &Ask) -> bool {
        if let Some(portraying) = &self.portraying {
            return !portraying.is_ready();
        }

        let is_short_of_something = !self.bench.kept_back.hidden.is_empty()
            && !self.bench.plays
            && self.bench.document.is_some();

        if is_short_of_something {
            self.portraying = Some(Portraying::before(then.clone()));
        }

        is_short_of_something
    }

    fn snapshot_of_the_scene(&mut self) {
        let is_whole = self.portraying.take().is_some() || self.bench.kept_back.hidden.is_empty();
        let document = self.bench.document.as_ref();

        let Some(document) = document.filter(|_| !self.bench.plays && is_whole) else {
            return;
        };

        self.snapshot_of = Some(Portrayed {
            project: self
                .bench
                .project
                .as_ref()
                .map(|project| project.folder.clone()),
            scene: document.path().to_owned(),
        });
        self.snaps = true;
    }

    fn closes_the_project(&mut self) {
        self.snapshot_of_the_scene();
        self.remembers();
        self.together.everyone_leaves();
        self.bench.puts_away();
        self.lets_its_game_go();
        self.bench.project = None;
        self.bench.came_from.clear();
        self.panels.viewport.forgets(&mut self.bench);
        self.is_in_the_game = false;
        self.stood_before_the_game = None;
        self.closes = true;
    }

    fn takes_off(&mut self, folder: &Path) {
        self.memory.forgets(folder);

        let kept = self.memory.keep();
        let forgotten = self.album.forgets(folder);

        self.bench.tried(kept);
        self.bench.tried(forgotten);

        if let Some(hub) = &mut self.hub {
            hub.takes_off(folder);
        }
    }

    fn shows_the_hub(&mut self) {
        let is_bare = self.bench.document.is_none()
            && self.opening.is_none()
            && self.to_open.is_none()
            && !self.leaves;

        if !is_bare {
            self.hub = None;
        } else if self.hub.is_none() {
            self.hub = Some(Hub::of(
                self.memory.opened(),
                &self.album,
                (&self.samples, self.where_projects_are().as_deref()),
                &self.bench,
            ));
        }
    }

    pub fn is_asked_to_leave(&mut self) {
        self.bench.asks.push(Ask::Leave);
    }

    pub fn looks_out_for_crashes(&self) -> Option<Lookout> {
        match Crashes::of_the_editor(&self.bench.folders).watched() {
            Ok((lookout, ended)) => {
                for ended in ended {
                    self.bench.messages.say(Level::WARN, ended.to_string());
                }

                Some(lookout)
            }

            Err(source) => {
                self.bench.messages.complain(&Error::Runtime {
                    source: Box::new(source),
                });

                None
            }
        }
    }

    pub fn complain(&mut self, error: &Error) {
        self.opening = None;
        self.bench.messages.complain(error);
    }

    pub fn peeks(&mut self, word: &str, account: Option<&Account>) -> Result<()> {
        let spot = account
            .and_then(|account| shown_as(account, word))
            .ok_or_else(|| Error::NoSuchPicture {
                word: word.to_owned(),
            })?;

        self.panels.graph.peeks(spot);

        Ok(())
    }

    pub fn choose(&mut self, word: &str) -> Result<()> {
        self.chooses(word, false)
    }

    pub fn chooses_too(&mut self, word: &str) -> Result<()> {
        self.chooses(word, true)
    }

    fn chooses(&mut self, word: &str, adds: bool) -> Result<()> {
        let known = Id::new(word).filter(|id| {
            self.bench
                .document
                .as_ref()
                .is_some_and(|document| document.scene().entities.contains_key(id))
        });

        let Some(id) = known else {
            let opens = self
                .bench
                .stands_of(word)
                .and_then(|stands| FileKind::of(&stands.path))
                .and_then(|kind| match kind {
                    FileKind::Material => Some(Ask::OpenMaterial(word.to_owned())),
                    FileKind::Model if is_a_figure(word) => Some(Ask::OpenFigure(word.to_owned())),
                    FileKind::Effect => Some(Ask::OpenNodes(word.to_owned())),
                    FileKind::Story => Some(Ask::OpenStory(word.to_owned())),
                    _ => None,
                });

            if let Some(opens) = opens {
                self.bench.asks.push(opens);

                return Ok(());
            }

            let is_what_is_shared = self
                .bench
                .stands_of(word)
                .is_some_and(|stands| FileKind::of(&stands.path) == Some(FileKind::Values));

            if is_what_is_shared {
                self.bench.asks.push(Ask::OpenShared(Some(word.to_owned())));

                return Ok(());
            }

            return Err(Error::NoSuchEntity {
                word: word.to_owned(),
            });
        };

        self.bench.choose(&id, adds);
        self.bench.scrolls_to_the_foremost = true;

        Ok(())
    }

    pub fn picks(&mut self, word: &str) -> Result<()> {
        let bench = &mut self.bench;

        bench.picks = bench.document.as_ref().and_then(|document| {
            let (part, field) = word.split_once('.')?;
            let parts = match &bench.foremost {
                Some(id) => &document.scene().entities.get(id)?.parts,
                None => &document.scene().whole,
            };

            let known = document
                .registry()
                .part(part)
                .filter(|known| parts.contains_key(known.name))?;

            known
                .fields
                .iter()
                .any(|known| known.name == field && known.kind == Kind::Colour)
                .then(|| (part.to_owned(), field.to_owned()))
        });

        if bench.picks.is_none() {
            return Err(Error::NoSuchColour {
                word: word.to_owned(),
            });
        }

        Ok(())
    }

    fn unless_unsaved(&mut self, then: Ask) -> bool {
        let document = self.bench.document.as_ref();

        if document.is_some_and(Document::is_saving) {
            self.after_saving = Some(then);

            return false;
        }

        let is_unsaved = document.is_some_and(Document::is_unsaved);

        if is_unsaved {
            self.dialog = Some(Dialog::Unsaved { then });
        }

        !is_unsaved
    }

    fn unless_scripts_unsaved(&mut self, of: Option<&Path>, then: Ask) -> bool {
        let unsaved: Vec<PathBuf> = match of {
            Some(path) => self
                .bench
                .scripts
                .of(path)
                .filter(|tab| tab.is_unsaved())
                .map(|tab| tab.path.clone())
                .into_iter()
                .collect(),
            None => self.bench.scripts.unsaved(),
        };

        if unsaved.is_empty() {
            return true;
        }

        self.dialog = Some(Dialog::ScriptsUnsaved {
            files: unsaved,
            then,
        });

        false
    }

    pub fn opens_a_script(&mut self, file: &str) -> Result<()> {
        let path = self.bench.script_at(file)?;

        self.bench.scripts.opens(&path)?;

        if let Some(tab) = self.bench.scripts.front_mut() {
            tab.selects = Some(0..0);
        }

        self.brings_up = Some(Pane::Scripts);

        Ok(())
    }

    fn holds_whole(&mut self, file: &str) {
        let held = self.bench.holds_whole(file);

        let Some(path) = self.bench.tried(held).flatten() else {
            return;
        };

        if self.bench.scripts.holds(&path) {
            self.bench.scripts.closes(&path);

            let opened = self.bench.scripts.opens(&path);

            self.bench.tried(opened);
        }

        self.bench
            .messages
            .say(Level::INFO, format!("{file} is held whole by the mod"));
    }

    fn copies_a_script(&mut self, path: &Path) -> Result<()> {
        if is_made_over_a_game(path)
            && let Some(file) = self
                .bench
                .shelves()
                .ok()
                .map(|shelves| shelves.name_in_the_project(path))
        {
            self.holds_whole(&file);

            return Ok(());
        }

        let project = self
            .bench
            .project
            .as_ref()
            .ok_or_else(|| Error::NoProjectForTheScript {
                path: path.to_owned(),
            })?;

        let copy = copied_into(&project.folder, path)?;

        self.bench.scripts.opens(&copy)?;
        self.bench.versions.looks_again();

        Ok(())
    }

    fn replaces_in_all(&mut self, replacing: &Replacing) {
        let now = self.face.context.input(|input| input.time);
        let done = replacing.does(&mut self.bench.scripts, now);

        for error in &done.failed {
            self.bench.messages.complain(error);
        }

        if !done.changed_meanwhile.is_empty() {
            self.bench.messages.say(
                Level::WARN,
                format!(
                    "Changed on disk since it was searched, and left alone: {}",
                    done.changed_meanwhile.join(", ")
                ),
            );
        }

        let mut said = if done.matches == 1 {
            "Replaced 1 match".to_owned()
        } else {
            format!("Replaced {} matches", done.matches)
        };

        if !done.written.is_empty() {
            said.push_str(&format!("; written: {}", done.written.join(", ")));
        }

        if !done.in_tabs.is_empty() {
            said.push_str(&format!("; unsaved in tabs: {}", done.in_tabs.join(", ")));
        }

        self.bench.messages.say(Level::INFO, said);
        self.bench.versions.looks_again();
    }

    fn saves_a_script(&mut self, path: &Path) -> bool {
        let saved = self.bench.scripts.saves(path);
        let is_saved = self.bench.tried(saved).is_some();

        if is_saved {
            self.bench.versions.looks_again();
        }

        is_saved
    }

    fn finishes_saving(&mut self) {
        let Some(document) = &mut self.bench.document else {
            return;
        };
        let Some(finished) = document.finishes_saving() else {
            return;
        };

        let is_saving = document.is_saving();
        let is_done = self.bench.tried(finished).is_some();

        if !is_done {
            self.after_saving = None;
            self.following = None;
        } else if !is_saving {
            self.bench.versions.looks_again();

            let then = self.after_saving.take();

            self.asks_after_saving(then);
        }
    }

    fn is_saving(&self) -> bool {
        self.bench
            .document
            .as_ref()
            .is_some_and(Document::is_saving)
    }

    fn asks_after_saving(&mut self, then: Option<Ask>) {
        let Some(following) = self.following.take() else {
            self.bench.asks.extend(then);

            return;
        };

        if following.follows.is_empty() {
            for left in &following.left {
                self.bench.messages.say(
                    Level::WARN,
                    format!("{} still says the ID there was: {}", left.named, left.why),
                );
            }

            self.bench.asks.extend(then);

            return;
        }

        self.dialog = Some(Dialog::NamedElsewhere {
            following,
            then: then.map(Box::new),
        });
    }

    fn follows_elsewhere(&mut self, follows: &[Follows]) {
        let mut followed = Vec::new();

        for one in follows {
            let written = one.is_written();

            if self.bench.tried(written).is_some() {
                followed.push(one.named.as_str());
            }
        }

        if !followed.is_empty() {
            self.bench.messages.say(
                Level::INFO,
                format!("Renamed in {} too", followed.join(", ")),
            );
        }

        self.bench.versions.looks_again();
    }

    fn save(&mut self) -> bool {
        let following = self
            .bench
            .document
            .as_ref()
            .map(|document| {
                Following::of(document, self.bench.project.as_ref(), &self.bench.folders)
            })
            .filter(|following| !following.is_nothing());

        let saved = self.bench.document.as_mut().map(|document| document.save());
        let is_saved = saved.is_some_and(|saved| self.bench.tried(saved).is_some());

        if is_saved {
            self.following = following;
            self.snapshot_of_the_scene();
        }

        is_saved
    }

    fn exports_into(&mut self, into: PathBuf, anyway: bool, one_file: bool) {
        let Some(project) = self
            .bench
            .project
            .as_ref()
            .map(|opened| opened.folder.clone())
        else {
            return;
        };

        let folders = self.bench.folders.clone();
        let shipping = Shipping {
            layout: Layout::Kept,
            anyway,
            one_file,
        };

        let begun = self
            .bench
            .exporting
            .begins(project, into, folders, shipping);

        self.bench.tried(begun);
    }

    fn films(&mut self, asked: &ToFilm) {
        let Some(scene) = self
            .bench
            .document
            .as_ref()
            .map(|document| document.path().to_owned())
        else {
            return;
        };

        let folders = self.bench.folders.clone();
        let begun = self.bench.filming.begins(asked, scene, folders);

        self.bench.tried(begun);
    }

    fn film_of(&self, cutscene: &Id) -> Option<ToFilm> {
        let document = self.bench.document.as_ref()?;
        let named = document
            .scene()
            .entities
            .get(cutscene)?
            .name
            .clone()
            .unwrap_or_else(|| cutscene.to_string());
        let folder = match &self.bench.project {
            Some(opened) => opened.folder.as_path(),
            None => document.path().parent()?,
        };
        let film = named.replace(['/', '\\'], "-");

        Some(ToFilm::of(
            cutscene.clone(),
            &folder.join(format!("{film}.webm")),
        ))
    }

    fn finishes_filming(&mut self) {
        let Some(finished) = self.bench.filming.finishes() else {
            return;
        };

        let Some(wrapped) = self.bench.tried(finished.outcome) else {
            return;
        };

        let said = match wrapped {
            Wrapped::Made(shot) => format!(
                "Filmed {} pictures, {:.2} s, into {}",
                shot.pictures,
                shot.seconds,
                finished.into.display()
            ),
            Wrapped::Stopped => "Stopped filming, and left nothing of it".to_owned(),
        };

        self.bench.messages.say(Level::INFO, said);
    }

    fn unless_refused<Taken>(&self, asked: std::result::Result<Taken, Refused>) -> Option<Taken> {
        asked
            .inspect_err(|refused| self.bench.messages.say(Level::WARN, refused.to_string()))
            .ok()
    }

    fn looks_through_for_what_is_to_be_replaced(&mut self) {
        if let Some(Dialog::OneFileForAnother(asked)) = &mut self.dialog {
            self.bench.looks_through_for(asked);
        }
    }

    fn follows_the_checking(&mut self) {
        if let Some(Dialog::Delete(deleting)) = &self.dialog
            && deleting.named_by == NamedBy::Awaited
        {
            self.bench.checking.is_looked_at();
        }

        self.bench.follows_the_checking();

        if let Some(Dialog::Delete(deleting)) = &mut self.dialog
            && deleting.named_by == NamedBy::Awaited
        {
            deleting.named_by = self.bench.who_names(deleting);
        }
    }

    fn goes_to_what_says_it(&mut self, at: &Where) {
        let Some(path) = self
            .bench
            .is_checked_in()
            .map(|folder| folder.join(&at.file))
        else {
            return;
        };

        let is_open = self
            .bench
            .document
            .as_ref()
            .and_then(|document| std::path::absolute(document.path()).ok())
            .is_some_and(|open| open == path);

        match (FileKind::of(&path), &at.entity) {
            (Some(FileKind::Scene), Some(id)) if is_open => self.bench.chooses_and_scrolls_to(id),

            (Some(FileKind::Scene), None) if is_open => {
                self.bench.choose_nothing();
                self.brings_up = Some(Pane::Parts);
            }

            (Some(FileKind::Scene), entity) => {
                self.bench.chooses_once_open = entity.clone().map(|entity| (path.clone(), entity));
                self.bench.asks.push(Ask::OpenThis(path));
            }

            (Some(FileKind::Script | FileKind::Shader), _) => {
                let opened = self.opens_a_script(&at.file);

                if self.bench.tried(opened).is_some()
                    && let Some(line) = at.line
                {
                    self.shows_the_line(line);
                }
            }

            (Some(FileKind::Material), _) => {
                self.bench.asks.push(Ask::OpenMaterial(at.file.clone()));
            }

            (Some(FileKind::Model), _) if is_a_figure(&at.file) => {
                self.bench.asks.push(Ask::OpenFigure(at.file.clone()));
            }

            (Some(FileKind::Effect), _) => {
                self.bench.asks.push(Ask::OpenNodes(at.file.clone()));
            }

            (Some(FileKind::Story), _) => {
                self.bench.asks.push(Ask::OpenStory(at.file.clone()));
            }

            (Some(FileKind::Values), _) => {
                self.bench.asks.push(Ask::OpenShared(Some(at.file.clone())));
            }

            _ if at.file == PROJECT => self.bench.asks.push(Ask::OfTheProject),
            _ => self.bench.asks.push(Ask::Reveal(at.file.clone())),
        }
    }

    fn shows_the_line(&mut self, line: usize) {
        if let Some(tab) = self.bench.scripts.front_mut() {
            let begins = tab.begins_at(line);

            tab.selects = Some(begins..begins);
            tab.shows = Some(begins);
        }
    }

    fn asks_where_to_save_the_recording(&mut self) {
        if self.panels.profiler.takes_the_wish_to_save() {
            self.dialog = Some(Dialog::Recording {
                typed: RECORDING_AT_FIRST.to_owned(),
            });
        }
    }

    fn opens_the_script_from_the_profiler(&mut self) {
        let Some((file, hook)) = self.panels.profiler.takes_the_script_to_open() else {
            return;
        };

        let opened = self.bench.script_at(&file).and_then(|path| {
            self.bench.scripts.opens(&path)?;

            if let Some(tab) = self.bench.scripts.front_mut() {
                let defined = laurus_script::defined_in(&tab.text);
                let span = defined
                    .iter()
                    .find(|one| {
                        one.name == hook.name()
                            && matches!(
                                one.what,
                                laurus_script::Defines::Function { takes, .. }
                                    if hook.is_written_to_take(takes)
                            )
                    })
                    .map(|one| one.span.clone());

                if let Some(span) = span {
                    let line = laurus_script::where_in(&tab.text, span.start).line;

                    tab.selects = Some(span);
                    tab.shows = Some(tab.begins_at(line));
                } else {
                    tab.selects = Some(0..0);
                }
            }

            self.brings_up = Some(Pane::Scripts);

            Ok(())
        });

        self.bench.tried(opened);
    }

    fn in_the_project(&self, asked: &Path) -> PathBuf {
        let project = self.bench.project.as_ref();

        project.map_or_else(|| asked.to_owned(), |opened| opened.folder.join(asked))
    }

    fn saves_the_recording(&mut self, asked: &Path) {
        let into = recording::file_for(&self.in_the_project(asked));
        let begun = self.panels.profiler.saves_into(into);

        self.bench.tried(begun);
    }

    pub fn writes_the_recording(&self, asked: &Path) -> Result<()> {
        self.panels
            .profiler
            .writes_into(&recording::file_for(asked))
    }

    fn finishes_saving_the_recording(&mut self) {
        let Some(finished) = self.panels.profiler.finishes_saving() else {
            return;
        };

        if self.bench.tried(finished.outcome).is_some() {
            self.bench.messages.say(
                Level::INFO,
                format!(
                    "Saved {} frames into {}",
                    finished.frames,
                    finished.into.display()
                ),
            );
        }
    }

    fn finishes_exporting(&mut self) {
        if let Some(program) = self.bench.exporting.has_ended_badly() {
            self.bench.messages.say(
                Level::WARN,
                format!(
                    "{} ended before it was left: its log says why",
                    program.display()
                ),
            );
        }

        for line in self.bench.exporting.said() {
            self.bench.messages.say(Level::INFO, line);
        }

        let finished = self.bench.exporting.finishes();

        let Some(finished) = finished else {
            return;
        };

        if let Err(Error::Exporting { source, .. }) = &finished.outcome
            && let Some(refused) = refused_export(&finished.into, finished.one_file, source)
            && self.dialog.is_none()
        {
            self.dialog = Some(Dialog::ExportRefused(Box::new(refused)));
        }

        let exported = match self.bench.tried(finished.outcome) {
            Some(Made::AGame(exported)) => exported,

            Some(Made::AMod(made)) => {
                self.says_what_was_packed(&made);

                return;
            }

            Some(Made::ToBeTried { program }) => {
                let begun = self.bench.exporting.starts(program, finished.into);

                self.bench.tried(begun);

                return;
            }

            None => return,
        };

        for file in &exported.missing {
            self.bench.messages.say(
                Level::WARN,
                format!("{file} is asked for and was not found, and is not in the export"),
            );
        }

        for (language, files) in &exported.voices_lacking {
            self.bench
                .messages
                .say(Level::WARN, said_of_the_voices_lacking(language, files));
        }

        for said in said_of_what_is_handed_on(&exported) {
            self.bench.messages.say(said.0, said.1);
        }

        self.bench.messages.say(
            Level::INFO,
            format!(
                "Exported {} files, {} MB, into {}",
                exported.files,
                exported.bytes >> 20,
                finished.into.display()
            ),
        );

        if self.dialog.is_none() {
            self.dialog = Some(Dialog::Exported {
                sizes: Box::new(exported.sizes),
                runs_on: exported.runs_on,
            });
        }
    }

    fn does(&mut self, ask: Ask, stage: Option<(&mut Stage, View)>) {
        match ask {
            Ask::MakeAPrefab { of, into } => {
                let stage = stage.as_ref().map(|(stage, _)| &**stage);

                self.bench.makes_a_prefab(&of, into.as_deref(), stage);
            }

            Ask::WriteIntoItsPrefab { placed, pieces } => {
                let stage = stage.as_ref().map(|(stage, _)| &**stage);

                self.bench.writes_differences_in(&placed, &pieces, stage);
            }

            Ask::PartFromItsPrefab(placed) => {
                let stage = stage.as_ref().map(|(stage, _)| &**stage);

                self.bench.parts_from_its_prefab(&placed, stage);
            }

            Ask::GoInto(into) => {
                if self.unless_unsaved(Ask::GoInto(into.clone())) {
                    self.goes_into(*into);
                }
            }

            Ask::GoBack => {
                if self.unless_unsaved(Ask::GoBack) {
                    self.goes_back();
                }
            }

            Ask::New => {
                if self.unless_unsaved(Ask::New) {
                    self.dialog = Some(Dialog::New {
                        typed: String::new(),
                    });
                }
            }

            Ask::NewProject(template) => {
                if self.unless_unsaved(Ask::NewProject(template)) {
                    self.dialog = Some(Dialog::to_begin(
                        template,
                        self.where_projects_are().as_deref(),
                    ));
                }
            }

            Ask::NewMod => {
                if self.unless_unsaved(Ask::NewMod) {
                    self.asks_what_to_mod();
                }
            }

            Ask::TryTheMod => {
                if self.unless_unsaved(Ask::TryTheMod) {
                    self.tries_the_mod();
                }
            }

            Ask::HoldWhole(file) => self.holds_whole(&file),

            Ask::AsksToHoldWhole(file) => {
                self.dialog = Some(Dialog::HoldWholeToShape { file });
            }

            Ask::CopySample(sample) => {
                if self.unless_unsaved(Ask::CopySample(sample)) {
                    self.goes_to_a_copy_of(sample);
                }
            }

            Ask::Open => {
                if self.unless_unsaved(Ask::Open) {
                    let before = self
                        .memory
                        .opened()
                        .iter()
                        .map(|visit| visit.path.as_path());

                    self.dialog = Some(Dialog::to_open(&self.bench.scenes(), before));
                }
            }

            Ask::Close => {
                if !(self.unless_unsaved(Ask::Close)
                    && self.unless_scripts_unsaved(None, Ask::Close))
                {
                    self.portraying = None;
                } else if !self.waits_to_be_pictured(&Ask::Close) {
                    self.closes_the_project();
                    self.bench.scripts.closes_all();
                }
            }

            Ask::TakeOff(folder) => self.takes_off(&folder),

            Ask::Export => {
                if self.unless_unsaved(Ask::Export) && !self.asks_where_to_pack() {
                    let program = self
                        .bench
                        .project
                        .as_ref()
                        .and_then(|opened| program_said(&opened.folder));

                    self.dialog = Some(Dialog::Export {
                        typed: String::new(),
                        program,
                        one_file: false,
                    });
                }
            }

            Ask::Film(cutscene) => {
                if self.unless_unsaved(Ask::Film(cutscene.clone())) {
                    self.dialog = self.film_of(&cutscene).map(Dialog::Film);
                }
            }

            Ask::CutIntoRegions => {
                self.dialog = Some(Dialog::Cut {
                    across: ACROSS_A_CELL_AT_FIRST,
                    seen_from: SEEN_FROM_AT_FIRST,
                    of: self.bench.chosen.clone(),
                    only_these: !self.bench.chosen.is_empty(),
                });
            }

            Ask::MakeAnEffectOf(of) => {
                let stage = stage.as_ref().map(|(stage, _)| &**stage);
                let forgone = self.bench.forgone_by_an_effect_of(&of, stage);

                if forgone.is_empty() {
                    self.bench.plays_an_effect_instead(&of);
                } else {
                    self.dialog = Some(Dialog::AnEffectOf { of, forgone });
                }
            }

            Ask::PlayAnEffectInstead(of) => self.bench.plays_an_effect_instead(&of),

            Ask::Cut { of, grid } => {
                let stage = stage.as_ref().map(|(stage, _)| &**stage);

                self.bench.cuts_into_regions(of.as_ref(), grid, stage);
            }

            Ask::Paste => {
                self.bench.awaits_a_part = false;
                self.face.asks_to_paste = true;
            }

            Ask::PasteAPart => self.face.asks_to_paste = true,

            Ask::OpenFirst => {
                if !self.is_a_mod_that_cannot() {
                    self.opens_first();
                }
            }

            Ask::OfTheProject => {
                if !self.is_a_mod_that_cannot() {
                    self.asks_of_the_project();
                }
            }

            Ask::ReloadBindings => {
                if let Some((stage, _)) = stage {
                    self.bench
                        .tried(stage.reload_bindings().map_err(|source| Error::Runtime {
                            source: Box::new(source),
                        }));
                }
            }

            Ask::OpenThis(path) => {
                if self.unless_unsaved(Ask::OpenThis(path.clone())) {
                    self.goes_to(&path);
                }
            }

            Ask::OpenScript(file) => {
                let opened = self.opens_a_script(&file);

                self.bench.tried(opened);
            }

            Ask::GoIntoScript { path, name, takes } => {
                let gone = self.bench.scripts.goes_into(&path, &name, takes);

                self.bench.tried(gone);
            }

            Ask::GoIntoSlang { path, span } => {
                let gone = self.bench.scripts.goes_to(&path, span);

                self.bench.tried(gone);
            }

            Ask::CopyScript(path) => {
                let copied = self.copies_a_script(&path);

                self.bench.tried(copied);
            }

            Ask::SaveScript => {
                let front = self.bench.scripts.front().map(|tab| tab.path.clone());

                if let Some(path) = front {
                    self.saves_a_script(&path);
                }
            }

            Ask::ReplaceFile(of) => {
                if let Some(asked) = self.bench.would_ask_to_replace(of.as_deref()) {
                    self.dialog = Some(Dialog::OneFileForAnother(Box::new(asked)));
                }
            }

            Ask::ReplaceInAll(replacing) => {
                self.dialog = Some(Dialog::ReplaceInAll(replacing));
            }

            Ask::CloseScript(path) => {
                if self.unless_scripts_unsaved(Some(&path), Ask::CloseScript(path.clone())) {
                    self.bench.scripts.closes(&path);
                }
            }

            Ask::Leave => {
                let may_leave = self.unless_unsaved(Ask::Leave)
                    && self.unless_scripts_unsaved(None, Ask::Leave);

                if !may_leave {
                    self.portraying = None;
                }

                self.leaves = may_leave && !self.waits_to_be_pictured(&Ask::Leave);

                if self.leaves {
                    self.snapshot_of_the_scene();
                    self.remembers();
                }
            }

            Ask::Settings => self.settings.open = true,
            Ask::SettingsAt(section) => self.settings.opens_at(section),
            Ask::Palette => self.palette.opens(&self.bench),
            Ask::Deeds => self.deeds.opens(&self.bench),
            Ask::Places => self.places.opens(),
            Ask::KeepPlace => self.asks_what_the_place_is_called(stage),
            Ask::KeepPlaceUnder(key) => self.keeps_the_place_under(key, stage),

            Ask::GoToPlace(name) => {
                self.goes_to_a_place(stage, |vantage| vantage.name == name, &name)
            }

            Ask::GoToPlaceUnder(key) => {
                self.goes_to_a_place(
                    stage,
                    |vantage| vantage.key == Some(key),
                    &format!("Alt+{key}"),
                );
            }

            Ask::PanesPutBack => self.docks.puts_back(),
            Ask::TurnTo(workspace) => self.docks.turns_to(workspace),
            Ask::Show(pane) => self.brings_up = Some(pane),
            Ask::ShowHere(pane) => self.docks.shows_here(pane),
            Ask::Hide(Pane::Scripts) => self.bench.scripts.is_open = false,
            Ask::Hide(pane) => self.docks.hides(pane),

            Ask::Reveal(file) => {
                self.panels.files.reveals(&file);
                self.brings_up = Some(Pane::Files);
            }

            Ask::GoTo(at) => self.goes_to_what_says_it(&at),

            Ask::GoToLine { path, line } => {
                let opened = self.bench.scripts.opens(&path);

                if self.bench.tried(opened).is_some() {
                    self.shows_the_line(line);
                    self.brings_up = Some(Pane::Scripts);
                }
            }

            Ask::RunTests => {
                self.bench.testing.runs(TestsChosen::All);
                self.brings_up = Some(Pane::Tests);
            }

            Ask::Check => {
                self.bench.checks_again();
                self.panels.findings.shows_all();
                self.brings_up = Some(Pane::Findings);
            }

            Ask::WhoNames(files) => {
                let what = self.bench.what_goes(&files);

                if let Some(deleting) = self.unless_refused(what) {
                    self.panels.findings.shows_who_names(deleting);
                    self.brings_up = Some(Pane::Findings);
                }
            }

            Ask::Delete(files) => {
                let would = self.bench.would_delete(&files);

                if let Some(deleting) = self.unless_refused(would) {
                    self.bench.checks_again();
                    self.dialog = Some(Dialog::Delete(deleting));
                }
            }

            Ask::OpenMaterial(file) => {
                self.bench.opens_a_material(&file);
                self.brings_up = Some(Pane::Parts);
            }

            Ask::OpenFigure(file) => {
                self.bench.opens_a_figure(&file);
                self.brings_up = Some(Pane::Parts);
            }

            Ask::OpenShared(file) => self.opens_what_is_shared(file),

            Ask::OpenNodes(file) => {
                self.bench.opens_the_nodes(&file);
                self.brings_up = Some(Pane::Nodes);
            }

            Ask::OpenStory(file) => {
                self.bench.opens_a_story(&file);
                self.brings_up = Some(Pane::Story);
            }

            Ask::OpenCutscene(id) => {
                self.bench.choose(&id, false);
                self.bench.storying.left_for = Some(id);
                self.brings_up = Some(Pane::Timeline);
            }

            Ask::Save => {
                if self.save() && !self.is_saving() {
                    self.asks_after_saving(None);
                }
            }

            Ask::SaveAs => {
                if let Some(document) = &self.bench.document {
                    self.dialog = Some(Dialog::to_save(document.path()));
                }
            }

            Ask::Play => {
                if let Some((stage, view)) = stage {
                    self.plays(stage, view);
                }
            }

            Ask::PlayTheStoryFrom(node) => {
                let who = self.bench.who_plays_it_in_the_scene();

                if let Some(((stage, view), who)) = stage.zip(who) {
                    self.plays(stage, view);
                    stage.sends_a_story_to(&who, &node);
                    self.brings_up = Some(Pane::View);
                }
            }

            Ask::HoldOrLetGo => {
                if let Some((stage, _)) = stage
                    && self.can_be_held()
                {
                    self.holds_the_game(!self.bench.is_held, stage);
                }
            }

            Ask::LeadOnByAStep => {
                if let Some((stage, _)) = stage
                    && self.can_be_held()
                {
                    self.leads_on_by_a_step(stage);
                }
            }

            Ask::OneMoreJoins => {
                if let Some((stage, view)) = stage {
                    self.has_one_more_join(stage, view);
                }
            }

            Ask::OneLeaves(joined) => {
                if self.together.has_the_keys() == Some(joined) {
                    self.is_in_the_game = false;
                    self.overheard = Overheard::default();
                }

                self.together.one_leaves(joined);
            }

            Ask::KeysGoTo(joined) => self.gives_the_keys_to(joined),

            Ask::PlayOver(network) => {
                self.settings.changes.extend(
                    network
                        .settings()
                        .map(|(setting, value)| Adjust::Set(setting, value)),
                );
            }

            Ask::GoesDead(joined, lasts) => self.together.goes_dead(joined, lasts),
            Ask::Speaks(joined, speaks) => self.together.one_speaks(joined, speaks),

            Ask::HearsTheMicrophone(hears) => {
                if let Some((stage, _)) = stage {
                    self.together.hears_the_microphone(stage, hears);
                }
            }

            Ask::GoOn(onward) => {
                if let Some((stage, _)) = stage {
                    self.goes_on(onward, stage);
                }
            }

            Ask::OpenTheConsole => {
                if let Some((stage, _)) = stage
                    && !self.bench.refuses_at_an_earlier_moment()
                {
                    stage.wishes_for_its_console();
                    self.gives_the_keys_to(None);
                }
            }

            Ask::LookBack(whither) => {
                if let Some((stage, _)) = stage {
                    self.looks_back(whither, stage);
                }
            }

            Ask::LookThroughTheGame => self.looks_through_the_game = true,

            Ask::OpenAMark { path, line } => self.opens_at_a_mark(&path, line),

            Ask::LetsAMarkGo { path, line } => {
                self.bench.scripts.lets_go_of_a_mark(&path, line);
            }

            Ask::LetsAllMarksGo => self.bench.scripts.lets_go_of_every_mark(),

            Ask::LookAtTheCall(level) => {
                let gone = self.bench.scripts.goes_to_the_call(level);

                self.bench.tried(gone);
            }

            Ask::Stop => {
                if let Some((stage, _)) = stage {
                    self.together.everyone_leaves();
                    self.together.hears_the_microphone(stage, false);
                    stage.stop();
                    self.bench.scripts.stood = None;
                    self.bench.plays = false;
                    self.bench.is_held = false;
                    self.is_in_the_game = false;
                    self.panels.viewport.stands_at = self.stood_before_the_game.take();
                }
            }

            Ask::Frame if self.bench.plays && !self.sees_by_its_own_eye() => {
                self.bench
                    .messages
                    .say(Level::INFO, SEEN_BY_THE_GAME_NOTHING_IS_FRAMED.to_owned());
            }

            Ask::Frame => {
                if let Some((stage, view)) = stage
                    && let Some(document) = &self.bench.document
                {
                    self.panels
                        .viewport
                        .frames(stage, &view, document, &self.bench.chosen);
                }
            }

            Ask::SetDown(leans) => {
                if let Some((stage, _)) = stage {
                    self.panels
                        .viewport
                        .sets_down(&mut self.bench, stage, leans);
                }
            }

            Ask::StandAt(view) => {
                self.bench.shows.seen = Facing::Freely;
                self.panels.viewport.stands_at = Some(view);
            }

            Ask::ViewFromHere => {
                if let Some((stage, view)) = stage {
                    self.adds_a_view(&as_a_view_of(stage, &view));
                }
            }

            Ask::SeesFrom(facing) => {
                if let Some((_, view)) = stage {
                    self.panels
                        .viewport
                        .sees_from(facing, &view, &mut self.bench);
                }
            }

            Ask::Splits(split) => self.docks.views().split = split,
            Ask::WorksInTheNext => self.docks.views().works_in_the_next(),

            Ask::MakeARepository => self.bench.versions.makes_a_repository(),

            Ask::OpenClip(file) => {
                let stage = stage.as_ref().map(|(stage, _)| &**stage);

                if self.bench.opens_a_clip_file(&file, stage) {
                    self.brings_up = Some(Pane::Clips);
                }
            }

            Ask::NewFile { of, within } => {
                let typed = self.bench.suggested_for_a_new(of);

                self.dialog = Some(Dialog::NewFile { of, within, typed });
            }

            Ask::Duplicate(files) => self.bench.doubles(&files),
            Ask::ShowInFiles(file) => self.bench.shows_in_the_files(&file),

            Ask::RenameClip(file) => {
                let typed = name_of_a_made_clip(Path::new(&file))
                    .unwrap_or_default()
                    .to_owned();

                self.dialog = Some(Dialog::RenameClip { file, typed });
            }

            Ask::NewBranch => {
                self.dialog = Some(Dialog::NewBranch {
                    typed: String::new(),
                });
            }

            Ask::ThrowAway(files) => self.asks_to_throw_away(files),

            Ask::PutAside(files) => {
                if self.unless_unsaved(Ask::PutAside(files.clone())) {
                    let files = self.changed_files_meant(files);

                    self.bench
                        .versions
                        .puts_aside(files, self.panels.git.message.clone());
                }
            }

            Ask::TakeBack(id) => {
                if self.unless_unsaved(Ask::TakeBack(id)) {
                    self.bench.versions.takes_back(id);
                }
            }

            Ask::ForgetAside(id) => {
                let message = self.bench.versions.look.as_ref().and_then(|look| {
                    look.aside
                        .iter()
                        .find(|aside| aside.id == id)
                        .map(|aside| aside.message.clone())
                });

                if let Some(message) = message {
                    self.dialog = Some(Dialog::ForgetAside { id, message });
                }
            }

            Ask::Mend => {
                if self.unless_unsaved(Ask::Mend) {
                    self.asks_how_to_mend();
                }
            }

            Ask::MendWith { message, tracks } => {
                let again = Ask::MendWith {
                    message: message.clone(),
                    tracks: tracks.clone(),
                };

                if self.unless_unsaved(again) {
                    self.mends(message, tracks);
                }
            }

            Ask::ManageBranches => {
                if let Some(look) = &self.bench.versions.look {
                    self.dialog = Some(Dialog::Branches {
                        branches: look.branches.clone(),
                        current: look.head.branch().map(str::to_owned),
                    });
                }
            }

            Ask::Commit => {
                if self.unless_unsaved(Ask::Commit)
                    && let Some(look) = &self.bench.versions.look
                {
                    let heavy = self.panels.git.heavy_to_commit(look);

                    if heavy.is_empty() {
                        self.commits_tracking(Vec::new());
                    } else {
                        self.dialog = Some(Dialog::Heavy {
                            files: heavy,
                            mends: None,
                        });
                    }
                }
            }

            Ask::CommitTracking(tracks) => {
                if self.unless_unsaved(Ask::CommitTracking(tracks.clone())) {
                    self.commits_tracking(tracks);
                }
            }

            Ask::Track(tracks) => self.bench.versions.tracks(tracks),
            Ask::FetchLargeFiles => self.bench.versions.fetches_large_files(),
            Ask::SeekSpareLargeFiles => self.bench.versions.seeks_spare_large_files(),
            Ask::SeekLocks => self.bench.versions.asks_for_locks(),
            Ask::Lock(file) => self.bench.versions.locks(file),

            Ask::Unlock(lock) => {
                if lock.is_ours {
                    self.bench.versions.unlocks(lock);
                } else {
                    self.dialog = Some(Dialog::TakeALock(lock));
                }
            }

            Ask::StopGit => self.bench.versions.stops(),

            Ask::SwitchTo(branch) => {
                if self.unless_unsaved(Ask::SwitchTo(branch.clone())) {
                    self.bench.versions.switches_to(branch);
                }
            }

            Ask::Pull => {
                if self.unless_unsaved(Ask::Pull) {
                    self.bench.versions.pulls();
                }
            }

            Ask::Push => self.bench.versions.pushes(),

            Ask::Merge(branch) => {
                if self.unless_unsaved(Ask::Merge(branch.clone())) {
                    self.bench.versions.merges(branch);
                }
            }

            Ask::Settle(file, side) => {
                if self.unless_unsaved(Ask::Settle(file.clone(), side)) {
                    self.bench.versions.settles(file, side);
                }
            }

            Ask::SettleByEntity(file) => {
                if self.unless_unsaved(Ask::SettleByEntity(file.clone())) {
                    self.settles_by_entity(file);
                }
            }

            Ask::FinishMerge => {
                let message = self.panels.git.message.clone();

                self.bench.versions.finishes_the_merge(message);
            }

            Ask::AbortMerge => {
                if self.unless_unsaved(Ask::AbortMerge) {
                    self.bench.versions.aborts_the_merge();
                }
            }
        }
    }

    fn changed_files_meant(&self, meant: Option<Vec<String>>) -> Vec<String> {
        meant.unwrap_or_else(|| {
            self.bench
                .versions
                .look
                .as_ref()
                .map(|look| self.panels.git.files_to_commit(look))
                .unwrap_or_default()
        })
    }

    fn asks_to_throw_away(&mut self, meant: Option<Vec<String>>) {
        let document = self.bench.document.as_ref();

        if document.is_some_and(Document::is_saving) {
            self.after_saving = Some(Ask::ThrowAway(meant));

            return;
        }

        let files = self.changed_files_meant(meant);

        if files.is_empty() {
            self.bench.messages.say(
                Level::INFO,
                "No change is ticked to be thrown away".to_owned(),
            );

            return;
        }

        let unsaved = document
            .map(Document::unsaved_files)
            .unwrap_or_default()
            .into_iter()
            .chain(self.bench.scripts.unsaved())
            .filter_map(|path| self.bench.versions.file_of(&path))
            .filter(|file| files.contains(file))
            .collect::<BTreeSet<_>>()
            .into_iter()
            .collect();

        self.dialog = Some(Dialog::ThrowAway { files, unsaved });
    }

    fn asks_how_to_mend(&mut self) {
        let versions = &self.bench.versions;

        let Some(last) = versions.history.first() else {
            self.bench
                .messages
                .say(Level::INFO, "There is no commit to mend yet".to_owned());

            return;
        };

        let typed = self.panels.git.message.trim();
        let typed = if typed.is_empty() {
            last.message.trim_end().to_owned()
        } else {
            typed.to_owned()
        };
        let files = self.changed_files_meant(None).len();

        self.dialog = Some(Dialog::Mend { typed, files });
    }

    fn mends(&mut self, message: String, tracks: Option<Vec<Tracks>>) {
        let Some(look) = &self.bench.versions.look else {
            return;
        };

        let heavy = self.panels.git.heavy_to_commit(look);

        if tracks.is_none() && !heavy.is_empty() {
            self.dialog = Some(Dialog::Heavy {
                files: heavy,
                mends: Some(message),
            });

            return;
        }

        let files = self.panels.git.files_to_commit(look);

        self.bench
            .versions
            .mends(files, message, tracks.unwrap_or_default());
    }

    fn commits_tracking(&mut self, tracks: Vec<Tracks>) {
        if let Some(look) = &self.bench.versions.look {
            let files = self.panels.git.files_to_commit(look);
            let message = self.panels.git.message.clone();

            self.bench.versions.commits(files, message, tracks);
        }
    }

    fn settles_by_entity(&mut self, file: String) {
        let Some(document) = &self.bench.document else {
            return;
        };
        let Some((of, reconciled)) = &self.bench.versions.reconciled else {
            return;
        };

        let Some(merge) = reconciled.merge().filter(|_| *of == file) else {
            return;
        };
        let Some(answers) = self.panels.git.answers_to(&file, merge) else {
            return;
        };

        let registry = document.registry();
        let settled = merge
            .settled(&answers, registry)
            .map(|settled| (settled.scene.written(registry), settled.let_go))
            .map_err(|source| Error::Settling {
                file: file.clone(),
                source,
            });

        if let Some((text, let_go)) = self.bench.tried(settled) {
            self.bench.versions.settles_as(file, text, let_go);
        }
    }

    fn hears_of_git(&mut self, events: &[Event], passed: Duration) {
        let comes_back = events
            .iter()
            .any(|event| matches!(event, Event::Focused(true)));

        if comes_back {
            self.bench.versions.looks_again();

            if let Some(hub) = &mut self.hub {
                hub.looks_again();
            }
        }

        self.bench
            .versions
            .follows(passed, self.panels.git.is_shown);

        for heard in self.bench.versions.hears() {
            match heard {
                Ok(done) => {
                    if matches!(done, Done::Committed { .. } | Done::Finished(_)) {
                        self.panels.git.committed();
                    }

                    if matches!(done, Done::Mended { .. }) {
                        self.panels.git.mended();
                    }

                    if matches!(done, Done::PutAside(_)) {
                        self.panels.git.message.clear();
                    }

                    if let Done::Unmerged { name, commits } = &done
                        && self.dialog.is_none()
                    {
                        self.dialog = Some(Dialog::RemoveBranch {
                            name: name.clone(),
                            commits: *commits,
                        });

                        continue;
                    }

                    if let Done::Spare(spare) = &done
                        && spare.files > 0
                        && self.dialog.is_none()
                    {
                        self.dialog = Some(Dialog::Spare(*spare));

                        continue;
                    }

                    let is_a_warning = matches!(
                        done,
                        Done::Lacking { .. } | Done::TakenBack(TakenBack::Conflicted { .. })
                    );
                    let level = if is_a_warning {
                        Level::WARN
                    } else {
                        Level::INFO
                    };

                    self.bench.messages.say(level, done.to_string());
                }

                Err(error) => self.bench.messages.complain(&error),
            }
        }
    }

    fn reads_what_is_heard(&mut self, stage: &mut Stage) {
        let voice = self
            .panels
            .story
            .is_shown
            .then(|| self.bench.is_said_with_a_voice())
            .flatten()
            .map(|said| said.voice);

        if voice.is_none() {
            self.bench.storying.voice = Read::default();
        }

        if voice.is_none() && !self.panels.timeline.is_shown {
            return;
        }

        let mut files = self.panels.timeline.files_played();

        files.extend(voice.clone());

        let Some((recordings, are_all_read)) = stage.follows_the_recordings(&files) else {
            return;
        };

        if let Some(file) = voice {
            let recording = recordings.get(&file).cloned();

            self.bench
                .storying
                .voice
                .comes(file, recording, are_all_read);
        }

        self.panels
            .timeline
            .takes_what_was_read(recordings, are_all_read);
    }

    fn says_who_joins_instead(&self) {
        self.bench.messages.say(
            Level::WARN,
            "The game asked for the network, which it has only where it is played by itself; here One more joins the game plays it with others".to_owned(),
        );
    }

    fn grants(&mut self, wish: &Wish, stage: &mut Stage) {
        if let Wish::MakeReady { scene } = wish {
            stage.makes_ready(scene);

            return;
        }

        let mut game = Game::default();

        game.has_the_players_of(&stage.game);
        game.has_the_network_of(&stage.game);

        let granted = match wish {
            Wish::FillTheScreen { .. } | Wish::MakeReady { .. } | Wish::LetSceneGo => return,

            Wish::OpenSettings => {
                self.settings.open = true;
                self.is_in_the_game = false;

                return;
            }

            Wish::Leave => {
                self.bench.asks.push(Ask::Stop);

                return;
            }

            Wish::Host(_) | Wish::Join(_) | Wish::GoOnAlone => {
                self.says_who_joins_instead();

                return;
            }

            Wish::StartOver | Wish::BeginAnew => stage.start_over(game),
            Wish::GoTo { scene } => stage.go_to(scene, game),
            Wish::Save { slot, by, says } => stage.save_saying(slot, Some(*by), says.as_ref()),
            Wish::Load { slot, .. } | Wish::LoadAllTheSame { slot, .. } => stage.load(slot, game),
        };
        let granted = granted.map_err(|source| Error::Runtime {
            source: Box::new(source),
        });

        if self.bench.tried(granted).is_none() {
            stage.says_it_could_not(wish);

            return;
        }

        if !matches!(wish, Wish::Save { .. }) {
            let network = network_over(stage);
            let followed = self
                .together
                .follows_the_host_that_began_anew(stage, network);

            self.bench.tried(followed);
        }
    }

    fn grants_whoever_joined(&mut self) {
        for (joined, wish) in self.together.takes_wishes() {
            match wish {
                Wish::FillTheScreen { .. } => {}

                Wish::OpenSettings => {
                    self.settings.open = true;
                    self.is_in_the_game = false;
                }

                Wish::Host(_) | Wish::Join(_) | Wish::GoOnAlone => self.says_who_joins_instead(),
                Wish::Leave => self.bench.asks.push(Ask::OneLeaves(joined)),
                wish => self.together.says_it_could_not(joined, &wish),
            }
        }
    }

    fn has_one_more_join(&mut self, stage: &mut Stage, view: View) {
        if !self.bench.plays {
            self.plays(stage, view);
        }

        if self.bench.plays {
            self.together.one_more_joins();
        }
    }

    fn gives_the_keys_to(&mut self, joined: Option<Joined>) {
        if self.together.has_the_keys() != joined {
            self.overheard = Overheard::default();
        }

        self.together.has_the_keys_now(joined);
        self.is_in_the_game =
            self.bench.plays && self.bench.scripts.stood.is_none() && !self.bench.is_held;
    }

    const fn sees_by_its_own_eye(&self) -> bool {
        (self.bench.is_held || self.bench.looking_back.is_back()) && !self.is_in_the_game
    }

    fn can_be_held(&self) -> bool {
        self.bench.plays && self.bench.scripts.stood.is_none()
    }

    fn holds_the_game(&mut self, holds: bool, stage: &mut Stage) {
        if self.bench.is_held != holds {
            self.bench.is_held = holds;

            if holds {
                self.was_in_the_game_as_it_was_held = self.is_in_the_game;
                self.is_in_the_game = false;
            } else {
                self.is_in_the_game = self.was_in_the_game_as_it_was_held;
            }
        }

        for stage in iter::once(stage).chain(self.together.stages()) {
            stage.holds_still(holds);
        }
    }

    fn leads_on_by_a_step(&mut self, stage: &mut Stage) {
        self.holds_the_game(true, stage);

        for stage in iter::once(stage).chain(self.together.stages()) {
            stage.leads_on_by_a_step();
        }
    }

    fn goes_on_together(
        &mut self,
        watched: Option<&mut Watched<'_>>,
        (during, events, desk): (During<'_>, &[Event], Option<&mut Desk>),
        (pixels_a_point, size): (f32, Size),
    ) {
        let Some((watched, document)) = watched.zip(self.bench.document.as_ref()) else {
            return;
        };

        if !self.bench.plays {
            return;
        }

        if watched.stage.stands_still().is_some()
            || watched.stage.looks_back()
            || one_who_joined_stands(&mut self.together, watched.stage)
        {
            self.together.stands_still();

            return;
        }

        watched.stage.holds_still(self.bench.is_held);

        for guest in self.together.stages() {
            guest.holds_still(self.bench.is_held);
        }

        let network = network_over(watched.stage);

        if mem::replace(&mut self.bench.seats.network, network) != network {
            self.together.goes_over(network);
        }

        let set_out = self.together.whoever_is_asked_sets_out(
            during.gpu,
            document.path(),
            &self.bench.folders,
        );
        let joined = self.together.whoever_is_ready_joins(
            during.gpu,
            (&mut *watched.stage, document),
            network,
        );

        self.bench.tried(set_out);
        self.bench.tried(joined);

        let went_on = self.together.goes_on(Frame {
            during,
            events,
            desk,
            seats: &self.bench.seats,
            pixels_a_point,
            size,
            is_in_the_game: self.is_in_the_game,
            with_escape: self.bench.is_the_console_open,
        });

        self.bench.tried(went_on);

        if self.together.standing().is_some() {
            watched.stage.holds_still(true);
        }

        self.grants_whoever_joined();

        for stage in self.together.stages() {
            says_what_was_not_led(stage, &self.bench.messages);
        }
    }

    fn hands_the_stages_the_scene(&mut self, stage: &mut Stage, hides: bool) {
        self.bench.lets_go_of_what_is_gone();

        let Some(document) = &mut self.bench.document else {
            return;
        };
        let Some((partly, changed)) = self.bench.kept_back.hands_over(document, hides) else {
            return;
        };
        let _changing = span("change the scene");

        let handed = partly.as_ref().unwrap_or_else(|| document.scene());

        for stage in iter::once(stage).chain(self.together.stages()) {
            if self.bench.plays {
                stage.knows_the_prefabs(document.prefabs());
            }

            if let Err(source) = stage.change(handed, &changed) {
                self.bench.messages.complain(&Error::Runtime {
                    source: Box::new(source),
                });
            }
        }
    }

    fn plays(&mut self, stage: &mut Stage, view: View) {
        self.hands_the_stages_the_scene(stage, false);

        if let Some(document) = &self.bench.document {
            stage.game.world.insert_resource(document.prefabs().clone());
        }

        let played = stage
            .play(Game::default())
            .map_err(|source| Error::Runtime {
                source: Box::new(source),
            });

        if self.bench.tried(played).is_some() {
            stage.holds_still(false);
            self.bench.messages.are_of_no_run();
            self.bench.begins_to_play();
            self.is_in_the_game = true;
            self.was_in_the_game_as_it_stood = false;
            self.stood_before_the_game = Some(self.panels.timeline.stood_before(view));
            self.sees_whether_the_game_stands(stage);
        }
    }

    fn opens_at_a_mark(&mut self, path: &Path, line: usize) {
        let opened = self.bench.scripts.opens(path);

        if self.bench.tried(opened).is_some()
            && let Some(tab) = self.bench.scripts.front_mut()
        {
            let begins = tab.begins_at(line);

            tab.selects = Some(begins..begins);
            self.bench.scripts.is_open = true;
        }
    }

    fn looks_back(&mut self, whither: Whither, stage: &mut Stage) {
        if whither == Whither::ToTheRun {
            stage.comes_back_from_its_run();

            return;
        }

        let Some(frame) = frame_for(stage, whither) else {
            return;
        };

        let makes = Makes::from(|| Ok(Game::default()));
        let looked = stage
            .looks_back_to(frame, &makes)
            .map_err(|source| Error::Runtime {
                source: Box::new(source),
            });

        self.bench.tried(looked);
    }

    fn follows_the_run(&mut self, stage: &mut Stage) {
        stage.keeps_its_run(self.memory.keeps_the_run());

        if let Some(source) = stage.takes_why_it_could_not_look_back() {
            self.bench.messages.complain(&Error::Runtime {
                source: Box::new(source),
            });
        }

        let goes_on = self.bench.plays && !stage.is_held() && stage.stands_still().is_none();
        let now = goes_on.then(|| stage.time_of_its_run()).flatten();

        self.bench.messages.is_at(now);
        self.bench
            .looking_back
            .follows(self.bench.plays.then_some(&*stage));
    }

    fn goes_on(&mut self, onward: Onward, stage: &mut Stage) {
        if matches!(onward, Onward::Sets { .. }) && self.bench.refuses_at_an_earlier_moment() {
            return;
        }

        let runs_on = onward == Onward::RunsOn;

        if !matches!(onward, Onward::Sets { .. }) {
            self.bench.scripts.stood = None;
        }

        match self.together.standing_mut() {
            Some(joined) if stage.stands_still().is_none() => joined.goes_on(onward),
            _ => stage.goes_on(onward),
        }

        self.sees_whether_the_game_stands(stage);

        if self.bench.scripts.stood.is_none() && runs_on && !self.bench.is_held {
            self.is_in_the_game = self.was_in_the_game_as_it_stood;
        }
    }

    fn sees_whether_the_game_stands(&mut self, stage: &Stage) {
        let stood_before = self.bench.scripts.stood.is_some();
        let roots = self.bench.where_scripts_are();

        let (still, of_whom) = match (stage.stands_still(), self.together.standing()) {
            (None, Some((named, joined))) => (joined.stands_still(), Some(named)),
            (still, _) => (still, None),
        };

        let stands = self
            .bench
            .scripts
            .stands_where(still, of_whom, roots.as_ref());
        let is_anew = self.bench.tried(stands).unwrap_or_default();

        if self.bench.scripts.stood.is_none() {
            return;
        }

        if !stood_before && self.is_in_the_game {
            self.was_in_the_game_as_it_stood = true;
        }

        if is_anew {
            self.brings_up = Some(Pane::Scripts);
        }

        self.is_in_the_game = false;
    }

    fn goes_to(&mut self, path: &Path) {
        if self.is_gone_to(path) {
            self.bench.came_from.clear();
        }
    }

    fn is_gone_to(&mut self, path: &Path) -> bool {
        if !self.lies_over_its_game(path) {
            return false;
        }

        let Some(scene) = self.bench.tried(self.scene_to_open(path)) else {
            return false;
        };

        self.snapshot_of_the_scene();
        self.to_open = Some(scene);

        true
    }

    fn goes_into(&mut self, into: GoesInto) {
        let GoesInto {
            file,
            chooses,
            from,
        } = into;

        if self.is_gone_to(&file) {
            self.bench.chooses_once_open = chooses.map(|id| (file, id));
            self.bench.came_from.push(from);
        }
    }

    fn goes_back(&mut self) {
        let Some(Stood { scene, chosen }) = self.bench.came_from.last().cloned() else {
            return;
        };

        if self.is_gone_to(&scene) {
            let scene = std::path::absolute(&scene).unwrap_or(scene);

            self.bench.chooses_once_open = chosen.map(|id| (scene, id));
            self.bench.came_from.pop();
        }
    }

    fn goes_to_a_copy_of(&mut self, sample: &'static Sample) {
        let copied = self
            .where_projects_are()
            .ok_or(Error::NowhereForACopy)
            .and_then(|within| {
                self.samples
                    .copied(sample, &within, &self.bench.folders.sources)
                    .map_err(|source| Error::CopyingASample {
                        sample: sample.called,
                        source: Box::new(source),
                    })
            });

        if let Some(copy) = self.bench.tried(copied) {
            self.goes_to(&copy.folder);
        }
    }

    fn where_projects_are(&self) -> Option<PathBuf> {
        self.memory
            .opened()
            .iter()
            .map(|visit| visit.path.as_path())
            .find(|path| Opened::is_at(path))
            .and_then(Path::parent)
            .map(Path::to_owned)
            .or_else(|| std::env::var_os("HOME").map(PathBuf::from))
    }

    fn changes_the_project(&mut self, changes: impl FnOnce(&Opened, &mut Project)) {
        let Some(opened) = &self.bench.project else {
            return;
        };

        let kept = opened.folder.join(PROJECT);

        if self.bench.tried(refuses_what_wants_a_lock(&kept)).is_none() {
            return;
        }

        let Some(opened) = &self.bench.project else {
            return;
        };

        let changed = Opened::at(&opened.folder).and_then(|mut opened| {
            saved(&mut opened, changes)?;

            Ok(opened)
        });
        let changed = changed.map_err(|source| Error::Runtime {
            source: Box::new(source),
        });

        if let Some(opened) = self.bench.tried(changed) {
            self.bench.project = Some(opened);
            self.bench.asks.push(Ask::ReloadBindings);
        }
    }

    fn says_of_the_project(&mut self, before: &Project, mut said: Project) {
        let are_voices_changed = said.voices != before.voices;
        let voices = std::mem::take(&mut said.voices);
        let has_a_document = self.bench.document.is_some();
        let mut listed_before = None;

        self.changes_the_project(|_, project| {
            listed_before = Some(project.voices.clone());

            said.voices = if has_a_document || !are_voices_changed {
                before.voices.clone()
            } else {
                voices.clone()
            };

            project.takes_what_differs(before, said);
        });

        if let Some((document, listed_before)) = self.bench.document.as_mut().zip(listed_before) {
            document.knows_the_voices(listed_before);

            if are_voices_changed {
                document.lists_voices(voices);
            }
        }

        self.bench.heeds_the_project();
    }

    fn lists_voices(&mut self, voices: Vec<String>) {
        self.changes_the_project(|_, project| project.voices = voices);
    }

    fn opens_what_is_shared(&mut self, file: Option<String>) {
        if let Some(why) = self.bench.why_not_shared_in(file.as_deref()) {
            self.bench.messages.say(Level::WARN, why.said().to_owned());

            return;
        }

        if self.bench.stands_of_what_is_shared().is_none() {
            let asked = file
                .and_then(|file| self.bench.stands_of(&file))
                .zip(self.bench.project.as_ref())
                .and_then(|(stands, opened)| {
                    let within = stands.path.strip_prefix(&opened.folder).ok()?;

                    within.to_str().map(str::to_owned)
                });
            let listed = asked.or_else(|| self.bench.makes_a_file_of_shared_values());

            self.changes_the_project(|_, project| project.values = listed);
        }

        self.bench.opens_what_is_shared();
        self.brings_up = Some(Pane::Parts);
    }

    fn uses_packs(&mut self, packs: Vec<String>) {
        let Some(opened) = &self.bench.project else {
            return;
        };

        let used = Opened::at(&opened.folder)
            .and_then(|mut opened| opened.uses_packs(packs).map(|()| opened))
            .map_err(|source| Error::Runtime {
                source: Box::new(source),
            });

        if let Some(opened) = self.bench.tried(used) {
            self.bench.project = Some(opened);
            self.bench.files.look_again();
            self.panels.packs.look_again();
        }
    }

    fn opens_first(&mut self) {
        let Some(document) = &self.bench.document else {
            return;
        };
        let path = document.path().to_owned();

        self.changes_the_project(|opened, project| {
            let inside = std::path::absolute(path).ok().and_then(|path| {
                path.strip_prefix(&opened.folder)
                    .ok()
                    .and_then(Path::to_str)
                    .map(str::to_owned)
            });

            project.opens = inside;
        });
    }

    fn asks_of_the_project(&mut self) {
        let Some(opened) = &self.bench.project else {
            return;
        };

        let read = Opened::at(&opened.folder).map_err(|source| Error::Runtime {
            source: Box::new(source),
        });

        if let Some(opened) = self.bench.tried(read) {
            let lettering = Lettering::among(&self.bench.files, &opened.folder);
            let drafted = Drafted::among(&self.bench.files, &opened.folder, &opened.project);

            self.dialog = Some(Dialog::OfTheProject(Box::new(OfTheProject::of(
                opened.project,
                lettering,
                drafted,
            ))));
        }
    }

    fn standpoint_to_keep_or_go_to(
        &self,
        stage: Option<(&mut Stage, View)>,
    ) -> Option<(Standpoint, View)> {
        if self.bench.plays && !self.sees_by_its_own_eye() {
            self.bench
                .messages
                .say(Level::INFO, SEEN_BY_THE_GAME_NO_PLACE.to_owned());

            return None;
        }

        let (_, view) = stage?;

        self.bench.document.as_ref()?;

        Some((self.panels.viewport.standpoint(&view, &self.bench), view))
    }

    fn asks_what_the_place_is_called(&mut self, stage: Option<(&mut Stage, View)>) {
        if let Some((stands, _)) = self.standpoint_to_keep_or_go_to(stage) {
            self.dialog = Some(Dialog::KeepPlace {
                typed: String::new(),
                stands,
            });
        }
    }

    fn keeps_a_place(&mut self, name: &str, stands: Standpoint) {
        let Some(document) = &self.bench.document else {
            return;
        };

        match self.memory.keeps_a_place(document.path(), name, stands) {
            Ok(()) => {
                self.bench.tried(self.memory.keep());
            }

            Err(unkept) => self.bench.messages.say(Level::WARN, unkept.to_string()),
        }
    }

    fn keeps_the_place_under(&mut self, key: u8, stage: Option<(&mut Stage, View)>) {
        let Some((stands, _)) = self.standpoint_to_keep_or_go_to(stage) else {
            return;
        };
        let Some(document) = &self.bench.document else {
            return;
        };

        match self.memory.keeps_under(document.path(), key, stands) {
            Ok(name) => {
                self.bench.tried(self.memory.keep());
                self.bench
                    .messages
                    .say(Level::INFO, format!("{name} is kept under Alt+{key}"));
            }

            Err(unkept) => self.bench.messages.say(Level::WARN, unkept.to_string()),
        }
    }

    fn goes_to_a_place(
        &mut self,
        stage: Option<(&mut Stage, View)>,
        is_meant: impl Fn(&Vantage) -> bool,
        said: &str,
    ) {
        let Some((_, view)) = self.standpoint_to_keep_or_go_to(stage) else {
            return;
        };
        let Some(document) = &self.bench.document else {
            return;
        };
        let held = self.memory.vantages(document.path());
        let Some(vantage) = held.iter().find(|vantage| is_meant(vantage)) else {
            self.bench
                .messages
                .say(Level::INFO, format!("No place is kept as {said}"));

            return;
        };

        self.panels
            .viewport
            .goes_to_a_standpoint(vantage.stands, &view, &mut self.bench);
    }

    fn adds_a_view(&mut self, view: &View) {
        let (stands, mut seen) = stood_and_seen(view);

        if let Some(named) = self.view_naming_the_table_of(view) {
            seen.table = named.table;
            seen.table_shows = named.table_shows;
        }

        let place = Place {
            roll: 0.0,
            scale: 1.0,
            ..rounded(&Standing::default().place_of(&stands))
        };

        self.bench
            .add("view", Written::default().with(&place).with(&seen));
    }

    fn view_naming_the_table_of(&self, view: &View) -> Option<laurus_scene::View> {
        self.bench
            .document
            .as_ref()?
            .scene()
            .entities
            .values()
            .filter_map(|written| written.part::<laurus_scene::View>())
            .find(|named| !named.table.is_empty() && grading_of(named).tables == view.grade.tables)
    }

    fn answered(&mut self, answer: Answer) {
        self.dialog = None;

        match answer {
            Answer::Never => {}
            Answer::Open(word) => self.goes_to(&self.bench.scene_named(&word)),
            Answer::OpenThis(path) => self.goes_to(&path),

            Answer::New(word) => {
                let path = self.bench.scene_named(&word);
                let begun = begin_a_scene(&path).map_err(|source| Error::Runtime {
                    source: Box::new(source),
                });

                if self.bench.tried(begun).is_some() {
                    self.bench.came_from.clear();
                    self.to_open = Some(path);
                }
            }

            Answer::NewProject(Beginning {
                template,
                name,
                folder,
            }) => {
                let begun =
                    Opened::begun(&folder, &name, template).map_err(|source| Error::Runtime {
                        source: Box::new(source),
                    });

                if self.bench.tried(begun).is_some() {
                    self.goes_to(&folder);
                }
            }

            Answer::NewMod { asked, folder } => self.begins_a_mod(asked, &folder),
            Answer::TheGameIs(sought) => self.is_told_where_the_game_is(sought),
            Answer::PacksTheMod(word) => self.packs_the_mod_into(&word),

            Answer::Export { folder, one_file } => {
                self.exports_into(PathBuf::from(folder), false, one_file);
            }

            Answer::ExportAnyway { into, one_file } => self.exports_into(into, true, one_file),
            Answer::KeepsAPlace { name, stands } => self.keeps_a_place(&name, stands),
            Answer::Records(word) => self.saves_the_recording(Path::new(&word)),
            Answer::Film(asked) => self.films(&asked),

            Answer::CommitsTracking(tracks) => {
                self.bench.asks.push(Ask::CommitTracking(tracks));
            }

            Answer::Mends(message) => {
                self.bench.asks.push(Ask::MendWith {
                    message,
                    tracks: None,
                });
            }

            Answer::MendsTracking { message, tracks } => {
                self.bench.asks.push(Ask::MendWith {
                    message,
                    tracks: Some(tracks),
                });
            }

            Answer::ThrowsAway(files) => self.bench.versions.throws_away(files),
            Answer::ForgetsAside(id) => self.bench.versions.forgets_aside(id),

            Answer::AsksToRename(from) => {
                self.dialog = Some(Dialog::RenameBranch {
                    typed: from.clone(),
                    from,
                });
            }

            Answer::RenamesABranch { from, to } => {
                self.bench.versions.renames_a_branch(from, to);
            }

            Answer::RemovesABranch { name, may_lose } => {
                self.bench.versions.removes_a_branch(name, may_lose);
            }

            Answer::FreesLargeFiles => self.bench.versions.frees_large_files(),
            Answer::Deletes(goes) => self.bench.deletes(&goes),

            Answer::ShowsWhoNames(deleting) => {
                self.panels.findings.shows_who_names(deleting);
                self.brings_up = Some(Pane::Findings);
            }

            Answer::TakesTheLock(lock) => self.bench.versions.takes_the_lock_away(lock),

            Answer::PlaysAnEffectInstead(of) => {
                self.bench.asks.push(Ask::PlayAnEffectInstead(of));
            }

            Answer::Cut { of, grid } => self.bench.asks.push(Ask::Cut { of, grid }),
            Answer::ReplacesAFile { of, by } => self.bench.replaces_a_file(&of, &by),
            Answer::NewBranch(name) => self.bench.versions.makes_a_branch(name),
            Answer::RenamesAClip { file, anew } => self.bench.renames_a_clip_file(&file, &anew),

            Answer::MakesAFile { of, within, named } => {
                self.bench.makes_a_new_file(of, within.as_deref(), &named);
            }

            Answer::TheProjectIs { before, said } => self.says_of_the_project(&before, *said),

            Answer::SaveAs(word) => {
                let path = self.bench.scene_named(&word);
                let saved = self
                    .bench
                    .document
                    .as_mut()
                    .map(|document| document.save_as(&path));

                if let Some(saved) = saved {
                    self.bench.tried(saved);
                }
            }

            Answer::SaveThen(then) => {
                if self.save() {
                    if self.is_saving() {
                        self.after_saving = Some(then);
                    } else {
                        self.asks_after_saving(Some(then));
                    }
                }
            }

            Answer::LoseThen(then) => {
                self.remembers();
                self.bench.document = None;

                let forgotten = self.unsaved.forgets();

                self.bench.tried(forgotten);
                self.bench.asks.push(then);
            }

            Answer::SaveScriptsThen { files, then } => {
                if files.iter().all(|path| self.saves_a_script(path)) {
                    self.bench.asks.push(then);
                }
            }

            Answer::LoseScriptsThen { files, then } => {
                for path in &files {
                    self.bench.scripts.closes(path);
                }

                self.bench.asks.push(then);
            }

            Answer::ReplacesInAll(replacing) => self.replaces_in_all(&replacing),
            Answer::HoldsWhole(file) => self.holds_whole(&file),

            Answer::FollowsElsewhere { follows, then } => {
                self.follows_elsewhere(&follows);
                self.bench.asks.extend(then.map(|then| *then));
            }

            Answer::StaysElsewhere { then } => {
                self.bench.asks.extend(then.map(|then| *then));
            }

            Answer::TakesUp(kept) => {
                let taken = self
                    .bench
                    .document
                    .as_mut()
                    .map(|document| document.takes_up(&kept));

                if let Some(taken) = taken {
                    self.bench.tried(taken);
                }
            }

            Answer::LeavesIt => {
                let forgotten = self.unsaved.forgets();

                self.bench.tried(forgotten);
            }
        }
    }

    fn follows_what_was_written_again(&mut self, stage: &mut Stage) {
        self.follows_what_the_mod_changes();

        let Some(document) = &mut self.bench.document else {
            return;
        };

        stage.is_kept_at(document.path());

        if self.panels.viewport.brushes.are_at_work() {
            return;
        }

        let followed = document.follows_its_own_files();

        if self.bench.tried(followed) == Some(true) {
            self.bench.versions.looks_again();
        }

        let Some(document) = &mut self.bench.document else {
            return;
        };
        let files = stage.take_what_was_written_again();

        if files.is_empty() {
            return;
        }

        self.bench.versions.looks_again();

        match document.follows_its_files(&files) {
            Ok(true) => tracing::info!("the scene follows what was written elsewhere"),
            Ok(false) => {}

            Err(error) => {
                self.bench.tried::<()>(Err(error));
            }
        }

        let followed = self
            .bench
            .document
            .as_mut()
            .map_or(Ok(()), Document::follows_its_clips);

        self.bench.tried(followed);
    }

    fn takes_up_a_stage(&mut self, around: &Around<'_>) {
        let Some(watched) = &around.watched else {
            return;
        };

        if let Some(path) = self.opening.take() {
            self.bench.takes_up(&path, watched.stage);

            let remembered = self
                .bench
                .project
                .as_ref()
                .map_or(path.as_path(), |project| project.folder.as_path());

            self.memory.opens(remembered, SystemTime::now());
            self.bench.tried(self.memory.keep());

            if self.memory.restores_camera()
                && let Some(stood) = self.memory.stood_in(&path)
            {
                self.panels
                    .viewport
                    .stands_where_it_stood(stood, &watched.view, &mut self.bench);
            }

            if let Some(left) = self.bench.tried(self.unsaved.left_of(&path)).flatten() {
                self.unsaved.is_of(&path);
                self.dialog = Some(Dialog::Left(left));
            }
        }
    }

    fn hears_what_is_asked_of_the_game(&mut self, around: &mut Around<'_>) {
        let asked = asked_of_it(&mut around.asked_aloud);
        let Some(watched) = &mut around.watched else {
            return;
        };

        if !self.bench.plays {
            return;
        }

        for request in asked {
            self.is_in_the_game = true;

            match self.together.who_has_the_keys() {
                Some(guest) => guest.is_asked_aloud(request),
                None => is_asked_of_what_is_played(watched.stage, request),
            }
        }
    }

    fn tells(
        &mut self,
        watched: Option<&Watched<'_>>,
        (world_in, points): (Area, f32),
    ) -> Option<Trees> {
        let whole = self.face.take_what_is_told()?;
        let viewport = &self.panels.viewport;
        let guest = self.together.who_has_the_keys();
        let canvas = match self.bench.seats.who_has_the_keys() {
            Some(seat) => seat.canvas,
            None => viewport.canvas,
        };

        let Some((watched, canvas)) = watched
            .filter(|_| self.bench.plays && viewport.is_shown)
            .zip(canvas)
        else {
            self.overheard = Overheard::default();

            return Some(Trees {
                whole,
                within: None,
            });
        };

        let points = f64::from(points);
        let under = Under {
            canvas,
            placed: Placed {
                corner: world_in.at.map(|pixels| f64::from(pixels) * points),
                scale: points,
            },
            has_the_keys: self.is_in_the_game,
        };

        Some(told_under_the_view(
            whole,
            &mut self.overheard,
            guest.map_or(&*watched.stage, |guest| guest.stage()),
            under,
        ))
    }

    fn follows_what_is_kept(&mut self, around: &Around<'_>) {
        let stage = around
            .watched
            .as_ref()
            .map(|watched| &*watched.stage)
            .filter(|stage| {
                self.bench.plays && (stage.looks_back() || stage.stands_still().is_none())
            });
        let chosen = (self.bench.chosen.len() == 1)
            .then(|| self.bench.chosen.first())
            .flatten()
            .filter(|_| stage.is_some());

        self.bench.variables.follows(chosen, stage, around.passed);
    }

    fn follows_shift(&mut self, events: &[Event]) {
        for event in events {
            match event {
                Event::Modified(held) => {
                    self.holds_shift = held.shift;
                    self.holds_control = held.control;
                }

                Event::Focused(false) => {
                    self.holds_shift = false;
                    self.holds_control = false;
                }

                _ => {}
            }
        }
    }

    fn hears_of_the_game(&mut self, events: &[Event], host: Option<&Stage>) {
        let holds_the_pointer = match self.together.who_has_the_keys() {
            Some(guest) => guest.holds_the_pointer(),
            None => self.together.is_anyone_there() && host.is_some_and(Stage::holds_the_pointer),
        };

        if mem::take(&mut self.panels.viewport.asks_to_go_in) && self.bench.plays {
            self.gives_the_keys_to(None);
        }

        for event in events {
            match event {
                Event::Key {
                    key: Key::F5,
                    press: Press::Pressed,
                } => {
                    let asked = match (self.holds_control, self.holds_shift) {
                        (true, true) => Ask::LeadOnByAStep,
                        (true, false) => Ask::HoldOrLetGo,
                        (false, true) => Ask::OneMoreJoins,
                        (false, false) => self.bench.what_playing_asks(),
                    };

                    self.bench.asks.push(asked);
                }

                Event::Key {
                    key: GIVES_THE_KEYS_TO_THE_NEXT,
                    press: Press::Pressed,
                } if self.together.is_anyone_there() => {
                    self.gives_the_keys_to(self.bench.seats.after_the_one_with_the_keys());
                }

                Event::Key {
                    key: Key::Escape,
                    press: Press::Pressed,
                } if self.bench.scripts.is_asked_what_first || self.bench.scripts.is_typed_anew => {
                }

                Event::Key {
                    key: Key::Escape,
                    press: Press::Pressed,
                } if self.bench.looking_back.is_back_or_goes_there()
                    && !self.panels.viewport.is_at_work() =>
                {
                    self.bench.asks.push(Ask::LookBack(Whither::ToTheRun));
                }

                Event::Key {
                    key: Key::Escape,
                    press: Press::Pressed,
                } if self.bench.plays && !self.panels.viewport.is_at_work() => {
                    if self.is_in_the_game {
                        self.is_in_the_game = self.bench.is_the_console_open;
                    } else {
                        self.bench.asks.push(Ask::Stop);
                    }
                }

                Event::PointerButton {
                    press: Press::Pressed,
                    ..
                } if self.bench.plays && !(self.is_in_the_game && holds_the_pointer) => {
                    let viewport = &self.panels.viewport;
                    let is_over_the_host = viewport.is_hovered
                        && (self.is_in_the_game || !viewport.is_taken_by_a_handle());
                    let is_over = seats::is_over(&self.bench.seats);

                    if is_over.is_some() || is_over_the_host {
                        self.gives_the_keys_to(is_over);
                    } else {
                        self.is_in_the_game = false;
                    }
                }

                Event::Focused(false) => self.is_in_the_game = false,
                _ => {}
            }
        }

        self.is_in_the_game &= self.bench.scripts.stood.is_none();
    }

    fn hears_of_files(&mut self, events: &[Event], points_a_pixel: f32) {
        let carried = &mut self.bench.bringing.carried;
        let in_points =
            |at: Position| Pos2::new(at.x as f32 * points_a_pixel, at.y as f32 * points_a_pixel);

        for event in events {
            match event {
                Event::FilesOver { at } => carried.over = Some(in_points(*at)),
                Event::FilesNamed { files } => carried.named.clone_from(files),

                Event::FilesGone => {
                    carried.over = None;
                    carried.named.clear();
                }

                Event::FilesDropped { at, files } => {
                    carried.over = None;
                    carried.named.clear();
                    carried.dropped = Some(Dropped {
                        at: in_points(*at),
                        files: files.clone(),
                    });
                }

                _ => {}
            }
        }
    }

    fn takes_in_files(&mut self) {
        let carried = &mut self.bench.bringing.carried;
        let not_taken = carried
            .refused
            .take()
            .and_then(|refused| NotTaken::where_dropped(&refused));

        if let Some(dropped) = carried.dropped.take() {
            let said =
                "Files are taken by the view, the entities, the Files pane and the file of a part";

            match (not_taken, dropped.files.into_iter().next()) {
                (Some(why), Some(file)) => self.bench.messages.complain(&refused(file, why)),
                _ => self.bench.messages.say(Level::WARN, said.to_owned()),
            }
        }

        let viewport = &self.panels.viewport;

        if !viewport.is_at_work() {
            self.bench
                .takes_in_what_came(|ticket| viewport.still_learns_where(ticket));
        }
    }

    fn drawn(
        &mut self,
        around: &Around<'_>,
        views: &[(String, View)],
    ) -> Result<laurus_platform::Cursor> {
        let sight = around.watched.as_ref().map(|watched| Sight {
            stage: watched.stage,
            view: watched.view,
            stood: self.panels.timeline.stood_before(watched.view),
            found: watched.found.clone(),
            passed: around.passed,
        });

        self.seconds_a_frame +=
            (around.passed.as_secs_f32() - self.seconds_a_frame) * SHARE_OF_THE_LAST_FRAME;

        self.panels
            .costs
            .hears(around.timed, around.culled, around.rays);
        self.panels.graph.hears(around.account);

        if let Some(watched) = &around.watched {
            self.panels
                .profiler
                .hears_of_late(watched.stage.late_frames());
        }

        self.panels.profiler.counts(
            around.gpu,
            around.watched.as_ref().map(|watched| &*watched.stage),
            around.passed,
        );

        let told = Told {
            fraction_of_a_second: self.seconds_a_frame,
            copies: self.bench.bringing.copying(),
            brings: sight
                .as_ref()
                .and_then(|sight| sight.stage.is_bringing())
                .map(str::to_owned),
            missing: sight
                .as_ref()
                .map_or(0, |sight| sight.stage.missing().len()),
            opens_for: around.opens_for,
            room: around.gpu.room(),
        };
        let hears_keys = !self.panels.viewport.is_flying && !self.is_in_the_game;
        let types = self.face.is_typed_in();

        let Self {
            face,
            memory,
            settings,
            docks,
            palette,
            deeds,
            places,
            panels,
            bench,
            dialog,
            is_in_the_game,
            brings_up,
            hub,
            ..
        } = self;
        let mut answer = None;
        let mut steers = None;

        panels.viewport.is_shown = false;
        panels.viewport.beside.clear();
        panels.graph.is_shown = false;
        panels.profiler.is_shown = false;
        panels.costs.is_shown = false;
        panels.git.is_shown = false;
        panels.motion.is_shown = false;
        panels.mind.is_shown = false;
        panels.nodes.is_shown = false;
        panels.nodes.playing.is_out_of_sight();
        panels.story.is_shown = false;
        panels.story.shows_the_scene_in = None;
        panels.timeline.is_shown = false;
        bench.clipping.begins_a_frame();

        let cursor = face.drawn(around, hears_keys, |ui| {
            let is_another = ui.input(|input| {
                input.pointer.any_pressed()
                    || input.key_pressed(Pressed::Tab)
                    || input.key_pressed(Pressed::Enter)
                    || input.events.iter().any(aloud::begins_a_nudge)
                    || !types && input.events.iter().any(begins_a_stroke)
            });

            if is_another {
                bench.another_gesture();
            }

            let is_over_all = palette.is_open() || deeds.is_open() || places.is_open();

            if dialog.is_none() && !settings.open && !is_over_all {
                shortcuts(ui, bench, types);
            }

            bench.files_worked_in.clear();
            bench.changes_worked_in.clear();
            bench.noding.is_worked_in = false;
            bench.storying.is_worked_in = false;
            bench.noding.stops_are_worked_on = false;
            bench.scripts.marks_are_worked_in = false;

            bench
                .dragging
                .begins(ui.ctx(), &bench.bringing.carried, bench.document.as_ref());
            steers = bar(ui, bench, docks, around.framing);
            bench.lets_go_of_what_is_gone();
            status(ui, bench, &told, *is_in_the_game, memory.shows_metrics());
            panels.viewport.is_in_the_game = *is_in_the_game;

            if let Some(hub) = hub {
                hub.show(ui, &mut bench.asks);
            } else {
                docked(
                    ui,
                    docks,
                    Shown {
                        hair: look::hair(ui.ctx()),
                        sheets: Vec::new(),
                        alone: Vec::new(),
                        absent: Vec::new(),
                        places: Vec::new(),
                        room: Room::IconsAndWords,
                        moves_the_focus: aloud::moves_the_focus(ui.ctx()),
                        wanted: None,
                        bench,
                        panels,
                        sight: sight.as_ref(),
                        views,
                    },
                    brings_up.take(),
                );
            }

            if settings.open && dialog.is_none() {
                settings.show(
                    ui.ctx(),
                    memory,
                    sight.as_ref().map(|s| s.stage),
                    around.events,
                );

                if !settings.open {
                    bench.tried(memory.keep());
                }
            }

            if let Some(dialog) = dialog
                && let Some(given) = dialog.show(ui.ctx(), around.events)
            {
                answer = Some(given);
            }

            if dialog.is_none() && !settings.open {
                palette.show(ui.ctx(), bench);
                deeds.show(ui.ctx(), bench);
                places.show(ui.ctx(), bench, memory);
            } else {
                palette.closes();
                deeds.closes();
                places.closes();
            }

            bench.dragging.ends(ui.ctx(), &mut bench.bringing.carried);
        })?;

        if let Some(answer) = answer {
            self.answered(answer);
        }

        self.steers = self.face.take_the_steer().or(steers);

        Ok(cursor)
    }

    fn seen_beside(&self, stage: &Stage, (pixels_a_point, size): (f32, Size)) -> Vec<Beside> {
        let onlookers = self.panels.viewport.beside.iter();

        onlookers
            .map(|onlooker| Beside {
                eye: onlooker.eye,
                view: stage.as_it_is_looked_at(onlooker.view),
                size: pixels_of(onlooker.shown_in, pixels_a_point, size).size,
                effort: Effort {
                    lit: if onlooker.reveals.is_some() {
                        stage.lit()
                    } else {
                        Lit::Rasterized
                    },
                    ..stage.fixed_quality()
                },
                reveals: onlooker.reveals,
                one_frame_in: ONE_FRAME_IN_FOR_A_VIEW_NOT_WORKED_IN,
                rests_after: Some(FRAMES_UNTIL_A_STILL_VIEW_RESTS),
            })
            .collect()
    }

    fn where_whoever_joined_writes(
        &mut self,
        pixels_a_point: f32,
        size: Size,
    ) -> Option<laurus_platform::Writing> {
        let shown_in = self.bench.seats.who_has_the_keys()?.shown_in;

        self.together
            .who_has_the_keys()
            .filter(|_| self.is_in_the_game)?
            .writes_at(pixels_of(shown_in, pixels_a_point, size))
    }

    fn shows_the_world_in(&self, pixels_a_point: f32, size: Size) -> Area {
        if self.panels.viewport.is_shown {
            pixels_of(self.panels.viewport.shown_in, pixels_a_point, size)
        } else {
            Area::whole(Size {
                width: 0,
                height: 0,
            })
        }
    }
}

fn one_who_joined_stands(together: &mut Together, host: &mut Stage) -> bool {
    let Some(joined) = together.standing_mut() else {
        return false;
    };

    joined.advance(Duration::ZERO);

    let is_standing = joined.stands_still().is_some();

    if is_standing {
        host.holds_still(true);
    }

    is_standing
}

fn network_over(stage: &Stage) -> NetworkChosen {
    NetworkChosen::of(|setting| stage.setting(setting))
}

impl Overseer for Editor {
    fn oversees(&mut self, mut around: Around<'_>) -> laurus_runtime::Result<Oversight> {
        around.points_a_pixel /= self.memory.scale();
        self.panels.profiler.hears(around.told.take());

        let preview = self.memory.preview();

        self.bench.display = around.display;
        self.bench.tool_keys = self.memory.tool_keys();
        look::moves(&self.face.context, !self.memory.wants_less_motion());
        self.bench.orbit = [
            preview.sensitivity,
            if preview.inverted {
                -preview.sensitivity
            } else {
                preview.sensitivity
            },
        ];

        let pixels_a_point = 1.0 / around.points_a_pixel;
        let is_passed_to_the_host = |editor: &Self| {
            editor.panels.viewport.is_flying
                || editor.is_in_the_game && editor.together.has_the_keys().is_none()
        };
        let passed_before = is_passed_to_the_host(self);

        self.together
            .lets_go_of_who_left(around.desk.as_deref_mut());

        self.hears_what_is_asked_of_the_game(&mut around);

        self.takes_up_a_stage(&around);
        self.shows_the_hub();
        self.bench.files.follow();
        self.panels
            .files
            .lent(around.gpu, &self.bench.folders.library);
        self.panels.files.pictured().hears(&self.face.context);
        self.hears_of_files(around.events, around.points_a_pixel);

        if let Some(picture) = around.picture_pasted.take()
            && self.bench.noding.is_worked_in
        {
            self.bench.takes_in_a_picture_pasted(&picture);
        }

        if let Some(watched) = &around.watched {
            self.bench.is_the_console_open = self
                .together
                .who_has_the_keys()
                .map_or(&*watched.stage, |guest| guest.stage())
                .is_its_console_open();

            if self.bench.plays {
                self.bench.shows.what_scripts_draw = watched.stage.are_sketches_shown();
            }

            self.sees_whether_the_game_stands(watched.stage);
            self.panels
                .viewport
                .hears_what_was_met(&mut self.bench, watched.stage, &watched.met);
        }

        if let Some(watched) = &mut around.watched {
            self.follows_the_run(watched.stage);
        }

        self.follows_shift(around.events);

        let dialog_listens = self.dialog.as_ref().is_some_and(Dialog::listens);

        if !self.settings.open && !dialog_listens {
            let host = around.watched.as_ref().map(|watched| &*watched.stage);

            self.hears_of_the_game(around.events, host);
        }

        self.bench.lets_go_of_what_is_gone();
        self.finishes_saving();
        self.finishes_exporting();
        self.asks_where_to_save_the_recording();
        self.opens_the_script_from_the_profiler();
        self.finishes_saving_the_recording();
        self.finishes_filming();
        self.follows_the_checking();
        self.looks_through_for_what_is_to_be_replaced();
        self.bench.follows_the_testing();
        self.bench.follows_the_tools();
        self.bench.takes_in_what_was_fetched();
        self.bench.hears_of_what_was_doubled();
        self.bench.follows_scripts_elsewhere();
        self.hears_of_git(around.events, around.passed);

        let views = around
            .watched
            .as_mut()
            .map(|watched| {
                watched
                    .stage
                    .views()
                    .into_iter()
                    .map(|named| (named.name, named.view))
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default();

        if let Some(watched) = &around.watched {
            self.bench.volumes = watched.stage.volumes();

            if !self.bench.plays {
                self.stands = Some(self.panels.timeline.stood_before(watched.view));
            }

            if !watched.stage.looks_back() {
                self.bench.hears_the_faults_of(&watched.stage.game.world);
            }

            self.bench.follows_the_motion(watched.stage, around.passed);
            self.bench.follows_the_clips(watched.stage, around.passed);

            let is_typed_into = mem::take(&mut self.bench.holds_the_timeline);

            if is_typed_into || self.panels.viewport.holds_a_handle() {
                self.panels.timeline.holds_still();
            }

            self.panels.timeline.goes_on(around.passed);

            if let Some(file) = self.bench.scripted_by().map(str::to_owned) {
                self.bench.offered = Offered {
                    variables: watched.stage.variables_of(&file),
                    file,
                };
            }
        }

        if self.dialog.is_none()
            && let Some(document) = &self.bench.document
        {
            let followed = self.unsaved.follows(document, around.passed);

            self.bench.tried(followed);
        }

        if let Some(watched) = &mut around.watched {
            self.bench
                .follows_what_keys_say(watched.stage, (&self.face.context, around.points_a_pixel));
        }

        self.bench.follows_what_effects_offer();
        self.bench.seats = self.together.says(self.bench.seats.network);

        let drawn = self.drawn(&around, &views);
        let cursor = self.bench.tried(drawn).unwrap_or_default();

        self.takes_in_files();
        self.bench.does_what_was_undone();
        self.follows_what_is_kept(&around);

        if let Some(packs) = self
            .bench
            .document
            .as_mut()
            .and_then(Document::take_the_packs_if_changed)
        {
            self.uses_packs(packs);
        }

        if let Some(voices) = self
            .bench
            .document
            .as_mut()
            .and_then(Document::take_the_voices_if_changed)
        {
            self.lists_voices(voices);
        }

        let Around {
            gpu,
            events,
            size,
            passed,
            spells,
            caps,
            wired,
            pads,
            desk,
            mut watched,
            ..
        } = around;

        if let Some(watched) = &mut watched {
            self.follows_what_was_written_again(watched.stage);
        }

        if let Some(watched) = &mut watched {
            let hides = !self.bench.plays && self.portraying.is_none();

            self.hands_the_stages_the_scene(watched.stage, hides);

            let is_bringing = watched.stage.is_bringing().is_some();

            if let Some(then) = self
                .portraying
                .as_mut()
                .and_then(|portraying| portraying.goes_on(is_bringing))
            {
                self.bench.asks.push(then);
            }
        }

        if let Some(watched) = &mut watched
            && self.bench.plays
        {
            watched
                .stage
                .holds_by_hand(&self.panels.viewport.held_by_hand());

            says_what_was_not_led(watched.stage, &self.bench.messages);
        }

        if let Some(watched) = &mut watched {
            let edited = self.bench.chosen.iter().filter(|_| !self.bench.plays);

            watched.stage.looks_into_the_panels_of(edited);
        }

        if let Some(watched) = &mut watched
            && (!self.bench.plays || watched.stage.plays_what_is_edited())
            && let Some(document) = &mut self.bench.document
        {
            for (file, heights) in document.take_what_was_drawn() {
                for stage in self.together.stages() {
                    stage.shapes(&file, &heights);
                }

                watched.stage.shapes(&file, &heights);
            }
        }

        let mut not_shown = Vec::new();

        if let Some(watched) = &mut watched
            && let Some(document) = &mut self.bench.document
        {
            for (file, draft) in document.take_what_is_drafted_of_figures() {
                for stage in self.together.stages() {
                    not_shown.extend(
                        stage
                            .drafts_a_figure(&file, draft.as_ref())
                            .err()
                            .map(|error| (file.clone(), error)),
                    );
                }

                not_shown.extend(
                    watched
                        .stage
                        .drafts_a_figure(&file, draft.as_ref())
                        .err()
                        .map(|error| (file.clone(), error)),
                );
            }

            not_shown.extend(watched.stage.take_draft_faults());

            for (file, draft) in document.take_what_is_drafted() {
                for stage in self.together.stages() {
                    stage.drafts_a_material(&file, draft.clone());
                }

                watched.stage.drafts_a_material(&file, draft);
            }

            for (file, draft) in document.take_what_is_drafted_of_effects() {
                for stage in self.together.stages() {
                    stage.drafts_an_effect(&file, draft.clone());
                }

                watched.stage.drafts_an_effect(&file, draft);
            }

            for (file, draft) in document.take_what_is_drafted_of_stories() {
                for stage in self.together.stages() {
                    stage.drafts_a_story(&file, draft.clone());
                }

                watched.stage.drafts_a_story(&file, draft);
            }

            for (file, draft) in document.take_what_is_drafted_of_casts() {
                for stage in self.together.stages() {
                    stage.drafts_a_cast(&file, draft.clone());
                }

                watched.stage.drafts_a_cast(&file, draft);
            }

            for (file, draft) in document.take_what_is_drafted_of_what_is_shared() {
                for stage in self.together.stages() {
                    stage.drafts_shared_values(&file, draft.clone());
                }

                watched.stage.drafts_shared_values(&file, draft);
            }

            self.bench.shared = watched.stage.shared_values().clone();
        }

        for (file, error) in not_shown {
            self.bench.says_a_figure_is_not_shown(file, error);
        }

        if let Some(watched) = &mut watched {
            let held_over = self
                .bench
                .document
                .as_ref()
                .map(Document::clips_held_over)
                .unwrap_or_default();

            watched.stage.holds_clips(&held_over);

            for stage in self.together.stages() {
                stage.holds_clips(&held_over);
            }

            match self.bench.clipping.shown() {
                Some(alone) => watched.stage.shows_a_clip_alone(alone),

                None => {
                    watched
                        .stage
                        .holds_a_motion_at(self.bench.preview.as_ref().map(|preview| {
                            let looked = &preview.looked;

                            (&looked.of, looked.clip.as_deref(), preview.seconds)
                        }));
                }
            }

            self.panels.motion.tries_on(watched.stage);
            watched
                .stage
                .shows_an_effect_alone(self.panels.nodes.playing.what_is_seen());

            let line = self
                .panels
                .story
                .shows_a_line()
                .then(|| self.bench.is_seen_of_the_story())
                .flatten();

            watched.stage.shows_a_story_as_it_stands(line.as_ref());

            let said = self
                .panels
                .story
                .is_shown
                .then(|| self.bench.is_heard_of_the_story())
                .flatten();

            watched.stage.hears_a_story_as_it_stands(said);
            self.reads_what_is_heard(watched.stage);
            self.panels.timeline.stands_on(watched.stage);
            watched.stage.lets_particles_go(&self.bench.chosen);
            watched
                .stage
                .points_out(pointed_out(&self.bench, 1.0 / around.points_a_pixel));

            if watched.stage.stands_still().is_none()
                && !watched.stage.looks_back()
                && self.together.standing().is_none()
            {
                for wish in watched.stage.take_wishes() {
                    self.grants(&wish, watched.stage);
                }
            }

            if let Some(source) = watched.stage.take_why_it_was_not_saved() {
                self.bench.messages.complain(&Error::Runtime {
                    source: Box::new(source),
                });
            }
        }

        if let Some(watched) = &mut watched {
            let roots = self.bench.where_scripts_are();

            let in_vain = self.together.halts_in_vain();

            self.bench.scripts.stops_the_game_where_marked(
                (watched.stage, in_vain),
                roots.as_ref(),
                self.bench.plays,
            );

            for joined in self.together.stages() {
                joined.halts_at(watched.stage.halts().to_vec());
            }
        }

        for ask in std::mem::take(&mut self.bench.asks) {
            let stage = watched
                .as_mut()
                .map(|watched| (&mut *watched.stage, watched.view));

            self.does(ask, stage);
        }

        if let Some(watched) = &mut watched {
            watched.stage.reveals(self.bench.shows.reveal());

            if let Err(source) = watched
                .stage
                .shows_where_one_walks(self.bench.shows.where_one_walks)
            {
                self.bench.messages.complain(&Error::Runtime {
                    source: Box::new(source),
                });
            }

            watched
                .stage
                .shows_sketches(self.bench.shows.what_scripts_draw);
            watched
                .stage
                .has_chosen(self.bench.foremost.clone().filter(|_| self.bench.plays));
            watched
                .stage
                .hides_its_interface(self.bench.hides_the_interface);
            watched.stage.speaks(self.bench.speaking.spoken_in());
            watched.stage.voiced(self.bench.speaking.heard_in());
            watched.stage.sound_at(self.bench.volumes);
            watched.stage.preview(self.memory.preview());

            let changes = std::mem::take(&mut self.settings.changes);

            for change in &changes {
                watched.stage.adjust(change.clone());
            }

            for stage in self.together.stages() {
                stage.shows_sketches(self.bench.shows.what_scripts_draw);
                stage.hides_its_interface(self.bench.hides_the_interface);
                stage.speaks(self.bench.speaking.spoken_in());
                stage.voiced(self.bench.speaking.heard_in());
                stage.sound_at(self.bench.volumes);
                stage.preview(self.memory.preview());

                for change in &changes {
                    stage.adjust(change.clone());
                }
            }

            let viewport = &mut self.panels.viewport;
            let moved = (viewport.stands_at.take(), viewport.is_flying);

            viewport.stands_at = self.panels.timeline.looks_through(
                (watched.stage, self.bench.plays),
                watched.view,
                moved,
            );
        }

        let to_the_games: Vec<Event> = events
            .iter()
            .filter(|event| {
                !matches!(event, Event::Key { key, .. } if *key == GIVES_THE_KEYS_TO_THE_NEXT)
                    || !self.together.is_anyone_there()
            })
            .cloned()
            .collect();
        let during = During {
            gpu,
            passed,
            spells,
            caps: &caps,
            wired,
            pads,
        };

        self.goes_on_together(
            watched.as_mut(),
            (during, &to_the_games, desk),
            (pixels_a_point, size),
        );

        let passes = is_passed_to_the_host(self);
        let world_in = self.shows_the_world_in(pixels_a_point, size);
        let played_in = self
            .bench
            .seats
            .who_has_the_keys()
            .map_or(world_in, |seat| {
                pixels_of(seat.shown_in, pixels_a_point, size)
            });
        let beside = watched
            .as_ref()
            .map(|watched| self.seen_beside(watched.stage, (pixels_a_point, size)))
            .unwrap_or_default();

        let writes_there = self.where_whoever_joined_writes(pixels_a_point, size);
        let tells = self.tells(watched.as_ref(), (played_in, 1.0 / pixels_a_point));

        Ok(Oversight {
            world_in,
            heard: self.passed.on(
                &to_the_games,
                (passes || passed_before, self.bench.is_the_console_open),
                passed_before && !passes,
            ),
            cursor,
            lets_the_game_draw_the_pointer: passes
                && self.is_in_the_game
                && cursor == Cursor::Arrow,
            stands_at: self.panels.viewport.stands_at.take(),
            beside,
            lets_the_pointer_go: !passes,
            plays_another: self.together.plays_another(self.is_in_the_game),
            asks_what_is_at: self.panels.viewport.asks_what_is_at(pixels_a_point),
            asks_what_is_met: self.panels.viewport.asks_what_is_met(),
            asks_for_an_account: self.panels.graph.is_shown,
            asks_for_rays: self.panels.costs.is_shown,
            asks_for_spans: self.panels.profiler.asks_for_spans(),
            asks_for_a_snapshot: mem::take(&mut self.snaps),
            looks_through_the_game: mem::take(&mut self.looks_through_the_game),
            peeks_at: self.panels.graph.peeks_at(),
            copies: self.face.take_what_was_copied(),
            selects: self.face.take_what_was_selected(),
            asks_to_paste: self.face.takes_the_wish_to_paste(),
            asks_to_paste_the_selection: self.face.takes_the_wish_to_paste_the_selection(),
            writes_at: self.face.writes_at().or(writes_there),
            steers: self.steers.take(),
            tells,
        })
    }

    fn overlay(&self) -> Option<Overlay<'_>> {
        self.face.overlay()
    }

    fn overlays_beneath_it(&self) -> Vec<Overlay<'_>> {
        self.together.overlays()
    }

    fn glances(&self, since_the_last: Duration) -> Vec<Glance<'_>> {
        self.together.glances(since_the_last)
    }

    fn tells_itself(&self) -> bool {
        true
    }
}

fn docked(ui: &mut Ui, docks: &mut Docks, mut shown: Shown<'_, '_>, brings_up: Option<Pane>) {
    aloud::panes_are_seen_anew(ui.ctx());

    let whole = ui.available_rect_before_wrap();
    let within = whole.shrink2(vec2(look::GUTTER, 0.0));
    let size = within.size();

    shown.bench.scripts.is_open |= brings_up == Some(Pane::Scripts);
    shown.bench.scripts.is_typed_in = false;
    shown.bench.scripts.is_typed_anew = false;

    if let Some(asked) = brings_up {
        docks.brings_up(asked, size);
    }

    docks.settles(size, shown.bench.scripts.is_open);

    if let Some(asked) = brings_up {
        docks.shows(asked, size);
    }

    shown.bench.divided = *docks.views();

    for margin in [
        whole.with_max_x(within.left()),
        whole.with_min_x(within.right()),
    ] {
        ui.painter().rect_filled(margin, 0.0, look::UNDER_ALL);
    }

    let now = docks.now();

    docks.dock(size).simplify(&simplified());

    let widened = docks.widens_the_sides(size);
    let dock = docks.dock(size);

    shown.sheets = sheets(dock);
    shown.alone = views_alone(dock);
    shown.absent = absent(dock);

    if aloud::is_read(ui.ctx()) {
        shown.places = places(dock);
    }

    let under_the_panes = ui.painter().add(Shape::Noop);

    ui.scope_builder(
        UiBuilder::new().max_rect(within).id_salt(now.word()),
        |ui| {
            dock.ui(&mut shown, ui);
        },
    );

    shown.panels.lends_the_scene_to_the_story();

    if !shown.panels.viewport.is_shown {
        ui.painter().set(
            under_the_panes,
            Shape::rect_filled(within, 0.0, look::UNDER_ALL),
        );
    }

    docks.views().worked_in = shown.bench.divided.worked_in;

    match shown.wanted {
        Some(Wanted::Shown { pane, among }) => docks.shows_among(pane, among),
        Some(Wanted::Hidden(pane)) => docks.hides(pane),
        Some(Wanted::Carried { pane, by }) => docks.carries(pane, by),
        None => {}
    }

    docks.gives_the_widths_back(widened);
}

#[cfg(test)]
pub mod tests;
#[cfg(test)]
mod versioned {
    mod tests;
}
