use std::{
    env, fs, mem,
    path::PathBuf,
    process,
    thread::sleep,
    time::{Duration, Instant},
};

use egui::{
    Context, Event, Key, Modifiers, Pos2, RawInput, Rect,
    accesskit::{Action, ActionRequest, Node, NodeId, TreeId, TreeUpdate},
    vec2,
};
use laurus_runtime::{Folders, Game, Opened, PrefabFiles};
use laurus_scene::{Id, Place, Value};

use super::{NOTHING_CHANGED, OPENS_ITS_SCRIPT, PUTS_BACK, RUNS};
use crate::{
    aloud::is_read_from_now,
    bench::{Ask, Bench},
    commands::NEW_TOOL,
    dock::Pane,
    document::Document,
    editor::tests::aloud::without_a_name,
    log::Messages,
    look,
    panels::{messages, tools},
};

const PROJECT: &str =
    "laurus = \"project\"\nversion = 2\nname = \"Tested\"\nopens = \"yard.toml\"\n";
const YARD: &str = "laurus = \"scene\"\nversion = 1\n\n[entities.post]\nplace.at = [1.0, 0.0, 0.0]\n\n[entities.lamp]\nplace.at = [2.0, 0.0, 0.0]\nlamp.lumens = 100.0\n";
const MARKS: &str = "fn tool() { #{ name: \"Mark\", says: \"Adds a mark.\" } }
fn runs(given) { pick(add(#{ id: free_id(\"mark\") })); }
";
const RAISES: &str = "fn tool() {
    #{ name: \"Raise\", says: \"Raises what is selected.\", takes: [
        #{ name: \"by\", kind: \"number\", says: \"Metres\", first: 1.5, least: 0, most: 10 },
        #{ name: \"steps\", kind: \"whole\", first: 1, least: 1, most: 4 },
        #{ name: \"called\", kind: \"text\" },
        #{ name: \"lit\", kind: \"flag\" },
        #{ name: \"tint\", kind: \"colour\" },
        #{ name: \"way\", kind: \"one_of\", of: [\"up\", \"down\"] },
        #{ name: \"beside\", kind: \"entity\" },
        #{ name: \"what\", kind: \"chosen\" },
    ] }
}

