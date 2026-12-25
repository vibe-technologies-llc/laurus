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
    Context, Event, Key, Modifiers, Pos2, RawInput, Rect,
    accesskit::{Action, ActionRequest, Role, TreeId, TreeUpdate},
    vec2,
};
use laurus_runtime::{Folders, Game, Opened, PrefabFiles};
use laurus_scene::Registry;

use super::{
    MATCHES_CASE, REPLACES, REPLACES_ALL, TAKES_WHOLE_WORDS, Writing,
    everywhere::{CLOSES_THE_SEARCH_IN_ALL, FOUND_IN_SCRIPTS, REPLACES_IN_ALL, SEARCHES_ALL},
};
use crate::{
    bench::{Ask, Bench},
    dialog::{Answer, Dialog, REPLACES_EVERYWHERE},
    document::Document,
    log::Messages,
    look,
    scripts::marks::Mark,
    shortcuts::shortcuts,
};

const CONTROL: Modifiers = Modifiers {
    alt: false,
    ctrl: true,
    shift: false,
    mac_cmd: false,
    command: true,
};
const CART: &str = "let lamp = 1;\nlamp + lamp;\n";
const SETTLES_IN: usize = 3;
const MOST_WAITS: usize = 500;

static FOLDERS: AtomicU64 = AtomicU64::new(0);

fn document_of(scene: &Path, folders: &Folders) -> Document {
    let registry = Registry::default();
    let mut prefabs = PrefabFiles::beside(scene, folders);

    let written = prefabs.opened(scene, &registry).expect("a scene");

    Document::of(scene, written, prefabs, registry)
}

struct Pane {
    context: Context,
    writing: Writing,
    bench: Bench,
    dialog: Option<Dialog>,
    answered: Option<Answer>,
    told: Option<TreeUpdate>,
    folder: PathBuf,
    time: f64,
}

impl Pane {
    fn new() -> Self {
        let turn = FOLDERS.fetch_add(1, Ordering::Relaxed);
        let folder = env::temp_dir().join(format!("laurus-pane-{}-{turn}", process::id()));

        fs::create_dir_all(folder.join("scripts")).expect("a folder");
        fs::write(
            folder.join("project.toml"),
            "laurus = \"project\"\nversion = 1\n",
        )
        .expect("a project");
        fs::write(folder.join("scripts/cart.rhai"), CART).expect("a script");
        fs::write(folder.join("scripts/dock.rhai"), "// lamp by the dock\n").expect("a script");

        let folders = Folders {
            sources: folder.join("sources"),
            library: folder.join("library"),
            settings: folder.join("settings"),
            saves: folder.join("saves"),
            upscalers: folder.join("data"),
            packs: folder.join("packs"),
        };
        let mut bench = Bench::new(Messages::default(), folders);

        bench.project = Some(Opened::at(&folder).expect("the project"));
        bench.scripts.scripting = Some(Arc::new(Game::default().scripting()));

        let scene = folder.join("scene.toml");

        fs::write(&scene, "laurus = \"scene\"\nversion = 1\n").expect("a scene");
        bench.document = Some(document_of(&scene, &bench.folders));

        let context = Context::default();

        look::dressed(&context);
        context.enable_accesskit();

        Self {
            context,
            writing: Writing::default(),
            bench,
            dialog: None,
            answered: None,
            told: None,
            folder,
            time: 0.0,
        }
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
            writing,
            bench,
            dialog,
            answered,
            context,
            ..
        } = self;

        let mut output = context.run_ui(input, |ui| {
            shortcuts(ui, bench, types);
            writing.show(ui, bench);

            if let Some(dialog) = dialog {
                let given = dialog.show(ui.ctx(), &[]);

                *answered = given.or(answered.take());
            }
        });

        output.textures_delta.clear();

