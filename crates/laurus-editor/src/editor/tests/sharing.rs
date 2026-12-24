use std::fs;

use egui::{accesskit::Action, vec2};
use laurus_asset::Plain;
use laurus_platform::Key;
use laurus_scene::{
    Id, SharedFile, SharedIs, Value,
    nodes::{Carries, OF, READS, Sort},
};

use super::Driven;
use crate::{
    bench::Ask,
    dock::Pane,
    panels::{
        canvas::wired::{End, Passes},
        inspector::shared::{ADDS_ONE, ALTERS_LIGHT, REMOVES_IT, TITLE, opens_with},
        nodes::side::READS_ONE,
    },
};

const VALUES: &str = "values.toml";
const WEATHER: &str = r#"laurus = "values"
version = 1

[values.isNight]
is = "switch"

[values.rain]
hint = "How hard it rains"
is = "number"
least = 0.0
most = 1.0
usual = 0.25

[values.team]
is = "colour"
usual = [0.8, 0.1, 0.05]
"#;
const STONE: &str = "materials/stone.toml";
const SAID_OF_STONE: &str = r#"laurus = "material"
version = 1

[nodes.look]
is = "surface"
lies = [248.0, 0.0]

[nodes.end]
is = "end"
lies = [496.0, 0.0]
surface = "look"
"#;
const MOSS: &str = "materials/moss.slang";
const SAID_OF_MOSS: &str = "import laurus;

