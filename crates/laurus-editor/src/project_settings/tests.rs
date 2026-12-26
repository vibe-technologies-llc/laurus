use std::{
    collections::BTreeSet,
    env, fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process,
    sync::atomic::{AtomicUsize, Ordering},
};

use egui::{
    Context, Event, Key, Modifiers, Pos2, RawInput, Rect,
    accesskit::{Action, ActionData, ActionRequest, Node, NodeId, Role, TreeId, TreeUpdate},
    vec2,
};
use laurus_platform::Size;
use laurus_runtime::{Opened, as_png};
use laurus_scene::{Lighting, Project, Release};

use super::{
    ADDS_A_GROUP, ADDS_A_KEY, ALLOW_FLIGHT, DESCRIPTION, Drafted, FOLDER_OF_TESTS,
    FRAME_RATE_LIMIT, FULL_SCREEN, HOMEPAGE, ICON, LICENCE, LIGHTING, MADE_BY, MAKING_AIDS,
    MEMORY_FOR_REGIONS, NAME, PACKAGE, PROGRAM, RELEASE, SHARED_VALUES, SUMMARY, TAKES_MODS,
    WAITING_PANEL, WINDOW_SIZE, saved,
};
use crate::{
    aloud::is_read_from_now,
    dialog::{Answer, Dialog},
    editor::tests::aloud::{labels, without_a_name},
    files::Files,
    keys::OfTheProject,
    lettering::{LANGUAGE, Lettering, NEW_FONT, SUBTITLE_FONT, VOICES},
    look,
};

const HEADER: &str =
    "laurus = \"project\"\nversion = 2\nname = \"Tested\"\nopens = \"yard.toml\"\n";
const SCENE: &str = "laurus = \"scene\"\nversion = 1\n";
const SHARED: &str = "laurus = \"values\"\nversion = 1\n\n[values.rain]\nis = \"number\"\n";
const TALL: f32 = 2400.0;
const SHORT: f32 = 700.0;
const SETTLES_IN: usize = 4;
const MOST_STOPS: usize = 1000;

const SAID_HERE: [(&str, &str); 27] = [
    ("name", NAME),
    ("release", RELEASE),
    ("takes_mods", TAKES_MODS),
    ("icon", ICON),
    ("waiting", WAITING_PANEL),
    ("program", PROGRAM),
    ("program_package", PACKAGE),
    ("flight", ALLOW_FLIGHT),
    ("making_aids", MAKING_AIDS),
    ("frames_a_second", FRAME_RATE_LIMIT),
    ("memory_for_regions", MEMORY_FOR_REGIONS),
    ("lighting", LIGHTING),
    ("window", WINDOW_SIZE),
    ("sound", ADDS_A_GROUP),
    ("values", SHARED_VALUES),
    ("tests", FOLDER_OF_TESTS),
    ("language", LANGUAGE),
    ("fonts", NEW_FONT),
    ("subtitle_font", SUBTITLE_FONT),
    ("voices", VOICES),
    ("bindings", "Keys"),
    ("keys_in_code", ADDS_A_KEY),
    ("summary", SUMMARY),
    ("description", DESCRIPTION),
    ("made_by", MADE_BY),
    ("homepage", HOMEPAGE),
    ("licence", LICENCE),
];
const SAID_ELSEWHERE: [&str; 2] = ["opens", "packs"];

static FOLDERS: AtomicUsize = AtomicUsize::new(0);

struct Shown {
    context: Context,
    dialog: Dialog,
    answer: Option<Answer>,
    told: Option<TreeUpdate>,
    folder: PathBuf,
    height: f32,
    time: f64,
}