        if let Some(told) = output.platform_output.accesskit_update.take() {
            self.told = Some(told);
        }
    }

    fn settles(&mut self) {
        for _ in 0..SETTLES_IN {
            self.frame(Vec::new());
        }
    }

    fn waits_for_the_search(&mut self) {
        self.settles();

        for _ in 0..MOST_WAITS {
            if !self.writing.everywhere.is_awaited() {
                break;
            }

            thread::sleep(Duration::from_millis(5));
            self.frame(Vec::new());
        }

        self.settles();
    }

    fn presses(&mut self, modifiers: Modifiers, key: Key) {
        self.frame(vec![
            Event::ModifiersChanged(modifiers),
            Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers,
            },
        ]);
        self.frame(vec![Event::Key {
            key,
            physical_key: None,
            pressed: false,
            repeat: false,
            modifiers,
        }]);
        self.frame(vec![Event::ModifiersChanged(Modifiers::NONE)]);
        self.settles();
    }

    fn types(&mut self, text: &str) {
        self.frame(vec![Event::Text(text.to_owned())]);
        self.settles();
    }

    fn labels(&self) -> Vec<String> {
        self.told
            .iter()
            .flat_map(|told| &told.nodes)
            .filter_map(|(_, node)| node.label().or(node.value()).map(str::to_owned))
            .collect()
    }

    fn is_told(&self, said: &str) -> bool {
        self.labels().iter().any(|label| label == said)
    }

    fn clicks(&mut self, said: &str) {
        let target = self
            .told
            .as_ref()
            .and_then(|told| {
                told.nodes.iter().find(|(_, node)| {
                    node.label() == Some(said) && node.supports_action(Action::Click)
                })
            })
            .map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("nothing to press is called {said}: {:?}", self.labels()));

        self.frame(vec![Event::AccessKitActionRequest(ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node: target,
            data: None,
        })]);
        self.settles();
    }

    fn opens_the_cart(&mut self) {
        let path = self.folder.join("scripts/cart.rhai");

        self.bench.scripts.opens(&path).expect("a tab");

        if let Some(tab) = self.bench.scripts.front_mut() {
            tab.selects = Some(0..0);
        }

        self.settles();
    }

    fn text(&self) -> &str {
        &self.bench.scripts.front().expect("a tab").text
    }

    fn chosen(&self) -> std::ops::Range<usize> {
        let tab = self.bench.scripts.front().expect("a tab");
        let id = egui::Id::unique("script").with(tab.serial);

        super::chosen_in(&self.context, id, &tab.text)
    }

    fn searches_in_all(&mut self, sought: &str) {
        self.presses(CONTROL.plus(Modifiers::SHIFT), Key::F);
        self.asks_were_taken();
        self.types(sought);
        self.waits_for_the_search();
    }

    fn asks_were_taken(&mut self) {
        self.bench.asks.clear();
    }

    fn closes(self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

#[test]
fn ctrl_h_opens_the_search_with_a_row_to_replace_and_ctrl_f_without() {
    let mut pane = Pane::new();

    pane.opens_the_cart();
    pane.presses(CONTROL, Key::H);

    assert!(pane.is_told(REPLACES));
    assert!(pane.is_told(REPLACES_ALL));
    assert!(pane.is_told(MATCHES_CASE));
    assert!(pane.is_told(TAKES_WHOLE_WORDS));
    assert_eq!(pane.text(), CART);

    pane.presses(Modifiers::NONE, Key::Escape);

    assert!(!pane.is_told(REPLACES));

    pane.frame(Vec::new());
    pane.opens_the_cart();
    pane.presses(CONTROL, Key::F);

    assert!(pane.is_told(MATCHES_CASE));
    assert!(!pane.is_told(REPLACES_ALL));

    pane.closes();
}

#[test]
fn replace_goes_to_a_match_first_then_changes_it_and_goes_to_the_next() {
    let mut pane = Pane::new();

    pane.opens_the_cart();
    pane.presses(CONTROL, Key::H);
    pane.types("lamp");

    pane.writing.with = "lamplamp".to_owned();
    pane.clicks(REPLACES);

    assert_eq!(pane.text(), CART);
    assert_eq!(pane.chosen(), 4..8);

    pane.clicks(REPLACES);

    assert_eq!(pane.text(), "let lamplamp = 1;\nlamp + lamp;\n");
    assert_eq!(pane.chosen(), 18..22);

    pane.clicks(REPLACES);
    pane.clicks(REPLACES);

    assert_eq!(pane.text(), "let lamplamp = 1;\nlamplamp + lamplamp;\n");

    pane.closes();
}

#[test]
fn replace_all_is_one_step_of_undo_and_says_how_many() {
    let mut pane = Pane::new();

    pane.opens_the_cart();

    if let Some(tab) = pane.bench.scripts.front_mut() {
        tab.is_marked_with(vec![Mark::at(2)]);
    }

    pane.presses(CONTROL, Key::H);
    pane.types("lamp");
    pane.writing.with = "lampa".to_owned();
    pane.clicks(REPLACES_ALL);

    assert_eq!(pane.text(), "let lampa = 1;\nlampa + lampa;\n");
    assert!(
        pane.bench
            .messages
            .last()
            .is_some_and(|said| said.said == "Replaced 3 matches in cart.rhai")
    );

    let tab = pane.bench.scripts.front_mut().expect("a tab");

    assert_eq!(tab.marked()[0].line, 2);
    assert!(tab.undo(0, 100.0).is_some());
    assert_eq!(tab.text, CART);
    assert!(!tab.can_undo());

    pane.closes();
}

#[test]
fn ctrl_shift_f_lists_matches_of_every_script_by_file_and_enter_opens_the_tab_at_the_match() {
    let mut pane = Pane::new();

    pane.searches_in_all("lamp");

    let found = pane.writing.everywhere.found().expect("a search");
    let files: Vec<(&str, usize)> = found
        .files
        .iter()
        .map(|file| (file.named.as_str(), file.all))
        .collect();

    assert_eq!(files, [("scripts/cart.rhai", 3), ("scripts/dock.rhai", 1)]);
    assert!(pane.is_told("4 matches in 2 files"));
    assert!(pane.is_told("scripts/dock.rhai, 1 match"));
    assert!(pane.is_told("scripts/dock.rhai line 1, column 4: // lamp by the dock"));

    pane.clicks("scripts/cart.rhai line 2, column 1: lamp + lamp;");

    assert_eq!(pane.text(), CART);
    assert_eq!(pane.chosen(), 14..18);

    pane.presses(CONTROL.plus(Modifiers::SHIFT), Key::F);
    pane.presses(Modifiers::NONE, Key::ArrowDown);
    pane.presses(Modifiers::NONE, Key::ArrowDown);
    pane.presses(Modifiers::NONE, Key::Enter);

    assert_eq!(pane.chosen(), 21..25);

    pane.closes();
}

#[test]
fn arrows_go_through_what_was_found_and_escape_closes_the_search_in_all() {
    let mut pane = Pane::new();

    pane.searches_in_all("lamp");
    pane.clicks("scripts/dock.rhai, 1 match");

    assert!(
        pane.bench
            .scripts
            .front()
            .is_some_and(|tab| { tab.name() == "dock.rhai" && tab.text[pane.chosen()] == *"lamp" })
    );
    assert!(pane.is_told(FOUND_IN_SCRIPTS));

    pane.presses(CONTROL.plus(Modifiers::SHIFT), Key::F);
    pane.presses(Modifiers::NONE, Key::Escape);

    assert!(!pane.writing.everywhere.is_shown);
    assert!(!pane.is_told(CLOSES_THE_SEARCH_IN_ALL));

    pane.closes();
}

fn without_a_name(told: &TreeUpdate) -> usize {
    told.nodes
        .iter()
        .filter(|(_, node)| {
            node.supports_action(Action::Click) || node.supports_action(Action::Focus)
        })
        .filter(|(_, node)| {
            !node.is_hidden() && node.label().is_none_or(|label| label.trim().is_empty())
        })
        .filter(|(_, node)| node.role() == Role::Button || node.role() == Role::TextInput)
        .count()
}

#[test]
fn all_that_is_pressed_or_typed_into_in_both_searches_has_a_name() {
    let mut pane = Pane::new();

    pane.opens_the_cart();
    pane.presses(CONTROL, Key::H);
    pane.searches_in_all("lamp");

    let told = pane.told.as_ref().expect("it is told");

    assert_eq!(without_a_name(told), 0);

    pane.closes();
}

#[test]
fn replace_in_all_asks_first_and_changes_nothing_until_it_is_said() {
    let mut pane = Pane::new();

    pane.opens_the_cart();
    pane.searches_in_all("lamp");

    assert!(pane.is_told(SEARCHES_ALL));

    pane.writing.everywhere.with = "sun".to_owned();
    pane.settles();
    pane.clicks(REPLACES_IN_ALL);

    let asked = pane.bench.asks.pop().expect("it asks");
    let Ask::ReplaceInAll(replacing) = asked else {
        panic!("another ask: {asked:?}");
    };

    assert_eq!(replacing.matches, 4);
    assert_eq!(replacing.files.len(), 2);
    assert_eq!(pane.text(), CART);

    pane.dialog = Some(Dialog::ReplaceInAll(replacing.clone()));
    pane.settles();

    assert!(pane.is_told("Replace in 2 files?"));
    assert!(
        pane.labels()
            .iter()
            .any(|said| said.contains("cannot be undone"))
    );

    pane.clicks(REPLACES_EVERYWHERE);

    assert_eq!(
        pane.answered,
        Some(Answer::ReplacesInAll(replacing.clone()))
    );

    pane.dialog = None;

    let done = replacing.does(&mut pane.bench.scripts, pane.time);

    assert_eq!(done.matches, 4);

    pane.waits_for_the_search();

    assert!(pane.is_told("No matches"));

    pane.closes();
}
