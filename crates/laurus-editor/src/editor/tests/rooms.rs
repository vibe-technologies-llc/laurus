use std::fs;

use egui::{Pos2, accesskit::Action};
use glam::{DVec3, Vec3};
use laurus_asset::Library;
use laurus_platform::{Button, Event, Key, Modifiers, Press};
use laurus_runtime::Pointed;
use laurus_scene::{Block, Id, Model};

use super::{Driven, aloud::SHIFT, button, id, key_event, moved};
use crate::{camera::Camera, commands, handles::Tool, rooms::Lays};

const YARD: &str = "laurus = \"scene\"
version = 1

[entities.wall]
place.at = [0.0, 0.0, -2.0]
block.size = [6.0, 3.0, 0.4]

[entities.view]
place = { at = [2.0, 7.0, 9.0], pitch = -32.0, bearing = -12.0 }
view = {}
";
const A_PROJECT: &str = "laurus = \"project\"
version = 1

name = \"Yard\"
opens = \"scene.toml\"
";
const CONTROL_AND_SHIFT: Modifiers = Modifiers {
    control: true,
    shift: true,
    alt: false,
    logo: false,
};

impl Driven {
    fn with_a_wall(named: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            fs::write(folder.join("project.toml"), A_PROJECT).expect("a project");
            fs::write(folder.join("scene.toml"), YARD).expect("a scene");
        })?;

        driven.editor.bench.tool = Tool::Rooms;
        driven.frame(&[]);
        Some(driven)
    }

    fn begins_laying(&mut self, lays: Lays) {
        self.editor.bench.rooms.lays = lays;
        self.frame(&[]);
    }

    fn block(&self, word: &str) -> Block {
        self.document().scene().entities[&id(word)]
            .part::<Block>()
            .expect("a block")
    }

    fn has_one(&self, word: &str) -> bool {
        self.document().scene().entities.contains_key(&id(word))
    }

    fn metres_ahead(&self, at: DVec3) -> f32 {
        let camera = Camera::of(&self.view, self.editor.panels.viewport.shown_in);

        camera.ahead(at) as f32
    }

    fn presses_on(&mut self, at: DVec3, on: Option<(&str, Vec3)>) {
        self.frame(&[moved(self.shown(at))]);
        self.frame(&[button(Button::Left, Press::Pressed)]);
        self.found = Some(on.map(|(word, facing)| Pointed {
            id: id(word),
            metres_ahead: self.metres_ahead(at),
            facing,
            slot: None,
        }));
        self.frame(&[]);
    }

    fn releases(&mut self) {
        self.frame(&[button(Button::Left, Press::Released)]);
    }

    fn draws_a_footprint(&mut self, from: DVec3, to: DVec3) {
        self.presses_on(from, None);
        self.frame(&[moved(self.shown(from.lerp(to, 0.5)))]);
        self.frame(&[moved(self.shown(to))]);
        self.releases();
    }

    fn middle_of(&mut self, named: &str) -> Pos2 {
        let told = self.reads();
        let bounds = told
            .nodes
            .iter()
            .find(|(_, node)| node.label() == Some(named))
            .and_then(|(_, node)| node.bounds())
            .expect("it is shown somewhere");

        Pos2::new(
            f64::midpoint(bounds.x0, bounds.x1) as f32,
            f64::midpoint(bounds.y0, bounds.y1) as f32,
        )
    }

    fn drags_a_hold(&mut self, from: DVec3, to: DVec3) {
        let (from, to): (Pos2, Pos2) = (self.shown(from), self.shown(to));

        self.drag(from, to);
    }
}

fn is_near(found: [f64; 3], wanted: [f64; 3]) -> bool {
    DVec3::from(found).distance(DVec3::from(wanted)) < 1e-6
}

