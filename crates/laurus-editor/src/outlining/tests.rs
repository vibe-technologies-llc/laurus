use std::{collections::BTreeSet, env, fs, path::PathBuf, process};

use egui::{Context, Event, Key, Modifiers, Pos2, RawInput, Rect, pos2};
use glam::{DVec3, Vec2, Vec3};
use laurus_render::{Exposure, Flat, Grading, Lens, Shutter, View};
use laurus_runtime::{Folders, Game, PrefabFiles};
use laurus_scene::{Id, corners_of};

use super::{
    Handle, Outlining, Reached, adds_after_the_chosen, chosen_corner, goes_to_a_corner,
    handle_under, middles, named, nudges_the_chosen, outline_of, removes_the_chosen_corner, shown,
    told,
};
use crate::{
    aloud::Steps, bench::Bench, camera::Camera, corners::Cornered, document::Document,
    handles::Tool, log::Messages, shortcuts::shortcuts,
};

const SQUARE: &str = "0 0, 2 0, 2 2, 0 2";
const TRIANGLE: &str = "0 0, 2 0, 2 2";
const NEAR_ENOUGH: f32 = 0.05;

struct Laid {
    folder: PathBuf,
    bench: Bench,
    camera: Camera,
    outlining: Outlining,
}

impl Drop for Laid {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

fn id(text: &str) -> Id {
    Id::new(text).expect("an id")
}

fn camera_over(flat: bool) -> Camera {
    let (position, toward) = if flat {
        (DVec3::new(1.0, 0.0, 100.0), Vec3::NEG_Z)
    } else {
        (DVec3::new(1.0, 20.0, 3.0), Vec3::new(0.0, -1.0, -0.2))
    };

    Camera::of(
        &View {
            position,
            toward: toward.normalize(),
            up: Vec3::Y,
            vertical_field: 1.0,
            exposure: Exposure::Metered { brighter: 0.0 },
            white: None,
            flat: flat.then_some(Flat { high: 16.0 }),
            grade: Grading::NONE,
            lens: Lens::NONE,
            shutter: Shutter::NONE,
        },
        Rect::from_min_max(pos2(0.0, 0.0), pos2(1000.0, 700.0)),
    )
}

impl Laid {
    fn over(named: &str, flat: bool, footing: &str) -> Self {
        let folder = env::temp_dir().join(format!("laurus-outlining-{named}-{}", process::id()));
        let path = folder.join("scene.toml");
        let folders = Folders {
            sources: folder.join("sources"),
            library: folder.join("library"),
            settings: folder.join("settings"),
            saves: folder.join("saves"),
            upscalers: folder.join("data"),
            packs: folder.join("packs"),
        };
        let plane = if flat { "[flat]\nhigh = 8.0\n" } else { "" };
        let place = if flat {
            "place.at = [1.0, -1.0, 0.0]"
        } else {
            "place.at = [1.0, 0.0, -1.0]\nplace.bearing = 90.0\nplace.scale = 2.0"
        };
        let scene = format!(
            "laurus = \"scene\"\nversion = 1\n{plane}\n[entities.bog]\n{place}\nfooting = {footing}\n"
        );

        fs::create_dir_all(&folder).expect("a folder");
        fs::write(&path, scene).expect("a scene");

        let registry = Game::default().registry().clone();
        let mut prefabs = PrefabFiles::beside(&path, &folders);

        let written = prefabs.opened(&path, &registry).expect("a scene");
        let mut bench = Bench::new(Messages::default(), folders);

        bench.document = Some(Document::of(&path, written, prefabs, registry));
        bench.choose(&id("bog"), false);

        Self {
            folder,
            bench,
            camera: camera_over(flat),
            outlining: Outlining::default(),
        }
    }

    fn outlined(named: &str, points: &str) -> Self {
        Self::over(named, false, &Self::footing(points))
    }

    fn footing(points: &str) -> String {
        format!("{{ kind = \"mud\", shape = \"outline\", points = \"{points}\" }}")
    }

