use std::{
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    thread,
    time::Duration,
};

use egui::{
    Context, Event, Key, Modifiers, Pos2, RawInput, Rect,
    accesskit::{Action, ActionRequest, Role, TreeId, TreeUpdate},
    vec2,
};
use laurus_fuzz::Scratch;
use laurus_runtime::{Folders, Game, Opened, PrefabFiles};
use laurus_scene::{Registry, ecs::entity::Entity};
use laurus_script::{Hook, Level, Onward, Settable, Shown, Simple, Standstill};

use super::{
    ALL_THE_MARKS, ELSEWHERE, GOES_TO_A_LINE, MATCHES_CASE, REPLACES, REPLACES_ALL,
    TAKES_WHOLE_WORDS, THE_MARKS, TYPED_ANEW, WHAT_IS_HELD, Writing,
    everywhere::{CLOSES_THE_SEARCH_IN_ALL, FOUND_IN_SCRIPTS, REPLACES_IN_ALL, SEARCHES_ALL},
};
use crate::{
    aloud,
    bench::{Ask, Bench},
    dialog::{Answer, Dialog, REPLACES_EVERYWHERE},
    document::Document,
    files::Files,
    log::Messages,
    look,
    scripts::{marks::Mark, stood::Stood},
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
const LAMPS: &str = "fn lights() {\n    let lamp = 1;\n    lamp + lamp\n}\n";
const SETTLES_IN: usize = 3;
const MOST_WAITS: usize = 500;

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
    _scratch: Scratch,
    time: f64,
}

impl Pane {
    fn new() -> Self {
        let scratch = Scratch::named("laurus-pane");
        let folder = scratch.folder().to_path_buf();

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
            _scratch: scratch,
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

impl Pane {
    fn asks_of(&mut self, said: &str, action: Action) {
        let target = self
            .told
            .as_ref()
            .and_then(|told| {
                told.nodes
                    .iter()
                    .find(|(_, node)| node.label().is_some_and(|label| label.starts_with(said)))
            })
            .map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("nothing is called {said}: {:?}", self.labels()));

        self.frame(vec![Event::AccessKitActionRequest(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node: target,
            data: None,
        })]);
        self.settles();
    }

    fn clicks_the_cross_of(&mut self, said: &str) {
        let bounds = self
            .told
            .as_ref()
            .and_then(|told| {
                told.nodes.iter().find_map(|(_, node)| {
                    node.label()
                        .filter(|label| label.starts_with(said))
                        .and_then(|_| node.bounds())
                })
            })
            .unwrap_or_else(|| panic!("nothing is called {said}: {:?}", self.labels()));
        let at = Pos2::new(
            bounds.x1 as f32 - 8.0,
            ((bounds.y0 + bounds.y1) / 2.0) as f32,
        );
        let pressed = |pressed| Event::PointerButton {
            pos: at,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Modifiers::NONE,
        };

        self.frame(vec![Event::PointerMoved(at)]);
        self.frame(vec![pressed(true)]);
        self.frame(vec![pressed(false)]);
        self.settles();
    }

    fn marked_in_both() -> Self {
        let mut pane = Self::new();

        let cart = pane.folder.join("scripts/cart.rhai");
        let dock = pane.folder.join("scripts/dock.rhai");

        fs::write(&cart, LAMPS).expect("a script");
        pane.bench.scripts.is_marked_with([
            (dock, Mark::at(1)),
            (cart.clone(), Mark::at(3)),
            (cart, Mark::at(2)),
        ]);
        pane.settles();
        pane.clicks(&format!("{THE_MARKS} (3)"));

        pane
    }

    fn rows_of_marks(&self) -> Vec<String> {
        let mut rows: Vec<String> = self
            .labels()
            .into_iter()
            .filter(|label| label.starts_with("scripts/"))
            .collect();

        rows.sort();
        rows.dedup();
        rows
    }

