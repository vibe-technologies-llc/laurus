use std::{
    fs,
    path::{Path, PathBuf},
    process,
};

use laurus_runtime::{Error as Misread, Folders, Gait, Game, PrefabFiles, State, Way};
use laurus_scene::{Id, Scene};

use super::{
    Chart, Misnamed, Opened, adds_a_sample, begins_with, changes_a_way, deletes_a_state,
    draws_a_way, fault_in, makes_a_graph, makes_a_state, moves_a_sample, moves_a_state,
    renames_a_state, sets_a_condition,
};
use crate::document::{Document, Hand};

const FOX: &str = "laurus = \"scene\"
version = 1

[entities.fox]
model.file = \"fox.glb\"
motion.clip = \"body\"

[entities.stands]
parent = \"fox\"
state = { of = \"body\", name = \"stands\", plays = \"Idle\", begins = true }

[entities.goes]
parent = \"fox\"
state = { of = \"body\", name = \"goes\", plays = \"legs\" }

[entities.walks]
parent = \"fox\"
state = { of = \"legs\", name = \"walks\", plays = \"paces\" }

[entities.sets-off]
parent = \"fox\"
way = { of = \"body\", from = \"stands\", to = \"goes\", when = \"speed > 0.3\" }

[entities.halts]
parent = \"fox\"
way = { of = \"body\", from = \"goes\", to = \"stands\", when = \"speed < 0.1\" }

[entities.slow]
parent = \"fox\"
gait = { of = \"paces\", clip = \"Walk\", x = 1.0 }

[entities.fast]
parent = \"fox\"
gait = { of = \"paces\", clip = \"Run\", x = 4.0, y = 2.0 }

[entities.speed]
parent = \"fox\"
value = { name = \"speed\" }
";

pub struct Scratch(PathBuf);

impl Scratch {
    pub fn new(named: &str) -> Self {
        let folder =
            std::env::temp_dir().join(format!("laurus-graphing-{named}-{}", process::id()));

        fs::create_dir_all(&folder).expect("a scratch folder");

        Self(folder)
    }

    pub fn folder(&self) -> &Path {
        &self.0
    }

    pub fn opened(&self, text: &str) -> Document {
        fs::write(self.0.join("scene.toml"), text).expect("a scene");

        self.again()
    }

    fn again(&self) -> Document {
        let path = self.0.join("scene.toml");
        let registry = Game::default().registry().clone();
        let folders = Folders {
            sources: self.0.clone(),
            library: self.0.clone(),
            settings: self.0.clone(),
            saves: self.0.clone(),
            upscalers: self.0.clone(),
            packs: self.0.join("packs"),
        };

        let mut prefabs = PrefabFiles::beside(&path, &folders);

        let scene = prefabs.opened(&path, &registry).expect("a scene");

        Document::of(&path, scene, prefabs, registry)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn chart(document: &Document) -> Chart {
    Chart::of(document, &id("fox"))
}

fn state(document: &Document, of: &str) -> State {
    chart(document).state(&id(of)).cloned().expect("a state")
}

fn way(document: &Document, of: &str) -> Way {
    chart(document).way(&id(of)).cloned().expect("a way")
}

fn undone_and_done_again(document: &mut Document, before: &Scene) {
    let after = document.scene().clone();

    document.undo();

    assert_eq!(document.scene(), before);

    document.redo();

    assert_eq!(document.scene(), &after);
}

#[test]
fn each_edit_of_a_graph_is_one_deed_that_undo_takes_back_and_redo_does_again() {
    let scratch = Scratch::new("deeds");
    let mut document = scratch.opened(FOX);

    let before = document.scene().clone();
    let now = chart(&document);
    let made = makes_a_state(&mut document, &now, "body", [40.4, 200.6]).expect("a state");

    assert_eq!(state(&document, made.as_str()).name, "state");
    assert_eq!(
        [
            state(&document, made.as_str()).x,
            state(&document, made.as_str()).y
        ],
        [Some(40.0), Some(201.0)]
    );

    undone_and_done_again(&mut document, &before);

    let before = document.scene().clone();

    let now = chart(&document);

    moves_a_state(&mut document, &now, &made, [60.0, 10.0], Hand(1));

    let now = chart(&document);

    moves_a_state(&mut document, &now, &made, [80.0, 20.0], Hand(1));

    assert_eq!(state(&document, made.as_str()).x, Some(80.0));

    undone_and_done_again(&mut document, &before);

    let before = document.scene().clone();

    let now = chart(&document);

    renames_a_state(&mut document, &now, &id("stands"), "rests", Hand(2)).expect("a name");

    assert_eq!(way(&document, "sets-off").from, "rests");
    assert_eq!(way(&document, "halts").to, "rests");

    let now = chart(&document);

    assert_eq!(
        renames_a_state(&mut document, &now, &id("stands"), "goes", Hand(3)),
        Err(Misnamed::Taken)
    );

    let now = chart(&document);

    assert_eq!(
        renames_a_state(&mut document, &now, &id("stands"), "a/b", Hand(3)),
        Err(Misnamed::Slashed)
    );

    undone_and_done_again(&mut document, &before);

    let before = document.scene().clone();
    let now = chart(&document);
    let drawn = draws_a_way(&mut document, &now, "body", "state", "goes");

    assert!(drawn.is_some());

    undone_and_done_again(&mut document, &before);

    let before = document.scene().clone();

    let now = chart(&document);

    sets_a_condition(
        &mut document,
        &now,
        &id("sets-off"),
        "speed  >= 2 and not tired",
        Hand(4),
    )
    .expect("a condition");

    let now = chart(&document);

    changes_a_way(&mut document, &now, &id("sets-off"), Hand(5), |way| {
        way.rank = 2;
        way.in_step = true;
        way.over = 0.5;
    });

    let changed = way(&document, "sets-off");

    assert_eq!(changed.when, "speed >= 2 and not tired");
    assert_eq!(
        (changed.rank, changed.in_step, changed.over),
        (2, true, 0.5)
    );

    document.undo();

    assert_eq!(way(&document, "sets-off").rank, 0);

    document.undo();

    assert_eq!(document.scene(), &before);

    document.redo();
    document.redo();

    let before = document.scene().clone();

    let now = chart(&document);

    begins_with(&mut document, &now, &id("goes"));

    assert!(state(&document, "goes").begins && !state(&document, "stands").begins);
    assert_eq!(chart(&document).entry("body"), Some(&id("goes")));

    undone_and_done_again(&mut document, &before);

    let before = document.scene().clone();

    let now = chart(&document);

    deletes_a_state(&mut document, &now, &id("goes"));

    let left = chart(&document);

    assert!(left.state(&id("goes")).is_none());
    assert!(left.way(&id("sets-off")).is_none() && left.way(&id("halts")).is_none());

    undone_and_done_again(&mut document, &before);
}

#[test]
fn a_condition_with_a_fault_is_refused_and_the_fault_is_found_where_it_is() {
    let scratch = Scratch::new("faults");
    let mut document = scratch.opened(FOX);

    let before = document.scene().clone();
    let typed = "speed > 0.3 and tired ~ 2 and fresh";

    let now = chart(&document);
    let refused = sets_a_condition(&mut document, &now, &id("sets-off"), typed, Hand(1))
        .expect_err("a fault");

    assert_eq!(&typed[refused.at.clone()], "tired ~ 2");
    assert!(matches!(*refused.why, Misread::ClauseUnread { .. }));
    assert_eq!(document.scene(), &before);
    assert_eq!(document.can_undo(), None);

    let number = fault_in("speed > fast").expect("a fault");
    let dangling = fault_in("speed > 1 and ").expect("a fault");

    assert_eq!(number.at, 0..12);
    assert!(matches!(*number.why, Misread::NotANumber { .. }));
    assert_eq!(dangling.at, 9..14);
    assert!(fault_in("").is_none() && fault_in("a and not b and c <= 2").is_none());
}

#[test]
fn a_sample_moved_changes_its_x_and_y_tidied_and_one_added_and_removed_is_a_deed_each() {
    let scratch = Scratch::new("samples");
    let mut document = scratch.opened(FOX);

    let before = document.scene().clone();

    let now = chart(&document);

    moves_a_sample(
        &mut document,
        &now,
        &id("slow"),
        [1.23456, -0.5432],
        Hand(1),
    );

    let moved: Gait = chart(&document)
        .gait(&id("slow"))
        .cloned()
        .expect("a sample");

    assert!((moved.x - 1.23).abs() < 1e-5, "{}", moved.x);
    assert!((moved.y + 0.54).abs() < 1e-5, "{}", moved.y);

    undone_and_done_again(&mut document, &before);

    let before = document.scene().clone();
    let now = chart(&document);
    let added = adds_a_sample(&mut document, &now, "paces", "Trot", [2.0, 1.0]).expect("a sample");

    assert_eq!(chart(&document).gaits_of("paces").count(), 3);
    assert_eq!(
        chart(&document).gait(&added).map(|gait| gait.clip.as_str()),
        Some("Trot")
    );

    undone_and_done_again(&mut document, &before);
}

#[test]
fn a_graph_written_before_its_boxes_had_places_keeps_them_once_moved() {
    let scratch = Scratch::new("places");
    let mut document = scratch.opened(FOX);

    assert_eq!(state(&document, "goes").x, None);

    let now = chart(&document);

    moves_a_state(&mut document, &now, &id("goes"), [300.0, 120.0], Hand(1));
    document.save().expect("saved");

    while document.finishes_saving().is_none() && document.is_saving() {}

    let again = scratch.again();
    let moved = state(&again, "goes");

    assert_eq!((moved.x, moved.y), (Some(300.0), Some(120.0)));
    assert_eq!(state(&again, "stands").x, None);
}

#[test]
fn a_graph_or_a_space_is_opened_along_the_states_that_lead_into_it() {
    let scratch = Scratch::new("paths");
    let document = scratch.opened(FOX);

    let chart = chart(&document);

    assert_eq!(chart.first(), Some(Opened::Graph("body".to_owned())));
    assert_eq!(
        chart.path_to(&Opened::Space("paces".to_owned())),
        [
            Opened::Graph("body".to_owned()),
            Opened::Graph("legs".to_owned()),
            Opened::Space("paces".to_owned()),
        ]
    );
    assert_eq!(
        chart.holder_of(&id("fast")),
        Some(Opened::Space("paces".to_owned()))
    );
}

#[test]
fn a_model_with_a_clip_and_no_graph_is_given_one_that_plays_the_clip() {
    let scratch = Scratch::new("first");
    let mut document = scratch.opened(
        "laurus = \"scene\"\nversion = 1\n\n[entities.fox]\nmodel.file = \"fox.glb\"\nmotion.clip = \"Idle\"\n",
    );

    let made = makes_a_graph(&mut document, &id("fox"), "Idle").expect("a state");
    let chart = chart(&document);

    assert_eq!(chart.motion.clip, "body");
    assert_eq!(
        chart.state(&made).map(|state| state.plays.as_str()),
        Some("Idle")
    );
    assert_eq!(chart.entry("body"), Some(&made));

    document.undo();

    assert_eq!(Chart::of(&document, &id("fox")).motion.clip, "Idle");
}

#[test]
fn a_state_without_a_name_is_named_and_deleted_and_ways_from_any_state_stay_as_they_were() {
    const WITH_A_NAMELESS_STATE: &str = "
[entities.falls]
parent = \"fox\"
way = { of = \"body\", to = \"stands\", when = \"speed > 9\" }

[entities.unfinished]
parent = \"fox\"
way = { of = \"body\", from = \"goes\", when = \"speed > 8\" }

[entities.nameless]
parent = \"fox\"
state = { of = \"body\", plays = \"Idle\" }
";

    let scratch = Scratch::new("nameless");
    let mut document = scratch.opened(&format!("{FOX}{WITH_A_NAMELESS_STATE}"));

    let before = document.scene().clone();
    let now = chart(&document);
    let ways = ["falls", "unfinished"].map(|of| way(&document, of));

    renames_a_state(&mut document, &now, &id("nameless"), "falls", Hand(1)).expect("a name");

    assert_eq!(state(&document, "nameless").name, "falls");
    assert_eq!(["falls", "unfinished"].map(|of| way(&document, of)), ways);

    document.undo();
    deletes_a_state(&mut document, &now, &id("nameless"));

    assert!(chart(&document).state(&id("nameless")).is_none());
    assert_eq!(["falls", "unfinished"].map(|of| way(&document, of)), ways);

    document.undo();

    assert_eq!(document.scene(), &before);
}