impl Drop for Shown {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

fn a_program() -> Vec<u8> {
    let machine: u16 = if cfg!(target_arch = "aarch64") {
        183
    } else {
        62
    };
    let mut program = b"\x7fELF\x02\x01\x01\x00".to_vec();

    program.resize(16, 0);
    program.extend(2_u16.to_le_bytes());
    program.extend(machine.to_le_bytes());
    program.extend([0; 40]);
    program
}

fn a_project(said: &str) -> PathBuf {
    let folder = env::temp_dir().join(format!(
        "laurus-project-settings-{}-{}",
        process::id(),
        FOLDERS.fetch_add(1, Ordering::Relaxed)
    ));
    let pixels = vec![[0.8, 0.4, 0.2, 1.0]; 32 * 32];
    let size = Size {
        width: 32,
        height: 32,
    };

    fs::remove_dir_all(&folder).ok();

    for within in ["art", "built", "game/src", "checks"] {
        fs::create_dir_all(folder.join(within)).expect("a folder");
    }

    fs::write(folder.join("project.toml"), format!("{HEADER}{said}")).expect("a project");
    fs::write(folder.join("yard.toml"), SCENE).expect("a scene");
    fs::write(folder.join("waits.toml"), SCENE).expect("a scene");
    fs::write(folder.join("shared.toml"), SHARED).expect("values");
    fs::write(
        folder.join("broken.toml"),
        "laurus = \"values\"\nversion = 1\nnonsense = [",
    )
    .expect("values");
    fs::write(
        folder.join("art/mark.png"),
        as_png(&pixels, size, false).expect("a picture"),
    )
    .expect("a picture");
    fs::write(folder.join("art/torn.png"), b"torn").expect("a torn picture");
    fs::write(folder.join("art/words.ttf"), b"letters").expect("a font");
    fs::write(
        folder.join("game/Cargo.toml"),
        "[package]\nname = \"game\"\n",
    )
    .expect("a package");
    fs::write(folder.join("built/game"), a_program()).expect("a program");
    fs::set_permissions(folder.join("built/game"), fs::Permissions::from_mode(0o755))
        .expect("its permissions");

    folder
}

fn asked_of(folder: &Path) -> Dialog {
    let opened = Opened::at(folder).expect("a project");
    let files = Files::within(&[folder]);
    let lettering = Lettering::among(&files, folder);

    let drafted = Drafted::among(&files, folder, &opened.project);

    Dialog::OfTheProject(Box::new(OfTheProject::of(
        opened.project,
        lettering,
        drafted,
    )))
}

impl Shown {
    fn of(said: &str) -> Self {
        Self::as_high_as(said, TALL)
    }

    fn as_high_as(said: &str, height: f32) -> Self {
        let folder = a_project(said);
        let context = Context::default();

        look::dressed(&context);
        is_read_from_now(&context, true);

        let mut shown = Self {
            context,
            dialog: asked_of(&folder),
            answer: None,
            told: None,
            folder,
            height,
            time: 0.0,
        };

        shown.settles();
        shown
    }

