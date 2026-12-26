use std::{
    env, fs, mem,
    path::{Path, PathBuf},
    process,
    time::Duration,
};

use egui::{
    Context, Event, Key, Modifiers, PointerButton, Pos2, RawInput, Rect,
    accesskit::{Node, NodeId, TreeUpdate},
    vec2,
};
use laurus_git::{Kind, Repository};
use laurus_runtime::{Folders, Game, PrefabFiles};
use laurus_scene::Id;

use crate::{
    aloud::is_read_from_now,
    dialog::{Dialog, MENDS, REMOVES_THE_BRANCH, THROWS_AWAY},
    document::Document,
    editor::{Editor, tests::aloud::without_a_name},
    log::Messages,
    look,
    panels::{
        difference::{AS_A_SCENE, AS_TEXT, NAMED, ONLY_WRITTEN_OTHERWISE},
        git::{ASIDE, MANAGES_BRANCHES, MENDS_THE_LAST, MERGES, MORE, TAKES_BACK},
    },
    shortcuts::shortcuts,
    versions::Versions,
};

const SCENE: &str = "laurus = \"scene\"\nversion = 1\n\n[entities.lamp]\nplace.at = [0.0, 1.0, 0.0]\nlamp.lumens = 500.0\n";
const SETTLES_IN: usize = 4;
const MOST_STOPS: usize = 100;

struct Told {
    context: Context,
    editor: Box<Editor>,
    tree: Option<TreeUpdate>,
    folder: PathBuf,
    time: f64,
}

impl Drop for Told {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

fn a_repository_in(folder: &Path) -> Repository {
    let made = Repository::made(folder).expect("a repository");
    let mut config = fs::read_to_string(folder.join(".git/config")).expect("its config");

    config.push_str(
        "[user]\n\tname = Ada Lovelace\n\temail = ada@example.org\n[credential]\n\thelper =\n",
    );
    fs::write(folder.join(".git/config"), config).expect("a config");
    drop(made);

    Repository::open(folder)
        .expect("a repository")
        .expect("one is there")
}

impl Told {
    fn with(named: &str, writes: impl FnOnce(&Path, &Repository)) -> Self {
        let folder = env::temp_dir().join(format!("laurus-versioned-{named}-{}", process::id()));
        let scene = folder.join("scene.toml");

        fs::remove_dir_all(&folder).ok();
        fs::create_dir_all(&folder).expect("a folder");
        fs::write(&scene, SCENE).expect("a scene");
        fs::write(folder.join(".gitignore"), "settings/\n").expect("what is left out");

        let repository = a_repository_in(&folder);

        repository
            .commit_files(&["scene.toml".to_owned(), ".gitignore".to_owned()], "Begin")
            .expect("a commit");
        writes(&folder, &repository);

        let folders = Folders {
            sources: folder.join("sources"),
            library: folder.join("library"),
            settings: folder.join("settings"),
            saves: folder.join("saves"),
            upscalers: folder.join("data"),
            packs: folder.join("packs"),
        };
        let registry = Game::default().registry().clone();
        let mut prefabs = PrefabFiles::beside(&scene, &folders);

        let written = prefabs.opened(&scene, &registry).expect("a scene");

        let mut editor = Editor::new(Messages::default(), folders);

        editor.bench.document = Some(Document::of(&scene, written, prefabs, registry));
        editor.bench.versions = Versions::of(&folder, true).expect("git");

        let context = Context::default();

        look::dressed(&context);
        is_read_from_now(&context, true);

        let mut told = Self {
            context,
            editor: Box::new(editor),
            tree: None,
            folder,
            time: 0.0,
        };

        told.settles();
        told
    }