#[test]
fn a_box_is_drawn_by_its_footprint_and_its_height_in_one_deed() {
    let Some(mut driven) = Driven::with_a_wall("rooms-drawn") else {
        return;
    };

    driven.draws_a_footprint(DVec3::new(-1.0, 0.0, 1.0), DVec3::new(1.0, 0.0, 2.5));

    assert!(is_near(driven.block("box").size, [2.0, 3.0, 1.5]));

    let foot = DVec3::new(1.0, 0.0, 2.5);

    driven.frame(&[moved(driven.shown(foot + DVec3::Y * 2.0))]);
    driven.frame(&[moved(driven.shown(foot + DVec3::Y))]);

    assert!(is_near(driven.block("box").size, [2.0, 2.0, 1.5]));

    driven.frame(&[button(Button::Left, Press::Pressed)]);
    driven.releases();
    driven.frame(&[]);

    assert!(is_near(driven.place("box").at, [0.0, 0.0, 1.75]));
    assert_eq!(driven.block("box").sort, "box");
    assert_eq!(driven.editor.bench.foremost, Some(id("box")));
    assert_eq!(driven.document().can_undo(), Some("draw a block"));

    driven.press_with_control(Key::KeyZ);

    assert!(!driven.has_one("box"));
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_footprint_catches_at_the_corner_of_a_wall_and_a_line_is_a_wall_of_its_own() {
    let Some(mut driven) = Driven::with_a_wall("rooms-caught") else {
        return;
    };

    driven.draws_a_footprint(DVec3::new(3.04, 0.0, -1.77), DVec3::new(3.02, 0.0, 2.0));

    let [wide, _, deep] = driven.block("box").size;
    let [x, _, z] = driven.place("box").at;

    assert!((wide - 0.2).abs() < 1e-6, "{wide}");
    assert!((x - 3.0).abs() < 1e-6, "{x}");
    assert!((z - deep / 2.0 + 1.8).abs() < 1e-6, "{z} {deep}");
}

#[test]
fn stairs_climb_the_way_they_are_drawn_and_escape_gives_them_up() {
    let Some(mut driven) = Driven::with_a_wall("rooms-stairs") else {
        return;
    };

    driven.begins_laying(Lays::Stairs);
    driven.draws_a_footprint(DVec3::new(-2.0, 0.0, 1.0), DVec3::new(1.0, 0.0, 2.0));

    assert!(is_near(driven.block("stairs").size, [1.0, 3.0, 3.0]));
    assert!((driven.place("stairs").bearing - 90.0).abs() < 1e-3);

    driven.press(Key::Escape);

    assert!(!driven.has_one("stairs"));
    assert_eq!(driven.document().can_undo(), None);
    assert_eq!(driven.document().can_redo(), None);
}

#[test]
fn a_click_with_the_tool_still_chooses_and_draws_nothing() {
    let Some(mut driven) = Driven::with_a_wall("rooms-clicked") else {
        return;
    };
    let on_the_wall = DVec3::new(-1.0, 1.5, -1.8);

    driven.frame(&[moved(driven.shown(on_the_wall))]);
    driven.frame(&[button(Button::Left, Press::Pressed)]);
    driven.releases();
    driven.found = Some(Some(Pointed {
        id: id("wall"),
        metres_ahead: driven.metres_ahead(on_the_wall),
        facing: Vec3::Z,
        slot: None,
    }));
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.foremost, Some(id("wall")));
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_side_of_a_block_is_dragged_while_the_other_and_its_doorways_stay() {
    let Some(mut driven) = Driven::with_a_wall("rooms-stretched") else {
        return;
    };

    driven.editor.choose("wall").expect("a wall");
    driven.editor.bench.cuts_a_doorway();
    driven.editor.choose("wall").expect("a wall");
    driven.frame(&[]);

    let cut = driven.place("doorway").at;

    driven.drags_a_hold(DVec3::new(3.0, 1.5, -2.0), DVec3::new(4.0, 1.5, -2.0));

    assert!(is_near(driven.block("wall").size, [7.0, 3.0, 0.4]));
    assert!(is_near(driven.place("wall").at, [0.5, 0.0, -2.0]));
    assert!(is_near(
        driven.place("doorway").at,
        [cut[0] - 0.5, cut[1], cut[2]]
    ));
    assert_eq!(driven.document().can_undo(), Some("stretch a block"));

    driven.drags_a_hold(DVec3::new(0.5, 3.0, -2.0), DVec3::new(0.5, 2.5, -2.0));

    assert!(is_near(driven.block("wall").size, [7.0, 2.5, 0.4]));

    driven.press_with_control(Key::KeyZ);
    driven.press_with_control(Key::KeyZ);

    assert!(is_near(driven.block("wall").size, [6.0, 3.0, 0.4]));
    assert!(is_near(driven.place("wall").at, [0.0, 0.0, -2.0]));
    assert!(is_near(driven.place("doorway").at, cut));
}

#[test]
fn a_doorway_is_cut_where_a_wall_is_pressed_and_slid_along_it_but_never_out() {
    let Some(mut driven) = Driven::with_a_wall("rooms-cut") else {
        return;
    };

    driven.begins_laying(Lays::Doorway);
    driven.presses_on(DVec3::new(-1.0, 1.0, -1.8), Some(("wall", Vec3::Z)));
    driven.frame(&[]);

    assert!(is_near(driven.place("doorway").at, [-1.0, 0.0, 0.0]));

    driven.frame(&[moved(driven.shown(DVec3::new(-0.5, 1.0, -1.8)))]);
    driven.frame(&[moved(driven.shown(DVec3::new(0.5, 1.0, -1.8)))]);
    driven.releases();
    driven.frame(&[]);

    let slid = driven.place("doorway").at;

    assert!(slid[0] > -0.4 && slid[0] < 0.6, "{slid:?}");
    assert_eq!(slid[1], 0.0);
    assert_eq!(driven.document().can_undo(), Some("cut an opening"));

    let middle = DVec3::new(slid[0], driven.block("doorway").size[1] / 2.0, -2.0);

    driven.drags_a_hold(middle, middle + DVec3::X * 20.0);

    assert!(is_near(driven.place("doorway").at, [2.5, 0.0, 0.0]));
    assert_eq!(driven.document().can_undo(), Some("slide an opening"));

    driven.press_with_control(Key::KeyZ);
    driven.press_with_control(Key::KeyZ);

    assert!(!driven.has_one("doorway"));
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn nothing_is_cut_out_of_what_is_no_wall() {
    let Some(mut driven) = Driven::with_a_wall("rooms-uncut") else {
        return;
    };

    driven.begins_laying(Lays::Window);
    driven.presses_on(DVec3::new(0.0, 0.0, 2.0), None);
    driven.frame(&[]);
    driven.releases();

    assert_eq!(driven.document().can_undo(), None);
    assert!(
        driven
            .said()
            .iter()
            .any(|said| said.contains("that is none"))
    );
}

#[test]
fn a_box_is_drawn_raised_and_stretched_by_keys_and_all_of_it_is_said() {
    let Some(mut driven) = Driven::with_a_wall("rooms-by-keys") else {
        return;
    };

    driven.asks_of("View, ", Action::Focus);
    driven.press(Key::ArrowDown);

    let begins = driven.stands_on();

    assert!(
        begins.starts_with("View, nothing selected, the brush at"),
        "{begins}"
    );

    driven.frame(&[key_event(Key::Space, Press::Pressed)]);

    for _ in 0..4 {
        driven.press(Key::ArrowRight);
    }

    driven.press(Key::ArrowDown);
    driven.press(Key::ArrowDown);
    driven.frame(&[key_event(Key::Space, Press::Released)]);
    driven.frame(&[]);

    assert!(is_near(driven.block("box").size, [1.0, 3.0, 0.5]));

    driven.press(Key::ArrowUp);
    driven.press(Key::ArrowUp);

    assert!(is_near(driven.block("box").size, [1.0, 3.5, 0.5]));

    let raised = driven.stands_on();

    assert!(
        raised.contains("box 1 m wide, 3.5 m high, 0.5 m deep"),
        "{raised}"
    );

    driven.press(Key::Space);
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.foremost, Some(id("box")));
    assert_eq!(driven.document().can_undo(), Some("draw a block"));

    driven.press_with_control(Key::ArrowRight);

    assert!(is_near(driven.block("box").size, [1.25, 3.5, 0.5]));

    driven.press_with(CONTROL_AND_SHIFT, Key::ArrowUp);

    assert!(is_near(driven.block("box").size, [1.25, 3.5, 0.25]));

    driven.press_with_control(Key::PageDown);

    assert!(is_near(driven.block("box").size, [1.25, 3.25, 0.25]));

    let stretched = driven.stands_on();

    assert!(
        stretched.contains("1.25 m wide, 3.25 m high, 0.25 m deep"),
        "{stretched}"
    );

    for _ in 0..4 {
        driven.press_with_control(Key::KeyZ);
    }

    assert!(!driven.has_one("box"));
}

#[test]
fn what_is_drawn_by_keys_is_given_up_by_escape_while_it_is_raised() {
    let Some(mut driven) = Driven::with_a_wall("rooms-keys-given-up") else {
        return;
    };

    driven.asks_of("View, ", Action::Focus);
    driven.press(Key::ArrowDown);
    driven.frame(&[key_event(Key::Space, Press::Pressed)]);
    driven.press_with(SHIFT, Key::ArrowRight);
    driven.press(Key::ArrowRight);
    driven.frame(&[key_event(Key::Space, Press::Released)]);
    driven.frame(&[]);

    assert!(driven.has_one("box"));

    driven.press(Key::Escape);

    assert!(!driven.has_one("box"));

    let stands = driven.stands_on();

    assert!(stands.starts_with("View, "), "{stands}");
}

#[test]
fn a_window_is_cut_slid_and_widened_by_keys() {
    let Some(mut driven) = Driven::with_a_wall("rooms-window-by-keys") else {
        return;
    };

    driven.editor.choose("wall").expect("a wall");
    driven.begins_laying(Lays::Window);
    driven.asks_of("View, ", Action::Focus);
    driven.press(Key::ArrowRight);
    driven.frame(&[key_event(Key::Space, Press::Pressed)]);
    driven.press(Key::ArrowRight);
    driven.frame(&[key_event(Key::Space, Press::Released)]);
    driven.frame(&[]);

    let cut = driven.place("window").at;

    assert!((cut[0] - 0.5).abs() < 1e-6, "{cut:?}");
    assert!((cut[1] - 0.9).abs() < 0.11, "{cut:?}");
    assert_eq!(driven.editor.bench.foremost, Some(id("window")));

    let size = driven.block("window").size;

    driven.press_with_control(Key::ArrowLeft);

    let slid = driven.place("window").at;

    assert!((slid[0] - 0.25).abs() < 1e-6, "{slid:?}");

    driven.press_with(CONTROL_AND_SHIFT, Key::ArrowRight);

    let widened = driven.block("window").size;

    assert!(widened[0] > size[0], "{widened:?} {size:?}");

    driven.press_with_control(Key::PageUp);

    assert!(driven.place("window").at[1] > slid[1]);
}

#[test]
fn a_doorway_is_cut_and_a_model_made_by_a_press_in_the_inspector_or_by_the_palette_alone() {
    const MAKES_ONE: &str = "Make a model of its blocks";

    let by_the_palette = |driven: &mut Driven, command: &str| {
        driven.press_with_control(Key::KeyP);
        driven.frame(&[]);
        driven.types(command);
        driven.press(Key::Enter);
        driven.frame(&[]);
    };

    for is_pressed in [true, false] {
        let Some(mut driven) = Driven::with_a_wall("rooms-model-by-hand") else {
            return;
        };

        driven.editor.choose("wall").expect("a wall");
        driven.frame(&[]);
        by_the_palette(&mut driven, "Cut a doorway");

        assert_eq!(driven.document().can_undo(), Some("cut an opening"));

        driven.editor.choose("wall").expect("a wall");
        driven.frame(&[]);

        if is_pressed {
            let at = driven.middle_of(MAKES_ONE);

            driven.click(at);
            driven.frame(&[]);
        } else {
            by_the_palette(&mut driven, MAKES_ONE);
        }

        assert_eq!(
            driven.document().can_undo(),
            Some("make a model of blocks"),
            "{is_pressed}"
        );
        assert!(driven.folder.join("models/wall.glb").is_file());
        assert!(!driven.has_one("doorway"));

        driven.press_with_control(Key::KeyZ);

        assert!(driven.has_one("doorway"));
        assert_eq!(driven.block("wall").size, [6.0, 3.0, 0.4]);
    }
}

#[test]
fn what_was_drawn_is_made_one_model_in_its_place_in_one_deed() {
    let Some(mut driven) = Driven::with_a_wall("rooms-a-model") else {
        return;
    };

    driven.editor.choose("wall").expect("a wall");
    driven.editor.bench.cuts_a_doorway();
    driven.editor.bench.choose_nothing();
    driven.draws_a_footprint(DVec3::new(-1.0, 0.0, 1.0), DVec3::new(1.0, 0.0, 2.5));
    driven.frame(&[button(Button::Left, Press::Pressed)]);
    driven.releases();

    let before = driven.document().scene().clone();

    driven.editor.bench.choose(&id("box"), false);
    driven.editor.bench.choose(&id("wall"), true);

    let command = commands::MAKES_A_MODEL_OF_BLOCKS;

    assert!(command.is_possible(&driven.editor.bench));

    driven.editor.bench.makes_a_model_of_its_blocks();

    let now = driven.document().scene();
    let names: Vec<&Id> = now.entities.keys().collect();
    let wall = &now.entities[&id("wall")];
    let model = wall.part::<Model>().expect("a model");
    let path = driven.folder.join(&model.file);
    let library = Library::in_folder(driven.folder.join("library"));

    let imported = laurus_asset::imported(&path, &library).expect("a model").it;

    assert_eq!(names, [&id("view"), &id("wall")]);
    assert_eq!(model.file, "models/wall.glb");
    assert!(!wall.parts.contains_key("block"));
    assert_eq!(wall.parts["solid"]["shape"].as_str(), Some("mesh"));
    assert_eq!(imported.meshes.len(), 1);
    assert_eq!(driven.document().can_undo(), Some("make a model of blocks"));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(*driven.document().scene(), before);
}

#[test]
fn a_block_that_moves_is_left_out_of_a_model_of_those_that_do_not() {
    let Some(mut driven) = Driven::with("rooms-loose", |folder| {
        let loose = "\n[entities.crate]\nplace.at = [0.0, 0.0, 1.0]\nblock = {}\nbody = {}\n";

        fs::write(folder.join("project.toml"), A_PROJECT).expect("a project");
        fs::write(folder.join("scene.toml"), format!("{YARD}{loose}")).expect("a scene");
    }) else {
        return;
    };

    driven.editor.bench.choose(&id("wall"), false);
    driven.editor.bench.choose(&id("crate"), true);
    driven.editor.bench.choose(&id("wall"), true);
    driven.editor.bench.choose(&id("wall"), true);
    driven.editor.bench.makes_a_model_of_its_blocks();

    let entities = &driven.document().scene().entities;

    assert!(entities[&id("wall")].parts.contains_key("model"));
    assert!(entities[&id("crate")].parts.contains_key("block"));
}

#[test]
fn the_tool_and_what_it_lays_are_taken_by_their_keys() {
    let Some(mut driven) = Driven::with_a_wall("rooms-keys") else {
        return;
    };

    driven.press(Key::KeyW);

    assert_eq!(driven.editor.bench.tool, Tool::Move);

    driven.press(Key::KeyC);
    driven.press(Key::Digit3);

    assert_eq!(driven.editor.bench.tool, Tool::Rooms);
    assert_eq!(driven.editor.bench.rooms.lays, Lays::Stairs);
    assert!(
        driven
            .said()
            .iter()
            .any(|said| said.contains("Drag from its foot"))
    );

    driven.frame(&[Event::Modified(Modifiers::default())]);
}

#[test]
fn a_hidden_block_shows_no_holds_to_stretch_it_by() {
    let Some(mut driven) = Driven::with_a_wall("rooms-hidden") else {
        return;
    };

    driven.editor.choose("wall").expect("a wall");
    driven
        .editor
        .bench
        .kept_back
        .turns_hidden(&[id("wall")].into());
    driven.frame(&[]);
    driven.drags_a_hold(DVec3::new(3.0, 1.5, -2.0), DVec3::new(4.0, 1.5, -2.0));

    assert!(is_near(driven.block("wall").size, [6.0, 3.0, 0.4]));
}