    fn frame(&mut self, events: Vec<Event>) {
        self.time += 0.5;

        let input = RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1280.0, self.height))),
            time: Some(self.time),
            focused: true,
            events,
            ..RawInput::default()
        };
        let Self {
            context,
            dialog,
            answer,
            ..
        } = self;

        let mut output = context.run_ui(input, |ui| {
            if let Some(answered) = dialog.show(ui.ctx(), &[]) {
                *answer = Some(answered);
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

    fn told(&self) -> &TreeUpdate {
        self.told.as_ref().expect("a tree")
    }

    fn found(&self, named: &str, suits: impl Fn(&Node) -> bool) -> Option<&(NodeId, Node)> {
        self.told()
            .nodes
            .iter()
            .find(|(_, node)| node.label().or(node.value()) == Some(named) && suits(node))
    }

    fn node(&self, named: &str, suits: impl Fn(&Node) -> bool) -> (NodeId, &Node) {
        let (id, node) = self
            .found(named, suits)
            .unwrap_or_else(|| panic!("nothing is called {named}: {:?}", labels(self.told())));

        (*id, node)
    }

    fn is_told(&self, said: &str) -> bool {
        labels(self.told()).iter().any(|label| label.contains(said))
    }

    fn does(&mut self, target_node: NodeId, action: Action, data: Option<ActionData>) {
        self.frame(vec![Event::AccessKitActionRequest(ActionRequest {
            action,
            target_tree: TreeId::ROOT,
            target_node,
            data,
        })]);
        self.settles();
    }

    fn clicks(&mut self, named: &str) {
        let pressed =
            |node: &Node| node.supports_action(Action::Click) && node.role() != Role::SpinButton;
        let target = self
            .found(named, |node| pressed(node) && node.role() != Role::ComboBox)
            .map_or_else(|| self.node(named, pressed).0, |(id, _)| *id);

        self.does(target, Action::Click, None);
    }

    fn sets(&mut self, named: &str, number: f64) {
        let (target, _) = self.node(named, |node| node.role() == Role::SpinButton);

        self.does(
            target,
            Action::SetValue,
            Some(ActionData::NumericValue(number)),
        );
    }

    fn presses(&mut self, key: Key, modifiers: Modifiers) {
        for pressed in [true, false] {
            self.frame(vec![Event::Key {
                key,
                physical_key: None,
                pressed,
                repeat: false,
                modifiers,
            }]);
        }
    }

    fn types(&mut self, named: &str, text: &str) {
        let (target, _) = self.node(named, |node| {
            matches!(node.role(), Role::TextInput | Role::MultilineTextInput)
        });

        self.does(target, Action::Focus, None);
        self.presses(Key::A, Modifiers::COMMAND);
        self.presses(Key::Backspace, Modifiers::NONE);

        if !text.is_empty() {
            self.frame(vec![Event::Text(text.to_owned())]);
        }

        self.settles();
    }

    fn picks(&mut self, row: &str, file: &str) {
        self.clicks(&format!("Choose {}", row.to_lowercase()));
        self.clicks(file);
    }

    fn is_save_held(&self) -> bool {
        self.node("Save", |node| node.role() == Role::Button)
            .1
            .is_disabled()
    }

    fn saves(&mut self) -> Project {
        self.answer = None;
        self.clicks("Save");

        let Some(Answer::TheProjectIs { before, said }) = self.answer.take() else {
            panic!("Save answered nothing");
        };
        let mut opened = Opened::at(&self.folder).expect("a project");

        saved(&mut opened, |_, project| {
            project.takes_what_differs(&before, *said);
        })
        .expect("saved");

        self.dialog = asked_of(&self.folder);
        self.settles();

        Opened::at(&self.folder).expect("a project").project
    }

    fn file(&self) -> String {
        fs::read_to_string(self.folder.join("project.toml")).expect("a project")
    }
}

#[test]
fn the_window_and_how_the_game_plays_are_set_written_and_left_out_again() {
    let mut shown = Shown::of("");

    shown.clicks(WINDOW_SIZE);
    shown.sets("Window wide", 1600.0);
    shown.sets("Window high", 900.0);
    shown.clicks(FULL_SCREEN);
    shown.clicks(FRAME_RATE_LIMIT);
    shown.sets(FRAME_RATE_LIMIT, 30.0);
    shown.clicks(LIGHTING);
    shown.clicks(ALLOW_FLIGHT);
    shown.clicks(MEMORY_FOR_REGIONS);
    shown.sets(MEMORY_FOR_REGIONS, 2048.0);
    shown.types(NAME, "Renamed");

    let project = shown.saves();

    assert_eq!(project.name, "Renamed");
    assert_eq!(project.window.size, Some([1600, 900]));
    assert!(project.window.fills_the_screen);
    assert_eq!(project.frames_a_second, Some(30.0));
    assert_eq!(project.lighting, Some(Lighting::Rasterized));
    assert!(!project.flight);
    assert_eq!(project.memory_for_regions, Some(2048));

    shown.clicks("Path traced");

    assert_eq!(shown.saves().lighting, Some(Lighting::Traced));

    shown.clicks(WINDOW_SIZE);
    shown.clicks(FULL_SCREEN);
    shown.clicks(FRAME_RATE_LIMIT);
    shown.clicks(LIGHTING);
    shown.clicks(ALLOW_FLIGHT);
    shown.clicks(MEMORY_FOR_REGIONS);

    for absent in [
        "Default",
        "Default: path traced",
        "Default: what the card allows",
    ] {
        assert!(
            shown.is_told(absent),
            "{absent}: {:?}",
            labels(shown.told())
        );
    }

    let project = shown.saves();

    assert_eq!(project.window.size, None);
    assert!(!project.window.fills_the_screen);
    assert_eq!(project.frames_a_second, None);
    assert_eq!(project.lighting, None);
    assert!(project.flight);
    assert_eq!(project.memory_for_regions, None);
}

#[test]
fn each_file_is_typed_or_picked_written_and_left_out_again() {
    let mut shown = Shown::of("");

    shown.picks(ICON, "art/mark.png");
    shown.picks(WAITING_PANEL, "waits.toml");
    shown.picks(SHARED_VALUES, "shared.toml");
    shown.types(FOLDER_OF_TESTS, "checks");
    shown.picks(PROGRAM, "built/game");

    assert!(!shown.is_save_held(), "{:?}", labels(shown.told()));

    let project = shown.saves();

    assert_eq!(project.icon.as_deref(), Some("art/mark.png"));
    assert_eq!(project.waiting.as_deref(), Some("waits.toml"));
    assert_eq!(project.values.as_deref(), Some("shared.toml"));
    assert_eq!(project.tests.as_deref(), Some("checks"));
    assert_eq!(project.program.as_deref(), Some("built/game"));

    for row in [ICON, WAITING_PANEL, SHARED_VALUES, FOLDER_OF_TESTS, PROGRAM] {
        shown.clicks(&format!("Leave out the {}", row.to_lowercase()));
    }

    let project = shown.saves();

    assert_eq!(
        [
            project.icon,
            project.waiting,
            project.values,
            project.tests,
            project.program,
        ],
        [None, None, None, None, None]
    );

    shown.types(PACKAGE, "game");

    assert!(!shown.is_save_held(), "{:?}", labels(shown.told()));
    assert_eq!(shown.saves().program_package.as_deref(), Some("game"));

    shown.types(PACKAGE, "");

    assert_eq!(shown.saves().program_package, None);
}

#[test]
fn what_an_export_heeds_is_set_written_and_left_out_again() {
    let mut shown = Shown::of("");

    shown.types(RELEASE, "1.2.0");
    shown.clicks(TAKES_MODS);
    shown.clicks(MAKING_AIDS);

    let project = shown.saves();

    assert_eq!(project.release, Release::read("1.2.0"));
    assert_eq!(
        project
            .release
            .map(|release| release.to_string())
            .as_deref(),
        Some("1.2.0")
    );
    assert!(project.takes_mods);
    assert!(project.making_aids);

    shown.types(RELEASE, "");
    shown.clicks(TAKES_MODS);
    shown.clicks(MAKING_AIDS);

    let project = shown.saves();

    assert_eq!(project.release, None);
    assert!(!project.takes_mods);
    assert!(!project.making_aids);
}

#[test]
fn what_is_said_of_a_game_for_a_shop_is_written_left_out_again_and_held_where_it_is_no_address() {
    let mut shown = Shown::of("");

    shown.types(SUMMARY, "A walk");
    shown.types(DESCRIPTION, "About a yard.");
    shown.types(MADE_BY, "Us");
    shown.types(LICENCE, "GPL-3.0-or-later");
    shown.types(HOMEPAGE, "walk.example");

    assert!(shown.is_told("an address beginning with https://"));
    assert!(shown.is_save_held());

    shown.types(HOMEPAGE, "https://walk.example");

    assert!(!shown.is_save_held());

    let said = shown.saves();

    assert_eq!(said.summary.as_deref(), Some("A walk"));
    assert_eq!(said.description.as_deref(), Some("About a yard."));
    assert_eq!(said.made_by.as_deref(), Some("Us"));
    assert_eq!(said.licence.as_deref(), Some("GPL-3.0-or-later"));
    assert_eq!(said.homepage.as_deref(), Some("https://walk.example"));

    for row in [SUMMARY, DESCRIPTION, MADE_BY, LICENCE, HOMEPAGE] {
        shown.types(row, "");
    }

    let none = shown.saves();

    assert_eq!(
        (
            none.summary,
            none.description,
            none.made_by,
            none.licence,
            none.homepage
        ),
        (None, None, None, None, None)
    );
}

#[test]
fn a_release_that_does_not_read_is_said_under_its_row_and_holds_save() {
    let mut shown = Shown::of("");

    shown.types(RELEASE, "one");

    assert!(shown.is_told("a release is numbers with dots between them"));
    assert!(shown.is_save_held());

    shown.types(RELEASE, "1");

    assert!(!shown.is_told("a release is numbers with dots between them"));
    assert!(!shown.is_save_held());
}

#[test]
fn a_file_that_is_not_what_its_row_needs_is_said_under_it_and_holds_save() {
    let mut shown = Shown::of("");

    for (row, typed, said) in [
        (ICON, "art/none.png", "art/none.png"),
        (ICON, "art/torn.png", "art/torn.png"),
        (ICON, "../mark.png", "../mark.png"),
        (WAITING_PANEL, "none.toml", "none.toml"),
        (SHARED_VALUES, "broken.toml", "broken.toml"),
        (SHARED_VALUES, "none.toml", "none.toml"),
        (FOLDER_OF_TESTS, "/tests", "/tests"),
        (PROGRAM, "yard.toml", "no header of a program"),
        (PROGRAM, "none", "there is no file there"),
        (PACKAGE, "art", "there is no package to build"),
        (PACKAGE, ".", "not the project itself"),
    ] {
        shown.types(row, typed);

        assert!(
            shown.is_told(said),
            "{row} {typed}: {:?}",
            labels(shown.told())
        );
        assert!(shown.is_save_held(), "{row} {typed}");

        shown.types(row, "");

        assert!(!shown.is_save_held(), "{row} {typed}");
    }

    shown.types(PROGRAM, "built/game");
    shown.types(PACKAGE, "game");

    assert!(shown.is_told("a program or a package to build, not both"));
    assert!(shown.is_save_held());

    shown.types(PROGRAM, "");

    assert!(!shown.is_save_held());
}

#[test]
fn a_file_that_is_mended_on_disk_no_longer_holds_save() {
    let mut shown = Shown::of("");

    shown.types(WAITING_PANEL, "later.toml");

    assert!(shown.is_save_held());

    fs::write(shown.folder.join("later.toml"), SCENE).expect("a scene");
    shown.settles();

    assert!(!shown.is_save_held());
}

#[test]
fn what_was_wrong_in_the_file_already_is_said_and_keeps_nothing_else_from_being_saved() {
    let mut shown = Shown::of("icon = \"art/gone.png\"\n\n[sound.groups]\nvoice = \"effects\"\n");

    assert!(shown.is_told("gone.png"));
    assert!(!shown.is_save_held());

    shown.clicks(TAKES_MODS);

    let saved = shown.saves();

    assert!(saved.takes_mods);
    assert_eq!(saved.icon.as_deref(), Some("art/gone.png"));

    let mut shown = Shown::of("icon = \"art/gone.png\"\n");

    shown.types(ICON, "art/torn.png");

    assert!(shown.is_save_held());
}

#[test]
fn sound_groups_are_added_named_given_one_of_the_five_and_removed() {
    let mut shown = Shown::of("");

    shown.clicks(ADDS_A_GROUP);

    assert!(shown.is_save_held());

    shown.types("Name of group 1", "radio");
    shown.clicks("Group 1 is of");
    shown.clicks("Voices");

    assert!(!shown.is_save_held(), "{:?}", labels(shown.told()));

    let groups = shown.saves().sound.groups;

    assert_eq!(
        groups.into_iter().collect::<Vec<_>>(),
        [("radio".to_owned(), "voices".to_owned())]
    );

    shown.clicks("Remove group 1");

    assert!(shown.saves().sound.groups.is_empty());
}

#[test]
fn a_group_no_project_may_have_is_said_as_the_engine_says_it_and_holds_save() {
    let mut shown = Shown::of("");

    shown.clicks(ADDS_A_GROUP);

    for name in ["Radio", "voices", "all"] {
        shown.types("Name of group 1", name);

        assert!(shown.is_told(name), "{name}: {:?}", labels(shown.told()));
        assert!(shown.is_save_held(), "{name}");
    }

    shown.types("Name of group 1", "radio");

    assert!(!shown.is_save_held());

    shown.clicks(ADDS_A_GROUP);
    shown.types("Name of group 2", "radio");

    assert!(shown.is_told("another group is called this"));
    assert!(shown.is_save_held());

    shown.types("Name of group 2", "horn");

    assert!(!shown.is_save_held());
    assert_eq!(shown.saves().sound.groups.len(), 2);
}

#[test]
fn a_project_with_as_many_groups_as_it_may_have_is_offered_no_more() {
    let groups: Vec<String> = (0..laurus_runtime::MOST_OWN_GROUPS)
        .map(|at| format!("group_{at} = \"effects\""))
        .collect();
    let shown = Shown::of(&format!("\n[sound.groups]\n{}\n", groups.join("\n")));
    let (_, adds) = shown.node(ADDS_A_GROUP, |node| node.role() == Role::Button);

    assert!(adds.is_disabled());
}

#[test]
fn the_keys_the_code_asks_for_are_listed_written_taken_out_again_and_held_where_wrong() {
    let mut shown = Shown::of("");

    shown.clicks(ADDS_A_KEY);

    assert!(shown.is_save_held());

    shown.types("Key asked for 1", "quest.*");
    shown.clicks(ADDS_A_KEY);
    shown.types("Key asked for 2", "a.*.b");

    assert!(shown.is_save_held(), "{:?}", labels(shown.told()));

    shown.types("Key asked for 2", "quest.*");

    assert!(shown.is_told("this key is listed already"));
    assert!(shown.is_save_held());

    shown.types("Key asked for 2", "hud.score");

    assert!(!shown.is_save_held(), "{:?}", labels(shown.told()));
    assert_eq!(shown.saves().keys_in_code, ["quest.*", "hud.score"]);

    shown.clicks("Remove key 1");

    assert_eq!(shown.saves().keys_in_code, ["hud.score"]);

    shown.clicks("Remove key 1");

    assert!(shown.saves().keys_in_code.is_empty());
    assert!(!shown.file().contains("keys_in_code"));
}

#[test]
fn save_writes_nothing_where_nothing_was_changed() {
    let mut shown = Shown::of("# kept\nnot_known = 3\n");

    let before = shown.file();

    shown.saves();

    assert_eq!(shown.file(), before);
}

#[test]
fn what_was_written_meanwhile_stays_where_the_dialogue_did_not_change_it() {
    let mut shown = Shown::of("not_known = 3\n");

    shown.clicks(TAKES_MODS);
    fs::write(
        shown.folder.join("project.toml"),
        format!("{HEADER}not_known = 4\nmaking_aids = true\n"),
    )
    .expect("a project");

    let project = shown.saves();

    assert!(project.takes_mods);
    assert!(project.making_aids);
    assert!(shown.file().contains("not_known = 4"));
}

#[test]
fn all_that_can_be_gone_to_or_pressed_has_a_name_and_is_reached_by_tab() {
    let mut shown = Shown::as_high_as("", SHORT);

    shown.clicks(ADDS_A_GROUP);
    shown.types("Name of group 1", "radio");

    let nameless: Vec<&Node> = without_a_name(shown.told())
        .into_iter()
        .filter(|node| node.role() != Role::ScrollBar)
        .collect();

    assert!(nameless.is_empty(), "{nameless:?}");

    let mut stood = BTreeSet::new();
    let mut gone_by = BTreeSet::new();

    for _ in 0..MOST_STOPS {
        shown.presses(Key::Tab, Modifiers::NONE);
        shown.settles();

        let told = shown.told();

        if !gone_by.insert(told.focus.0) {
            break;
        }

        let Some((_, node)) = told.nodes.iter().find(|(id, _)| *id == told.focus) else {
            continue;
        };
        let Some(named) = node.label() else {
            continue;
        };
        let (_, save) = shown.node("Save", |node| node.role() == Role::Button);
        let bottom = save.bounds().expect("a place").y0;

        if named != "Save" && named != "Cancel" {
            let at = node.bounds().expect("a place");

            assert!(at.y0 >= 0.0 && at.y1 <= bottom, "{named} at {at:?}");
        }

        stood.insert(named.to_owned());
    }

    for named in [
        NAME,
        WINDOW_SIZE,
        FULL_SCREEN,
        ICON,
        "Choose icon",
        FRAME_RATE_LIMIT,
        LIGHTING,
        ALLOW_FLIGHT,
        MEMORY_FOR_REGIONS,
        WAITING_PANEL,
        SHARED_VALUES,
        FOLDER_OF_TESTS,
        RELEASE,
        TAKES_MODS,
        MAKING_AIDS,
        PROGRAM,
        PACKAGE,
        "Name of group 1",
        "Group 1 is of",
        "Remove group 1",
        ADDS_A_GROUP,
        "Save",
        "Cancel",
    ] {
        assert!(stood.contains(named), "{named} is never reached: {stood:?}");
    }
}

#[test]
fn every_field_of_a_project_is_said_here_or_elsewhere() {
    let written = format!("{:#?}", Project::default());
    let fields: BTreeSet<&str> = written
        .lines()
        .filter_map(|line| line.strip_prefix("    "))
        .filter(|line| !line.starts_with(' '))
        .filter_map(|line| line.split_once(':'))
        .map(|(field, _)| field)
        .filter(|field| *field != "besides")
        .collect();
    let said: BTreeSet<&str> = SAID_HERE
        .iter()
        .map(|(field, _)| *field)
        .chain(SAID_ELSEWHERE)
        .collect();
    let shown = Shown::of("");

    assert_eq!(fields, said);

    for (field, label) in SAID_HERE {
        assert!(shown.is_told(label), "{field}: {:?}", labels(shown.told()));
    }
}