    fn changed(named: &str) -> Self {
        Self::with(named, |folder, _| {
            fs::write(folder.join("scene.toml"), SCENE.replace("500.0", "1800.0"))
                .expect("a scene");
            fs::write(folder.join("lamp.rhai"), "fn ready() {}\n").expect("a script");
        })
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.5;

        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(900.0, 900.0))),
            time: Some(self.time),
            focused: true,
            events,
            ..RawInput::default()
        };
        let editor = &mut self.editor;
        let mut answer = None;

        editor.hears_of_git(&[], Duration::ZERO);

        let mut output = self.context.run_ui(input, |ui| {
            if editor.dialog.is_none() {
                shortcuts(ui, &mut editor.bench, false);
            }

            editor.bench.changes_worked_in.clear();
            editor.panels.git.show(ui, &mut editor.bench);

            if let Some(dialog) = &mut editor.dialog {
                answer = dialog.show(ui.ctx(), &[]);
            }
        });

        output.textures_delta.clear();

        if let Some(tree) = output.platform_output.accesskit_update.take() {
            self.tree = Some(tree);
        }

        if let Some(answer) = answer {
            editor.answered(answer);
        }

        for ask in mem::take(&mut editor.bench.asks) {
            editor.does(ask, None);
        }

        editor.hears_of_git(&[], Duration::ZERO);
    }

    fn settles(&mut self) {
        for _ in 0..SETTLES_IN {
            self.frame(Vec::new());
        }
    }

    fn nodes(&self) -> impl Iterator<Item = &(NodeId, Node)> {
        self.tree.iter().flat_map(|tree| &tree.nodes)
    }

    fn labels(&self) -> Vec<&str> {
        self.nodes()
            .filter_map(|(_, node)| node.label().or(node.value()))
            .collect()
    }

    fn stands_on(&self, said: &str) -> bool {
        let tree = self.tree.as_ref().expect("a tree");
        let node_of = |sought: NodeId| {
            tree.nodes
                .iter()
                .find_map(|(id, node)| (*id == sought).then_some(node))
        };

        let Some(focused) = node_of(tree.focus) else {
            return false;
        };
        let stood = focused.active_descendant().and_then(node_of);

        [Some(focused), stood].into_iter().flatten().any(|node| {
            node.label()
                .or(node.value())
                .is_some_and(|label| label.starts_with(said))
        })
    }

    fn presses(&mut self, key: Key) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers: Modifiers::NONE,
            }]);
        }

        self.settles();
    }

    fn presses_with_the_pointer_on(&mut self, said: &str) {
        let bounds = self
            .nodes()
            .filter(|(_, node)| node.label().is_some_and(|label| label.starts_with(said)))
            .find_map(|(_, node)| node.bounds())
            .unwrap_or_else(|| panic!("{said} is nowhere: {:?}", self.labels()));

        let at = Pos2::new(
            (bounds.x0 + bounds.x1) as f32 * 0.5,
            (bounds.y0 + bounds.y1) as f32 * 0.5,
        );

        self.frame(vec![Event::PointerMoved(at)]);

        for pressed in [true, false] {
            self.frame(vec![Event::PointerButton {
                pos: at,
                button: PointerButton::Primary,
                pressed,
                modifiers: Modifiers::NONE,
            }]);
        }

        self.settles();
    }

    fn says(&self, said: &str) -> bool {
        self.labels().iter().any(|label| label.starts_with(said))
    }

    fn goes_by_tab_to(&mut self, said: &str) {
        for _ in 0..MOST_STOPS {
            if self.stands_on(said) {
                return;
            }

            self.presses(Key::Tab);
        }

        panic!("{said} is never reached: {:?}", self.labels());
    }

    fn enters(&mut self, said: &str) {
        self.goes_by_tab_to(said);
        self.presses(Key::Enter);
    }

    fn names_all_that_can_be_gone_to(&self) {
        let tree = self.tree.as_ref().expect("a tree");
        let nameless: Vec<_> = without_a_name(tree)
            .into_iter()
            .map(|node| format!("{:?} {:?}", node.role(), node.bounds()))
            .collect();

        assert!(nameless.is_empty(), "{nameless:#?}");
    }

    fn read(&self, file: &str) -> String {
        fs::read_to_string(self.folder.join(file)).unwrap_or_default()
    }

    fn kind_of(&self, file: &str) -> Option<Kind> {
        self.editor.bench.versions.kind_of(&self.folder.join(file))
    }

    fn last_said(&self) -> String {
        self.editor
            .bench
            .messages
            .last()
            .map(|message| message.said.clone())
            .unwrap_or_default()
    }

    fn repository(&self) -> Repository {
        Repository::open(&self.folder)
            .expect("a repository")
            .expect("one is there")
    }
}

