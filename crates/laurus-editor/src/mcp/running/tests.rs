use std::{collections::BTreeMap, fs, path::PathBuf, process, time::Instant};

use laurus_runtime::{Folders, Game, Opened, OwnTools, PrefabFiles};
use laurus_scene::{Id, Lamp, Place, Value, Written};
use laurus_script::{OwnTool, VERBS_OF_TOOLS, a_tool_begun};

use super::{BTreeSet, Ran, Run};
use crate::{
    document::Document,
    log::Messages,
    mcp::{
        ground::Ground,
        held::Halt,
        refusal::{Refusal, Result},
    },
};

const FILE: &str = "tools/any.rhai";
const SCENE: &str = "yard.toml";
const TREE: &str = "laurus = \"scene\"\nversion = 1\n\n[entities.trunk]\nname = \"Trunk\"\nplace.at = [0.0, 1.0, 0.0]\n";
const YARD: &str = "laurus = \"scene\"\nversion = 1\n\n[sky]\nsun_height = 20.0\n\n[entities.post]\nname = \"Post\"\nplace.at = [1.0, 0.0, 0.0]\nplace.bearing = 90.0\n\n[entities.lamp]\nparent = \"post\"\nplace.at = [0.0, 2.0, 0.0]\nlamp.lumens = 100.0\n\n[entities.grove]\nfrom = \"tree.toml\"\nplace.at = [5.0, 0.0, 0.0]\n\n[entities.\"grove/trunk\"]\nname = \"Old trunk\"\n";

struct Yard {
    folder: PathBuf,
    ground: Ground,
    document: Document,
    chosen: BTreeSet<Id>,
    halt: Halt,
}

impl Yard {
    fn new(named: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("laurus-editor-tool-{named}-{}", process::id()));

        fs::create_dir_all(&folder).expect("a scratch folder");

        let folder = folder.canonicalize().expect("a scratch folder");

        for (file, text) in [("tree.toml", TREE), (SCENE, YARD)] {
            fs::write(folder.join(file), text).expect("a scene");
        }

        let path = folder.join(SCENE);
        let folders = Folders {
            sources: folder.clone(),
            library: folder.clone(),
            settings: folder.clone(),
            saves: folder.clone(),
            upscalers: folder.clone(),
            packs: folder.join("packs"),
        };
        let registry = Game::default().registry().clone();

        let mut prefabs = PrefabFiles::beside(&path, &folders);

        let scene = prefabs.opened(&path, &registry).expect("a scene");

        Self {
            ground: Ground {
                folder: folder.clone(),
                messages: Messages::default(),
            },
            folder,
            document: Document::of(&path, scene, prefabs, registry),
            chosen: BTreeSet::new(),
            halt: Halt::default(),
        }
    }

    fn runs(&mut self, tool: &OwnTool, given: &[(&str, Value)]) -> Result<Ran> {
        let given: BTreeMap<String, Value> = given
            .iter()
            .map(|(name, value)| ((*name).to_owned(), value.clone()))
            .collect();

        Run {
            tool,
            given: &given,
            chosen: &self.chosen,
            halt: &self.halt,
        }
        .as_one_deed((&self.ground, SCENE), &mut self.document)
    }

    fn does(&mut self, body: &str) -> Result<Ran> {
        self.runs(&read(&written(body)), &[])
    }

    fn entity(&self, word: &str) -> &Written {
        &self.document.scene().entities[&id(word)]
    }

    fn at(&self, word: &str) -> [f64; 3] {
        self.entity(word).part::<Place>().expect("a place").at
    }

    fn printed(&self) -> Vec<String> {
        self.ground
            .messages
            .among(0..self.ground.messages.count())
            .into_iter()
            .map(|message| message.said)
            .collect()
    }
}

