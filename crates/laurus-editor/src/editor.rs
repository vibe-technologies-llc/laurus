use std::{
    mem,
    path::{Path, PathBuf},
    time::{Duration, SystemTime},
};

use egui::{
    Align, Button, Event as Heard, Frame, Key as Pressed, Layout, Margin, Modifiers, Panel, Pos2,
    Rect, RichText, Sense, Slider, Ui, UiBuilder, pos2, vec2,
};
use egui_tiles::Tile;
use laurus_core::span;
use laurus_git::Tracks;
use laurus_platform::{Button as PointerButton, Event, Framing, Key, Position, Press, Size, Steer};
use laurus_render::{Account, Area, Aspect, Overlay, Room, View};
use laurus_runtime::{
    Around, Crashes, Folders, Game, Language, Lookout, Opened, Overseer, Oversight, Snapshot,
    Stage, Template, Volumes, Wish, begin_a_scene, scene_asked_for, settings::Page,
};
use laurus_scene::{Id, Kind, Place, Project, Standing, Written};
use tracing::Level;

use crate::{
    asked::Stands,
    bench::{Ask, Bench, Offered},
    bringing::{Copying, Dropped, NotTaken, refused},
    camera::{rounded, stood_and_seen},
    decorations,
    dialog::{Answer, Beginning, Dialog},
    dock::{Pane, Panels, Shown, laid_out},
    document::{Document, Toward},
    error::{Error, Result},
    face::{Face, pixels_of},
    glyph::Icon,
    handles::Tool,
    hub::{Album, Hub},
    keys::OfTheProject,
    layout,
    log::Messages,
    look,
    memory::Memory,
    panels::{
        free::sized,
        graph::shown_as,
        shaping as brushes, tiling as tiles,
        viewport::{Sight, pointed_out},
    },
    settings::{Settings, TOOLS},
    shaping::Wielded,
    tiling::tiles_are_chosen,
    unsaved::Unsaved,
    versions::Done,
};

const SHARE_OF_THE_LAST_FRAME: f32 = 0.05;

#[derive(Default)]
struct Passed {
    keys: Vec<Key>,
    buttons: Vec<PointerButton>,
}

struct Told {
    fraction_of_a_second: f32,
    copies: Option<Copying>,
    brings: Option<String>,
    missing: usize,
    opens_for: Option<Duration>,
    room: Room,
}

pub struct Editor {
    face: Face,
    dock: Option<egui_tiles::Tree<Pane>>,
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
    stood_before_the_game: Option<View>,
    passed: Passed,
    seconds_a_frame: f32,
    brings_up: Option<Pane>,
    after_saving: Option<Ask>,
    steers: Option<Steer>,
    hub: Option<Hub>,
    album: Album,
    snaps: bool,
    snapshot_of: Option<PathBuf>,
    closes: bool,
}

impl Passed {
    fn on(&mut self, events: &[Event], passes: bool, ends: bool) -> Vec<Event> {
        let mut heard = Vec::new();

        for event in events {
            let is_passed = match event {
                Event::Focused(_) | Event::Resized { .. } => true,

                Event::Key {
                    key: Key::Escape | Key::F5,
                    ..
                } => false,

                Event::Key {
                    key,
                    press: Press::Pressed,
                } if passes => {
                    self.keys.push(*key);

                    true
                }

                Event::PointerButton {
                    button,
                    press: Press::Pressed,
                } if passes => {
                    self.buttons.push(*button);

                    true
                }

                _ => passes,
            };

            if is_passed {
                heard.push(event.clone());
            }
        }

        if ends {
            heard.extend(self.keys.drain(..).map(|key| Event::Key {
                key,
                press: Press::Released,
            }));
            heard.extend(self.buttons.drain(..).map(|button| Event::PointerButton {
                button,
                press: Press::Released,
            }));
        }

        heard
    }
}

impl Editor {
    pub fn new(messages: Messages, folders: Folders) -> Self {
        Self {
            face: Face::default(),
            dock: None,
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
            stood_before_the_game: None,
            passed: Passed::default(),
            seconds_a_frame: 0.0,
            brings_up: None,
            after_saving: None,
            steers: None,
            hub: None,
            album: Album::default(),
            snaps: false,
            snapshot_of: None,
            closes: false,
        }
    }