#[test]
fn delete_on_a_changed_file_asks_before_it_is_thrown_away_and_nothing_goes_until_it_is_said() {
    let mut told = Told::changed("delete-key");

    told.goes_by_tab_to("lamp.rhai, ");
    told.presses(Key::Delete);

    assert!(matches!(
        &told.editor.dialog,
        Some(Dialog::ThrowAway { files, unsaved }) if files == &["lamp.rhai"] && unsaved.is_empty()
    ));
    assert!(told.folder.join("lamp.rhai").exists());
    assert!(
        told.labels()
            .iter()
            .any(|label| label.contains("This cannot be undone")),
        "{:?}",
        told.labels()
    );

    told.names_all_that_can_be_gone_to();

    told.presses(Key::Escape);

    assert_eq!(told.editor.dialog, None);
    assert!(told.folder.join("lamp.rhai").exists());

    told.goes_by_tab_to("lamp.rhai, ");
    told.presses(Key::Delete);
    told.enters(THROWS_AWAY);

    assert!(!told.folder.join("lamp.rhai").exists());
    assert_eq!(told.kind_of("lamp.rhai"), None);
    assert_eq!(told.kind_of("scene.toml"), Some(Kind::Modified));
    assert_eq!(told.editor.bench.chosen, [].into());
    assert_eq!(told.last_said(), "Threw away the changes of 1 file");
}

#[test]
fn throwing_away_what_is_ticked_names_each_file_and_what_of_them_is_not_saved() {
    let mut told = Told::changed("unsaved");

    told.editor
        .bench
        .add("lamp", laurus_scene::Written::default());

    told.enters(MORE);
    told.enters("Throw away 2 files…");

    assert!(matches!(
        &told.editor.dialog,
        Some(Dialog::ThrowAway { files, unsaved })
            if files == &["lamp.rhai", "scene.toml"] && unsaved == &["scene.toml"]
    ));
    assert!(told.read("scene.toml").contains("800.0"));

    told.enters(THROWS_AWAY);

    assert_eq!(told.read("scene.toml"), SCENE);
    assert!(!told.folder.join("lamp.rhai").exists());
}

#[test]
fn what_is_ticked_is_put_aside_listed_and_taken_back_by_keys() {
    let mut told = Told::changed("aside");

    let changed = told.read("scene.toml");

    told.editor.panels.git.message = "half a lamp".to_owned();
    told.enters(MORE);
    told.enters("Put aside 2 files");

    assert_eq!(told.read("scene.toml"), SCENE);
    assert!(!told.folder.join("lamp.rhai").exists());
    assert!(told.editor.panels.git.message.is_empty());

    told.enters(&format!("{ASIDE} 1"));
    told.names_all_that_can_be_gone_to();

    assert!(
        told.labels()
            .iter()
            .any(|label| label.starts_with("half a lamp, on ")),
        "{:?}",
        told.labels()
    );

    told.enters(&format!("{TAKES_BACK} half a lamp"));

    assert_eq!(told.read("scene.toml"), changed);
    assert!(told.folder.join("lamp.rhai").exists());
    assert_eq!(told.repository().aside().expect("aside"), []);
    assert_eq!(told.last_said(), "Took back what was put aside");
}

#[test]
fn what_was_put_aside_is_thrown_away_only_once_it_is_said() {
    let mut told = Told::with("forgotten", |folder, repository| {
        fs::write(folder.join("lamp.rhai"), "fn ready() {}\n").expect("a script");
        repository
            .puts_aside(&["lamp.rhai".to_owned()], "a lamp")
            .expect("put aside");
    });

    told.enters(&format!("{ASIDE} 1"));
    told.enters("Throw away a lamp");

    assert!(matches!(
        &told.editor.dialog,
        Some(Dialog::ForgetAside { message, .. }) if message == "a lamp"
    ));

    told.enters("Cancel");

    assert_eq!(told.repository().aside().expect("aside").len(), 1);

    told.enters("Throw away a lamp");
    told.enters(THROWS_AWAY);

    assert_eq!(told.repository().aside().expect("aside"), []);
}

#[test]
fn putting_aside_asks_about_unsaved_work_first() {
    let mut told = Told::changed("aside-unsaved");

    told.editor
        .bench
        .add("lamp", laurus_scene::Written::default());

    told.enters(MORE);
    told.enters("Put aside 2 files");

    assert!(matches!(told.editor.dialog, Some(Dialog::Unsaved { .. })));
    assert!(told.read("scene.toml").contains("800.0"));
    assert_eq!(told.repository().aside().expect("aside"), []);
}

#[test]
fn the_last_commit_is_mended_from_a_dialog_that_begins_with_its_message() {
    let mut told = Told::changed("mended");

    told.enters(MORE);
    told.enters(MENDS_THE_LAST);

    assert!(matches!(
        &told.editor.dialog,
        Some(Dialog::Mend { typed, files: 2 }) if typed == "Begin"
    ));

    told.names_all_that_can_be_gone_to();

    told.enters(MENDS);

    let history = told.repository().history(10).expect("a history");

    assert_eq!(history.len(), 1);
    assert_eq!(history[0].summary, "Begin");
    assert_eq!(told.kind_of("lamp.rhai"), None);
    assert!(
        told.last_said()
            .starts_with("Mended 2 files into the last commit"),
        "{}",
        told.last_said()
    );
}