    fn waits_for_what_is_said_of_marks(&mut self, said: &str) {
        for _ in 0..MOST_WAITS {
            if self.rows_of_marks().iter().any(|row| row.ends_with(said)) {
                return;
            }

            thread::sleep(Duration::from_millis(5));
            self.frame(Vec::new());
        }

        panic!("never said {said}: {:?}", self.rows_of_marks());
    }

    fn stands_with(&mut self, level: usize) {
        let held = |name: &str, says: &str, takes| Shown {
            name: name.to_owned(),
            says: says.to_owned(),
            takes,
            ..Shown::default()
        };
        let call = |holds| Level {
            function: "each_frame".to_owned(),
            file: "scripts/cart.rhai".to_owned(),
            line: 1,
            holds,
        };

        let still = Standstill {
            of: Entity::PLACEHOLDER,
            hook: Hook::EachFrame,
            made_of: Vec::new(),
            levels: vec![
                call(vec![held("steps", "0", Some(Settable::Whole))]),
                call(vec![held("steps", "0", None)]),
            ],
            me: held("me", "cart", None),
            is_lent: true,
        };
        let mut stood = Stood::of(still, None);

        stood.level = level;
        self.bench.scripts.stood = Some(stood);
        self.opens_the_cart();
        self.asks_were_taken();
    }

    fn types_into_the_first_held(&mut self, typed: &str) {
        self.asks_of(WHAT_IS_HELD, Action::Focus);
        self.presses(Modifiers::NONE, Key::Home);
        self.presses(Modifiers::NONE, Key::Enter);
        self.presses(CONTROL, Key::A);
        self.types(typed);
    }

    fn is_typing_anew(&self) -> bool {
        self.labels()
            .iter()
            .any(|label| label.starts_with(TYPED_ANEW))
    }

    fn set_to(&self) -> Vec<Simple> {
        self.bench
            .asks
            .iter()
            .filter_map(|ask| match ask {
                Ask::GoOn(Onward::Sets { name, to }) if name == "steps" => Some(to.clone()),
                _ => None,
            })
            .collect()
    }
}

#[test]
fn every_mark_is_listed_by_file_and_line_and_a_press_asks_to_open_it() {
    let mut pane = Pane::marked_in_both();

    pane.waits_for_what_is_said_of_marks("lamp + lamp");

    assert_eq!(
        pane.rows_of_marks(),
        [
            "scripts/cart.rhai:2: let lamp = 1;",
            "scripts/cart.rhai:3: lamp + lamp",
            "scripts/dock.rhai:1: // lamp by the dock, nothing runs on the line",
        ]
    );

    let ordered: Vec<(&str, usize)> = pane
        .bench
        .scripts
        .listing
        .each
        .iter()
        .map(|mark| (mark.file.as_str(), mark.line))
        .collect();

    assert_eq!(
        ordered,
        [
            ("scripts/cart.rhai", 2),
            ("scripts/cart.rhai", 3),
            ("scripts/dock.rhai", 1),
        ]
    );

    pane.asks_were_taken();
    pane.clicks("scripts/cart.rhai:3: lamp + lamp");

    let folder = pane.folder.clone();
    let opened = move |line| Ask::OpenAMark {
        path: folder.join("scripts/cart.rhai"),
        line,
    };

    assert!(
        pane.bench.asks.contains(&opened(3)),
        "{:?}",
        pane.bench.asks
    );

    pane.asks_were_taken();
    pane.asks_of(ALL_THE_MARKS, Action::Focus);
    pane.presses(Modifiers::NONE, Key::Home);
    pane.presses(Modifiers::NONE, Key::Enter);

    assert_eq!(pane.bench.asks, [opened(2)]);

    pane.closes();
}