    fn outline(&self) -> Option<Cornered> {
        let standing = self.document().standing(&id("bog"));

        outline_of(&self.bench, Some(standing))
    }

    fn document(&self) -> &Document {
        self.bench.document.as_ref().expect("a document")
    }

    fn points(&self) -> String {
        self.document().scene().entities[&id("bog")].parts["footing"]["points"]
            .as_str()
            .expect("text")
            .to_owned()
    }

    fn are_its_corners(&self, wanted: &[[f32; 2]]) {
        let corners = corners_of(&self.points()).expect("corners");

        assert_eq!(corners.len(), wanted.len(), "{corners:?}");

        for (corner, wanted) in corners.iter().zip(wanted) {
            assert!(
                corner.distance((*wanted).into()) < NEAR_ENOUGH,
                "{corners:?}"
            );
        }
    }

    fn on_screen(&self, corner: [f32; 2]) -> Pos2 {
        let outline = self.outline().expect("an outline");

        shown(&outline, &self.camera, Vec2::from(corner)).expect("a corner ahead")
    }

    fn frame(&mut self, pointer: Pos2, pressed: bool, down: bool, stops: bool) -> Option<Handle> {
        let outline = self.outline();
        let reached = Reached {
            pointer: Some(pointer),
            is_over_it: true,
            pressed,
            down,
            stops,
            snaps: false,
        };

        self.outlining
            .goes(&mut self.bench, outline.as_ref(), &self.camera, reached)
    }

    fn drags(&mut self, from: [f32; 2], to: [f32; 2]) {
        let (from, to) = (self.on_screen(from), self.on_screen(to));

        self.bench.another_gesture();
        self.frame(from, true, true, false);
        self.frame(to, false, true, false);
        self.frame(to, false, false, false);
    }

    fn clicks(&mut self, corner: [f32; 2]) {
        let at = self.on_screen(corner);

        self.bench.another_gesture();
        self.frame(at, true, true, false);
        self.frame(at, false, false, false);
    }

    fn presses_the_key(&mut self, key: Key) {
        let input = RawInput {
            events: vec![Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Modifiers::NONE,
            }],
            ..RawInput::default()
        };
        let context = Context::default();
        let bench = &mut self.bench;

        let mut output = context.run_ui(input, |ui| shortcuts(ui, bench, false));

        output.textures_delta.clear();
    }

    fn undoes(&mut self) {
        self.bench.document.as_mut().expect("a document").undo();
    }

    fn redoes(&mut self) {
        self.bench.document.as_mut().expect("a document").redo();
    }

    fn is_told_to_stay(&self) -> bool {
        self.bench
            .messages
            .last()
            .is_some_and(|message| message.said.contains("is held in place"))
    }
}

#[test]
fn a_corner_dragged_in_a_turned_and_scaled_place_writes_what_is_seen() {
    let mut laid = Laid::outlined("dragged", SQUARE);

    let goal = laid.on_screen([3.0, 2.5]);

    laid.drags([2.0, 2.0], [3.0, 2.5]);

    laid.are_its_corners(&[[0.0, 0.0], [2.0, 0.0], [3.0, 2.5], [0.0, 2.0]]);

    let written = corners_of(&laid.points()).expect("corners")[2];
    let seen = laid.on_screen(written.into());

    assert!(seen.distance(goal) < 2.0, "{seen:?} {goal:?}");
    assert_eq!(laid.document().can_undo(), Some("move a corner"));
    assert!(laid.points().len() < 40, "{}", laid.points());

    laid.undoes();

    assert_eq!(laid.points(), SQUARE);
    assert_eq!(laid.document().can_undo(), None);

    laid.redoes();

    laid.are_its_corners(&[[0.0, 0.0], [2.0, 0.0], [3.0, 2.5], [0.0, 2.0]]);
}