#[test]
fn a_branch_is_renamed_and_removed_by_keys_and_asked_about_where_commits_would_be_lost() {
    let mut told = Told::with("branches", |folder, repository| {
        repository.make_branch("other").expect("a branch");
        fs::write(folder.join("a.md"), "a\n").expect("written");
        repository
            .commit_files(&["a.md".to_owned()], "A")
            .expect("a commit");
    });

    let repository = told.repository();

    let first = repository
        .branches()
        .expect("branches")
        .into_iter()
        .find(|branch| branch != "other")
        .expect("the first");

    repository.switch_to(&first).expect("switched");
    told.editor.bench.versions.looks_again();
    told.settles();

    told.enters("Branch the project is on");
    told.enters(MANAGES_BRANCHES);
    told.names_all_that_can_be_gone_to();
    told.enters("Rename other");

    assert!(matches!(
        &told.editor.dialog,
        Some(Dialog::RenameBranch { from, typed }) if from == "other" && typed == "other"
    ));

    if let Some(Dialog::RenameBranch { typed, .. }) = &mut told.editor.dialog {
        "brighter".clone_into(typed);
    }

    told.enters("Rename");

    assert!(
        repository
            .branches()
            .expect("branches")
            .contains(&"brighter".to_owned())
    );

    told.enters("Branch the project is on");
    told.enters(MANAGES_BRANCHES);
    told.enters("Remove brighter");

    assert!(matches!(
        &told.editor.dialog,
        Some(Dialog::RemoveBranch { name, commits: 1 }) if name == "brighter"
    ));
    assert_eq!(repository.branches().expect("branches").len(), 2);

    told.enters(REMOVES_THE_BRANCH);

    assert_eq!(repository.branches().expect("branches"), [first]);
}

fn with_a_branch_ahead(named: &str) -> Told {
    Told::with(named, |folder, repository| {
        let first = repository
            .branches()
            .expect("branches")
            .pop()
            .expect("the first");

        repository.make_branch("other").expect("a branch");
        repository.switch_to("other").expect("switched");
        fs::write(folder.join("a.md"), "a\n").expect("written");
        repository
            .commit_files(&["a.md".to_owned()], "A")
            .expect("a commit");
        repository.switch_to(&first).expect("switched back");
    })
}

#[test]
fn a_branch_switched_to_by_keys_leaves_no_menu_open() {
    let mut told = with_a_branch_ahead("switched");

    told.enters("Branch the project is on");
    told.enters("other");

    assert_eq!(told.read("a.md"), "a\n");
    assert!(
        !told.labels().contains(&MANAGES_BRANCHES),
        "{:?}",
        told.labels()
    );
}

#[test]
fn a_branch_merged_by_keys_leaves_no_menu_open() {
    let mut told = with_a_branch_ahead("merged");

    told.enters(MERGES);
    told.enters("other");

    assert_eq!(told.read("a.md"), "a\n");
    assert!(!told.labels().contains(&"other"), "{:?}", told.labels());
}

const CHANGED_LAMP: &str = "lamp, changed, 1 line unfolded";
const ITS_LUMENS: &str = "Lamp: Brightness, 500 lm before, 1800 lm after";

fn with_the_scene_chosen(named: &str, after: &str) -> Told {
    let mut told = Told::with(named, |folder, _| {
        fs::write(folder.join("scene.toml"), after).expect("a scene");
    });

    told.enters("scene.toml, ");
    told
}

#[test]
fn a_changed_scene_is_told_by_entity_and_field_and_walked_and_chosen_by_keys() {
    let after = SCENE.replace("500.0", "1800.0");
    let mut told = with_the_scene_chosen("as-scene", &after);

    assert!(told.says(AS_A_SCENE), "{:?}", told.labels());
    assert!(told.says(CHANGED_LAMP), "{:?}", told.labels());
    assert!(told.says(ITS_LUMENS), "{:?}", told.labels());

    told.names_all_that_can_be_gone_to();

    told.goes_by_tab_to(NAMED);
    told.presses(Key::ArrowDown);

    assert!(told.stands_on(CHANGED_LAMP), "{:?}", told.labels());
    assert_eq!(told.editor.bench.chosen, [].into());

    told.presses(Key::Enter);

    let lamp = Id::new("lamp").expect("an id");

    assert_eq!(told.editor.bench.chosen, [lamp].into());

    told.presses(Key::ArrowLeft);

    assert!(
        told.stands_on("lamp, changed, 1 line folded"),
        "{:?}",
        told.labels()
    );
    assert!(!told.says(ITS_LUMENS), "{:?}", told.labels());

    told.presses(Key::ArrowRight);
    told.presses(Key::ArrowDown);

    assert!(told.stands_on(ITS_LUMENS), "{:?}", told.labels());

    told.presses(Key::ArrowLeft);

    assert!(told.stands_on(CHANGED_LAMP), "{:?}", told.labels());
}