#[test]
fn a_mark_is_let_go_by_delete_by_its_cross_and_all_of_them_by_one_button() {
    let mut pane = Pane::marked_in_both();

    let folder = pane.folder.clone();
    let gone = move |name: &str, line| Ask::LetsAMarkGo {
        path: folder.join(name),
        line,
    };

    pane.asks_were_taken();
    pane.asks_of(ALL_THE_MARKS, Action::Focus);
    pane.presses(Modifiers::NONE, Key::End);
    pane.asks_were_taken();
    pane.presses(Modifiers::NONE, Key::Delete);

    assert_eq!(pane.bench.asks, [gone("scripts/dock.rhai", 1)]);

    pane.asks_were_taken();
    pane.clicks_the_cross_of("scripts/cart.rhai:3");

    assert_eq!(pane.bench.asks, [gone("scripts/cart.rhai", 3)]);

    pane.asks_were_taken();
    pane.clicks("Let all marks go");

    assert_eq!(pane.bench.asks, [Ask::LetsAllMarksGo]);

    pane.bench.scripts.lets_go_of_every_mark();
    pane.settles();

    assert!(pane.rows_of_marks().is_empty());
    assert!(!pane.is_told(&format!("{THE_MARKS} (0)")));

    pane.closes();
}

#[test]
fn a_mark_whose_file_is_gone_is_said_so() {
    let mut pane = Pane::marked_in_both();

    pane.waits_for_what_is_said_of_marks("lamp + lamp");
    fs::remove_file(pane.folder.join("scripts/dock.rhai")).expect("a file gone");
    pane.waits_for_what_is_said_of_marks("the file is gone");

    pane.closes();
}

#[test]
fn a_held_number_is_typed_anew_where_it_is_and_asked_of_the_game() {
    let mut pane = Pane::new();

    pane.stands_with(0);
    pane.types_into_the_first_held("12");

    assert!(pane.is_typing_anew());
    assert!(pane.set_to().is_empty());

    pane.presses(Modifiers::NONE, Key::Enter);

    assert_eq!(pane.set_to(), [Simple::Whole(12)]);
    assert!(!pane.is_typing_anew());

    pane.asks_were_taken();
    pane.types_into_the_first_held("14");
    pane.asks_of(super::THE_CALLS, Action::Focus);

    assert_eq!(pane.set_to(), [Simple::Whole(14)]);

    pane.closes();
}

#[test]
fn what_is_not_of_its_kind_is_refused_in_words_and_escape_asks_nothing() {
    let mut pane = Pane::new();

    aloud::is_read_from_now(&pane.context, true);
    pane.stands_with(0);
    pane.types_into_the_first_held("1.5");
    pane.presses(Modifiers::NONE, Key::Enter);

    assert!(pane.is_typing_anew());
    assert!(pane.is_told("Not a whole number"));
    assert!(pane.set_to().is_empty());

    pane.presses(Modifiers::NONE, Key::Escape);

    assert!(!pane.is_typing_anew());
    assert!(pane.set_to().is_empty());
    assert!(!pane.bench.asks.contains(&Ask::Stop));

    pane.closes();
}

#[test]
fn what_a_call_above_holds_is_not_typed_anew() {
    let mut pane = Pane::new();

    pane.stands_with(1);
    pane.asks_of(WHAT_IS_HELD, Action::Focus);
    pane.presses(Modifiers::NONE, Key::Home);
    pane.presses(Modifiers::NONE, Key::Enter);

    assert!(!pane.is_typing_anew());
    assert!(pane.set_to().is_empty());

    pane.closes();
}

#[test]
fn ctrl_g_asks_a_line_by_name_and_enter_goes_there() {
    let mut pane = Pane::new();

    pane.opens_the_cart();
    pane.presses(CONTROL, Key::G);

    assert!(pane.is_told(GOES_TO_A_LINE));

    pane.types("2:6");
    pane.presses(Modifiers::NONE, Key::Enter);

    assert_eq!(pane.chosen(), 19..19);
    assert!(!pane.is_told(GOES_TO_A_LINE));

    pane.presses(CONTROL, Key::G);
    pane.types("500");
    pane.presses(Modifiers::NONE, Key::Enter);

    assert_eq!(pane.chosen(), 14..14);
    assert_eq!(pane.text(), CART);

    pane.closes();
}

