use std::{
    collections::{BTreeMap, BTreeSet},
    mem,
    ops::Range,
    path::{self, Component, Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

use egui::Context;
use glam::DVec3;
use laurus_asset::files;
use laurus_color::ImageDescription;
use laurus_git::{Id as CommitId, Lock, Side, Tracks};
use laurus_render::View;
use laurus_runtime::{
    ClipSayings, CodeDrafts, Folders, Opened, PrefabFiles, Sample, SceneAtHand, SharedValues,
    SoundGroups, Stage, Template, Volumes, Where, drafts_by_nodes, facing_out, holds_whole,
    is_made_over_a_game, material_among, settings::NetworkChosen, who_names_a_clip,
};
use laurus_scene::{
    CopiedPart, Decal, Flat, Id, MOST_FILES, Material, MaterialFile, Model, Parts, Piece, Place,
    Registry, Resolved, Sprite, Standing, Value, Written, ecs::world::World,
    folder_of_the_clips_of, name_of_a_made_clip,
};
use laurus_script::{Onward, Scripting, quoted_in};
use tracing::Level;

use crate::{
    bringing::{Beneath, Bringing, Brought, Goes, Landing, NotTaken, Roots, Ticket, refused},
    checking::Checking,
    clipping::{Chosen, Clipping},
    coding::{Coding, Known, Sought, begun_as},
    curves::{curve_of, goes_on_after, lays_a_curve},
    dock::{Pane, workspaces::Workspace},
    document::{
        Among, Document, Grid, Hand, OwnFile, Placing, Refusal, Stands, StillSaid, Texts,
        TimesChanged, Toward, around, called_after, called_anew,
    },
    doubling::Doubling,
    dragging::{Dragging, Refused},
    error::{Error, Result},
    exporting::Exporting,
    fetching::{Fetching, Landed},
    figuring::{Figuring, is_a_figure},
    files::{Files, Found, Kind, is_a_story},
    filing::{self, Moving, Naming, Shelves},
    filming::Filming,
    handles::{Steps, Tool},
    kept_back::KeptBack,
    log::Messages,
    looking_back::{LookingBack, Whither},
    making_files::Begun,
    moving::{Moves, Preview},
    noding::Noding,
    offering::Offering,
    outlining::ChosenCorner,
    panels::{
        beside::{Keeps, Made, beside},
        variables::Variables,
        viewport::bounds_of,
    },
    placed::{Differed, GoesInto, Stood},
    rooms::Rooms,
    scripts::{Scripts, across::Replacing},
    setting_down::Leans,
    settings::Section,
    shaping::{Shaping, Stamping},
    shown::Desktop,
    speaking::Speaking,
    storying::Storying,
    tailoring::Asked,
    testing::Testing,
    tiling::Tiling,
    timing::{KeyOfALane, removes_a_key, smooths_a_key},
    together::{Joined, Seats},
    tooling::Tooling,
    trash::Trash,
    versions::Versions,
    views::{Divided, Facing, Showing, Split},
};

const SCENES: &str = "scenes";
const SOUND: &str = "sound";
const SCRIPT: &str = "script";
const PANEL: &str = "panel";
const PICTURE: &str = "picture";
const SKY: &str = "sky";
const MODEL: &str = "model";
const FILE: &str = "file";
const EFFECT: &str = "effect";
const LOOPS: &str = "loops";
const VIDEO: &str = "video";
const A_MATERIAL: &str = "material";
pub const CODE: &str = "code";
const CHANGES_A_MATERIAL: &str = "change a material";
pub const NITS_OF_A_GLOW: f32 = 1000.0;
const LOOKS_AT_WHAT_IT_IS_MADE_AFTER_EVERY: Duration = Duration::from_millis(500);
const FILLS_THE_SCREEN: &str = "fills_the_screen";
const ADDS_A_PACK: &str = "add a pack";
const TAKES_OUT_A_PACK: &str = "take out a pack";
const SETS_THE_SKY: &str = "set the sky";

#[derive(Clone, Debug, PartialEq)]
pub enum Ask {
    OpenAMark {
        path: PathBuf,
        line: usize,
    },
    LetsAMarkGo {
        path: PathBuf,
        line: usize,
    },
    LetsAllMarksGo,
    Settings,
    SettingsAt(Section),
    Palette,
    Deeds,
    Places,
    KeepPlace,
    GoToPlace(String),
    GoToPlaceUnder(u8),
    KeepPlaceUnder(u8),
    TurnTo(Workspace),
    Show(Pane),
    ShowHere(Pane),
    Hide(Pane),
    Reveal(String),
    OpenClip(String),
    NewFile {
        of: Begun,
        within: Option<String>,
    },
    PasteAPart,
    Duplicate(Vec<String>),
    ReplaceFile(Option<String>),
    ShowInFiles(String),
    RenameClip(String),
    GoTo(Where),
    GoToLine {
        path: PathBuf,
        line: usize,
    },
    RunTests,
    Check,
    WhoNames(Vec<String>),
    Delete(Vec<String>),
    Play,
    Stop,
    OneMoreJoins,
    HoldOrLetGo,
    LeadOnByAStep,
    OneLeaves(Joined),
    KeysGoTo(Option<Joined>),
    PlayOver(NetworkChosen),
    GoesDead(Joined, Duration),
    Speaks(Joined, bool),
    HearsTheMicrophone(bool),
    GoOn(Onward),
    LookBack(Whither),
    LookThroughTheGame,
    OpenTheConsole,
    LookAtTheCall(usize),
    Save,
    SaveAs,
    New,
    NewProject(Template),
    CopySample(&'static Sample),
    Open,
    Close,
    TakeOff(PathBuf),
    NewMod,
    TryTheMod,
    HoldWhole(String),
    AsksToHoldWhole(String),
    Export,
    Film(Id),
    Paste,
    OpenFirst,
    OfTheProject,
    ReloadBindings,
    OpenThis(PathBuf),
    OpenScript(String),
    OpenMaterial(String),
    OpenFigure(String),
    OpenNodes(String),
    OpenStory(String),
    OpenCutscene(Id),
    PlayTheStoryFrom(Id),
    OpenShared(Option<String>),
    CopyScript(PathBuf),
    GoIntoScript {
        path: PathBuf,
        name: String,
        takes: usize,
    },
    GoIntoSlang {
        path: PathBuf,
        span: Range<usize>,
    },
    SaveScript,
    ReplaceInAll(Box<Replacing>),
    CloseScript(PathBuf),
    Leave,
    Frame,
    SetDown(Leans),
    StandAt(View),
    ViewFromHere,
    SeesFrom(Facing),
    Splits(Split),
    WorksInTheNext,
    PanesPutBack,
    MakeARepository,
    Commit,
    CommitTracking(Vec<Tracks>),
    Track(Vec<Tracks>),
    FetchLargeFiles,
    SeekSpareLargeFiles,
    SeekLocks,
    Lock(String),
    Unlock(Box<Lock>),
    StopGit,
    SwitchTo(String),
    NewBranch,
    Pull,
    Push,
    Merge(String),
    ThrowAway(Option<Vec<String>>),
    PutAside(Option<Vec<String>>),
    TakeBack(CommitId),
    ForgetAside(CommitId),
    Mend,
    MendWith {
        message: String,
        tracks: Option<Vec<Tracks>>,
    },
    ManageBranches,
    Settle(String, Side),
    SettleByEntity(String),
    CutIntoRegions,
    Cut {
        of: Option<BTreeSet<Id>>,
        grid: Grid,
    },
    FinishMerge,
    AbortMerge,
    MakeAPrefab {
        of: BTreeSet<Id>,
        into: Option<String>,
    },
    GoInto(Box<GoesInto>),
    GoBack,
    WriteIntoItsPrefab {
        placed: Id,
        pieces: Vec<Piece>,
    },
    PartFromItsPrefab(Id),
    MakeAnEffectOf(Id),
    PlayAnEffectInstead(Id),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum FieldOf {
    Part {
        part: String,
        field: String,
    },
    Among {
        part: String,
        field: String,
        at: usize,
    },
    Material {
        field: String,
    },
    Value {
        name: String,
    },
    Node,
    OfAStory,
    Slot(Option<String>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SpotOfAStory {
    Voice { node: Id, line: usize },
    Portrait { person: Id, mood: Option<Id> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FieldOfAFile {
    pub of: FieldOf,
    pub takes: Kind,
}

pub struct InWhole {
    file: String,
    changed: TimesChanged,
    looked_at: Instant,
    pub is: std::result::Result<Resolved, laurus_runtime::Error>,
}

impl InWhole {
    fn is_worked_by(&self, code: &str) -> bool {
        self.is
            .as_ref()
            .is_ok_and(|resolved| resolved.material.code == code)
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Offered {
    pub file: String,
    pub variables: Vec<(String, Value)>,
}

pub struct Bench {
    pub document: Option<Document>,
    pub project: Option<Opened>,
    pub chosen: BTreeSet<Id>,
    pub foremost: Option<Id>,
    pub is_the_console_open: bool,
    pub tool: Tool,
    pub tool_keys: [egui::Key; 6],
    pub shaping: Shaping,
    pub stamp: Stamping,
    pub tiling: Tiling,
    pub rooms: Rooms,
    pub orbit: [f32; 2],
    pub in_its_own_axes: bool,
    pub follows_surfaces: bool,
    pub turns_to_surfaces: bool,
    pub steps: Steps,
    pub kept_back: KeptBack,
    pub messages: Messages,
    pub folders: Folders,
    pub files: Files,
    pub bringing: Bringing,
    pub dragging: Dragging,
    pub exporting: Exporting,
    pub filming: Filming,
    pub checking: Checking,
    pub testing: Testing,
    pub tooling: Tooling,
    pub trash: Trash,
    pub doubling: Doubling,
    pub desktop: Desktop,
    pub files_worked_in: Vec<String>,
    pub changes_worked_in: Vec<String>,
    pub chooses_once_open: Option<(PathBuf, Id)>,
    pub came_from: Vec<Stood>,
    pub differed: Differed,
    pub fetching: Fetching,
    pub versions: Versions,
    pub answers_git_at_once: bool,
    pub asks: Vec<Ask>,
    pub plays: bool,
    pub is_held: bool,
    pub looking_back: LookingBack,
    pub variables: Variables,
    pub seats: Seats,
    pub shows: Showing,
    pub divided: Divided,
    pub scrolls_to_the_foremost: bool,
    pub ahead: DVec3,
    pub volumes: Volumes,
    pub offered: Offered,
    pub offering: Offering,
    pub hides_the_interface: bool,
    pub speaking: Speaking,
    pub moves: Moves,
    pub preview: Option<Preview>,
    pub called_anew: Vec<[Id; 2]>,
    pub made: Made,
    pub display: ImageDescription,
    pub picks: Option<(String, String)>,
    pub awaits_a_part: bool,
    pub key: Option<KeyOfALane>,
    pub corner: Option<ChosenCorner>,
    pub clipping: Clipping,
    pub material: Option<String>,
    pub shared: SharedValues,
    pub shows_what_is_shared: bool,
    pub asked: Option<Asked>,
    pub material_on: Option<String>,
    pub slots: Vec<String>,
    in_whole: Vec<InWhole>,
    codings: BTreeMap<String, Coding>,
    pub noding: Noding,
    pub figuring: Figuring,
    pub storying: Storying,
    pub holds_the_timeline: bool,
    pub scripts: Scripts,
    typed_at: Option<(Hand, f64)>,
    gesture: u64,
}

enum Lies {
    InTheWorld(Landing),
    InTheTree(Option<Id>, Among),
}

fn tidied(place: Place) -> Place {
    let to_a_hundredth = |degrees: f32| (degrees * 100.0).round() / 100.0;
    let to_a_millimetre = |metres: f64| (metres * 1000.0).round() / 1000.0;

    Place {
        at: place.at.map(to_a_millimetre),
        bearing: to_a_hundredth(place.bearing),
        pitch: to_a_hundredth(place.pitch),
        roll: to_a_hundredth(place.roll),
        scale: (place.scale * 1000.0).round() / 1000.0,
    }
}

fn value_a_picture_waits_for(
    field: &str,
    picture: &Value,
    in_whole: Option<&Material>,
) -> Option<(&'static str, Value)> {
    let in_whole = in_whole.filter(|_| *picture != Value::Text(String::new()))?;

    match field {
        "finish_picture" if in_whole.metal == 0.0 => Some(("metal", Value::Number(1.0))),

        "sheen_picture" if in_whole.sheen == [0.0; 3] => Some(("sheen", Value::Three([1.0; 3]))),

        "seeps_picture" if in_whole.seeps == 0.0 => Some(("seeps", Value::Number(1.0))),

        "seeps_forward_picture" if in_whole.seeps_forward == 0.0 => {
            Some(("seeps_forward", Value::Number(1.0)))
        }

        "coat_picture" | "coat_relief_picture" if in_whole.coat == 0.0 => {
            Some(("coat", Value::Number(1.0)))
        }

        "grain_picture" if in_whole.grain == 0.0 => Some(("grain", Value::Number(1.0))),

        "glow_picture" if in_whole.nits == 0.0 => {
            Some(("nits", Value::Number(NITS_OF_A_GLOW.into())))
        }

        _ => None,
    }
}

fn is_a_panel(written: &Written) -> bool {
    written.parts.contains_key(PANEL)
}

impl Bench {
    pub fn new(messages: Messages, folders: Folders) -> Self {
        Self {
            checking: Checking::default(),
            testing: Testing::default(),
            tooling: Tooling::default(),
            trash: Trash::beside(&folders.upscalers),
            files_worked_in: Vec::new(),
            changes_worked_in: Vec::new(),
            chooses_once_open: None,
            came_from: Vec::new(),
            differed: Differed::default(),
            document: None,
            project: None,
            chosen: BTreeSet::new(),
            is_the_console_open: false,
            foremost: None,
            tool: Tool::default(),
            tool_keys: crate::memory::Memory::default().tool_keys(),
            shaping: Shaping::default(),
            stamp: Stamping::default(),
            tiling: Tiling::default(),
            rooms: Rooms::default(),
            orbit: [1.0; 2],
            in_its_own_axes: false,
            follows_surfaces: false,
            turns_to_surfaces: false,
            steps: Steps::default(),
            kept_back: KeptBack::default(),
            messages,
            folders,
            files: Files::default(),
            doubling: Doubling::default(),
            desktop: Desktop::default(),
            bringing: Bringing::default(),
            dragging: Dragging::default(),
            exporting: Exporting::default(),
            filming: Filming::default(),
            fetching: Fetching::default(),
            versions: Versions::default(),
            answers_git_at_once: false,
            asks: Vec::new(),
            plays: false,
            is_held: false,
            looking_back: LookingBack::default(),
            variables: Variables::default(),
            seats: Seats::default(),
            shows: Showing::default(),
            divided: Divided::default(),
            scrolls_to_the_foremost: false,
            ahead: DVec3::ZERO,
            volumes: Volumes::default(),
            offered: Offered::default(),
            offering: Offering::default(),
            hides_the_interface: false,
            speaking: Speaking::default(),
            moves: Moves::default(),
            preview: None,
            called_anew: Vec::new(),
            made: Made::default(),
            display: ImageDescription::UNDESCRIBED,
            picks: None,
            awaits_a_part: false,
            key: None,
            corner: None,
            clipping: Clipping::default(),
            material: None,
            shared: SharedValues::default(),
            shows_what_is_shared: false,
            asked: None,
            material_on: None,
            slots: Vec::new(),
            in_whole: Vec::new(),
            codings: BTreeMap::new(),
            noding: Noding::default(),
            storying: Storying::default(),
            figuring: Figuring::default(),
            holds_the_timeline: false,
            typed_at: None,
            scripts: Scripts::default(),
            gesture: 0,
        }
    }

    pub fn takes_up(&mut self, path: &Path, stage: &Stage) {
        let Some(written) = stage.written() else {
            return;
        };
        let world = &stage.game.world;
        let beside = match path.parent() {
            Some(folder) if !folder.as_os_str().is_empty() => folder,
            _ => Path::new("."),
        };

        self.closes_what_is_shown_of_a_file();
        self.chosen.clear();
        self.foremost = None;
        self.kept_back = KeptBack::default();
        self.project = Opened::around(path);
        self.scripts.scripting = Some(Arc::new(stage.game.scripting()));
        self.has_the_folders_of_the_project(&stage.game.scripting());

        if let Some(project) = &self.project
            && let Err(error) = project.keeps_the_definitions_of(&stage.game.scripting())
        {
            tracing::warn!(
                error = &error as &dyn std::error::Error,
                "the definitions beside the project's scripts are left as they were"
            );
        }

        let project = self
            .project
            .as_ref()
            .map_or(beside, |project| project.folder.as_path());

        self.files = Files::following(&[beside, project, &self.folders.sources]);
        self.versions = self
            .tried(Versions::of(project, self.answers_git_at_once))
            .unwrap_or_default();
        self.bringing = Bringing::within(Roots {
            beside: beside.to_owned(),
            project: self.project.as_ref().map(|project| project.folder.clone()),
            sources: self.folders.sources.clone(),
        });

        let mut document = Document::of(
            path,
            written.clone(),
            world.resource::<PrefabFiles>().clone(),
            world.resource::<Registry>().clone(),
        );

        if let Some(project) = &self.project {
            document.knows_the_packs(project.project.packs.clone());
            document.knows_the_voices(project.project.voices.clone());
            document.knows_the_sound_groups(SoundGroups::of(&project.project.sound.groups));
        }

        self.document = Some(document);
        self.shared = stage.shared_values().clone();
        self.chooses_what_was_gone_to(path);
    }

    fn has_the_folders_of_the_project(&mut self, scripting: &Scripting) {
        self.scripts.has_tests_and_tools_in(
            self.project
                .as_ref()
                .map(|project| [project.tests(), project.tools()]),
            scripting,
        );
    }

    pub fn heeds_the_project(&mut self) {
        if let Some(scripting) = self.scripts.scripting.clone() {
            self.has_the_folders_of_the_project(&scripting);
        }

        if let Some((document, project)) = self.document.as_mut().zip(self.project.as_ref()) {
            document.knows_the_sound_groups(SoundGroups::of(&project.project.sound.groups));
        }
    }

    pub fn adds_a_pack(&mut self, pack: &Path) {
        let Some(project) = &self.project else {
            return;
        };

        let project = project.clone();
        let linked = project.links_a_pack(pack).map_err(|source| Error::Runtime {
            source: Box::new(source),
        });

        match self.tried(linked) {
            Some(Some(name)) => self.uses_a_pack_kept(name),

            Some(None) => {
                let begun = self.bringing.begins_a_pack(project, pack.to_owned());

                self.tried(begun);
            }

            None => {}
        }
    }

    fn uses_a_pack_kept(&mut self, name: String) {
        if let Some(document) = &mut self.document
            && !document.packs().contains(&name)
        {
            let mut packs = document.packs().to_vec();

            packs.push(name);
            document.uses_packs(ADDS_A_PACK, packs);
        }
    }

    pub fn takes_out_a_pack(&mut self, name: &str) {
        if let Some(document) = &mut self.document {
            let packs = document
                .packs()
                .iter()
                .filter(|used| *used != name)
                .cloned()
                .collect();

            document.uses_packs(TAKES_OUT_A_PACK, packs);
        }
    }

    pub fn is_of_a_mod(&self) -> bool {
        self.project
            .as_ref()
            .is_some_and(|project| is_made_over_a_game(&project.folder))
    }

    pub fn asks_to_hold_whole(&mut self, path: &Path) {
        if let Ok(shelves) = self.shelves() {
            let file = shelves.name_in_the_project(path);

            self.asks.push(Ask::AsksToHoldWhole(file));
        }
    }

    pub fn holds_whole(&mut self, file: &str) -> Result<Option<PathBuf>> {
        let Some(path) = self
            .shelves()
            .ok()
            .and_then(|shelves| shelves.path_of(file))
        else {
            return Ok(None);
        };

        holds_whole(&path)
            .transpose()
            .map_err(|source| Error::SavingIntoAMod {
                path: path.clone(),
                source: Box::new(source),
            })?;
        self.files.look_again();
        self.versions.looks_again();

        Ok(Some(path))
    }

    pub fn shelves(&self) -> std::result::Result<Shelves, Refused> {
        let document = self.document.as_ref().ok_or(Refused::NoScene)?;
        let project = self.project.as_ref().ok_or(Refused::NoProject)?;

        Ok(Shelves::of(document, &project.folder))
    }

    pub fn would_move(
        &self,
        name: &str,
        into: Option<&str>,
    ) -> std::result::Result<Moving, Refused> {
        let shelves = self.shelves()?;
        let document = self.document.as_ref().ok_or(Refused::NoScene)?;
        let of = |kind| {
            self.files
                .of(kind)
                .filter_map(|found| self.stands_of(&found.file))
        };
        let (stories, casts) = of(Kind::Story).partition(|stands| is_a_story(&stands.path));

        let figures = self
            .files
            .of(Kind::Model)
            .filter(|found| is_a_figure(&found.file));

        let roots = self.where_scripts_are().ok_or(Refused::NoScene)?;

        let by = Naming {
            texts: self
                .files
                .of(Kind::Shader)
                .filter_map(|found| shelves.path_of(&found.file))
                .collect(),
            unsaved: self
                .scripts
                .tabs
                .iter()
                .filter(|tab| tab.is_unsaved())
                .map(|tab| (tab.path.clone(), tab.text.clone()))
                .collect(),
            roots,
            others: [Kind::Scene, Kind::Script, Kind::Data]
                .into_iter()
                .flat_map(|kind| self.files.of(kind))
                .chain(figures)
                .filter_map(|found| shelves.path_of(&found.file))
                .collect(),
            materials: of(Kind::Material).collect(),
            effects: of(Kind::Effect).collect(),
            stories,
            casts,
            clips: self
                .files
                .of(Kind::Clip)
                .filter_map(|found| self.stands_of(&found.file))
                .collect(),
        };

        shelves.moving(name, into, document, &by)
    }

    pub(crate) fn who_names_this_clip(&self, clip_file: &Path, was: &str) -> Result<ClipSayings> {
        let Some(document) = &self.document else {
            return Ok(ClipSayings::default());
        };
        let at_hand = SceneAtHand {
            path: document.path(),
            written: document.folded()?,
            laid_out: document.scene(),
        };

        who_names_a_clip(
            at_hand,
            (&self.folders, document.registry()),
            (clip_file, was),
        )
        .map_err(|source| Error::Runtime {
            source: Box::new(source),
        })
    }

    pub fn would_rename_a_clip(
        &self,
        name: &str,
        anew: &str,
    ) -> std::result::Result<Moving, Refused> {
        let shelves = self.shelves()?;
        let document = self.document.as_ref().ok_or(Refused::NoScene)?;

        let unsaved = self
            .scripts
            .tabs
            .iter()
            .filter(|tab| tab.is_unsaved())
            .map(|tab| (tab.path.clone(), tab.text.clone()))
            .collect();

        shelves.renaming_a_clip(name, anew, (document, &unsaved), |clip_file, was| {
            self.who_names_this_clip(clip_file, was)
        })
    }

    pub fn renames_a_clip_file(&mut self, name: &str, anew: &str) {
        let renaming = match self.would_rename_a_clip(name, anew) {
            Ok(renaming) => renaming,

            Err(refused) => {
                self.messages.say(Level::WARN, refused.to_string());

                return;
            }
        };
        let [from, to] = renaming.moved.clone();
        let Some(was) = name_of_a_made_clip(&from).map(str::to_owned) else {
            return;
        };

        self.moves(&renaming);

        if files::is_file(&to) {
            self.says_which_scripts_still_say(&was);

            let folder = from.parent();

            if let Some(opened) = self.clipping.opened.as_mut()
                && opened.clip == was
                && folder
                    .is_some_and(|folder| folder.ends_with(folder_of_the_clips_of(&opened.model)))
            {
                anew.clone_into(&mut opened.clip);
            }
        }
    }

    pub(crate) fn says_which_scripts_still_say(&mut self, was: &str) {
        let Ok(shelves) = self.shelves() else {
            return;
        };

        let still_said: Vec<String> = self
            .files
            .of(Kind::Script)
            .filter_map(|found| {
                let path = shelves.path_of(&found.file)?;
                let text = files::read_to_string(&path).ok()?;

                Some((found.file.clone(), text))
            })
            .flat_map(|(file, text)| {
                quoted_in(&text)
                    .into_iter()
                    .filter(|quoted| quoted.text == was)
                    .map(|quoted| format!("{file}:{} still says {was}", quoted.line))
                    .collect::<Vec<_>>()
            })
            .collect();

        for said in still_said {
            self.messages.say(Level::WARN, said);
        }
    }

    pub fn stands_of(&self, material: &str) -> Option<Stands> {
        let path = match self.shelves() {
            Ok(shelves) => shelves.path_of(material),
            Err(_) => None,
        };

        Some(Stands {
            file: material.to_owned(),
            path: path.or_else(|| self.where_scripts_are()?.found(material).ok())?,
        })
    }

    pub fn moves(&mut self, moving: &Moving) {
        let taken_in = self
            .document
            .as_mut()
            .map_or(Ok(()), |document| document.takes_in_what_names(moving));

        if self.tried(taken_in).is_none() {
            return;
        }

        let moved = filing::moves(&moving.moved);

        if self.tried(moved).is_none() {
            return;
        }

        let rewritten = filing::rewrites(&moving.texts);

        if self.tried(rewritten).is_none() {
            let [from, to] = moving.moved.clone();

            let back = filing::moves(&[to, from]);

            self.tried(back);

            return;
        }

        if let Some(document) = &mut self.document {
            document.clips_go_along(&moving.moved);
            document.names_anew(moving);
        }

        self.files.look_again();
        self.versions.looks_again();
    }

    pub fn would_make_a_prefab(
        &self,
        of: &BTreeSet<Id>,
        into: Option<&str>,
    ) -> std::result::Result<PathBuf, Refused> {
        let shelves = self.shelves()?;
        let first = of.first().ok_or(Refused::NoScene)?;

        shelves.prefab_in(into, first)
    }

    pub fn makes_a_prefab(&mut self, of: &BTreeSet<Id>, into: Option<&str>, stage: Option<&Stage>) {
        let Some(path) = self.would_make_a_prefab(of, into).ok() else {
            return;
        };
        let Ok(shelves) = self.shelves() else {
            return;
        };
        let Some(document) = &self.document else {
            return;
        };

        let written = document
            .prefab_of(of)
            .and_then(|text| filing::writes_a_prefab(&path, &text));

        if self.tried(written).is_none() {
            return;
        }

        self.files.look_again();

        let shown = shelves.name_in_the_project(&path);

        let Some(named) = shelves
            .named_by_the_scene(&path)
            .filter(|named| shelves.path_of(named).as_ref() == Some(&path))
        else {
            self.messages.say(
                Level::WARN,
                format!(
                    "Made a prefab of it in {shown}; they stay as they are, since the scene would \
                     read another file by that name"
                ),
            );

            return;
        };

        self.stands_in(of, &named, &shown, stage);
    }

    fn stands_in(&mut self, of: &BTreeSet<Id>, file: &str, shown: &str, stage: Option<&Stage>) {
        let texts = self.texts_of_the_scripts(stage);
        let Some(document) = &mut self.document else {
            return;
        };

        let stood = document.stands_in(of, file, &texts, Placing::WHERE_THE_FIRST_STOOD);

        match self.tried(stood) {
            Some(Ok((id, still_said))) => {
                self.messages.say(
                    Level::INFO,
                    format!("Made a prefab of it in {shown}, which {id} places where it stood"),
                );

                for still in &still_said {
                    self.messages.say(Level::WARN, still.to_string());
                }

                self.choose_all(BTreeSet::from([id]));
            }

            Some(Err(unstood)) => self.messages.say(
                Level::WARN,
                format!("Made a prefab of it in {shown}; they stay as they are, since {unstood}"),
            ),

            None => {}
        }
    }

    pub fn cuts_into_regions(
        &mut self,
        of: Option<&BTreeSet<Id>>,
        grid: Grid,
        stage: Option<&Stage>,
    ) {
        let texts = self.texts_of_the_scripts(stage);
        let Some(document) = &mut self.document else {
            return;
        };
        let bounds_of = |id: &Id| {
            [
                stage.and_then(|stage| bounds_of(stage, id)),
                document.room_of(id),
            ]
            .into_iter()
            .flatten()
            .reduce(around)
        };

        let cutting = match of {
            Some(of) => document.cut_out(of, grid.seen_from, bounds_of),
            None => document.cut_by_a_grid(grid, &texts, bounds_of),
        };

        if cutting.pieces.is_empty() {
            self.messages.say(
                Level::WARN,
                "Nothing here can be a region: all of it is wider than a cell, or is a person, a \
                 view, a panel or what they name"
                    .to_owned(),
            );

            return;
        }

        let shelf = filing::Regions::of(document.path());
        let mut written = Vec::new();

        let cut = document.is_cut(&cutting, &texts, |piece, text| {
            let (path, named) = shelf.free(&piece.called)?;

            filing::writes_a_prefab(&path, text)?;
            written.push(path);

            Ok(named)
        });

        match cut {
            Ok((regions, still_said)) => {
                self.messages.say(
                    Level::INFO,
                    format!(
                        "Cut into {} regions in {}; {} things stay in the scene itself",
                        regions.len(),
                        shelf.folder.display(),
                        cutting.stays.len()
                    ),
                );

                for still in &still_said {
                    self.messages.say(Level::WARN, still.to_string());
                }

                self.choose_all(regions);
            }

            Err(refusal) => {
                filing::takes_back(&written);

                match refusal {
                    Refusal::Unstood(unstood) => self.messages.say(
                        Level::WARN,
                        format!("The scene stays as it is, since {unstood}"),
                    ),

                    Refusal::Failed(error) => {
                        self.tried::<()>(Err(error));
                    }
                }
            }
        }

        self.files.look_again();
    }

    pub fn texts_of_the_scripts(&self, stage: Option<&Stage>) -> Texts {
        let (Some(document), Some(stage)) = (&self.document, stage) else {
            return BTreeMap::new();
        };

        document
            .scene()
            .entities
            .values()
            .filter_map(|written| written.parts.get(SCRIPT)?.get(FILE)?.as_str())
            .map(|file| (file.to_owned(), stage.texts_of_a_script(file)))
            .collect()
    }

    pub fn begins_to_play(&mut self) {
        self.plays = true;
        self.is_held = false;
        self.made = Made::default();
    }

    pub fn refuses_at_an_earlier_moment(&self) -> bool {
        let wait = self.looking_back.wait();

        if let Some(wait) = wait {
            self.messages.say(Level::INFO, wait.to_string());
        }

        wait.is_some()
    }

    pub fn puts_away(&mut self) {
        self.document = None;
        self.files = Files::default();
        self.versions = Versions::default();
        self.bringing = Bringing::default();
        self.closes_what_is_shown_of_a_file();
        self.chosen.clear();
        self.foremost = None;
        self.kept_back = KeptBack::default();
        self.plays = false;
        self.seats = Seats::default();
        self.scripts.stood = None;
    }

    pub fn where_scripts_are(&self) -> Option<laurus_runtime::Roots> {
        let document = self.document.as_ref()?;

        Some(laurus_runtime::Roots::of(
            document.path(),
            self.project.as_ref(),
            &self.folders.sources,
        ))
    }

    pub const fn what_playing_asks(&self) -> Ask {
        if self.scripts.stood.is_some() {
            Ask::GoOn(Onward::RunsOn)
        } else if self.plays {
            Ask::Stop
        } else {
            Ask::Play
        }
    }

    pub fn hears_the_faults_of(&mut self, world: &World) {
        let roots = self.plays.then(|| self.where_scripts_are()).flatten();

        self.scripts
            .hears_the_game(self.plays.then_some(world), roots.as_ref());
    }

    pub fn script_at(&self, file: &str) -> Result<PathBuf> {
        let relative = Path::new(file);
        let stays = relative
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir));
        let beside = self
            .document
            .as_ref()
            .map(|document| document.path().with_file_name(""));
        let project = self.project.as_ref().map(|project| project.folder.clone());

        [beside, project, Some(self.folders.sources.clone())]
            .into_iter()
            .flatten()
            .filter(|_| stays)
            .map(|root| root.join(relative))
            .find(|path| files::is_file(path))
            .ok_or_else(|| Error::NoSuchScript {
                file: file.to_owned(),
            })
    }

    pub fn scenes(&self) -> PathBuf {
        self.project
            .as_ref()
            .map_or_else(|| PathBuf::from(SCENES), Opened::scenes)
    }

    pub fn scene_named(&self, word: &str) -> PathBuf {
        let path = Path::new(word);

        if path.components().count() == 1 && path.extension().is_none() && !path.is_dir() {
            return self.scenes().join(path).with_extension("toml");
        }

        match &self.project {
            Some(project) if !path.exists() => project.folder.join(path),
            _ => path.to_owned(),
        }
    }

    pub fn called(&self, document: &Document) -> String {
        let within = self.project.as_ref().and_then(|project| {
            let path = path::absolute(document.path()).ok()?;
            let within = path.strip_prefix(&project.folder).ok()?;

            Some(format!("{}: {}", project.project.name, within.display()))
        });

        within.unwrap_or_else(|| document.path().display().to_string())
    }

    pub fn scripted_by(&self) -> Option<&str> {
        let entities = &self.document.as_ref()?.scene().entities;
        let mut files = self.chosen.iter().map(|id| {
            entities
                .get(id)
                .and_then(|written| written.parts.get(SCRIPT)?.get(FILE)?.as_str())
        });

        let first = files.next()??;

        files.all(|file| file == Some(first)).then_some(first)
    }

    pub fn follows_what_keys_say(&mut self, stage: &mut Stage, drawn_by: (&Context, f32)) {
        let entities = self
            .document
            .as_ref()
            .map(|document| &document.scene().entities);
        let foremost = entities
            .zip(self.foremost.as_ref())
            .and_then(|(entities, foremost)| entities.get(foremost));

        self.speaking.follows(stage, foremost, drawn_by);
    }

    pub fn offers(&self, part: &str) -> &[(String, Value)] {
        if part == SCRIPT && self.scripted_by() == Some(&self.offered.file) {
            &self.offered.variables
        } else {
            &[]
        }
    }

    pub fn follows_the_motion(&mut self, stage: &Stage, passed: Duration) {
        let Some(document) = &self.document else {
            return;
        };

        self.moves = Moves::of(document, stage, self.foremost.as_ref());
        self.slots = self
            .foremost
            .as_ref()
            .map(|id| stage.slots_of(id))
            .unwrap_or_default();

        let lasts = self.moves.lasts(document);
        let is_of_what_is_chosen =
            |preview: &&mut Preview| !self.plays && self.moves.looked() == Some(&preview.looked);

        match (self.preview.as_mut().filter(is_of_what_is_chosen), lasts) {
            (Some(preview), Some(lasts)) => preview.goes_on(document, lasts, passed),
            _ => self.preview = None,
        }
    }

    pub fn another_gesture(&mut self) {
        self.gesture += 1;
    }

    pub const fn hand(&self) -> Hand {
        Hand(self.gesture)
    }

    pub fn types_at(&mut self, moment: f64) -> f64 {
        let hand = self.hand();
        let at = match self.typed_at {
            Some((typed_by, at)) if typed_by == hand => at,
            _ => moment,
        };

        self.typed_at = Some((hand, at));
        self.holds_the_timeline = true;

        at
    }

    pub fn chooses_a_key(&mut self, key: KeyOfALane) {
        self.choose(&key.lane, false);
        self.key = Some(key);
    }

    pub fn removes_the_chosen_key(&mut self) -> bool {
        if self.removes_what_is_chosen_of_the_clip() {
            return true;
        }

        self.key
            .take()
            .zip(self.document.as_mut())
            .is_some_and(|(key, document)| removes_a_key(document, &key))
    }

    pub fn smooths_the_chosen_key(&mut self) -> bool {
        if self.smooths_the_chosen_keys_of_the_clip() {
            return true;
        }

        self.key
            .clone()
            .zip(self.document.as_mut())
            .is_some_and(|(key, document)| smooths_a_key(document, &key))
    }

    pub fn has_a_key_chosen(&self) -> bool {
        self.key.is_some() || matches!(self.clipping.chosen, Some(Chosen::Keys { .. }))
    }

    pub fn choose(&mut self, id: &Id, adds: bool) {
        self.key = None;
        self.clipping.chosen = None;
        self.closes_what_is_shown_of_a_file();

        if !adds {
            self.chosen.clear();
        }

        if adds && self.chosen.remove(id) {
            if self.foremost.as_ref() == Some(id) {
                self.foremost = self.chosen.last().cloned();
            }

            return;
        }

        self.chosen.insert(id.clone());
        self.foremost = Some(id.clone());
    }

    pub fn choose_all(&mut self, ids: BTreeSet<Id>) {
        self.key = None;
        self.clipping.chosen = None;
        self.closes_what_is_shown_of_a_file();
        self.foremost = ids.first().cloned();
        self.chosen = ids;
    }

    pub fn choose_nothing(&mut self) {
        self.key = None;
        self.clipping.chosen = None;
        self.closes_what_is_shown_of_a_file();
        self.chosen.clear();
        self.foremost = None;
    }

    pub fn opens_a_material(&mut self, file: &str) {
        let Some(stands) = self.stands_of(file) else {
            self.tried::<()>(Err(Error::NoSuchMaterial {
                file: file.to_owned(),
            }));

            return;
        };
        let taken_in = self
            .document
            .as_mut()
            .map(|document| document.takes_in_a_material(&stands));

        if let Some(taken_in) = taken_in
            && self.tried(taken_in).is_some()
        {
            self.key = None;
            self.closes_what_is_shown_of_a_file();
            self.material = Some(stands.file);
        }
    }

    pub fn takes_in_an_effect(&mut self, file: &str) -> bool {
        let Some(stands) = self.stands_of(file) else {
            self.tried::<()>(Err(Error::NoSuchEffect {
                file: file.to_owned(),
            }));

            return false;
        };
        let taken_in = self
            .document
            .as_mut()
            .map(|document| document.takes_in_an_effect(&stands));

        taken_in.is_some_and(|taken_in| self.tried(taken_in).is_some())
    }

    pub fn closes_what_is_shown_of_a_file(&mut self) {
        self.material = None;
        self.asked = None;
        self.figuring.open = None;
        self.shows_what_is_shared = false;
    }

    pub fn closes_the_material(&mut self) {
        self.material = None;
    }

    pub fn material_in_whole(&mut self) -> Option<&InWhole> {
        let file = self.material.clone()?;

        self.in_whole_is(&file)
    }

    pub fn in_whole_is(&mut self, file: &str) -> Option<&InWhole> {
        let changed = self.document.as_ref()?.times_changed();
        let stands = [self.material.as_deref(), self.noding.open.as_deref()];

        self.in_whole
            .retain(|known| known.file == file || stands.contains(&Some(known.file.as_str())));
        self.codings
            .retain(|code, _| self.in_whole.iter().any(|known| known.is_worked_by(code)));

        let known_at = self.in_whole.iter().position(|known| known.file == file);
        let is_known = known_at.is_some_and(|at| {
            let known = &self.in_whole[at];

            known.changed == changed
                && known.looked_at.elapsed() < LOOKS_AT_WHAT_IT_IS_MADE_AFTER_EVERY
        });

        if !is_known {
            let roots = self.where_scripts_are()?;
            let drafts = self.document.as_ref()?.material_drafts();

            let anew = InWhole {
                is: material_among(file, &drafts, |file| roots.found(file)),
                file: file.to_owned(),
                changed,
                looked_at: Instant::now(),
            };

            match known_at {
                Some(at) => self.in_whole[at] = anew,
                None => self.in_whole.push(anew),
            }
        }

        self.in_whole.iter().find(|known| known.file == file)
    }

    pub fn material_written_in_slang(&self) -> Option<String> {
        let file = self.material.as_ref()?;
        let known = self.in_whole.iter().find(|known| known.file == *file)?;
        let resolved = known.is.as_ref().ok()?;

        (!resolved.material.code.is_empty() && resolved.by_nodes.is_none()).then(|| file.clone())
    }

    pub fn code_of_the_material(&mut self) -> Option<&Known> {
        let file = self.material.clone()?;

        self.code_of(&file)
    }

    pub fn is_looking_at_code(&self) -> bool {
        self.codings.values().any(Coding::is_awaited)
    }

    pub fn code_of(&mut self, material: &str) -> Option<&Known> {
        let resolved = self.in_whole_is(material)?.is.as_ref().ok()?;
        let file = resolved.material.code.clone();

        if file.is_empty() {
            return None;
        }

        let drafts = drafts_by_nodes(resolved);
        let mut sought = Sought {
            file: file.clone(),
            roots: self.where_scripts_are()?,
            library: self.folders.library.clone(),
            drafts: CodeDrafts::new(),
            shared: self.shared.clone(),
        };
        let coding = self.codings.entry(file).or_default();

        match drafts {
            Ok(drafts) => {
                sought.drafts = drafts;
                coding.of(&sought)
            }

            Err(error) => coding.is_not_even_told(sought, error.messages_of_code()),
        }
    }

    pub fn has_the_code_given(
        &mut self,
        file: &str,
        name: &str,
        value: Option<&Value>,
        hand: Option<Hand>,
    ) {
        if self.has_its_node_given(file, name, value, hand) {
            return;
        }

        let Some(document) = &mut self.document else {
            return;
        };
        let Some(mut material) = document.material(file).cloned() else {
            return;
        };

        match value {
            Some(value) => {
                if let Err(refused) = material.sets_a_value(name, value.clone()) {
                    tracing::warn!("{refused}");

                    return;
                }
            }

            None => material.leaves_a_value_unsaid(name),
        }

        let said = document.has_a_material_say(CHANGES_A_MATERIAL, hand, file, &material);

        self.tried(said);
    }

    pub fn makes_a_code_file_beside(&mut self, material: &str, text: &str) -> Option<String> {
        let place = self
            .shelves()
            .and_then(|shelves| Ok((shelves.code_beside(material)?, shelves)));

        let (path, shelves) = match place {
            Ok(place) => place,

            Err(refused) => {
                self.messages.say(Level::WARN, refused.to_string());

                return None;
            }
        };

        self.tried(filing::makes_code(&path, text))?;

        self.files.look_again();
        self.versions.looks_again();
        self.messages.say(
            Level::INFO,
            format!("Made {}", shelves.name_in_the_project(&path)),
        );

        shelves.named_by_the_scene(&path)
    }

    pub fn works_the_material_out_by_code(&mut self, file: &str) {
        let resolved = self
            .in_whole_is(file)
            .and_then(|known| known.is.as_ref().ok())
            .cloned()
            .unwrap_or_default();

        if resolved.by_nodes.is_some() {
            self.opens_the_nodes(file);
            self.noding.asks_whether_to_take_over = true;
            self.asks.push(Ask::OpenNodes(file.to_owned()));

            return;
        }

        if let Some(named) = self.makes_a_code_file_beside(file, &begun_as(&resolved.material)) {
            self.has_the_material_say(file, CODE, Some(&Value::Text(named.clone())), None);
            self.asks.push(Ask::OpenScript(named));
        }
    }

    pub fn has_the_material_say(
        &mut self,
        file: &str,
        field: &str,
        value: Option<&Value>,
        hand: Option<Hand>,
    ) {
        let in_whole = self
            .in_whole
            .iter()
            .find(|known| known.file == file)
            .and_then(|known| known.is.as_ref().ok())
            .map(|resolved| resolved.material.clone());

        let Some(document) = &mut self.document else {
            return;
        };
        let Some(mut material) = document.material(file).cloned() else {
            return;
        };

        match value {
            Some(value) => {
                let shows = value_a_picture_waits_for(field, value, in_whole.as_ref());

                for (field, value) in [(field, value.clone())].into_iter().chain(shows) {
                    if let Err(refused) = material.set(field, &value) {
                        tracing::warn!("{refused}");

                        return;
                    }
                }
            }

            None => material.leaves_unsaid(field),
        }

        let said = document.has_a_material_say(CHANGES_A_MATERIAL, hand, file, &material);

        self.tried(said);
    }

    pub fn makes_a_material(&mut self, into: Option<&str>, like: &str, says: &MaterialFile) {
        let made = self.makes_a_material_file(into, like, says);

        self.asks.extend(made.map(Ask::OpenMaterial));
    }

    pub fn makes_a_material_file(
        &mut self,
        into: Option<&str>,
        like: &str,
        says: &MaterialFile,
    ) -> Option<String> {
        let place = self
            .shelves()
            .and_then(|shelves| Ok((shelves.material_in(into, like)?, shelves)));

        self.makes_a_file_of_its_own(place, says)
    }

    pub fn makes_a_file_of_its_own(
        &mut self,
        place: std::result::Result<(PathBuf, Shelves), Refused>,
        says: &impl OwnFile,
    ) -> Option<String> {
        let (path, shelves) = match place {
            Ok(place) => place,

            Err(refused) => {
                self.messages.say(Level::WARN, refused.to_string());

                return None;
            }
        };

        self.tried(filing::makes_its_own(&path, says))?;

        self.files.look_again();
        self.versions.looks_again();
        self.messages.say(
            Level::INFO,
            format!("Made {}", shelves.name_in_the_project(&path)),
        );

        shelves.named_by_the_scene(&path)
    }

    pub fn makes_a_plain_material(&mut self, into: Option<&str>) {
        self.makes_a_material(into, A_MATERIAL, &MaterialFile::default());
    }

    pub fn makes_a_material_of(&mut self, picture: &str, into: Option<&str>) {
        let mut material = MaterialFile::default();

        let says = material.set("colour_picture", &Value::Text(picture.to_owned()));

        match says {
            Ok(()) => self.makes_a_material(into, picture, &material),
            Err(refused) => tracing::warn!("{refused}"),
        }
    }

    pub fn makes_a_material_after(&mut self, other: &str, into: Option<&str>) {
        self.makes_a_material(into, other, &MaterialFile::after(other));
    }

    fn follows_what_is_called_anew(&mut self) {
        let Some(document) = &mut self.document else {
            return;
        };

        for [before, now] in document.take_the_files_called_anew() {
            for open in [
                &mut self.material,
                &mut self.noding.open,
                &mut self.storying.open,
                &mut self.figuring.open,
            ] {
                if open.as_ref() == Some(&before) {
                    *open = Some(now.clone());
                }
            }
        }

        for [before, now] in document.take_what_is_called_anew() {
            let follow = |id: &mut Id| {
                if let Some(anew) = called_anew(id, [&before, &now]) {
                    *id = anew;
                }
            };

            self.chosen = mem::take(&mut self.chosen)
                .into_iter()
                .map(|mut id| {
                    follow(&mut id);
                    id
                })
                .collect();
            self.foremost.iter_mut().for_each(follow);
            self.kept_back.is_called_anew([&before, &now]);
            self.preview
                .iter_mut()
                .map(|preview| &mut preview.looked.of)
                .for_each(follow);
            self.called_anew.push([before, now]);
        }
    }

    pub fn calls(&mut self, id: &Id, anew: &Id, stage: Option<&Stage>) {
        let Some(document) = &mut self.document else {
            return;
        };
        let mut carried: BTreeMap<&str, Vec<&Id>> = BTreeMap::new();

        for (id, written) in &document.scene().entities {
            if let Some(file) = written
                .parts
                .get(SCRIPT)
                .and_then(|script| script.get(FILE)?.as_str())
            {
                carried.entry(file).or_default().push(id);
            }
        }

        let still_said: BTreeSet<StillSaid> = stage
            .into_iter()
            .flat_map(|stage| {
                carried.iter().flat_map(|(file, by)| {
                    let texts = stage.texts_of_a_script(file);

                    document.would_still_say(id, anew, by.iter().copied(), &texts)
                })
            })
            .collect();
        let follow = document.calls(id, anew);

        self.messages.say(
            Level::INFO,
            match follow {
                0 => format!("{id} is called {anew} now"),
                1 => format!("{id} is called {anew} now, and one entity that names it follows"),

                _ => {
                    format!("{id} is called {anew} now, and {follow} entities that name it follow")
                }
            },
        );

        for still in &still_said {
            self.messages.say(Level::WARN, still.to_string());
        }

        self.follows_what_is_called_anew();
    }

    pub fn looks_for_what_the_game_made(&mut self, stage: Option<&Stage>) {
        let stage = stage.filter(|stage| self.plays && stage.plays_what_is_edited());
        let mut made = mem::take(&mut self.made);

        if let Some(stage) = stage {
            made.looks_on(self, stage);
            self.made = made;
        }
    }

    pub fn keeps(&mut self, what: Keeps, stage: &Stage) {
        if self.refuses_at_an_earlier_moment() {
            return;
        }

        let of_the_chosen = match &what {
            Keeps::Everything => self
                .chosen
                .iter()
                .filter_map(|id| {
                    let kept = beside(self, stage, id)?.with_everything();

                    Some((Some(id.clone()), kept))
                })
                .collect(),

            Keeps::This(_) | Keeps::Made(_) => Vec::new(),
        };
        let foremost = self.foremost.clone();
        let Some(document) = &mut self.document else {
            return;
        };

        let kept = match what {
            Keeps::Everything => document.keeps(of_the_chosen),
            Keeps::This(written) => document.keeps([(foremost, written)]),

            Keeps::Made(id) => stage
                .copied_out_of_the_game(&id)
                .map_err(|source| Error::Runtime {
                    source: Box::new(source),
                })
                .and_then(|text| {
                    let Some(text) = text else {
                        return Ok(());
                    };

                    self.made
                        .is_kept_as(id, document.keeps_what_was_made(&text)?);

                    Ok(())
                }),
        };

        self.tried(kept);
    }

    pub fn lets_go_of_what_is_gone(&mut self) {
        self.follows_what_is_called_anew();

        let Some(document) = &self.document else {
            return;
        };
        let entities = &document.scene().entities;

        self.chosen.retain(|id| entities.contains_key(id));
        self.kept_back.keeps_only(|id| entities.contains_key(id));

        if self
            .foremost
            .as_ref()
            .is_none_or(|id| !self.chosen.contains(id))
        {
            self.foremost = self.chosen.last().cloned();
        }
    }

    pub fn tried<T>(&self, done: Result<T>) -> Option<T> {
        done.inspect_err(|error| self.messages.complain(error)).ok()
    }

    pub fn goes_back_to(&mut self, deeds_done: usize) {
        if self.refuses_at_an_earlier_moment() {
            return;
        }

        if let Some(document) = &mut self.document {
            document.goes_to(deeds_done);
        }
    }

    pub fn delete_the_chosen(&mut self) {
        if self.refuses_at_an_earlier_moment() {
            return;
        }

        if let Some(document) = &mut self.document {
            document.delete(&self.chosen);
        }

        self.choose_nothing();
    }

    pub fn copy_the_chosen(&self, context: &egui::Context) -> bool {
        if let Some(keys) = self.keys_copied() {
            context.copy_text(keys);

            return true;
        }

        let Some(document) = &self.document else {
            return false;
        };

        if self.chosen.is_empty() {
            return false;
        }

        self.tried(document.copied(&self.chosen))
            .map(|text| context.copy_text(text))
            .is_some()
    }

    pub fn cut_the_chosen(&mut self, context: &egui::Context) {
        if self.copy_the_chosen(context) && !self.removes_what_is_chosen_of_the_clip() {
            self.delete_the_chosen();
        }
    }

    pub fn paste(&mut self, text: &str) {
        if self.refuses_at_an_earlier_moment() {
            return;
        }

        if CopiedPart::is_one(text) {
            self.pastes_a_part(text);

            return;
        }

        if self.pastes_into_the_clip(text) {
            return;
        }

        let pasted = self.document.as_mut().map(|document| document.paste(text));

        if let Some(pasted) = pasted.and_then(|pasted| self.tried(pasted)) {
            self.choose_all(pasted);
            self.scrolls_to_the_foremost = true;
        }
    }

    pub fn moves_the_chosen(&mut self, toward: Toward) {
        if self.refuses_at_an_earlier_moment() {
            return;
        }

        if let Some(document) = &mut self.document {
            document.moves_among_its_siblings(&self.chosen, toward);
            self.scrolls_to_the_foremost = true;
        }
    }

    pub fn duplicate_the_chosen(&mut self) {
        if self.refuses_at_an_earlier_moment() {
            return;
        }

        if let Some(document) = &mut self.document {
            let copies = document.duplicate(&self.chosen);

            self.choose_all(copies);
            self.scrolls_to_the_foremost = true;
        }
    }

    pub fn add(&mut self, like: &str, written: Written) {
        self.add_among(like, written, &Among::ByItsId);
    }

    fn add_among(&mut self, like: &str, written: Written, among: &Among) {
        if let Some(document) = &mut self.document
            && let Some(id) = document.add(like, written, among)
        {
            self.choose(&id, false);
            self.scrolls_to_the_foremost = true;
        }
    }

    pub fn adds_a_curve(&mut self, like: &str, written: Written) {
        if let Some(document) = &mut self.document
            && let Some(id) = lays_a_curve(document, like, written)
        {
            self.choose(&id, false);
            self.scrolls_to_the_foremost = true;
        }
    }

    pub fn has_a_curve_chosen(&self) -> bool {
        self.document
            .as_ref()
            .zip(self.foremost.as_ref())
            .is_some_and(|(document, foremost)| curve_of(document, foremost).is_some())
    }

    pub fn adds_a_point_to_the_curve(&mut self) {
        if let Some(foremost) = self.foremost.clone()
            && let Some(document) = &mut self.document
            && let Some(point) = goes_on_after(document, &foremost)
        {
            self.choose(&point, false);
            self.scrolls_to_the_foremost = true;
        }
    }

    pub fn edits_a_flat_scene(&self) -> bool {
        self.document
            .as_ref()
            .is_some_and(|document| document.scene().part::<Flat>().is_some())
    }

    pub fn add_to_the_plane(&mut self, like: &str, parts: Parts) {
        let [across, up, _] = self.ahead.to_array();
        let mut written = Written {
            parts,
            ..Written::default()
        };

        written.put(&Place {
            at: [across, up, 0.0],
            ..Place::default()
        });
        self.add(like, written);
    }

    pub fn add_to_the_interface(&mut self, like: &str, parts: &Parts) {
        let Some(document) = &self.document else {
            return;
        };
        let entities = &document.scene().entities;

        let parent = self
            .foremost
            .clone()
            .filter(|id| entities.get(id).is_some_and(is_a_panel));

        self.add_to_the_interface_under(like, parts, parent, &Among::Last);
    }

    fn add_to_the_interface_under(
        &mut self,
        like: &str,
        parts: &Parts,
        parent: Option<Id>,
        among: &Among,
    ) {
        let mut written = Written {
            parent,
            parts: parts.clone(),
            ..Written::default()
        };

        written.parts.entry(PANEL.to_owned()).or_default();

        let among = match among {
            Among::ByItsId => &Among::Last,
            _ => among,
        };

        self.add_among(like, written, among);
    }

    pub fn brings_into_the_view(&mut self, files: Vec<PathBuf>, spot: Landing) -> Option<Ticket> {
        let begun = self.bringing.begins(files, Goes::IntoTheView(spot));

        self.tried(begun)
    }

    pub fn brings_to_be_worn(&mut self, files: Vec<PathBuf>, by: BTreeSet<Id>) -> Option<Ticket> {
        let begun = self.bringing.begins(files, Goes::IsWorn { by, slot: None });

        self.tried(begun)
    }

    pub fn stays_where_it_is(&self, id: &Id) -> bool {
        let stays = self
            .document
            .as_ref()
            .and_then(|document| self.kept_back.why_it_stays(document, id));

        if let Some(stays) = &stays {
            self.messages.say(Level::WARN, stays.to_string());
        }

        stays.is_some()
    }

    pub fn keeps_the_chosen_still(&self) -> bool {
        self.foremost
            .as_ref()
            .is_some_and(|id| self.stays_where_it_is(id))
    }

    pub fn wears_a_material(&self, id: &Id) -> bool {
        self.document
            .as_ref()
            .and_then(|document| document.scene().entities.get(id))
            .is_some_and(|written| written.parts.contains_key(MODEL))
    }

    pub fn has_worn(&mut self, by: &BTreeSet<Id>, slot: Option<&str>, material: &str) {
        let wearers: BTreeSet<Id> = by
            .iter()
            .filter(|id| self.wears_a_material(id))
            .cloned()
            .collect();

        if wearers.is_empty() {
            self.messages
                .say(Level::WARN, Refused::NothingWears.to_string());
        } else if let Some(document) = &mut self.document {
            document.has_worn(&wearers, slot, material);
        }
    }

    pub fn brings_into_the_tree(&mut self, files: Vec<PathBuf>, under: Option<Id>, among: Among) {
        let begun = self
            .bringing
            .begins(files, Goes::ToTheTree { under, among });

        self.tried(begun);
    }

    pub fn brings_into_a_folder(&mut self, files: Vec<PathBuf>, folder: Option<String>) {
        let begun = self.bringing.begins(files, Goes::ToAFolder { folder });

        self.tried(begun);
    }

    pub fn brings_into_a_field(&mut self, files: Vec<PathBuf>, into: FieldOfAFile) {
        let FieldOfAFile { of, takes } = into;

        let Some(first) = files.first().cloned() else {
            return;
        };

        let goes = match (of, &self.material) {
            (FieldOf::Part { part, field }, _) => Goes::IntoAField {
                of: self.chosen.clone(),
                part,
                field,
            },

            (FieldOf::Among { part, field, at }, _) => Goes::AmongFiles {
                of: self.chosen.clone(),
                part,
                field,
                at,
            },

            (FieldOf::Slot(slot), _) => Goes::IsWorn {
                by: self.chosen.clone(),
                slot,
            },

            (FieldOf::Node, _) => {
                let Some((file, id)) = self
                    .noding
                    .open
                    .clone()
                    .zip(self.noding.picked.foremost.clone())
                else {
                    return;
                };

                Goes::IntoANode {
                    file,
                    within: self.noding.within.clone(),
                    id,
                }
            }

            (FieldOf::Material { field }, Some(file)) => Goes::IntoAMaterial {
                file: file.clone(),
                field,
            },

            (FieldOf::Value { name }, Some(file)) => Goes::IntoAValue {
                file: file.clone(),
                name,
            },

            (FieldOf::Material { .. } | FieldOf::Value { .. }, None) | (FieldOf::OfAStory, _) => {
                return;
            }
        };

        let takes_several = matches!(goes, Goes::AmongFiles { .. });
        let fits: Vec<PathBuf> = files
            .into_iter()
            .filter(|file| Kind::of(file) == Some(takes))
            .take(if takes_several { MOST_FILES } else { 1 })
            .collect();

        let begun = if fits.is_empty() {
            Err(refused(first, NotTaken::OfAnotherKind))
        } else {
            self.bringing.begins(fits, goes)
        };

        self.tried(begun);
    }

    pub fn takes_in_what_came(&mut self, is_still_learned: impl Fn(Ticket) -> bool) {
        for brought in self.bringing.hears_what_came() {
            let Some(Brought {
                found,
                is_copied,
                lacking,
            }) = self.tried(brought)
            else {
                continue;
            };

            if is_copied {
                self.files.look_again();
                self.messages
                    .say(Level::INFO, format!("{} is in the project now", found.file));
            }

            if !lacking.is_empty() {
                self.messages.say(
                    Level::WARN,
                    format!(
                        "{} names what did not come with it: {}",
                        found.file,
                        lacking.join(", ")
                    ),
                );
            }
        }

        for kept in self.bringing.take_the_packs_kept() {
            if let Some(name) = self.tried(kept) {
                self.messages
                    .say(Level::INFO, format!("{name} is in the project now"));
                self.uses_a_pack_kept(name);
            }
        }

        for (ticket, goes, found) in self.bringing.take_what_is_ready(is_still_learned) {
            match goes {
                Goes::IntoTheView(spot) => {
                    for found in &found {
                        self.place(found, spot.clone());
                    }
                }

                Goes::IntoAField { of, part, field } => {
                    if let (Some(document), Some(found)) = (&mut self.document, found.first()) {
                        let file = Value::Text(found.file.clone());

                        document.set(&of, &part, &field, &file, None);
                    }
                }

                Goes::AmongFiles {
                    of,
                    part,
                    field,
                    at,
                } => {
                    if let Some(document) = &mut self.document {
                        let files: Vec<String> =
                            found.into_iter().map(|found| found.file).collect();

                        document.names_among(&of, (&part, &field), (at, &files));
                    }

                    self.bringing.goes_on_past_the_last(ticket);
                }

                Goes::IntoAMaterial { file, field } => {
                    if let Some(found) = found.first() {
                        let picture = Value::Text(found.file.clone());

                        self.has_the_material_say(&file, &field, Some(&picture), None);
                    }
                }

                Goes::IntoAValue { file, name } => {
                    if let Some(found) = found.first() {
                        let picture = Value::Text(found.file.clone());

                        self.has_the_code_given(&file, &name, Some(&picture), None);
                    }
                }

                Goes::IntoANode { file, within, id } => {
                    if self.noding.stands_in(&file, &within)
                        && let Some(found) = found.first()
                    {
                        let picture = Value::Text(found.file.clone());

                        self.has_a_node_say(&id, FILE, Some(picture.into()), None);
                    }
                }

                Goes::IntoAStory { file, spot } => {
                    if let Some(found) = found.first() {
                        self.has_a_story_name(&file, &spot, &found.file);
                    }
                }

                Goes::AmongTheNodes { file, within, at } => {
                    if self.noding.stands_in(&file, &within) {
                        self.adds_files_by_their_names(&found, at);
                    }
                }

                Goes::IsWorn { by, slot } => {
                    if let Some(found) = found.first() {
                        self.has_worn(&by, slot.as_deref(), &found.file);
                    }
                }

                Goes::ToTheTree { under, mut among } => {
                    for found in &found {
                        let foremost_before = self.foremost.clone();

                        self.place_under(found, under.clone(), among.clone());

                        if self.foremost != foremost_before
                            && let (Among::After(before), Some(placed)) =
                                (&mut among, &self.foremost)
                        {
                            before.clone_from(placed);
                            self.bringing.goes_on_after(ticket, placed);
                        }
                    }
                }

                Goes::ToAFolder { .. } => {}
            }
        }
    }

    pub fn takes_in_what_was_fetched(&mut self) {
        while let Some(fetched) = self.fetching.finishes() {
            match fetched {
                Ok(Landed {
                    named,
                    giver,
                    file,
                    is_from_another_project,
                }) => {
                    self.files.look_again();
                    self.versions.looks_again();
                    self.messages.say(
                        Level::INFO,
                        format!(
                            "{named} of {} is in the project now, as {file}{}",
                            giver.named(),
                            if is_from_another_project {
                                ", taken from another project"
                            } else {
                                ""
                            }
                        ),
                    );
                }

                Err(Error::Fetching { named, source }) if source.is_given_up() => {
                    self.messages
                        .say(Level::INFO, format!("{named} is not fetched after all"));
                }

                Err(error) => self.messages.complain(&error),
            }
        }
    }

    pub fn sets_the_sky(&mut self, file: &str) {
        if let Some(document) = &mut self.document {
            let picture = Value::Text(file.to_owned());

            document.sets_of_the_scene(SETS_THE_SKY, SKY, PICTURE, &picture);
        }
    }

    pub fn place(&mut self, found: &Found, spot: Landing) {
        if found.kind == Kind::Sky {
            self.sets_the_sky(&found.file);

            return;
        }

        self.puts(found, &Lies::InTheWorld(spot));
    }

    fn lays_over(&mut self, found: &Found, at: [f64; 3], under: &Beneath) {
        let Some(document) = &mut self.document else {
            return;
        };

        let parent = document
            .scene()
            .entities
            .contains_key(&under.id)
            .then(|| under.id.clone());
        let hangs_from = parent.as_ref().map_or_else(Standing::default, |id| {
            under.stands.unwrap_or_else(|| document.standing(id))
        });
        let place = hangs_from.place_of(&Standing {
            at: at.into(),
            turned: facing_out(under.facing),
        });

        let written = Written {
            parent,
            ..Written::default().with(&tidied(place)).with(&Decal {
                picture: found.file.clone(),
                ..Decal::default()
            })
        };
        let added = document.add(&called_after(&found.file), written, &Among::ByItsId);

        self.chooses_what_was_added(added);
    }

    fn chooses_what_was_added(&mut self, added: Option<Id>) {
        if let Some(id) = added {
            self.choose(&id, false);
            self.scrolls_to_the_foremost = true;
        }
    }

    pub fn place_under(&mut self, found: &Found, under: Option<Id>, among: Among) {
        self.puts(found, &Lies::InTheTree(under, among));
    }

    fn puts(&mut self, found: &Found, lies: &Lies) {
        if found.kind == Kind::Picture && !self.edits_a_flat_scene() {
            if let Lies::InTheWorld(Landing {
                at,
                under: Some(under),
            }) = lies
            {
                self.lays_over(found, *at, under);

                return;
            }

            let Some(document) = &self.document else {
                return;
            };
            let file = Value::Text(found.file.clone());

            let parts = document.part_with(PICTURE, FILE, &file);
            let like = called_after(&found.file);

            match lies {
                Lies::InTheWorld(_) => self.add_to_the_interface(&like, &parts),

                Lies::InTheTree(under, among) => {
                    self.add_to_the_interface_under(&like, &parts, under.clone(), among)
                }
            }

            return;
        }

        let Some(document) = &mut self.document else {
            return;
        };
        let (place, under, among) = match lies {
            Lies::InTheWorld(spot) => (
                Place {
                    at: spot.at,
                    ..Place::default()
                },
                None,
                &Among::ByItsId,
            ),

            Lies::InTheTree(None, among) => (
                Place {
                    at: self.ahead.to_array(),
                    ..Place::default()
                },
                None,
                among,
            ),

            Lies::InTheTree(Some(under), among) => (Place::default(), Some(under.clone()), among),
        };
        let hung = |written: Written| Written {
            parent: under.clone(),
            ..written
        };
        let file = Value::Text(found.file.clone());

        let placed = match found.kind {
            Kind::Scene => document.place_under(&found.file, &place, under.as_ref(), among),

            Kind::Picture => {
                let on_the_plane = Place {
                    at: [place.at[0], place.at[1], 0.0],
                    ..place
                };

                Ok(document.add(
                    &called_after(&found.file),
                    hung(Written::default().with(&on_the_plane).with(&Sprite {
                        picture: found.file.clone(),
                        ..Sprite::default()
                    })),
                    among,
                ))
            }

            Kind::Model => Ok(document.add(
                &called_after(&found.file),
                hung(Written::default().with(&place).with(&Model {
                    file: found.file.clone(),
                    ..Model::default()
                })),
                among,
            )),

            Kind::Sound => {
                let mut written = hung(Written::default().with(&place));

                written.parts.extend(document.part_with(SOUND, FILE, &file));

                if let Some(sound) = document.registry().part(SOUND)
                    && let Some(table) = written.parts.get(SOUND)
                    && let Ok(table) = sound.with(table, LOOPS, &Value::Flag(true))
                {
                    written.parts.insert(SOUND.to_owned(), table);
                }

                Ok(document.add(&called_after(&found.file), written, among))
            }

            Kind::Video => {
                let mut written = hung(Written::default().with(&place));

                written.parts.extend(document.part_with(VIDEO, FILE, &file));

                if let Some(video) = document.registry().part(VIDEO)
                    && let Some(table) = written.parts.get(VIDEO)
                    && let Ok(table) = video.with(table, FILLS_THE_SCREEN, &Value::Flag(false))
                {
                    written.parts.insert(VIDEO.to_owned(), table);
                }

                Ok(document.add(&called_after(&found.file), written, among))
            }

            Kind::Effect => {
                let mut written = hung(Written::default().with(&place));

                written
                    .parts
                    .extend(document.part_with(EFFECT, FILE, &file));

                Ok(document.add(&called_after(&found.file), written, among))
            }

            Kind::Font
            | Kind::Clip
            | Kind::Sky
            | Kind::Table
            | Kind::Profile
            | Kind::Material
            | Kind::Shader
            | Kind::Values
            | Kind::Story
            | Kind::Data
            | Kind::Words => {
                return;
            }

            Kind::Script => {
                let script = document.part_with(SCRIPT, FILE, &file);

                if !self.chosen.is_empty() && matches!(lies, Lies::InTheWorld(_)) {
                    document.put_parts(&self.chosen, &script);

                    return;
                }

                let mut written = hung(Written::default().with(&place));

                written.parts.extend(script);

                Ok(document.add(&called_after(&found.file), written, among))
            }
        };

        let placed = self.tried(placed).flatten();

        self.chooses_what_was_added(placed);
    }
}
