use std::{
    env, fs,
    path::{Path, PathBuf},
    process,
    sync::{
        Arc,
        atomic::{AtomicU64, Ordering},
    },
    thread,
    time::Duration,
};

use egui::{
    Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect,
    accesskit::{Action, ActionRequest, NodeId, Role, TreeId, TreeUpdate},
    vec2,
};
use laurus_runtime::{Folders, Game, Opened, PrefabFiles, Vocabulary};
use laurus_scene::{CastFile, Registry};
use laurus_script::faults_of;
use parking_lot::Mutex;

use super::Begun;
use crate::{
    aloud::is_read_from_now,
    bench::{Ask, Bench},
    dialog::{Answer, Dialog},
    document::Document,
    files::{Files as Listed, Kind},
    log::Messages,
    look,
    panels::files::{DOUBLES_IT, Files, SHOWS_IT_IN_THE_FILES},
    shortcuts::shortcuts,
    shown::Desktop,
};

const CONTROL: Modifiers = Modifiers {
    alt: false,
    ctrl: true,
    shift: false,
    mac_cmd: false,
    command: true,
};
const PROJECT: &str =
    "laurus = \"project\"\nversion = 2\nname = \"Mill\"\nopens = \"scene.toml\"\n";
const SCENE: &str = "laurus = \"scene\"\nversion = 1\n";
const WHOLE: &str = "scripts/whole.rhai";
const MOST_WAITS: usize = 500;

static FOLDERS: AtomicU64 = AtomicU64::new(0);

struct Pane {
    context: Context,
    files: Files,
    bench: Bench,
    dialog: Option<Dialog>,
    told: Option<TreeUpdate>,
    shown: Arc<Mutex<Vec<PathBuf>>>,
    folder: PathBuf,
    time: f64,
}

