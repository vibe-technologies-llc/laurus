use std::{fs, path::Path};

use egui::{Context, Modifiers, Pos2, Rect, vec2};
use laurus_asset::Figure;
use laurus_fuzz::Scratch;
use laurus_runtime::{Folders, Opened, PrefabFiles, Template};
use laurus_scene::{Id, Registry};

use super::{ADDS_A_JOINT, CHANGES_A_FIGURE, Part, REMOVES_A_JOINT};
use crate::{
    bench::{Ask, Bench},
    document::{Document, Hand},
    dragging::Refused,
    log::Messages,
    look,
    panels::inspector::figure,
};

const SHEET: &str = "drawn/person.png";
const DRAWN_FOR_THE_PUPPET: &str = concat!(
    env!("CARGO_MANIFEST_DIR"),
    "/../../scenes/puppet/person.png"
);
const PERSON: &str = "drawn/person.figure";

struct Benched {
    scratch: Scratch,
    bench: Bench,
}

impl Benched {
    fn set_up() -> Self {
        Self::set_up_with("")
    }

    fn set_up_with(entities: &str) -> Self {
        let scratch = Scratch::made();
        let game = scratch.path("game");
        let scene = game.join("scene.toml");

        let folders = Folders {
            sources: scratch.path("sources"),
            library: scratch.path("library"),
            settings: scratch.path("settings"),
            saves: scratch.path("saves"),
            upscalers: scratch.path("upscalers"),
            packs: scratch.path("packs"),
        };

        Opened::begun(&game, "game", Template::Walk).expect("a project");
        fs::create_dir_all(game.join("drawn")).expect("a folder");
        fs::create_dir_all(game.join("other")).expect("a folder");
        fs::write(
            &scene,
            format!("laurus = \"scene\"\nversion = 1\n{entities}"),
        )
        .expect("a scene");
        fs::copy(Path::new(DRAWN_FOR_THE_PUPPET), game.join(SHEET)).expect("a picture");

        let registry = Registry::default();
        let mut prefabs = PrefabFiles::beside(&scene, &folders);

        let read = prefabs.opened(&scene, &registry).expect("a scene");
        let mut bench = Bench::new(Messages::default(), folders);

        bench.document = Some(Document::of(&scene, read, prefabs, registry));
        bench.project = Some(Opened::at(&game).expect("a project"));

        Self { scratch, bench }
    }

    fn with_a_figure() -> Self {
        let mut benched = Self::set_up();

        benched.bench.makes_a_figure_of(SHEET);
        benched.bench.opens_a_figure(PERSON);
        benched.bench.asks.clear();

        benched
    }

    fn figure(&self) -> &Figure {
        self.bench.figure_open().expect("a figure").1
    }

    fn written(&self) -> Figure {
        Figure::at(&self.scratch.path("game").join(PERSON)).expect("a figure")
    }

    fn document(&mut self) -> &mut Document {
        self.bench.document.as_mut().expect("a scene")
    }

    fn shown(&mut self, context: &Context, events: Vec<egui::Event>) {
        let input = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(320.0, 900.0))),
            events,
            ..egui::RawInput::default()
        };
        let bench = &mut self.bench;

        context
            .run_ui(input, |ui| figure::show(ui, bench))
            .textures_delta
            .clear();
    }
}

#[test]
fn a_figure_made_of_a_picture_lies_beside_it_with_a_piece_for_each_of_its_parts() {
    let mut benched = Benched::set_up();

    benched.bench.makes_a_figure_of(SHEET);

    let made = benched.written();

    assert!(made.pieces.len() > 10, "{}", made.pieces.len());
    assert_eq!(made.joints.len(), made.pieces.len() + 1);
    assert_eq!(made.pictures["sheet"].file, "person.png");
    assert!(
        benched
            .bench
            .asks
            .iter()
            .any(|ask| matches!(ask, Ask::OpenFigure(file) if file == PERSON))
    );
}

#[test]
fn no_figure_is_made_of_what_lies_in_no_project() {
    let mut benched = Benched::set_up();

    benched.bench.makes_a_figure_of("drawn/nobody.png");

    assert!(benched.bench.asks.is_empty());
}