#[test]
fn a_press_on_an_entity_of_the_open_scene_chooses_it_and_the_text_is_a_press_away() {
    let after = SCENE.replace("500.0", "1800.0");
    let mut told = with_the_scene_chosen("as-text", &after);

    told.presses_with_the_pointer_on(CHANGED_LAMP);

    assert_eq!(told.editor.bench.chosen.len(), 1);

    told.enters(AS_TEXT);

    assert!(!told.says(ITS_LUMENS), "{:?}", told.labels());
    assert!(
        told.labels()
            .iter()
            .any(|label| label.contains("lamp.lumens = 1800.0")),
        "{:?}",
        told.labels()
    );
}

#[test]
fn an_entity_of_a_scene_that_is_not_open_is_not_chosen_by_its_like_named_one() {
    let after = SCENE.replace("500.0", "1800.0");
    let mut told = with_another_scene_chosen("other-scene", &after);

    told.goes_by_tab_to(NAMED);
    told.presses(Key::ArrowDown);
    told.presses(Key::Enter);

    assert!(told.stands_on(CHANGED_LAMP), "{:?}", told.labels());
    assert_eq!(told.editor.bench.chosen, [].into());
}

fn with_another_scene_chosen(named: &str, after: &str) -> Told {
    let mut told = Told::with(named, |folder, repository| {
        fs::write(folder.join("other.toml"), SCENE).expect("a scene");
        repository
            .commit_files(&["other.toml".to_owned()], "Another")
            .expect("a commit");
        fs::write(folder.join("other.toml"), after).expect("a scene");
    });

    told.enters("other.toml, ");
    told
}

#[test]
fn a_side_that_reads_as_no_scene_is_shown_as_text_saying_why() {
    let broken = SCENE.replace("version = 1", "version = 99");
    let told = with_another_scene_chosen("broken-side", &broken);

    assert!(
        told.says("Shown as text: the file after does not read as a scene, because "),
        "{:?}",
        told.labels()
    );
    assert!(!told.says(AS_A_SCENE), "{:?}", told.labels());
    assert!(
        told.labels()
            .iter()
            .any(|label| label.contains("version = 99")),
        "{:?}",
        told.labels()
    );

    told.names_all_that_can_be_gone_to();
}

#[test]
fn a_scene_only_written_otherwise_says_so_and_keeps_its_text() {
    let otherwise = SCENE.replace("lamp.lumens = 500.0", "lamp = { lumens = 500.0 }");
    let told = with_the_scene_chosen("written-otherwise", &otherwise);

    assert!(told.says(ONLY_WRITTEN_OTHERWISE), "{:?}", told.labels());
    assert!(told.says(AS_TEXT), "{:?}", told.labels());
}

#[test]
fn what_a_commit_changed_in_a_scene_is_told_as_a_scene() {
    let mut told = Told::with("of-a-commit", |folder, repository| {
        let after = SCENE.replace("500.0", "1800.0");

        fs::write(folder.join("scene.toml"), after).expect("a scene");
        repository
            .commit_files(&["scene.toml".to_owned()], "Brighter")
            .expect("a commit");
    });

    told.enters("History");
    told.enters("Brighter, ");
    told.enters("scene.toml, ");

    assert!(told.says(CHANGED_LAMP), "{:?}", told.labels());
    assert!(told.says(ITS_LUMENS), "{:?}", told.labels());

    told.names_all_that_can_be_gone_to();
}

#[test]
fn of_many_changed_entities_so_many_are_listed_and_the_rest_counted() {
    let crowd: String = (0..600)
        .map(|at| format!("[entities.lamp-{at:03}]\nplace.at = [0.0, 1.0, 0.0]\n"))
        .collect();
    let mut told = with_the_scene_chosen("crowd", &format!("{SCENE}{crowd}"));

    assert!(told.says("600 added"), "{:?}", told.labels());

    told.goes_by_tab_to(NAMED);
    told.presses(Key::End);

    assert!(
        told.stands_on("100 more entities not shown"),
        "{:?}",
        told.labels()
    );
}