#[test]
fn a_sides_middle_dragged_adds_a_corner_between_as_one_deed() {
    let mut laid = Laid::outlined("middle", SQUARE);

    laid.drags([1.0, 0.0], [1.0, -1.0]);

    laid.are_its_corners(&[[0.0, 0.0], [1.0, -1.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]);

    assert_eq!(laid.document().can_undo(), Some("add a corner"));
    assert_eq!(laid.bench.corner.as_ref().map(|corner| corner.at), Some(1));

    laid.undoes();

    assert_eq!(laid.points(), SQUARE);
    assert_eq!(laid.document().can_undo(), None);

    laid.redoes();

    laid.are_its_corners(&[[0.0, 0.0], [1.0, -1.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]);
}

#[test]
fn a_click_on_a_middle_adds_nothing() {
    let mut laid = Laid::outlined("middle-clicked", SQUARE);

    laid.clicks([1.0, 0.0]);

    assert_eq!(laid.points(), SQUARE);
    assert_eq!(laid.document().can_undo(), None);
    assert_eq!(laid.bench.corner, None);
}

#[test]
fn delete_takes_the_chosen_corner_and_then_with_none_chosen_the_entity() {
    let mut laid = Laid::outlined("deleted", SQUARE);

    laid.clicks([2.0, 2.0]);

    assert_eq!(laid.document().can_undo(), None);
    assert_eq!(told(&laid.bench).as_deref(), Some("Corner 3 of 4"));

    laid.presses_the_key(Key::Delete);

    laid.are_its_corners(&[[0.0, 0.0], [2.0, 0.0], [0.0, 2.0]]);

    assert_eq!(laid.document().can_undo(), Some("take out a corner"));
    assert_eq!(laid.bench.corner, None);

    laid.presses_the_key(Key::Delete);

    assert!(laid.document().scene().entities.is_empty());

    laid.undoes();
    laid.undoes();

    assert_eq!(laid.points(), SQUARE);

    laid.redoes();

    laid.are_its_corners(&[[0.0, 0.0], [2.0, 0.0], [0.0, 2.0]]);
}

#[test]
fn an_outline_never_has_fewer_than_three_corners() {
    let mut laid = Laid::outlined("three", TRIANGLE);

    laid.clicks([2.0, 2.0]);
    laid.presses_the_key(Key::Delete);

    assert_eq!(laid.points(), TRIANGLE);
    assert_eq!(laid.document().can_undo(), None);
    assert!(laid.document().scene().entities.contains_key(&id("bog")));
}

#[test]
fn escape_gives_a_drag_back_and_lets_the_corner_go() {
    let mut laid = Laid::outlined("escaped", SQUARE);

    let (from, to) = (laid.on_screen([2.0, 2.0]), laid.on_screen([3.0, 3.0]));

    laid.frame(from, true, true, false);
    laid.frame(to, false, true, false);
    laid.frame(to, false, true, true);
    laid.frame(to, false, false, false);

    assert_eq!(laid.points(), SQUARE);
    assert_eq!(laid.document().can_redo(), None);
    assert_eq!(laid.bench.corner, None);

    laid.clicks([0.0, 2.0]);
    laid.frame(from, false, false, true);

    assert_eq!(laid.bench.corner, None);
}

#[test]
fn an_outline_of_a_flat_scene_is_dragged_in_the_plane() {
    let mut laid = Laid::over("flat", true, &Laid::footing(SQUARE));

    laid.drags([2.0, 2.0], [2.5, 2.5]);

    laid.are_its_corners(&[[0.0, 0.0], [2.0, 0.0], [2.5, 2.5], [0.0, 2.0]]);
}

#[test]
fn what_cannot_be_read_as_an_outline_shows_no_handle_and_is_left_alone() {
    let unreadable = Laid::outlined("unreadable", "0 0, east");
    let boxed = Laid::over("boxed", false, "{ kind = \"mud\" }");
    let mut roomed = Laid::outlined("roomed", SQUARE);

    roomed.bench.tool = Tool::Rooms;

    assert!(unreadable.outline().is_none());
    assert!(boxed.outline().is_none());
    assert!(roomed.outline().is_none());
    assert_eq!(unreadable.points(), "0 0, east");
}

#[test]
fn a_held_outline_is_neither_dragged_nor_changed_by_keys_and_says_why() {
    let mut laid = Laid::outlined("held", SQUARE);

    laid.bench
        .kept_back
        .turns_held(&BTreeSet::from([id("bog")]));
    laid.drags([2.0, 2.0], [3.0, 3.0]);

    assert_eq!(laid.points(), SQUARE);
    assert!(laid.is_told_to_stay());

    assert!(goes_to_a_corner(&mut laid.bench, 1));
    assert!(removes_the_chosen_corner(&mut laid.bench));
    assert!(adds_after_the_chosen(&mut laid.bench));
    assert!(nudges_the_chosen(
        &mut laid.bench,
        &camera_over(false),
        Steps { right: 1, down: 0 }
    ));

    assert_eq!(laid.points(), SQUARE);
    assert_eq!(laid.document().can_undo(), None);
}

#[test]
fn corners_are_gone_to_moved_added_and_taken_out_by_keys() {
    let mut laid = Laid::outlined("keys", SQUARE);
    let camera = camera_over(false);

    assert!(goes_to_a_corner(&mut laid.bench, -1));
    assert_eq!(told(&laid.bench).as_deref(), Some("Corner 4 of 4"));

    goes_to_a_corner(&mut laid.bench, 1);

    assert_eq!(told(&laid.bench).as_deref(), Some("Corner 1 of 4"));
    assert!(adds_after_the_chosen(&mut laid.bench));
    assert_eq!(told(&laid.bench).as_deref(), Some("Corner 2 of 5"));
    assert_eq!(laid.document().can_undo(), Some("add a corner"));

    laid.bench.another_gesture();
    nudges_the_chosen(&mut laid.bench, &camera, Steps { right: 0, down: 1 });
    nudges_the_chosen(&mut laid.bench, &camera, Steps { right: 0, down: 1 });

    assert_eq!(laid.document().can_undo(), Some("move a corner"));
    assert!(removes_the_chosen_corner(&mut laid.bench));
    assert_eq!(laid.points(), SQUARE);

    laid.undoes();
    laid.undoes();

    laid.are_its_corners(&[[0.0, 0.0], [1.0, 0.0], [2.0, 0.0], [2.0, 2.0], [0.0, 2.0]]);

    laid.undoes();

    assert_eq!(laid.points(), SQUARE);
}

#[test]
fn a_nudge_goes_the_way_the_arrow_points_on_the_screen() {
    let mut laid = Laid::outlined("toward", SQUARE);
    let camera = camera_over(false);

    goes_to_a_corner(&mut laid.bench, 1);

    let before = laid.on_screen([0.0, 0.0]);

    nudges_the_chosen(&mut laid.bench, &camera, Steps { right: 1, down: 0 });

    let moved = corners_of(&laid.points()).expect("corners")[0];
    let after = laid.on_screen(moved.into());

    assert!(after.x > before.x + 1.0, "{before:?} {after:?}");
    assert!((after.y - before.y).abs() < 2.0, "{before:?} {after:?}");
}

#[test]
fn each_corner_is_named_and_stands_under_the_pointer_to_be_taken() {
    let laid = Laid::outlined("named", SQUARE);
    let outline = laid.outline().expect("an outline");

    assert_eq!(named(2, 5), "Corner 3 of 5");
    assert_eq!(middles(&outline.corners).count(), 4);
    assert_eq!(chosen_corner(&laid.bench, &outline), None);
    assert_eq!(
        handle_under(&outline, &laid.camera, laid.on_screen([2.0, 0.0])),
        Some(Handle::Corner(1))
    );
    assert_eq!(
        handle_under(&outline, &laid.camera, laid.on_screen([0.0, 1.0])),
        Some(Handle::Middle(4))
    );
}