#[test]
fn what_is_changed_of_a_figure_is_one_deed_a_hand_undone_and_written_with_the_scene() {
    let mut benched = Benched::with_a_figure();

    let before = benched.figure().clone();

    for across in [0.1, 0.2, 0.3] {
        benched
            .bench
            .changes_the_figure(CHANGES_A_FIGURE, Some(Hand(3)), |figure| {
                let joint = figure.joints.get_mut("piece 1").expect("a joint");

                joint.at[0] += across;
            });
    }

    let moved = benched.figure().joints["piece 1"].at[0] - before.joints["piece 1"].at[0];

    assert!((moved - 0.3).abs() < 1e-9, "{moved}");
    assert_eq!(benched.written(), before);

    let changed = benched.figure().clone();

    benched.document().save().expect("it is saved");

    assert_eq!(benched.written(), changed);

    benched.document().undo();

    assert_eq!(*benched.figure(), before);
}

#[test]
fn what_would_not_hold_together_is_told_and_not_done() {
    let mut benched = Benched::with_a_figure();

    let before = benched.figure().clone();

    let is_changed = benched
        .bench
        .changes_the_figure(REMOVES_A_JOINT, None, |figure| figure.joints.clear());

    assert!(!is_changed);
    assert_eq!(*benched.figure(), before);
    assert!(!benched.document().is_unsaved());
}

#[test]
fn a_joint_is_added_under_the_one_chosen_and_named_anew_wherever_it_is_named() {
    let mut benched = Benched::with_a_figure();

    benched.bench.figuring.chosen = Some(Part::Joint("piece 1".to_owned()));
    benched.bench.renames_the_part("arm");
    benched.bench.adds_a_joint();

    let figure = benched.figure();

    assert_eq!(figure.pieces["piece 1"].joints, ["arm"]);
    assert_eq!(figure.joints["joint"].under.as_deref(), Some("arm"));
    assert_eq!(
        benched.bench.part_of_the_figure(),
        Some(&Part::Joint("joint".to_owned()))
    );
    assert_eq!(benched.document().can_undo(), Some(ADDS_A_JOINT));
}

#[test]
fn a_figure_is_moved_with_the_folder_of_its_pictures_and_never_without_them() {
    let benched = Benched::with_a_figure();
    let refused = |name| benched.bench.would_move(name, Some("other")).err();

    assert_eq!(refused(PERSON), Some(Refused::LeavesItsPictures));
    assert_eq!(refused("drawn"), None);
}

#[test]
fn the_page_of_a_figure_changes_nothing_by_being_shown_and_is_walked_by_keys() {
    let mut benched = Benched::with_a_figure();
    let context = Context::default();
    let press = |key| {
        vec![egui::Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }]
    };

    look::dressed(&context);

    for part in [
        None,
        Some(Part::Joint("piece 2".to_owned())),
        Some(Part::Piece("piece 2".to_owned())),
    ] {
        benched.bench.figuring.chosen = part;

        for _ in 0..3 {
            benched.shown(&context, Vec::new());
        }
    }

    assert!(!benched.document().is_unsaved());

    benched.bench.figuring.chosen = None;

    let mut stood = Vec::new();

    for _ in 0..24 {
        benched.shown(&context, press(egui::Key::Tab));
        benched.shown(&context, Vec::new());
        benched.shown(&context, press(egui::Key::Home));
        stood.extend(benched.bench.figuring.chosen.take());
    }

    assert!(stood.contains(&Part::Joint("root".to_owned())), "{stood:?}");
    assert!(!benched.document().is_unsaved());
}

#[test]
fn a_changed_figure_is_drafted_for_the_stage_until_it_is_undone_and_nothing_is_written() {
    let mut benched = Benched::with_a_figure();

    let on_disk = benched.written();

    benched.document().take_what_is_drafted_of_figures();
    benched
        .bench
        .changes_the_figure(CHANGES_A_FIGURE, None, |figure| {
            figure.joints.get_mut("piece 1").expect("a joint").at[0] += 0.5;
        });

    let drafted = benched.document().take_what_is_drafted_of_figures();

    assert!(matches!(&drafted[..], [(file, Some(_))] if file == PERSON));
    assert!(
        benched
            .document()
            .take_what_is_drafted_of_figures()
            .is_empty()
    );
    assert_eq!(benched.written(), on_disk);

    benched.document().undo();

    let drafted = benched.document().take_what_is_drafted_of_figures();

    assert!(matches!(&drafted[..], [(file, None)] if file == PERSON));
}