struct Properties
{
    [Shared(\"rain\")]
    float wet;
};

Surface surfaceAt(Place place, Properties my)
{
    Surface surface = Surface(place);

    surface.roughness = my.wet;

    return surface;
}
";
const A_BALL: &str = "laurus = \"scene\"
version = 1

[entities.stone]
model = { file = \"models/stone.glb\", wears = \"materials/stone.toml\" }
";

impl Driven {
    fn with_weather(named: &str) -> Option<Self> {
        let mut driven = Self::in_a_project(named)?;

        let game = driven.folder.join("game");
        let scene = game.join("scenes/scene.toml");
        let project = fs::read_to_string(game.join("project.toml")).expect("a project");
        let listed = project.replacen("name = ", "values = \"values.toml\"\nname = ", 1);

        fs::create_dir_all(game.join("materials")).expect("a folder");
        fs::create_dir_all(game.join("models")).expect("a folder");
        fs::write(game.join("project.toml"), listed).expect("a project");
        fs::write(game.join(VALUES), WEATHER).expect("values");
        fs::write(game.join(STONE), SAID_OF_STONE).expect("a material");
        fs::write(game.join(MOSS), SAID_OF_MOSS).expect("a text");
        fs::write(game.join("models/stone.glb"), Plain::Ball.as_glb()).expect("a model");
        fs::write(&scene, A_BALL).expect("a scene");

        driven.opens(&scene);
        driven.stage.wait_for_what_is_coming();

        Some(driven)
    }

    fn opens_the_values(&mut self) {
        self.editor.bench.asks.push(Ask::OpenShared(None));

        for _ in 0..4 {
            self.frame(&[]);
        }
    }

    fn shares(&self) -> SharedFile {
        self.editor
            .bench
            .what_is_shared()
            .expect("values that are open")
            .clone()
    }

    fn usual(&self, name: &str) -> Option<Value> {
        self.shares().get(name).map(|shared| shared.is.usual())
    }

    fn played_as(&self, name: &str) -> Option<Value> {
        self.stage
            .shared_values()
            .get(name)
            .map(|shared| shared.is.usual())
    }

    fn opens_the_nodes_of_stone(&mut self) {
        self.editor
            .bench
            .asks
            .push(Ask::OpenNodes(STONE.to_owned()));

        for _ in 0..4 {
            self.frame(&[]);
        }
    }

    fn reads_of(&self, node: &Id) -> [String; 2] {
        let nodes = self
            .document()
            .material(STONE)
            .and_then(|material| material.nodes().cloned())
            .expect("nodes");
        let node = nodes.get(node).expect("a node");

        [node.text(READS), node.text(OF)]
    }
}

#[test]
fn the_values_a_project_shares_are_begun_listed_changed_renamed_and_removed_without_a_pointer() {
    let Some(mut driven) = Driven::in_a_project("sharing-begun") else {
        return;
    };

    driven.opens_the_values();

    let game = driven.folder.join("game");
    let project = fs::read_to_string(game.join("project.toml")).expect("a project");

    assert!(project.contains("values = \"values.toml\""), "{project}");
    assert!(driven.shares().is_empty());
    assert!(driven.said().contains(&TITLE));

    driven.asks_of(ADDS_ONE, Action::Click);
    driven.asks_of("Number", Action::Click);

    let name = driven
        .shares()
        .values()
        .next()
        .map(|(name, _)| name.to_owned());

    assert_eq!(name.as_deref(), Some("value"));
    assert!(driven.said().contains(&REMOVES_IT));

    driven.asks_of("Name", Action::Focus);
    driven.press_with_control(Key::KeyA);
    driven.types("rain");
    driven.press(Key::Enter);

    assert_eq!(driven.usual("rain"), Some(Value::Number(0.0)));
    assert_eq!(driven.usual("value"), None);

    driven.asks_of(ALTERS_LIGHT, Action::Click);

    assert!(!driven.shares().get("rain").expect("rain").lights);

    let slid = driven.finds("0").expect("the row of how hard it rains");

    driven.drag(slid, slid + vec2(40.0, 0.0));

    let Some(Value::Number(rains)) = driven.usual("rain") else {
        panic!("no rain");
    };

    assert!(rains > 0.05 && rains <= 1.0, "{rains}");

    driven.until("the stage has it", |driven| {
        driven.played_as("rain") == Some(Value::Number(rains))
    });

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.usual("rain"), Some(Value::Number(0.0)));

    driven.editor.bench.asks.push(Ask::Save);
    driven.until("it is saved", |driven| !driven.document().is_unsaved());

    let written = fs::read_to_string(game.join(VALUES)).expect("a file");

    assert_eq!(SharedFile::read(&written).expect("values"), driven.shares());

    driven.asks_of(REMOVES_IT, Action::Click);

    assert!(driven.shares().is_empty());

    driven.stops_only_at_what_has_a_name("the shared values");
}

#[test]
fn a_node_reads_the_value_that_fits_where_it_is_joined_and_the_one_chosen_after() {
    let Some(mut driven) = Driven::with_weather("sharing-nodes") else {
        return;
    };

    driven.opens_the_nodes_of_stone();
    driven.editor.bench.adds_a_node(
        Sort::Shared,
        [0.0, 0.0],
        Some(&End {
            node: super::id("look"),
            port: "colour".to_owned(),
            is_given: false,
            passes: Passes::Value(Carries::Colour),
        }),
    );
    driven.frame(&[]);

    let added = driven
        .editor
        .bench
        .noding
        .picked
        .foremost
        .clone()
        .expect("a node");
    let joined_to_a_colour = driven.reads_of(&added);

    driven.editor.bench.has_a_node_read(&added, "team");
    driven.frame(&[]);

    let told = driven.reads();
    let labels = super::aloud::labels(&told);

    assert_eq!(joined_to_a_colour, ["rain", "number"]);
    assert_eq!(driven.reads_of(&added), ["team", "colour"]);
    assert!(labels.contains(&READS_ONE), "{labels:?}");
    assert_eq!(driven.document().can_undo(), Some("change a node"));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.reads_of(&added), ["rain", "number"]);
    assert!(driven.said().contains(&"How hard it rains"));
}

#[test]
fn a_shared_value_is_no_row_of_a_material_and_a_name_no_longer_shared_is_told_at_its_line() {
    let Some(mut driven) = Driven::with_weather("sharing-code") else {
        return;
    };

    driven.editor.opens_a_script(MOSS).expect("a text");

    let is_checked = |driven: &Driven| {
        driven
            .editor
            .bench
            .scripts
            .front()
            .is_some_and(crate::scripts::tab::Tab::is_checked)
    };
    let flaws = |driven: &Driven| -> Vec<(usize, String)> {
        let tab = driven.editor.bench.scripts.front().expect("a tab");

        tab.flaws(&[])
            .into_iter()
            .map(|flaw| (flaw.at.line, flaw.says))
            .collect()
    };

    driven.until("it is read", is_checked);

    assert_eq!(flaws(&driven), []);

    driven.opens_the_values();

    assert!(driven.editor.bench.calls_a_shared_value("rain", "downpour"));

    driven.brings_up(Pane::Scripts);
    driven.until("it is told", |driven| !flaws(driven).is_empty());

    assert_eq!(
        flaws(&driven),
        [(5, "the project shares no value called rain".to_owned())]
    );
    assert!(matches!(
        driven.shares().get("downpour").map(|shared| &shared.is),
        Some(SharedIs::Number { usual: 0.25, .. })
    ));
    assert_eq!(opens_with("downpour"), "What downpour is");
}

#[test]
fn a_file_of_values_the_project_does_not_list_is_not_opened_over_the_one_it_does() {
    let Some(mut driven) = Driven::with_weather("sharing-other") else {
        return;
    };
    let other = driven.folder.join("game/other.toml");

    fs::write(&other, WEATHER).expect("values");
    driven.editor.bench.files.look_again();
    driven
        .editor
        .bench
        .asks
        .push(Ask::OpenShared(Some("other.toml".to_owned())));
    driven.frame(&[]);
    driven.frame(&[]);

    assert!(!driven.editor.bench.shows_what_is_shared);

    driven
        .editor
        .bench
        .asks
        .push(Ask::OpenShared(Some(VALUES.to_owned())));
    driven.frame(&[]);
    driven.frame(&[]);

    assert!(driven.editor.bench.shows_what_is_shared);
}