impl Pane {
    fn new() -> Self {
        let turn = FOLDERS.fetch_add(1, Ordering::Relaxed);
        let folder = env::temp_dir().join(format!("laurus-making-{}-{turn}", process::id()));

        fs::remove_dir_all(&folder).ok();

        for within in ["scripts", "models", "models/box.clips"] {
            fs::create_dir_all(folder.join(within)).expect("a folder");
        }

        for (file, text) in [
            ("project.toml", PROJECT),
            ("scene.toml", SCENE),
            (WHOLE, "fn begins() {}\n"),
            ("models/box.glb", "a model"),
            ("models/box.clips/walk.toml", "a clip"),
        ] {
            fs::write(folder.join(file), text).expect("a file");
        }

        let folders = Folders {
            sources: folder.join("sources"),
            library: folder.join("library"),
            settings: folder.join("settings"),
            saves: folder.join("saves"),
            upscalers: folder.join("data"),
            packs: folder.join("packs"),
        };
        let mut bench = Bench::new(Messages::default(), folders);
        let shown = Arc::new(Mutex::new(Vec::new()));
        let told = shown.clone();

        bench.desktop = Desktop::of(move |path, _| told.lock().push(path));
        bench.project = Some(Opened::at(&folder).expect("the project"));
        bench.document = Some(document_of(&folder.join("scene.toml"), &bench.folders));
        bench.files = Listed::within(&[&folder]);

        let context = Context::default();

        look::dressed(&context);
        is_read_from_now(&context, true);

        let mut pane = Self {
            context,
            files: Files::default(),
            bench,
            dialog: None,
            told: None,
            shown,
            folder,
            time: 0.0,
        };

        pane.settles();
        pane
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.5;

        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 700.0))),
            time: Some(self.time),
            focused: true,
            events,
            ..RawInput::default()
        };
        let types = self.context.egui_wants_keyboard_input();
        let Self {
            files,
            bench,
            dialog,
            context,
            ..
        } = self;
        let mut answered = None;

        let mut output = context.run_ui(input, |ui| {
            shortcuts(ui, bench, types);
            bench.files_worked_in.clear();
            files.show(ui, bench);

            if let Some(dialog) = dialog {
                answered = dialog.show(ui.ctx(), &[]);
            }
        });

        output.textures_delta.clear();

        if let Some(told) = output.platform_output.accesskit_update.take() {
            self.told = Some(told);
        }

        self.answers(answered);
        self.does_what_was_asked();
        self.bench.hears_of_what_was_doubled();
    }

    fn answers(&mut self, answered: Option<Answer>) {
        match answered {
            Some(Answer::MakesAFile { of, within, named }) => {
                self.dialog = None;
                self.bench.makes_a_new_file(of, within.as_deref(), &named);
            }

            Some(_) => self.dialog = None,
            None => {}
        }
    }

    fn does_what_was_asked(&mut self) {
        let asks = std::mem::take(&mut self.bench.asks);

        for ask in asks {
            match ask {
                Ask::NewFile { of, within } => {
                    let typed = self.bench.suggested_for_a_new(of);

                    self.dialog = Some(Dialog::NewFile { of, within, typed });
                }

                Ask::Duplicate(files) => self.bench.doubles(&files),
                Ask::ShowInFiles(file) => self.bench.shows_in_the_files(&file),
                Ask::Reveal(file) => self.files.reveals(&file),
                other => self.bench.asks.push(other),
            }
        }
    }

    fn settles(&mut self) {
        for _ in 0..3 {
            self.frame(Vec::new());
        }
    }

    fn waits_for(&mut self, what: &str, has: impl Fn(&Path) -> bool) {
        for _ in 0..MOST_WAITS {
            if has(&self.folder) {
                self.settles();

                return;
            }

            thread::sleep(Duration::from_millis(5));
            self.frame(Vec::new());
        }

        panic!("{what} never came: {:?}", self.said());
    }

    fn presses(&mut self, modifiers: Modifiers, key: Key) {
        let pressed = |is_down| Event::Key {
            key,
            physical_key: None,
            pressed: is_down,
            repeat: false,
            modifiers,
        };

        self.frame(vec![Event::ModifiersChanged(modifiers), pressed(true)]);
        self.frame(vec![pressed(false)]);
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        self.settles();
    }

    fn labels(&self) -> Vec<String> {
        self.told
            .iter()
            .flat_map(|told| &told.nodes)
            .filter_map(|(_, node)| node.label().or(node.value()).map(str::to_owned))
            .collect()
    }

    fn node(&self, said: impl Fn(&str) -> bool) -> (NodeId, Option<Pos2>) {
        self.told
            .iter()
            .flat_map(|told| &told.nodes)
            .find(|(_, node)| {
                node.label().is_some_and(&said)
                    && (node.supports_action(Action::Click) || node.role() == Role::Button)
            })
            .map(|(id, node)| {
                let at = node.bounds().map(|bounds| {
                    Pos2::new(
                        ((bounds.x0 + bounds.x1) / 2.0) as f32,
                        ((bounds.y0 + bounds.y1) / 2.0) as f32,
                    )
                });

                (*id, at)
            })
            .unwrap_or_else(|| panic!("nothing is called that: {:?}", self.labels()))
    }

    fn clicks(&mut self, said: &str) {
        let (target, _) = self.node(|label| label == said);

        self.frame(vec![Event::AccessKitActionRequest(ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: target,
            data: None,
        })]);
        self.settles();
    }

    fn opens_the_menu_of(&mut self, named: &str) {
        let (_, at) = self.node(|label| label.starts_with(named));
        let at = at.expect("a place on the screen");
        let pressed = |is_down| Event::PointerButton {
            pos: at,
            button: PointerButton::Secondary,
            pressed: is_down,
            modifiers: Modifiers::NONE,
        };

        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![pressed(true)]);
        self.frame(vec![pressed(false)]);
        self.settles();
    }

    fn chooses(&mut self, file: &str) {
        self.files.reveals(file);
        self.settles();
        self.bench.files_worked_in = vec![file.to_owned()];
    }

    fn said(&self) -> Vec<String> {
        self.bench
            .messages
            .looked_over(|kept| kept.iter().map(|message| message.said.clone()).collect())
    }

    fn doubles_by_keys(&mut self, file: &str) {
        self.files.reveals(file);
        self.settles();
        self.bench.files_worked_in = vec![file.to_owned()];
        self.presses(CONTROL, Key::D);
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.folder.join(file)).expect("a file")
    }

    fn closes(self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

fn document_of(scene: &Path, folders: &Folders) -> Document {
    let registry = Registry::default();
    let mut prefabs = PrefabFiles::beside(scene, folders);

    let written = prefabs.opened(scene, &registry).expect("a scene");

    Document::of(scene, written, prefabs, Game::default().registry().clone())
}

#[test]
fn a_new_script_table_and_cast_are_written_whole_and_each_reads_by_its_own_reader() {
    let mut pane = Pane::new();

    pane.bench.makes_a_new_file(Begun::Script, None, "door");
    pane.bench.makes_a_new_file(Begun::Words, None, "pl");
    pane.bench
        .makes_a_new_file(Begun::Cast, None, "village.toml");

    let script = pane.read("scripts/door.rhai");
    let words = Vocabulary::read(&pane.read("words/pl.toml")).expect("a table of words");
    let cast = CastFile::read(&pane.read("stories/village.toml")).expect("a cast");

    assert_eq!(script, "fn begins() {\n}\n");
    assert!(faults_of(&script).is_empty());
    assert!(words.faults().is_empty());
    assert_eq!(words.keys().collect::<Vec<_>>(), ["hello"]);
    assert_eq!(cast.people.len(), 1);
    assert_eq!(
        Kind::of(&pane.folder.join("words/pl.toml")),
        Some(Kind::Words)
    );
    assert_eq!(
        Kind::of(&pane.folder.join("stories/village.toml")),
        Some(Kind::Story)
    );

    pane.closes();
}

#[test]
fn a_new_file_is_never_written_over_one_that_is_there_nor_under_a_name_no_file_has() {
    let mut pane = Pane::new();

    pane.bench
        .makes_a_new_file(Begun::Script, Some("scripts"), "whole");
    pane.bench.makes_a_new_file(Begun::Script, None, "../out");
    pane.bench
        .makes_a_new_file(Begun::Words, None, "klingon-ish");

    assert_eq!(pane.read(WHOLE), "fn begins() {}\n");
    assert!(!pane.folder.join("out.rhai").exists());
    assert!(!pane.folder.join("words").exists());
    assert!(
        pane.said().contains(&format!("{WHOLE} is there already")),
        "{:?}",
        pane.said()
    );

    pane.closes();
}

#[test]
fn a_new_table_is_offered_under_the_language_the_project_is_made_in() {
    let pane = Pane::new();

    assert_eq!(pane.bench.suggested_for_a_new(Begun::Words), "en");
    assert_eq!(pane.bench.suggested_for_a_new(Begun::Script), "");

    pane.closes();
}

#[test]
fn a_duplicate_takes_the_next_free_name_and_a_model_takes_its_clips() {
    let mut pane = Pane::new();

    fs::write(pane.folder.join("scripts/whole-2.rhai"), "kept").expect("a file");
    pane.bench.files.look_again();
    pane.doubles_by_keys(WHOLE);
    pane.waits_for("the copy of the script", |folder| {
        folder.join("scripts/whole-3.rhai").exists()
    });
    pane.doubles_by_keys("models/box.glb");
    pane.waits_for("the copy of the model", |folder| {
        folder.join("models/box-2.glb").exists()
    });

    assert_eq!(pane.read("scripts/whole-2.rhai"), "kept");
    assert_eq!(pane.read("scripts/whole-3.rhai"), "fn begins() {}\n");
    assert_eq!(pane.read("models/box-2.clips/walk.toml"), "a clip");
    assert_eq!(pane.read("models/box.clips/walk.toml"), "a clip");

    pane.closes();
}

#[test]
fn a_folder_and_a_table_of_words_are_not_duplicated_and_it_is_said() {
    let mut pane = Pane::new();

    pane.bench.makes_a_new_file(Begun::Words, None, "en");
    pane.bench
        .doubles(&["scripts".to_owned(), "words/en.toml".to_owned()]);

    assert!(!pane.folder.join("scripts-2").exists());
    assert!(!pane.folder.join("words/en-2.toml").exists());
    assert!(
        pane.said()
            .contains(&"A folder is not doubled, only a file".to_owned())
    );
    assert!(
        pane.said()
            .contains(&"A table of words is named by its language".to_owned())
    );

    pane.closes();
}

#[test]
fn a_file_menu_shows_the_file_in_the_desktop_by_name() {
    let mut pane = Pane::new();

    pane.chooses(WHOLE);
    pane.opens_the_menu_of("whole.rhai");
    pane.clicks(SHOWS_IT_IN_THE_FILES);

    assert_eq!(*pane.shown.lock(), [pane.folder.join(WHOLE)]);

    pane.closes();
}

#[test]
fn a_file_menu_duplicates_by_name() {
    let mut pane = Pane::new();

    pane.chooses(WHOLE);
    pane.opens_the_menu_of("whole.rhai");
    pane.clicks(&format!("{DOUBLES_IT} Ctrl+D"));
    pane.waits_for("the copy", |folder| {
        folder.join("scripts/whole-2.rhai").exists()
    });

    pane.closes();
}

#[test]
fn a_script_that_does_not_read_is_told_so_among_the_files() {
    let mut pane = Pane::new();

    fs::write(pane.folder.join(WHOLE), "fn (\n").expect("a script");
    pane.files.reveals(WHOLE);

    for _ in 0..MOST_WAITS {
        pane.bench.follows_scripts_elsewhere();
        pane.frame(Vec::new());

        if pane
            .labels()
            .iter()
            .any(|label| label.starts_with("whole.rhai, script, does not read at line 1: "))
        {
            pane.closes();

            return;
        }

        thread::sleep(Duration::from_millis(5));
    }

    panic!("{:?}", pane.labels());
}