const PEOPLED: &str = r#"
[entities.person]
model.file = "drawn/person.figure"
motion = { clip = "nods", carries = "piece 1" }
figure.shows = "piece 1: nothing"

[entities.eyes]
parent = "person"
gaze = { joint = "piece 1", along = "piece 2, piece 1" }
"#;

const NODS: &str = r#"laurus = "clip"
version = 1
lasts = 1.0

[joints."piece 1"]
turn = "0 0 0 0"

[pieces."piece 1"]
order = "0 1 hold"
"#;

impl Benched {
    fn peopled() -> Self {
        let mut benched = Self::set_up_with(PEOPLED);

        let clips = benched.scratch.path("game/drawn/person.clips");

        benched.bench.makes_a_figure_of(SHEET);
        fs::create_dir_all(&clips).expect("a folder");
        fs::write(clips.join("nods.toml"), NODS).expect("a clip");
        benched.bench.opens_a_figure(PERSON);
        benched.bench.asks.clear();

        benched
    }

    fn field(&mut self, entity: &str, part: &str, field: &str) -> String {
        let id = Id::new(entity).expect("an id");

        self.document().scene().entities[&id].parts[part][field]
            .as_str()
            .expect("a text")
            .to_owned()
    }

    fn nods(&mut self) -> Option<Vec<String>> {
        let file = "drawn/person.clips/nods.toml";
        let clip = self.document().clip(file)?;

        Some(
            clip.joints
                .keys()
                .chain(clip.pieces.keys())
                .cloned()
                .collect(),
        )
    }

    fn renames(&mut self, part: Part, anew: &str) {
        self.bench.figuring.chosen = Some(part);
        self.bench.renames_the_part(anew);
    }
}

#[test]
fn a_joint_named_anew_is_followed_by_the_clips_and_the_scene_in_one_deed_and_undone_in_one() {
    let mut benched = Benched::peopled();

    let before = benched.figure().clone();

    benched.renames(Part::Joint("piece 1".to_owned()), "arm");

    assert!(benched.figure().joints.contains_key("arm"));
    assert_eq!(
        benched.nods(),
        Some(vec!["arm".to_owned(), "piece 1".to_owned()])
    );
    assert_eq!(benched.field("person", "motion", "carries"), "arm");
    assert_eq!(benched.field("eyes", "gaze", "joint"), "arm");
    assert_eq!(benched.field("eyes", "gaze", "along"), "piece 2, arm");
    assert_eq!(
        benched.field("person", "figure", "shows"),
        "piece 1: nothing"
    );

    benched.document().undo();

    assert_eq!(benched.figure(), &before);
    assert_eq!(
        benched.nods(),
        Some(vec!["piece 1".to_owned(), "piece 1".to_owned()])
    );
    assert_eq!(benched.field("eyes", "gaze", "along"), "piece 2, piece 1");
}

#[test]
fn a_piece_named_anew_is_followed_by_the_clips_and_by_what_the_scene_shows() {
    let mut benched = Benched::peopled();

    benched.renames(Part::Piece("piece 1".to_owned()), "hand");

    assert!(benched.figure().pieces.contains_key("hand"));
    assert_eq!(
        benched.nods(),
        Some(vec!["piece 1".to_owned(), "hand".to_owned()])
    );
    assert_eq!(benched.field("person", "figure", "shows"), "hand: nothing");
    assert_eq!(benched.field("person", "motion", "carries"), "piece 1");
}

#[test]
fn a_part_that_another_scene_names_keeps_its_name() {
    let mut benched = Benched::peopled();

    let before = benched.figure().clone();

    fs::write(
        benched.scratch.path("game/other.toml"),
        "laurus = \"scene\"\nversion = 1\n[entities.one]\nmodel.file = \"drawn/person.figure\"\n\
         motion = { carries = \"piece 2\" }\n",
    )
    .expect("another scene");
    benched.renames(Part::Joint("piece 2".to_owned()), "leg");

    assert_eq!(benched.figure(), &before);

    let said = benched.bench.messages.last().expect("a message").said;

    assert!(said.contains("other.toml"), "{said}");
}