impl Drop for Yard {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn ids(all: &[&str]) -> BTreeSet<Id> {
    all.iter().copied().map(id).collect()
}

fn written(body: &str) -> String {
    format!("fn tool() {{ #{{ name: \"Tidy\" }} }}\nfn runs(given) {{\n{body}\n}}\n")
}

fn read(text: &str) -> OwnTool {
    OwnTool::read(FILE, &[(FILE.to_owned(), text.to_owned())].into()).expect("a tool")
}

fn why(refusal: &Refusal) -> String {
    crate::log::with_its_causes(refusal)
}

#[test]
fn a_run_is_one_deed_called_by_the_tool_that_is_undone_and_done_again() {
    let mut yard = Yard::new("one-deed");

    let before = yard.document.scene().clone();

    let ran = yard
        .does(
            "let made = add(#{ id: \"box\", name: \"Box\", under: \"post\", parts: #{ lamp: #{ lumens: 5 } } });
             set_parts([made, \"lamp\"], #{ place: #{ at: vec(3, 0, 0) } });
             let copies = duplicate(made);
             rename(copies[0], #{ id: \"other\" });
             delete(\"grove\");
             set_whole(#{ sky: #{ sun_height: 45 } });
             pick([\"box\", \"other\"]);",
        )
        .expect("it ran");
    let after = yard.document.scene().clone();

    assert_eq!(yard.document.can_undo(), Some("Tidy"));
    assert_eq!(ran.picked, Some(ids(&["box", "other"])));
    assert_eq!(yard.at("lamp"), [3.0, 0.0, 0.0]);
    assert_eq!(
        yard.entity("other").part::<Lamp>().map(|lamp| lamp.lumens),
        Some(5.0)
    );
    assert!(!after.entities.contains_key(&id("grove/trunk")));

    yard.document.undo();

    assert_eq!(*yard.document.scene(), before);
    assert_eq!(yard.document.can_undo(), None);
    assert_eq!(yard.document.can_redo(), Some("Tidy"));

    yard.document.redo();

    assert_eq!(*yard.document.scene(), after);
}

#[test]
fn a_run_that_is_refused_fails_or_is_stopped_leaves_all_as_it_was_and_says_its_line() {
    let mut yard = Yard::new("refused");

    let before = yard.document.scene().clone();

    for (ends, line, because) in [
        ("delete(\"pots\");", 4, "no entity pots"),
        ("set_parts(\"post\", #{ lmap: #{} });", 4, "no part lmap"),
        (
            "set_parts(\"post\", #{ place: #{ at: \"up\" } });",
            4,
            "takes",
        ),
        (
            "set_parts(\"post\", #{ place: #{ bearing: 0.0 / 0.0 } });",
            4,
            "none",
        ),
        (
            "place_prefab(#{ file: \"../out.toml\" });",
            4,
            "out of the project",
        ),
        ("place_prefab(#{ file: \"yard.toml\" });", 4, "hold itself"),
        ("add(#{ id: \"post\" });", 4, "in the scene already"),
        ("add(#{ id: \"new\", \"do\": \"delete\" });", 4, "no do"),
        ("add(#{ id: \"new\", tool: \"Tidy\" });", 4, "no tool"),
        ("throw \"not like this\";", 4, "not like this"),
        ("loop {}", 3, "operations"),
    ] {
        let refusal = yard
            .does(&format!("delete(\"lamp\");\n{ends}"))
            .expect_err(ends);
        let said = why(&refusal);

        assert!(said.contains(&format!("{FILE}:{line}")), "{said}");
        assert!(said.contains(because), "{said}");
        assert_eq!(*yard.document.scene(), before);
        assert_eq!(yard.document.can_undo(), None);
        assert!(!yard.document.is_unsaved());
    }

    yard.halt.asks();

    assert!(matches!(
        yard.does("delete(\"lamp\");"),
        Err(Refusal::GivenUp)
    ));
    assert_eq!(*yard.document.scene(), before);
}

#[test]
fn a_run_that_changes_nothing_or_takes_its_changes_back_leaves_no_deed() {
    let mut yard = Yard::new("nothing");

    yard.document.edit("move", None, |editing| {
        if let Some(post) = editing.entity(&id("post")) {
            post.name = Some("Pole".to_owned());
        }
    });
    yard.document.undo();

    yard.does("print(every_entity().len());").expect("it ran");
    yard.does("add(#{ id: \"new\" });\ndelete(\"new\");")
        .expect("it ran");

    assert_eq!(yard.printed(), ["Tidy: 4"]);
    assert_eq!(yard.document.can_undo(), None);
    assert_eq!(yard.document.can_redo(), Some("move"));
}

#[test]
fn a_tool_reads_the_scene_as_it_is_written_with_what_is_left_unsaid() {
    let mut yard = Yard::new("reads");

    yard.chosen = ids(&["lamp", "post"]);
    yard.does(
        "print(chosen());
         print(every_entity());
         print(every_entity_with(\"lamp\"));
         print(`${is_there(\"post\")} ${is_there(\"pots\")} ${name_of(\"post\")} ${parent_of(\"lamp\")}`);
         print(children_of(\"post\"));
         print(read_part(\"post\", \"place\").scale);
         print(read_part(\"post\", \"lamp\") == ());
         print(read_whole(\"sky\").sun_height);
         print(standing(\"lamp\").at.x);
         print(free_id(\"post\"));
         print(free_id(\"new\"));
         rename(\"post\", #{ id: \"pole\" });
         print(chosen());",
    )
    .expect("it ran");

    assert_eq!(
        yard.printed(),
        [
            "Tidy: [\"lamp\", \"post\"]",
            "Tidy: [\"grove\", \"grove/trunk\", \"lamp\", \"post\"]",
            "Tidy: [\"lamp\"]",
            "Tidy: true false Post post",
            "Tidy: [\"lamp\"]",
            "Tidy: 1.0",
            "Tidy: true",
            "Tidy: 20.0",
            "Tidy: 1.0",
            "Tidy: post-2",
            "Tidy: new",
            "Tidy: [\"lamp\", \"pole\"]",
        ]
    );
}

#[test]
fn what_a_prefab_brought_is_changed_and_taken_back_as_an_agent_would() {
    let mut yard = Yard::new("prefabs");

    let ran = yard
        .does(
            "let placed = place_prefab(#{ file: \"tree.toml\", under: \"post\", parts: #{ place: #{ at: vec(0, 0, 2) } } });
             set_parts(placed + \"/trunk\", #{ lamp: #{} });
             take_back(\"grove/trunk\");
             part_from_prefab(\"grove\");",
        )
        .expect("it ran");

    assert_eq!(ran.made, [id("tree")]);
    assert_eq!(yard.at("tree"), [0.0, 0.0, 2.0]);
    assert!(yard.entity("tree/trunk").parts.contains_key("lamp"));
    assert_eq!(yard.entity("grove").from, None);
    assert_eq!(
        fs::read_to_string(yard.folder.join("tree.toml")).expect("a file"),
        TREE
    );

    yard.document.undo();

    assert_eq!(
        yard.entity("grove/trunk").name.as_deref(),
        Some("Old trunk")
    );
}

#[test]
fn a_run_makes_so_many_entities_and_no_more() {
    let mut yard = Yard::new("too-many");
    let began = Instant::now();

    let refusal = yard
        .does("let all = [\"post\"];\nloop { all += duplicate(all); }")
        .expect_err("too many");

    assert!(
        why(&refusal).contains("at most 10000 entities"),
        "{}",
        why(&refusal)
    );
    assert_eq!(yard.document.scene().entities.len(), 4);

    println!("too many were refused after {:?}", began.elapsed());
}

#[test]
fn the_example_of_every_verb_of_a_tool_runs() {
    for verb in VERBS_OF_TOOLS {
        let mut yard = Yard::new(verb.name);

        yard.chosen = ids(&["post"]);

        let example = verb.example.replace("grove/tree", "grove/trunk");
        let went = yard.does(&example);

        if let Err(refusal) = went {
            panic!("{}: {}", verb.name, why(&refusal));
        }
    }
}

#[test]
fn the_tool_to_begin_with_sets_out_a_ring_that_faces_its_middle() {
    let mut yard = Yard::new("begun");

    yard.does(
        "for x in 1..=4 { add(#{ id: `stone-${x}`, parts: #{ place: #{ at: vec(x, 0, 0) } } }); }",
    )
    .expect("it ran");

    let ring = read(&a_tool_begun("Ring"));

    let refusal = yard.runs(&ring, &[]).expect_err("nothing chosen");

    assert!(why(&refusal).contains("choose what is to stand in the ring"));

    yard.chosen = ids(&["stone-1", "stone-2", "stone-3", "stone-4"]);
    yard.runs(&ring, &[("radius", Value::Number(2.0))])
        .expect("it ran");

    for (stone, at, bearing) in [
        ("stone-1", [2.5, 0.0, 2.0], 0.0),
        ("stone-2", [0.5, 0.0, 0.0], 90.0),
        ("stone-3", [2.5, 0.0, -2.0], 180.0),
        ("stone-4", [4.5, 0.0, 0.0], 270.0),
    ] {
        let place = yard.entity(stone).part::<Place>().expect("a place");
        let off = (0..3).map(|along| (place.at[along] - at[along]).abs());

        assert!(off.into_iter().all(|off| off < 1e-6), "{stone}: {place:?}");
        assert!((place.bearing - bearing).abs() < 1e-3, "{stone}: {place:?}");
    }

    assert_eq!(yard.document.can_undo(), Some("Ring"));
    assert!(yard.runs(&ring, &[("radius", Value::Flag(true))]).is_err());
}

#[test]
fn the_tools_of_the_parkour_sample_copy_in_a_ring_and_turn_the_same_for_the_same_seed() {
    let mut yard = Yard::new("sample");
    let folder = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../scenes/parkour");

    let tools = OwnTools::of(&Opened::at(&folder).expect("the sample"), &yard.folder);

    assert_eq!(tools.usable().count(), tools.all.len());

    let ring = tools.named("Copies in a ring").expect("a tool");
    let turns = tools.named("Random turn").expect("a tool");

    yard.chosen = ids(&["post"]);

    let ran = yard
        .runs(ring, &[("copies", Value::Number(4.0))])
        .expect("it ran");
    let around = ran.picked.expect("the copies");

    assert_eq!(around.len(), 4);

    for id in &around {
        let at = yard.at(id.as_str());

        assert!(((at[0] - 1.0).hypot(at[2]) - 4.0).abs() < 1e-6, "{at:?}");
    }

    yard.chosen = around;

    let before = yard.document.scene().clone();

    let [first, again, other] = [1.0, 1.0, 2.0].map(|seed| {
        yard.runs(turns, &[("seed", Value::Number(seed))])
            .expect("it ran");

        let turned = yard.document.scene().clone();

        yard.document.undo();

        assert_eq!(*yard.document.scene(), before);

        turned
    });

    assert_eq!(first, again);
    assert_ne!(first, other);
    assert_ne!(first, before);
}

#[test]
fn a_thousand_entities_are_set_out_well_within_the_time_a_run_has() {
    let mut yard = Yard::new("a-thousand");
    let began = Instant::now();

    yard.does(
        "for x in 0..1000 {
             add(#{ id: free_id(\"stone\"), parts: #{ place: #{ at: vec(x, 0, random(0, 5)) } } });
         }",
    )
    .expect("it ran");

    println!("a thousand entities took {:?}", began.elapsed());

    assert_eq!(yard.document.scene().entities.len(), 1004);

    yard.document.undo();

    assert_eq!(yard.document.scene().entities.len(), 4);
}