    pub fn remembering(mut self) -> Self {
        self.memory = self
            .bench
            .tried(Memory::within(&self.bench.folders.settings))
            .unwrap_or_default();
        self.unsaved = Unsaved::within(&self.bench.folders.settings);
        self.album = Album::within(&self.bench.folders.settings);

        if let Some(panes) = self.memory.panes().and_then(layout::read) {
            self.dock = Some(panes);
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
        self.bench.puts_away();
        self.panels.viewport.forgets();
        self.opening = Some(path.to_owned());
        self.is_in_the_game = false;
        self.hub = None;
    }

    fn remembers(&mut self) {
        if let Some(document) = &self.bench.document
            && let Some(view) = self.stands
        {
            self.memory
                .stands(document.path(), view.position, view.toward);
        }

        let kept = self
            .dock
            .as_ref()
            .map(|dock| self.panels.where_written.as_it_is_kept(dock));

        if let Some(panes) = kept.as_ref().and_then(layout::written) {
            self.memory.panes_are(panes);
        }

        self.bench.tried(self.memory.keep());
    }

    pub fn scene_to_open(&self, asked_for: &Path) -> Result<PathBuf> {
        let last = Opened::is_at(asked_for)
            .then(|| self.memory.last_within(asked_for))
            .flatten();

        match last {
            Some(scene) => Ok(scene.to_owned()),
            None => scene_asked_for(asked_for).map_err(|source| Error::Runtime { source }),
        }
    }

    pub fn is_picturing(&self) -> bool {
        self.panels.files.is_picturing() || self.is_fetching()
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

    pub const fn shows(&mut self, aspect: Option<Aspect>) {
        self.bench.reveals = aspect;
    }

    pub const fn brings_up(&mut self, pane: Option<Pane>) {
        self.brings_up = pane;
    }

    pub fn is_asked_first(&mut self, stands: &Stands) {
        if stands.plays {
            self.bench.asks.push(Ask::Play);
        }

        if stands.project {
            self.bench.asks.push(Ask::OfTheProject);
        }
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
        let Some(project) = self.snapshot_of.take() else {
            return;
        };

        let kept = self.album.keeps(&project, snapshot);

        self.bench.tried(kept);
        self.hub = None;
    }

    fn snapshot_of_the_project(&mut self) {
        let project = self
            .bench
            .project
            .as_ref()
            .filter(|_| self.bench.document.is_some() && !self.bench.plays);

        if let Some(project) = project {
            self.snapshot_of = Some(project.folder.clone());
            self.snaps = true;
        }
    }

    fn closes_the_project(&mut self) {
        self.snapshot_of_the_project();
        self.remembers();
        self.bench.puts_away();
        self.bench.project = None;
        self.panels.viewport.forgets();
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
            self.hub = Some(Hub::of(self.memory.opened(), &self.album, &self.bench));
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
                self.bench.messages.complain(&Error::Runtime { source });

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
        let known = Id::new(word).filter(|id| {
            self.bench
                .document
                .as_ref()
                .is_some_and(|document| document.scene().entities.contains_key(id))
        });

        let Some(id) = known else {
            return Err(Error::NoSuchEntity {
                word: word.to_owned(),
            });
        };

        self.bench.choose(&id, false);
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
        } else if !is_saving {
            self.bench.versions.looks_again();

            if let Some(then) = self.after_saving.take() {
                self.bench.asks.push(then);
            }
        }
    }

    fn is_saving(&self) -> bool {
        self.bench
            .document
            .as_ref()
            .is_some_and(Document::is_saving)
    }

    fn save(&mut self) -> bool {
        let saved = self.bench.document.as_mut().map(|document| document.save());
        let is_saved = saved.is_some_and(|saved| self.bench.tried(saved).is_some());

        if is_saved {
            self.snapshot_of_the_project();
        }

        is_saved
    }

    fn exports_into(&mut self, into: PathBuf) {
        let Some(project) = self
            .bench
            .project
            .as_ref()
            .map(|opened| opened.folder.clone())
        else {
            return;
        };

        let folders = self.bench.folders.clone();
        let begun = self.bench.exporting.begins(project, into, folders);

        self.bench.tried(begun);
    }

    fn finishes_exporting(&mut self) {
        let Some(finished) = self.bench.exporting.finishes() else {
            return;
        };

        let Some(exported) = self.bench.tried(finished.outcome) else {
            return;
        };

        for file in &exported.missing {
            self.bench.messages.say(
                Level::WARN,
                format!("{file} is asked for and was not found, and is not in the export"),
            );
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
    }

    fn does(&mut self, ask: Ask, stage: Option<(&mut Stage, View)>) {
        match ask {
            Ask::MakeAPrefab { of, into } => {
                let stage = stage.as_ref().map(|(stage, _)| &**stage);

                self.bench.makes_a_prefab(&of, into.as_deref(), stage);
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
                if self.unless_unsaved(Ask::Close) && self.unless_scripts_unsaved(None, Ask::Close)
                {
                    self.closes_the_project();
                    self.bench.scripts.closes_all();
                }
            }

            Ask::TakeOff(folder) => self.takes_off(&folder),

            Ask::Export => {
                if self.unless_unsaved(Ask::Export) {
                    self.dialog = Some(Dialog::Export {
                        typed: String::new(),
                    });
                }
            }

            Ask::Paste => self.face.asks_to_paste = true,
            Ask::OpenFirst => self.opens_first(),
            Ask::OfTheProject => self.asks_of_the_project(),

            Ask::ReloadBindings => {
                if let Some((stage, _)) = stage {
                    self.bench.tried(
                        stage
                            .reload_bindings()
                            .map_err(|source| Error::Runtime { source }),
                    );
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

            Ask::SaveScript => {
                let front = self.bench.scripts.front().map(|tab| tab.path.clone());

                if let Some(path) = front {
                    self.saves_a_script(&path);
                }
            }

            Ask::CloseScript(path) => {
                if self.unless_scripts_unsaved(Some(&path), Ask::CloseScript(path.clone())) {
                    self.bench.scripts.closes(&path);
                }
            }

            Ask::Leave => {
                self.leaves = self.unless_unsaved(Ask::Leave)
                    && self.unless_scripts_unsaved(None, Ask::Leave);

                if self.leaves {
                    self.snapshot_of_the_project();
                    self.remembers();
                }
            }

            Ask::Settings => self.settings.open = true,
            Ask::PanesPutBack => self.dock = None,

            Ask::Save => {
                self.save();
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

            Ask::Stop => {
                if let Some((stage, _)) = stage {
                    stage.stop();
                    self.bench.plays = false;
                    self.is_in_the_game = false;
                    self.panels.viewport.stands_at = self.stood_before_the_game.take();
                }
            }

            Ask::Frame => {
                if let Some((stage, view)) = stage {
                    self.panels
                        .viewport
                        .frames(stage, &view, &self.bench.chosen);
                }
            }

            Ask::StandAt(view) => self.panels.viewport.stands_at = Some(view),

            Ask::ViewFromHere => {
                if let Some((_, view)) = stage {
                    self.adds_a_view(&view);
                }
            }

            Ask::MakeARepository => self.bench.versions.makes_a_repository(),

            Ask::NewBranch => {
                self.dialog = Some(Dialog::NewBranch {
                    typed: String::new(),
                });
            }

            Ask::Commit => {
                if self.unless_unsaved(Ask::Commit)
                    && let Some(look) = &self.bench.versions.look
                {
                    let heavy = self.panels.git.heavy_to_commit(look);

                    if heavy.is_empty() {
                        self.commits_tracking(Vec::new());
                    } else {
                        self.dialog = Some(Dialog::Heavy { files: heavy });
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

                    let level = if matches!(done, Done::Lacking { .. }) {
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

    fn grants(&mut self, wish: &Wish, stage: &mut Stage) {
        let mut game = Game::default();

        game.has_the_players_of(&stage.game);

        let granted = match wish {
            Wish::FillTheScreen { .. } => return,

            Wish::OpenSettings => {
                self.settings.open = true;

                return;
            }

            Wish::Leave => {
                self.bench.asks.push(Ask::Stop);

                return;
            }

            Wish::StartOver => stage.start_over(game),
            Wish::GoTo { scene } => stage.go_to(scene, game),
            Wish::Save { slot, by } => stage.save(slot, Some(*by)),
            Wish::Load { slot, .. } => stage.load(slot, game),
        };
        let granted = granted.map_err(|source| Error::Runtime { source });

        if self.bench.tried(granted).is_none() {
            stage.says_it_could_not(wish);
        }
    }

    fn plays(&mut self, stage: &mut Stage, view: View) {
        if let Some(document) = &self.bench.document {
            stage.game.world.insert_resource(document.prefabs().clone());
        }

        let played = stage
            .play(Game::default())
            .map_err(|source| Error::Runtime { source });

        if self.bench.tried(played).is_some() {
            self.bench.plays = true;
            self.is_in_the_game = true;
            self.stood_before_the_game = Some(self.panels.timeline.stood_before(view));
        }
    }

    fn goes_to(&mut self, path: &Path) {
        if let Some(scene) = self.bench.tried(self.scene_to_open(path)) {
            self.snapshot_of_the_project();
            self.to_open = Some(scene);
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

        let changed = Opened::at(&opened.folder).and_then(|mut opened| {
            let mut project = opened.project.clone();

            changes(&opened, &mut project);
            opened.project = project;
            opened.save()?;

            Ok(opened)
        });
        let changed = changed.map_err(|source| Error::Runtime { source });

        if let Some(opened) = self.bench.tried(changed) {
            self.bench.project = Some(opened);
            self.bench.asks.push(Ask::ReloadBindings);
        }
    }

    fn uses_packs(&mut self, packs: Vec<String>) {
        let Some(opened) = &self.bench.project else {
            return;
        };

        let used = Opened::at(&opened.folder)
            .and_then(|mut opened| opened.uses_packs(packs).map(|()| opened))
            .map_err(|source| Error::Runtime { source });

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

        let read = Opened::at(&opened.folder).map_err(|source| Error::Runtime { source });

        if let Some(opened) = self.bench.tried(read) {
            self.dialog = Some(Dialog::OfTheProject(Box::new(OfTheProject::of(
                opened.project,
            ))));
        }
    }

    fn adds_a_view(&mut self, view: &View) {
        let (stands, seen) = stood_and_seen(view);
        let place = Place {
            roll: 0.0,
            scale: 1.0,
            ..rounded(&Standing::default().place_of(&stands))
        };

        self.bench
            .add("view", Written::default().with(&place).with(&seen));
    }

    fn answered(&mut self, answer: Answer) {
        self.dialog = None;

        match answer {
            Answer::Never => {}
            Answer::Open(word) => self.goes_to(&self.bench.scene_named(&word)),
            Answer::OpenThis(path) => self.goes_to(&path),

            Answer::New(word) => {
                let path = self.bench.scene_named(&word);
                let begun = begin_a_scene(&path).map_err(|source| Error::Runtime { source });

                if self.bench.tried(begun).is_some() {
                    self.to_open = Some(path);
                }
            }

            Answer::NewProject(Beginning {
                template,
                name,
                folder,
            }) => {
                let begun = Opened::begun(&folder, &name, template)
                    .map_err(|source| Error::Runtime { source });

                if self.bench.tried(begun).is_some() {
                    self.goes_to(&folder);
                }
            }

            Answer::Export(folder) => self.exports_into(PathBuf::from(folder)),

            Answer::CommitsTracking(tracks) => {
                self.bench.asks.push(Ask::CommitTracking(tracks));
            }

            Answer::NewBranch(name) => self.bench.versions.makes_a_branch(name),

            Answer::TheProjectIs(said) => {
                self.changes_the_project(|_, project| *project = *said);
            }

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
                        self.bench.asks.push(then);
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
        let Some(document) = &mut self.bench.document else {
            return;
        };

        stage.is_kept_at(document.path());

        if self.panels.viewport.brushes.are_at_work() {
            return;
        }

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
                self.panels.viewport.stands_at = Some(View {
                    position: stood.at,
                    toward: stood.toward,
                    up: glam::Vec3::Y,
                    ..watched.view
                });
            }

            if let Some(left) = self.bench.tried(self.unsaved.left_of(&path)).flatten() {
                self.unsaved.is_of(&path);
                self.dialog = Some(Dialog::Left(left));
            }
        }
    }

    fn hears_of_the_game(&mut self, events: &[Event]) {
        for event in events {
            match event {
                Event::Key {
                    key: Key::F5,
                    press: Press::Pressed,
                } => self.bench.asks.push(if self.bench.plays {
                    Ask::Stop
                } else {
                    Ask::Play
                }),

                Event::Key {
                    key: Key::Escape,
                    press: Press::Pressed,
                } if self.bench.plays => {
                    if self.is_in_the_game {
                        self.is_in_the_game = false;
                    } else {
                        self.bench.asks.push(Ask::Stop);
                    }
                }

                Event::PointerButton {
                    press: Press::Pressed,
                    ..
                } if self.bench.plays => self.is_in_the_game = self.panels.viewport.is_hovered,

                Event::Focused(false) => self.is_in_the_game = false,
                _ => {}
            }
        }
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
            let said = if self.bench.plays {
                "Files are taken once the game is stopped"
            } else {
                "Files are taken by the view, the entities, the Files pane and the file of a part"
            };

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
            found: watched.found.clone(),
            passed: around.passed,
        });

        self.seconds_a_frame +=
            (around.passed.as_secs_f32() - self.seconds_a_frame) * SHARE_OF_THE_LAST_FRAME;

        self.panels
            .costs
            .hears(around.timed, around.culled, around.rays);
        self.panels.graph.hears(around.account);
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
        let types = self.face.wants_the_keyboard();

        let Self {
            face,
            memory,
            settings,
            dock,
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
        panels.graph.is_shown = false;
        panels.profiler.is_shown = false;
        panels.costs.is_shown = false;
        panels.git.is_shown = false;
        panels.motion.is_shown = false;
        panels.timeline.is_shown = false;

        let cursor = face.drawn(around, hears_keys, |ui| {
            let is_another = ui.input(|input| {
                input.pointer.any_pressed()
                    || input.key_pressed(Pressed::Tab)
                    || input.key_pressed(Pressed::Enter)
            });

            if is_another {
                bench.another_gesture();
            }

            if dialog.is_none() && !settings.open {
                shortcuts(ui, bench, types);
            }

            bench
                .dragging
                .begins(ui.ctx(), &bench.bringing.carried, bench.document.as_ref());
            steers = menu(ui, bench, around.framing);
            bench.lets_go_of_what_is_gone();
            status(ui, bench, &told, *is_in_the_game, memory.shows_metrics());

            if let Some(hub) = hub {
                hub.show(ui, &mut bench.asks);
            } else {
                let dock = dock.get_or_insert_with(|| laid_out(ui.available_size()));

                bench.scripts.is_open |= *brings_up == Some(Pane::Scripts);
                bench.scripts.is_typed_in = false;
                panels.where_written.settles(dock, bench.scripts.is_open);

                if let Some(asked) = brings_up.take() {
                    dock.make_active(|_, tile| matches!(tile, Tile::Pane(pane) if *pane == asked));
                }

                dock.ui(
                    &mut Shown {
                        bench,
                        panels,
                        sight: sight.as_ref(),
                        views,
                        hair: look::hair(ui.ctx()),
                        is_folded: false,
                        has_room_for_icons: true,
                    },
                    ui,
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

            bench.dragging.ends(ui.ctx(), &mut bench.bringing.carried);
        })?;

        if let Some(answer) = answer {
            self.answered(answer);
        }

        self.steers = self.face.take_the_steer().or(steers);

        Ok(cursor)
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

impl Overseer for Editor {
    fn oversees(&mut self, mut around: Around<'_>) -> laurus_runtime::Result<Oversight> {
        around.points_a_pixel /= self.memory.scale();
        self.panels.profiler.hears(around.told.take());

        let preview = self.memory.preview();

        self.bench.display = around.display;
        self.bench.tool_keys = self.memory.tool_keys();
        self.bench.orbit = [
            preview.sensitivity,
            if preview.inverted {
                -preview.sensitivity
            } else {
                preview.sensitivity
            },
        ];

        let pixels_a_point = 1.0 / around.points_a_pixel;
        let passed_before = self.panels.viewport.is_flying || self.is_in_the_game;

        self.takes_up_a_stage(&around);
        self.shows_the_hub();
        self.bench.files.follow();
        self.panels
            .files
            .lent(around.gpu, &self.bench.folders.library);
        self.hears_of_files(around.events, around.points_a_pixel);

        let dialog_listens = self.dialog.as_ref().is_some_and(Dialog::listens);

        if !self.settings.open && !dialog_listens {
            self.hears_of_the_game(around.events);
        }

        self.bench.lets_go_of_what_is_gone();
        self.finishes_saving();
        self.finishes_exporting();
        self.bench.takes_in_what_was_fetched();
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

            self.bench.hears_the_faults_of(&watched.stage.game.world);
            self.bench.follows_the_motion(watched.stage, around.passed);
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

        let drawn = self.drawn(&around, &views);
        let cursor = self.bench.tried(drawn).unwrap_or_default();

        self.takes_in_files();
        self.bench.moves_what_was_undone();

        if let Some(packs) = self
            .bench
            .document
            .as_mut()
            .and_then(Document::take_the_packs_if_changed)
        {
            self.uses_packs(packs);
        }

        let Around {
            events,
            size,
            mut watched,
            ..
        } = around;

        if let Some(watched) = &mut watched {
            self.follows_what_was_written_again(watched.stage);
        }

        if let Some(watched) = &mut watched
            && let Some(document) = &mut self.bench.document
            && let Some(changed) = document.take_what_changed()
        {
            let _changing = span("change the scene");
            let followed = watched
                .stage
                .change(document.scene(), &changed.entities, changed.whole)
                .map_err(|source| Error::Runtime { source });

            self.bench.tried(followed);
        }

        if let Some(watched) = &mut watched
            && !self.bench.plays
            && let Some(document) = &mut self.bench.document
        {
            for (file, heights) in document.take_what_was_drawn() {
                watched.stage.shapes(&file, &heights);
            }
        }

        if let Some(watched) = &mut watched {
            watched.stage.holds_a_motion_at(
                self.bench
                    .preview
                    .as_ref()
                    .map(|preview| (&preview.of, preview.seconds)),
            );

            self.panels.motion.tries_on(watched.stage);
            self.panels.timeline.stands_on(watched.stage);
            watched.stage.lets_particles_go(&self.bench.chosen);
            watched
                .stage
                .points_out(pointed_out(&self.bench, 1.0 / around.points_a_pixel));

            for wish in watched.stage.take_wishes() {
                self.grants(&wish, watched.stage);
            }

            if let Some(source) = watched.stage.take_why_it_was_not_saved() {
                self.bench.messages.complain(&Error::Runtime { source });
            }
        }

        for ask in std::mem::take(&mut self.bench.asks) {
            let stage = watched
                .as_mut()
                .map(|watched| (&mut *watched.stage, watched.view));

            self.does(ask, stage);
        }

        if let Some(watched) = &mut watched {
            watched.stage.reveals(self.bench.reveal());
            watched
                .stage
                .hides_its_interface(self.bench.hides_the_interface);
            watched.stage.speaks(self.bench.speaking.spoken_in());
            watched.stage.sound_at(self.bench.volumes);
            watched.stage.preview(self.memory.preview());

            for change in self.settings.changes.drain(..) {
                watched.stage.adjust(change);
            }

            let viewport = &mut self.panels.viewport;
            let moved = (viewport.stands_at.take(), viewport.is_flying);

            viewport.stands_at = self.panels.timeline.looks_through(
                (watched.stage, self.bench.plays),
                watched.view,
                moved,
            );
        }

        let passes = self.panels.viewport.is_flying || self.is_in_the_game;
        let world_in = self.shows_the_world_in(pixels_a_point, size);

        Ok(Oversight {
            world_in,
            heard: self
                .passed
                .on(events, passes || passed_before, passed_before && !passes),
            cursor,
            stands_at: self.panels.viewport.stands_at.take(),
            lets_the_pointer_go: !passes,
            asks_what_is_at: self.panels.viewport.asks_what_is_at(pixels_a_point),
            asks_for_an_account: self.panels.graph.is_shown,
            asks_for_rays: self.panels.costs.is_shown,
            asks_for_spans: self.panels.profiler.asks_for_spans(),
            asks_for_a_snapshot: mem::take(&mut self.snaps),
            peeks_at: self.panels.graph.peeks_at(),
            copies: self.face.take_what_was_copied(),
            selects: self.face.take_what_was_selected(),
            asks_to_paste: self.face.takes_the_wish_to_paste(),
            asks_to_paste_the_selection: self.face.takes_the_wish_to_paste_the_selection(),
            writes_at: self.face.writes_at(),
            steers: self.steers.take(),
        })
    }

    fn overlay(&self) -> Option<Overlay<'_>> {
        self.face.overlay()
    }
}

fn shortcuts(ui: &Ui, bench: &mut Bench, types: bool) {
    const REDOES: [(Modifiers, Pressed); 2] = [
        (Modifiers::COMMAND.plus(Modifiers::SHIFT), Pressed::Z),
        (Modifiers::COMMAND, Pressed::Y),
    ];
    const ASKED_WITH_CONTROL: [(Pressed, Ask); 2] =
        [(Pressed::O, Ask::Open), (Pressed::N, Ask::New)];

    let pressed = |held, key| ui.input_mut(|input| input.consume_key(held, key));

    if pressed(Modifiers::COMMAND, Pressed::Comma) {
        bench.asks.push(Ask::Settings);
    }

    if pressed(Modifiers::COMMAND.plus(Modifiers::SHIFT), Pressed::S) {
        bench.asks.push(Ask::SaveAs);
    }

    if pressed(Modifiers::COMMAND, Pressed::S) {
        bench.asks.push(if bench.scripts.is_typed_in {
            Ask::SaveScript
        } else {
            Ask::Save
        });
    }

    for (key, ask) in ASKED_WITH_CONTROL {
        if pressed(Modifiers::COMMAND, key) {
            bench.asks.push(ask);
        }
    }

    if types {
        return;
    }

    for (held, key) in REDOES {
        if pressed(held, key)
            && let Some(document) = &mut bench.document
        {
            document.redo();
        }
    }

    if pressed(Modifiers::COMMAND, Pressed::Z)
        && let Some(document) = &mut bench.document
    {
        document.undo();
    }

    if bench.plays {
        return;
    }

    let handed = ui.input(|input| {
        input
            .events
            .iter()
            .filter(|event| matches!(event, Heard::Copy | Heard::Cut | Heard::Paste(_)))
            .cloned()
            .collect::<Vec<_>>()
    });

    for event in handed {
        match event {
            Heard::Cut => bench.cut_the_chosen(ui.ctx()),
            Heard::Paste(text) => bench.paste(&text),

            _ => {
                bench.copy_the_chosen(ui.ctx());
            }
        }
    }

    if pressed(Modifiers::COMMAND, Pressed::D) {
        bench.duplicate_the_chosen();
    }

    for (key, toward) in [
        (Pressed::ArrowUp, Toward::TheFirst),
        (Pressed::ArrowDown, Toward::TheLast),
    ] {
        if pressed(Modifiers::ALT, key) {
            bench.moves_the_chosen(toward);
        }
    }

    if pressed(Modifiers::NONE, Pressed::Delete) && !bench.removes_the_chosen_key() {
        bench.delete_the_chosen();
    }

    if pressed(Modifiers::NONE, Pressed::F) {
        bench.asks.push(Ask::Frame);
    }

    if pressed(Modifiers::NONE, Pressed::X) {
        bench.in_its_own_axes = !bench.in_its_own_axes;
    }

    if bench.tool == Tool::Shape && tiles_are_chosen(bench) {
        tiles::shortcuts(bench, |key| pressed(Modifiers::NONE, key));
    } else if bench.tool == Tool::Shape {
        brushes::shortcuts(bench, |key, with_shift| {
            let held = if with_shift {
                Modifiers::SHIFT
            } else {
                Modifiers::NONE
            };

            pressed(held, key)
        });
    }

    for ((_, tool, ..), key) in TOOLS.into_iter().zip(bench.tool_keys) {
        if pressed(Modifiers::NONE, key) {
            bench.tool = tool;
        }
    }
}

fn bar() -> Frame {
    Frame::new()
        .fill(look::WINDOW)
        .inner_margin(Margin::symmetric(look::PAD as i8, 0))
}

fn menu(ui: &mut Ui, bench: &mut Bench, framing: Framing) -> Option<Steer> {
    const PLAY: egui::Vec2 = vec2(72.0, look::SECTION);

    let draws_its_own = framing.draws_its_own();
    let mut steers = None;

    let shown = Panel::top("menu")
        .exact_size(look::BAR)
        .frame(bar())
        .show(ui, |ui| {
            let whole = ui.max_rect();
            let bar = whole.expand2(vec2(look::PAD, 0.0));

            let named_up_to = if draws_its_own {
                bar.right() - decorations::width_of_the_controls(framing) - look::SPACE
            } else {
                whole.right()
            };

            if draws_its_own {
                steers = decorations::moved_by(ui, bar, framing);
            }

            ui.horizontal_centered(|ui| {
                ui.spacing_mut().item_spacing.x = look::TIGHT;

                look::flat(ui, |ui| {
                    scene_menu(ui, bench);
                    edit_menu(ui, bench);
                    ui.menu_button("Sound", |ui| sound_menu(ui, bench));
                });

                let least = ui.cursor().left() + look::SPACE + PLAY.x * 0.5;
                let middle = pos2(whole.center().x.max(least), whole.center().y);
                let play = Rect::from_center_size(middle, PLAY);
                let free = whole
                    .with_min_x(play.right() + look::SPACE)
                    .with_max_x(named_up_to);

                play_button(ui, bench, play);
                ui.scope_builder(
                    UiBuilder::new()
                        .max_rect(free)
                        .layout(Layout::right_to_left(Align::Center)),
                    |ui| scene_name(ui, bench),
                );
            });

            if draws_its_own {
                steers =
                    decorations::controls(ui, bar.right_top(), framing, &mut bench.asks).or(steers);
            }
        });

    look::rule_under(ui, shown.response.rect);

    steers
}

fn scene_name(ui: &mut Ui, bench: &Bench) {
    const DOT: f32 = 2.5;

    let Some(document) = &bench.document else {
        return;
    };
    let is_unsaved = document.is_unsaved();
    let (colour, state) = if is_unsaved {
        (look::TEXT, "\nUnsaved changes")
    } else {
        (look::QUIET, "")
    };

    ui.spacing_mut().item_spacing.x = look::GAP;

    if let Some(kind) = bench.versions.kind_of(document.path()) {
        let (said, tone, means) = crate::panels::git::letter_of(kind);

        ui.label(RichText::new(said).small().color(tone))
            .on_hover_text(means);
    }

    ui.add(egui::Label::new(RichText::new(bench.called(document)).color(colour)).truncate())
        .on_hover_text(format!("{}{state}", document.path().display()));

    if is_unsaved {
        let (dot, _) = ui.allocate_exact_size(vec2(2.0 * DOT, look::CONTROL), Sense::hover());

        ui.painter().circle_filled(dot.center(), DOT, look::TEXT);
    }
}

fn scene_menu(ui: &mut Ui, bench: &mut Bench) {
    const ASKED: [(&str, &str, Ask, bool); 5] = [
        ("New project…", "", Ask::NewProject(Template::Walk), false),
        ("New scene…", "Ctrl+N", Ask::New, false),
        ("Open…", "Ctrl+O", Ask::Open, false),
        ("Save", "Ctrl+S", Ask::Save, true),
        ("Save as…", "Ctrl+Shift+S", Ask::SaveAs, true),
    ];

    ui.menu_button("Scene", |ui| {
        for (said, keys, ask, of_a_scene) in ASKED {
            let button = Button::new(said).shortcut_text(keys);

            if ui
                .add_enabled(!of_a_scene || bench.document.is_some(), button)
                .clicked()
            {
                bench.asks.push(ask);
            }
        }

        let closes = if bench.project.is_some() {
            "Close project"
        } else {
            "Close scene"
        };

        if ui
            .add_enabled(bench.document.is_some(), Button::new(closes))
            .on_hover_text("Go back to the start, asking first about what is not saved")
            .clicked()
        {
            bench.asks.push(Ask::Close);
        }

        if bench.project.is_some() {
            ui.separator();

            if ui
                .button("Set as start scene")
                .on_hover_text("The scene a player starts in")
                .clicked()
            {
                bench.asks.push(Ask::OpenFirst);
            }

            if ui.button("Project settings…").clicked() {
                bench.asks.push(Ask::OfTheProject);
            }

            let is_free = bench.exporting.going_into().is_none();

            if ui
                .add_enabled(is_free, Button::new("Export project…"))
                .on_hover_text("Make a folder that runs by itself")
                .clicked()
            {
                bench.asks.push(Ask::Export);
            }
        }

        ui.separator();

        if ui.button("Reset layout").clicked() {
            bench.asks.push(Ask::PanesPutBack);
        }

        if ui.button("Quit").clicked() {
            bench.asks.push(Ask::Leave);
        }
    });
}

fn sound_menu(ui: &mut Ui, bench: &mut Bench) {
    const NAME: egui::Vec2 = vec2(64.0, look::CONTROL);

    for (named, setting) in Volumes::named().zip(Page::Audio.settings()) {
        let Some(mut volume) = bench.volumes.of(named) else {
            continue;
        };
        let slider = Slider::new(&mut volume, 0.0..=1.0)
            .custom_formatter(|volume, _| format!("{:.0}%", volume * 100.0))
            .custom_parser(|text| {
                let percent = text.trim_end_matches('%').trim().parse::<f64>().ok()?;

                Some(percent / 100.0)
            });

        let is_changed = ui
            .horizontal(|ui| {
                let name = ui
                    .allocate_ui_with_layout(NAME, Layout::left_to_right(Align::Center), |ui| {
                        ui.set_min_size(NAME);
                        ui.label(setting.title())
                    })
                    .inner;

                look::slider(ui, slider).labelled_by(name.id).changed()
            })
            .inner;

        if is_changed {
            bench.volumes.set(named, volume);
        }
    }
}

const THE_SCRIPTS_BESIDE: &str = "Scripts beside the view";

fn edit_menu(ui: &mut Ui, bench: &mut Bench) {
    ui.menu_button("Edit", |ui| {
        let can_undo = bench
            .document
            .as_ref()
            .and_then(|document| document.can_undo());
        let can_redo = bench
            .document
            .as_ref()
            .and_then(|document| document.can_redo());
        let said = |does: &str, what: Option<&str>| match what {
            Some(what) => format!("{does} {what}"),
            None => does.to_owned(),
        };

        let undo = Button::new(said("Undo", can_undo)).shortcut_text("Ctrl+Z");
        let redo = Button::new(said("Redo", can_redo)).shortcut_text("Ctrl+Shift+Z");

        if ui.add_enabled(can_undo.is_some(), undo).clicked()
            && let Some(document) = &mut bench.document
        {
            document.undo();
        }

        if ui.add_enabled(can_redo.is_some(), redo).clicked()
            && let Some(document) = &mut bench.document
        {
            document.redo();
        }

        ui.separator();

        if ui
            .add_enabled(
                bench.document.is_some(),
                Button::new("Paste").shortcut_text("Ctrl+V"),
            )
            .clicked()
        {
            bench.asks.push(Ask::Paste);
        }

        ui.add_enabled_ui(!bench.chosen.is_empty(), |ui| {
            crate::panels::tree::chosen_menu(ui, bench);
        });
        ui.separator();
        look::checkbox(ui, &mut bench.scripts.is_open, THE_SCRIPTS_BESIDE)
            .on_hover_text("Shows the scripts open, and what a script can reach");

        if ui
            .add(Button::new("Settings…").shortcut_text("Ctrl+,"))
            .clicked()
        {
            bench.asks.push(Ask::Settings);
        }
    });
}

fn play_button(ui: &mut Ui, bench: &mut Bench, within: Rect) {
    let (icon, tone, said, ask) = if bench.plays {
        (Icon::Stop, look::WRONG, "Stop", Ask::Stop)
    } else {
        (Icon::Play, look::SUCCESS, "Play", Ask::Play)
    };

    let button = Button::new((icon.toned(tone), said)).min_size(within.size());

    let pressed = ui
        .scope_builder(UiBuilder::new().max_rect(within), |ui| {
            ui.add_enabled(bench.document.is_some(), button)
        })
        .inner;

    if pressed
        .on_hover_text("F5\nWhile playing, Esc releases the pointer, then stops")
        .clicked()
    {
        bench.asks.push(ask);
    }
}

fn counted(count: usize, one: &str, several: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { several })
}

fn going_on(ui: &mut Ui, bench: &Bench, told: &Told) {
    const TRACK: egui::Vec2 = vec2(48.0, look::SMALL);

    let quiet = |said: String| RichText::new(said).small().color(look::QUIET);

    if let Some(opens_for) = told.opens_for {
        ui.label(quiet(format!("Opening {:.0} s", opens_for.as_secs_f32())));
    }

    if told.missing > 0 {
        let said = counted(told.missing, "missing model", "missing models");

        ui.label(RichText::new(said).small().color(look::WARNING));
    }

    if let Some(copying) = &told.copies {
        let (track, _) = ui.allocate_exact_size(TRACK, Sense::hover());
        let said = format!("Copying {}  {:.0}%", copying.file, copying.share() * 100.0);

        look::share(ui, track, copying.share());
        ui.add(egui::Label::new(quiet(said)).truncate());
    } else if let Some(fetch) = bench.fetching.first() {
        let (track, _) = ui.allocate_exact_size(TRACK, Sense::hover());
        let said = format!("Fetching {}  {:.0}%", fetch.named, fetch.share() * 100.0);

        look::share(ui, track, fetch.share());
        ui.add(egui::Label::new(quiet(said)).truncate());
    } else if let Some(deed) = bench.versions.going {
        let step = bench
            .versions
            .steps()
            .pop()
            .map_or_else(String::new, |step| match step.of {
                Some(of) if step.is_of_bytes => {
                    format!("  {} of {}", sized(step.done as u64), sized(of as u64))
                }

                Some(of) => format!("  {} {} of {of}", step.name, step.done),
                None if step.done > 0 => format!("  {} {}", step.name, step.done),
                None => format!("  {}", step.name),
            });

        ui.add(egui::Spinner::new().size(look::BODY).color(look::QUIET));
        ui.add(egui::Label::new(quiet(format!("{}{step}", deed.going()))).truncate());
    } else if let Some(into) = bench.exporting.going_into() {
        ui.add(egui::Spinner::new().size(look::BODY).color(look::QUIET));
        ui.add(egui::Label::new(quiet(format!("Exporting into {}", into.display()))).truncate());
    } else if let Some(brings) = &told.brings {
        ui.add(egui::Spinner::new().size(look::BODY).color(look::QUIET));
        ui.add(egui::Label::new(quiet(format!("Loading {brings}"))).truncate());
    } else if let Some(last) = bench.messages.last() {
        let colour = crate::panels::messages::tone(last.level);

        ui.add(egui::Label::new(RichText::new(last.said).small().color(colour)).truncate());
    }
}

fn measured(ui: &mut Ui, told: &Told) {
    let quiet = |said: String| RichText::new(said).small().color(look::QUIET);
    let gibibytes = |bytes: u64| bytes as f64 / f64::from(1 << 30);

    ui.label(quiet(format!(
        "GPU {:.1} / {:.1} GiB",
        gibibytes(told.room.used),
        gibibytes(told.room.most)
    )))
    .on_hover_text("Graphics memory in use by all applications");

    if told.fraction_of_a_second > 0.0 {
        ui.label(quiet(format!("{:.1} ms", told.fraction_of_a_second * 1e3)))
            .on_hover_text("Average frame time");
    }
}

fn status(ui: &mut Ui, bench: &Bench, told: &Told, is_in_the_game: bool, metrics: bool) {
    const ROOM_FOR_WHAT_IS_MEASURED: f32 = 560.0;

    let shown = Panel::bottom("status")
        .exact_size(look::STATUS)
        .frame(bar())
        .show(ui, |ui| {
            ui.horizontal_centered(|ui| {
                let quiet = |said: String| RichText::new(said).small().color(look::QUIET);
                let is_wide = ui.available_width() > ROOM_FOR_WHAT_IS_MEASURED;

                ui.spacing_mut().item_spacing.x = look::INDENT;

                if bench.plays {
                    let said = if is_in_the_game {
                        "Esc releases the pointer"
                    } else {
                        "Click the viewport to take control"
                    };

                    ui.label(RichText::new("Playing").small().color(look::SUCCESS));
                    ui.label(quiet(said.to_owned()));
                }

                if let Some(document) = &bench.document {
                    ui.label(quiet(counted(
                        document.scene().entities.len(),
                        "entity",
                        "entities",
                    )));
                }

                if bench.chosen.len() > 1 {
                    ui.label(quiet(format!("{} selected", bench.chosen.len())));
                }

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if is_wide && metrics {
                        measured(ui, told);
                    }

                    ui.with_layout(Layout::left_to_right(Align::Center), |ui| {
                        going_on(ui, bench, told);
                    });
                });
            });
        });

    look::rule_over(ui, shown.response.rect);
}

#[cfg(test)]
mod tests;