#[test]
fn ctrl_shift_backslash_goes_to_the_bracket_that_belongs_to_the_one_beside() {
    let mut pane = Pane::new();

    fs::write(pane.folder.join("scripts/cart.rhai"), "f(a, (b))\n").expect("a script");
    pane.opens_the_cart();
    pane.presses(CONTROL, Key::G);
    pane.types("1:2");
    pane.presses(Modifiers::NONE, Key::Enter);
    pane.presses(CONTROL.plus(Modifiers::SHIFT), Key::Backslash);

    assert_eq!(pane.chosen(), 8..8);

    pane.presses(CONTROL.plus(Modifiers::SHIFT), Key::Backslash);

    assert_eq!(pane.chosen(), 1..1);

    pane.closes();
}

#[test]
fn a_script_that_is_not_open_and_does_not_read_is_listed_and_a_press_opens_it_there() {
    let mut pane = Pane::new();

    pane.bench.files = Files::within(&[&pane.folder]);
    pane.opens_the_cart();
    fs::write(pane.folder.join("scripts/dock.rhai"), "let a = 1;\nfn (\n").expect("a script");

    for _ in 0..MOST_WAITS {
        pane.bench.follows_scripts_elsewhere();
        pane.frame(Vec::new());

        if pane.is_told(ELSEWHERE) {
            break;
        }

        thread::sleep(Duration::from_millis(5));
    }

    pane.settles();

    let row = pane
        .labels()
        .into_iter()
        .find(|label| label.starts_with("dock.rhai:2: "))
        .unwrap_or_else(|| panic!("{:?}", pane.labels()));

    pane.clicks(&row);

    assert!(
        pane.bench.asks.iter().any(
            |ask| matches!(ask, Ask::GoToLine { line: 2, path } if path.ends_with("dock.rhai"))
        )
    );

    pane.closes();
}

#[test]
fn f12_in_a_slang_text_moves_the_caret_to_what_is_named_here_and_in_an_import() {
    let mut pane = Pane::new();
    let text = "import near;\nfloat two() { float a = 1; return a + warped(a); }\n";
    let near = "float warped(float at) { return at; }\n";

    let path = pane.folder.join("scripts/a.slang");

    fs::write(&path, text).expect("a text");
    fs::write(pane.folder.join("scripts/near.slang"), near).expect("a text");
    pane.bench.scripts.opens(&path).expect("a tab");
    pane.settles();

    if let Some(tab) = pane.bench.scripts.front_mut() {
        let at = text.find("a + ").expect("a use");

        tab.selects = Some(at..at);
    }

    pane.settles();
    pane.presses(Modifiers::NONE, Key::F12);

    let declared = text.find("a = 1").expect("a local");

    assert_eq!(pane.chosen(), declared..declared + 1);

    if let Some(tab) = pane.bench.scripts.front_mut() {
        let at = text.find("warped").expect("a call");

        tab.selects = Some(at..at);
    }

    for _ in 0..MOST_WAITS {
        pane.frame(Vec::new());

        if !pane.bench.scripts.reached.imported.is_empty() {
            break;
        }

        thread::sleep(Duration::from_millis(5));
    }

    pane.settles();
    pane.asks_were_taken();
    pane.presses(Modifiers::NONE, Key::F12);

    let asked = pane.bench.asks.iter().find_map(|ask| match ask {
        Ask::GoIntoSlang { path, span } => Some((path.clone(), span.clone())),
        _ => None,
    });
    let (into, span) = asked.expect("asked to go");

    pane.bench.scripts.goes_to(&into, span).expect("a tab");
    pane.settles();

    let declared = near.find("warped").expect("a function");

    assert_eq!(pane.text(), near);
    assert_eq!(pane.chosen(), declared..declared + "warped".len());

    pane.closes();
}