fn runs(given) {
    for id in given.what {
        set_parts(id, #{ place: #{ at: read_part(id, \"place\").at + vec(0, given.by, 0) } });
    }

    if given.lit {
        delete(\"nobody\");
    }
}
";
const DELETES_AS_IT_IS_READ: &str =
    "fn tool() { delete(\"post\"); #{ name: \"Sly\" } }\nfn runs(given) {}\n";
const COMES_WITHIN: Duration = Duration::from_secs(20);
const SETTLES_IN: usize = 3;
const MOST_STOPS: usize = 100;

struct Panes {
    context: Context,
    told_pane: messages::Told,
    bench: Bench,
    told: Option<TreeUpdate>,
    folder: PathBuf,
    time: f64,
    shows_the_log: bool,
}

impl Drop for Panes {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

impl Panes {
    fn with(named: &str, scripts: &[(&str, &str)]) -> Self {
        let folder = env::temp_dir().join(format!("laurus-own-tools-{named}-{}", process::id()));
        let yard = folder.join("yard.toml");

        fs::create_dir_all(folder.join("tools")).expect("a folder");
        fs::write(folder.join("project.toml"), PROJECT).expect("a project");
        fs::write(&yard, YARD).expect("a scene");

        for (file, text) in scripts {
            fs::write(folder.join("tools").join(file), text).expect("a tool");
        }

        let folders = Folders {
            sources: folder.join("sources"),
            library: folder.join("library"),
            settings: folder.join("settings"),
            saves: folder.join("saves"),
            upscalers: folder.join("data"),
            packs: folder.join("packs"),
        };
        let registry = Game::default().registry().clone();
        let mut prefabs = PrefabFiles::beside(&yard, &folders);

        let written = prefabs.opened(&yard, &registry).expect("a scene");
        let mut bench = Bench::new(Messages::default(), folders);

        bench.document = Some(Document::of(&yard, written, prefabs, registry));
        bench.project = Opened::around(&yard);

        let context = Context::default();

        look::dressed(&context);
        is_read_from_now(&context, true);

        let mut panes = Self {
            context,
            told_pane: messages::Told::default(),
            bench,
            told: None,
            folder,
            time: 0.0,
            shows_the_log: false,
        };

        panes.waits_until(|bench| !bench.tooling.is_awaited());
        panes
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
        let Self {
            context,
            told_pane,
            bench,
            shows_the_log,
            ..
        } = self;

        bench.follows_the_tools();

        let mut output = context.run_ui(input, |ui| {
            if *shows_the_log {
                told_pane.show(ui, &bench.messages, None, &mut bench.asks);
            } else {
                tools::show(ui, bench);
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

    fn waits_until(&mut self, comes: impl Fn(&Bench) -> bool) {
        let began = Instant::now();

        loop {
            self.frame(Vec::new());

            if comes(&self.bench) {
                self.settles();

                return;
            }

            assert!(began.elapsed() < COMES_WITHIN, "it never came");

            sleep(Duration::from_millis(5));
        }
    }

    fn nodes(&self) -> impl Iterator<Item = &(NodeId, Node)> {
        self.told.iter().flat_map(|told| &told.nodes)
    }

    fn labels(&self) -> Vec<&str> {
        self.nodes()
            .filter_map(|(_, node)| node.label().or(node.value()))
            .collect()
    }

    fn is_told(&self, said: &str) -> bool {
        self.labels().iter().any(|label| label.contains(said))
    }

    fn clicks(&mut self, said: &str) {
        let target_node = self
            .nodes()
            .find(|(_, node)| {
                node.label().is_some_and(|label| label.contains(said))
                    && node.supports_action(Action::Click)
            })
            .map(|(id, _)| *id)
            .unwrap_or_else(|| panic!("nothing to press is called {said}: {:?}", self.labels()));

        self.frame(vec![Event::AccessKitActionRequest(ActionRequest {
            action: Action::Click,
            target_tree: TreeId::ROOT,
            target_node,
            data: None,
        })]);
        self.settles();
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
    }

    fn goes_by_tab_to(&mut self, said: &str) {
        for _ in 0..MOST_STOPS {
            let told = self.told.as_ref().expect("a tree");
            let is_there = told
                .nodes
                .iter()
                .any(|(id, node)| *id == told.focus && node.label() == Some(said));

            if is_there {
                return;
            }

            self.presses(Key::Tab);
        }

        panic!("{said} is never reached");
    }

    fn document(&self) -> &Document {
        self.bench.document.as_ref().expect("a scene")
    }

    fn height_of(&self, of: &str) -> f64 {
        self.document().scene().entities[&id(of)]
            .part::<Place>()
            .expect("a place")
            .at[1]
    }

    fn names(&self) -> Vec<&str> {
        self.bench
            .tooling
            .each()
            .map(|tool| tool.about.name.as_str())
            .collect()
    }

    fn goes_to(&mut self) -> Option<(PathBuf, usize)> {
        mem::take(&mut self.bench.asks)
            .into_iter()
            .find_map(|ask| match ask {
                Ask::GoToLine { path, line } => Some((path, line)),
                _ => None,
            })
    }
}

#[test]
fn a_tool_that_takes_nothing_runs_as_it_is_asked_for_and_one_that_takes_something_shows_its_rows() {
    let mut panes = Panes::with("asked", &[("mark.rhai", MARKS), ("raise.rhai", RAISES)]);

    panes.bench.asks_for_a_tool("Mark");

    assert_eq!(panes.document().can_undo(), Some("Mark"));
    assert_eq!(panes.bench.chosen, [id("mark")].into());
    assert!(panes.bench.asks.is_empty());

    panes.bench.asks_for_a_tool("Raise");
    panes.settles();

    assert!(panes.bench.asks.contains(&Ask::Show(Pane::Tools)));
    assert_eq!(panes.document().can_undo(), Some("Mark"));

    for said in [
        "Raises what is selected.",
        "What is selected, 1 entity",
        RUNS,
        OPENS_ITS_SCRIPT,
    ] {
        assert!(panes.is_told(said), "{said}: {:?}", panes.labels());
    }
}

#[test]
fn what_is_set_is_kept_run_after_run_until_it_is_put_back() {
    let mut panes = Panes::with("kept", &[("raise.rhai", RAISES)]);

    panes.bench.choose(&id("post"), false);
    panes.clicks(RUNS);

    assert_eq!(panes.height_of("post"), 1.5);

    let tools = panes.bench.tooling.tools();
    let raise = tools.named("Raise").expect("a tool");

    panes
        .bench
        .tooling
        .is_given(raise, "by", Value::Number(2.0));
    panes.clicks(RUNS);
    panes.clicks(RUNS);

    assert_eq!(panes.height_of("post"), 5.5);
    assert!(panes.is_told("Done as one deed"));

    panes.clicks(PUTS_BACK);
    panes.clicks(RUNS);

    assert_eq!(panes.height_of("post"), 7.0);

    if let Some(document) = &mut panes.bench.document {
        document.undo();
    }

    assert_eq!(panes.height_of("post"), 5.5);

    panes.bench.choose_nothing();
    panes.clicks(RUNS);

    assert!(panes.is_told(NOTHING_CHANGED));
    assert_eq!(panes.height_of("post"), 5.5);
}

#[test]
fn a_tool_reaches_what_is_hidden_or_held_as_the_inspector_does_and_leaves_it_so() {
    let mut panes = Panes::with("kept-back", &[("raise.rhai", RAISES)]);
    let both = [id("post"), id("lamp")];

    panes
        .bench
        .kept_back
        .turns_hidden(&both[..1].iter().cloned().collect());
    panes
        .bench
        .kept_back
        .turns_held(&both[1..].iter().cloned().collect());
    panes.bench.choose_all(both.into());
    panes.clicks(RUNS);

    assert_eq!(panes.height_of("post"), 1.5);
    assert_eq!(panes.height_of("lamp"), 1.5);
    assert!(panes.bench.kept_back.hides(panes.document(), &id("post")));
    assert!(panes.bench.kept_back.holds(panes.document(), &id("lamp")));
}

#[test]
fn a_run_that_fails_is_told_in_the_pane_and_the_log_and_a_press_goes_to_its_line() {
    let mut panes = Panes::with("fails", &[("raise.rhai", RAISES)]);

    let tools = panes.bench.tooling.tools();
    let raise = tools.named("Raise").expect("a tool");
    let path = panes.folder.join("tools/raise.rhai");

    panes.bench.choose(&id("post"), false);
    panes
        .bench
        .tooling
        .is_given(raise, "lit", Value::Flag(true));
    panes.clicks(RUNS);

    assert_eq!(panes.height_of("post"), 0.0);
    assert_eq!(panes.document().can_undo(), None);

    panes.bench.asks.clear();
    panes.clicks("tools/raise.rhai:20: ");

    assert_eq!(panes.goes_to(), Some((path.clone(), 20)));

    panes.shows_the_log = true;
    panes.settles();
    panes.clicks(messages::OPENS_THE_SCRIPT);

    assert_eq!(panes.goes_to(), Some((path, 20)));
}

#[test]
fn opening_a_project_runs_no_tool_and_one_that_would_do_something_as_it_is_read_is_refused() {
    let panes = Panes::with(
        "opened",
        &[("mark.rhai", MARKS), ("sly.rhai", DELETES_AS_IT_IS_READ)],
    );

    assert_eq!(panes.names(), ["Mark"]);
    assert_eq!(panes.document().scene().entities.len(), 2);
    assert_eq!(panes.document().can_undo(), None);
    assert!(panes.is_told("tools/sly.rhai:1: "), "{:?}", panes.labels());
}

#[test]
fn tools_are_followed_as_they_are_written_renamed_and_broken_and_what_is_amiss_is_told() {
    let mut panes = Panes::with("followed", &[]);

    let tools = panes.folder.join("tools");

    assert!(panes.is_told("No tools"));

    fs::write(tools.join("mark.rhai"), MARKS).expect("a tool");
    panes.waits_until(|bench| bench.tooling.each().count() == 1);

    assert_eq!(panes.names(), ["Mark"]);

    fs::write(tools.join("mark.rhai"), MARKS.replace("Mark", "Marks it")).expect("a tool");
    panes.waits_until(|bench| bench.tooling.tools().named("Marks it").is_some());
    fs::write(tools.join("other.rhai"), MARKS.replace("Mark", "Marks it")).expect("a tool");
    panes.waits_until(|bench| bench.tooling.tools().all.len() == 2);

    assert_eq!(panes.names(), ["Marks it"]);
    assert!(
        panes.is_told("tools/mark.rhai is called Marks it too"),
        "{:?}",
        panes.labels()
    );

    let last = panes.bench.messages.last().expect("a message");

    assert!(last.said.contains("tools/other.rhai"), "{}", last.said);

    fs::write(tools.join("other.rhai"), "fn tool() {").expect("a tool");
    panes.waits_until(|bench| {
        bench
            .messages
            .last()
            .is_some_and(|last| last.said.contains("tools/other.rhai:1: "))
    });
}

#[test]
fn a_new_tool_is_a_script_that_is_opened_and_can_be_run() {
    let mut panes = Panes::with("new", &[]);

    panes.clicks(NEW_TOOL.said);

    assert_eq!(
        panes.goes_to(),
        Some((panes.folder.join("tools/tool.rhai"), 1))
    );

    panes.waits_until(|bench| bench.tooling.each().count() == 1);
    panes.clicks(NEW_TOOL.said);

    assert_eq!(
        panes.goes_to(),
        Some((panes.folder.join("tools/tool-2.rhai"), 1))
    );

    panes.waits_until(|bench| bench.tooling.each().count() == 2);

    assert_eq!(panes.names(), ["New tool 2", "New tool"]);

    panes.bench.choose_all([id("post"), id("lamp")].into());
    panes.clicks(RUNS);

    assert!(panes.is_told("Done as one deed"), "{:?}", panes.labels());
}

#[test]
fn all_in_the_pane_has_a_name_and_a_tool_is_run_by_keys_alone() {
    let mut panes = Panes::with("aloud", &[("raise.rhai", RAISES), ("torn.rhai", "fn")]);

    let nameless: Vec<String> = without_a_name(panes.told.as_ref().expect("a tree"))
        .into_iter()
        .map(|node| format!("{node:?}"))
        .collect();

    assert!(nameless.is_empty(), "{nameless:#?}");

    for row in [
        "by", "steps", "called", "lit", "tint", "way", "beside", "what",
    ] {
        let is_named = |label: &&str| label.to_lowercase().starts_with(row);

        assert!(
            panes.labels().iter().any(is_named),
            "{row}: {:?}",
            panes.labels()
        );
    }

    panes.bench.choose(&id("post"), false);
    panes.goes_by_tab_to(RUNS);
    panes.presses(Key::Enter);

    assert_eq!(panes.height_of("post"), 1.5);
}
