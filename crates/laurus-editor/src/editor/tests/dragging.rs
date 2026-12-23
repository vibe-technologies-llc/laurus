use std::{fs, path::PathBuf};

use egui::{Pos2, Rect, vec2};
use laurus_asset::{Pack, Packing, Plain};
use laurus_platform::{Button, Event, Key, Modifiers, Position, Press};
use laurus_runtime::Opened;
use laurus_scene::{Id, MadeClip, Model};

use super::{A_PROJECT, CONTROL, Driven, button, id, key_event, looks::WINDOWS, moved};
use crate::{dock::Pane, look};

const A_LANTERN: &str = "laurus = \"scene\"
version = 1

[entities.glass]
lamp = {}
";

const A_SCENE: &str = "laurus = \"scene\"
version = 1

[entities.lamp]
place.at = [0.0, 1.0, 0.0]
lamp = {}

[entities.wick]
parent = \"lamp\"
place.at = [0.0, 0.5, 0.0]

[entities.post]
place.at = [2.0, 0.0, 0.0]

[entities.eye]
gaze = { at = \"\" }
sound = { file = \"\" }

[entities.seat]
place.at = [-2.0, 0.0, 0.0]
model.file = \"models/chair.glb\"

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const ANOTHER_SCENE: &str = "laurus = \"scene\"
version = 1

[entities.stool]
model.file = \"models/chair.glb\"
";
const A_SCREEN: &str = "laurus = \"scene\"
version = 1

[entities.screen]
video = { file = \"\" }

[entities.post]
place.at = [2.0, 0.0, 0.0]

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const A_BANNER: &str = "laurus = \"scene\"
version = 1

[entities.banner]
place.at = [0.0, 1.0, 0.0]
sprite = {}

[entities.ground]
place.at = [0.0, 0.0, 0.0]
tilemap = {}

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const A_SIGN: &str = "laurus = \"scene\"
version = 1

[entities.sign]
words = {}

[entities.post]
place.at = [2.0, 0.0, 0.0]

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const GAME: &str = "game";
const STEPS_OF_A_DRAG: usize = 4;
const FRAMES_A_ROW_IS_LINGERED_OVER: usize = 50;
const ALT: Modifiers = Modifiers {
    shift: false,
    control: false,
    alt: true,
    logo: false,
};
const SHIFT: Modifiers = Modifiers {
    shift: true,
    control: false,
    alt: false,
    logo: false,
};

fn at(point: Pos2) -> Position {
    Position {
        x: f64::from(point.x),
        y: f64::from(point.y),
    }
}

impl Driven {
    fn to_drag_in(named: &str) -> Option<Self> {
        Self::to_drag_among(named, A_SCENE)
    }

    fn to_drag_among(named: &str, scene: &str) -> Option<Self> {
        let mut driven = Self::with(named, |folder| {
            let chair = Plain::Reed.as_glb();
            let game = folder.join(GAME);

            fs::create_dir_all(&game).expect("a folder");
            fs::write(folder.join("scene.toml"), scene).expect("a scene");
            fs::write(game.join("scene.toml"), scene).expect("a scene");
            fs::write(game.join("project.toml"), A_PROJECT).expect("a project");

            for (file, bytes) in [
                ("models/chair.glb", chair.as_slice()),
                ("props/stool.glb", chair.as_slice()),
                ("sounds/hums.ogg", b"hums".as_slice()),
                ("pictures/sky.png", b"sky".as_slice()),
                ("fonts/serif.ttf", b"serif".as_slice()),
            ] {
                let path = game.join(file);

                fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
                fs::write(path, bytes).expect("a file");
            }
        })?;

        driven.opens(&driven.game().join("scene.toml"));

        for _ in 0..3 {
            driven.frame(&[]);
        }

        Some(driven)
    }

    fn game(&self) -> PathBuf {
        self.folder.join(GAME)
    }

    fn tree_ends_at(&self) -> f32 {
        self.editor.panels.viewport.shown_in.left()
    }

    fn in_the_tree(&self, word: &str) -> Pos2 {
        let ends = self.tree_ends_at();

        self.editor
            .face
            .said
            .iter()
            .find(|(said, within)| said == word && within.center().x < ends)
            .map_or_else(
                || panic!("{word} is not in the tree among {:?}", self.said()),
                |(_, within)| within.center(),
            )
    }

    fn is_in_the_tree(&self, word: &str) -> bool {
        let ends = self.tree_ends_at();

        self.editor
            .face
            .said
            .iter()
            .any(|(said, within)| said == word && within.center().x < ends)
    }

    pub(super) fn row_of(&self, word: &str) -> Pos2 {
        let at = self.in_the_tree(word);

        Pos2::new(self.tree_ends_at() * 0.5, at.y)
    }

    fn below_the_files(&self, word: &str) -> Pos2 {
        self.place_of_said(word) + vec2(0.0, look::ROW)
    }

    fn all_said(&self, word: &str) -> Vec<Pos2> {
        let said = &self.editor.face.said;

        said.iter()
            .filter(|(said, _)| said == word)
            .map(|(_, within)| within.center())
            .collect()
    }

    fn place_of_said(&self, word: &str) -> Pos2 {
        self.finds(word)
            .unwrap_or_else(|| panic!("{word} is not among {:?}", self.said()))
    }

    fn carries_into_props(&mut self) {
        let top = self.place_of_said("game");

        self.opens_among_the_files("models");

        let chair = self.place_of_said("chair.glb");

        assert_eq!(self.all_said("props").len(), 1);

        self.drags(chair, top);

        for _ in 0..FRAMES_A_ROW_IS_LINGERED_OVER {
            self.frame(&[]);
        }

        assert_eq!(self.all_said("props").len(), 2);

        let props = self.place_of_said("props");

        self.carries(top, props);
    }

    fn grips(&mut self, from: Pos2) {
        self.frame(&[moved(from)]);
        self.frame(&[button(Button::Left, Press::Pressed)]);
        self.frame(&[moved(from + vec2(0.0, 1.0))]);
    }

    fn carries(&mut self, from: Pos2, to: Pos2) {
        for step in 1..=STEPS_OF_A_DRAG {
            let share = step as f32 / STEPS_OF_A_DRAG as f32;

            self.frame(&[moved(from.lerp(to, share))]);
        }

        self.frame(&[]);
    }

    fn drags(&mut self, from: Pos2, to: Pos2) {
        self.grips(from);
        self.carries(from, to);
    }

    fn lets_go(&mut self) {
        self.frame(&[button(Button::Left, Press::Released)]);
        self.frame(&[]);
    }

    fn says(&self, hint: &str) -> bool {
        self.said().contains(&hint)
    }

    fn parent_of(&self, word: &str) -> Option<Id> {
        self.document().scene().entities[&id(word)].parent.clone()
    }

    fn at_the_root(&self) -> String {
        let root = self.document().scene().siblings(None);

        root.iter().map(Id::as_str).collect::<Vec<_>>().join(" ")
    }

    fn named_file(&self, word: &str, part: &str, field: &str) -> Option<String> {
        let parts = &self.document().scene().entities.get(&id(word))?.parts;
        let file = parts.get(part)?.get(field)?;

        file.as_str().map(str::to_owned)
    }
}

#[test]
fn a_file_dragged_from_the_files_pane_into_the_view_stands_where_it_is_dropped() {
    let Some(mut driven) = Driven::to_drag_in("drag-view") else {
        return;
    };

    driven.opens_among_the_files("models");

    let chair = driven.place_of_said("chair.glb");
    let pixel = driven.editor.panels.viewport.shown_in.center() + vec2(80.0, 30.0);

    driven.drags(chair, pixel);

    assert!(
        driven.says("Place where it is dropped"),
        "{:?}",
        driven.said()
    );

    driven.found = Some(None);
    driven.frame(&[]);

    let would_stand = driven.editor.panels.viewport.would_stand;

    assert!(would_stand.is_some_and(|stands| driven.shown(stands).distance(pixel) < 1.0));

    driven.lets_go();
    driven.found = Some(None);
    driven.frame(&[]);

    let chair = &driven.document().scene().entities[&id("chair")];

    assert_eq!(
        chair.part::<Model>().map(|model| model.file),
        Some("models/chair.glb".to_owned())
    );
    assert_eq!(chair.parent, None);
    assert!(
        driven
            .shown(driven.place("chair").at.into())
            .distance(pixel)
            < 1.0
    );
    assert_eq!(driven.editor.panels.viewport.would_stand, None);

    driven.press_with_control(Key::KeyZ);

    assert!(
        !driven
            .document()
            .scene()
            .entities
            .contains_key(&id("chair"))
    );
}

#[test]
fn a_file_dragged_onto_a_row_is_placed_under_it_and_between_rows_beside_it() {
    let Some(mut driven) = Driven::to_drag_in("drag-tree") else {
        return;
    };

    driven.opens_among_the_files("models");

    let chair = driven.place_of_said("chair.glb");
    let lamp = driven.row_of("lamp");

    driven.drags(chair, lamp);

    assert!(
        driven.says("Place as a child of lamp"),
        "{:?}",
        driven.said()
    );
    assert!(driven.says("chair.glb"));

    driven.lets_go();

    assert_eq!(driven.parent_of("chair"), Some(id("lamp")));
    assert_eq!(driven.place("chair").at, [0.0; 3]);

    driven.press_with_control(Key::KeyZ);

    assert!(
        !driven
            .document()
            .scene()
            .entities
            .contains_key(&id("chair"))
    );

    let between = driven.row_of("post") - vec2(0.0, look::ROW * 0.5 - 2.0);

    driven.drags(chair, between);

    assert!(driven.says("Place above post"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(driven.parent_of("chair"), None);
    assert_eq!(driven.at_the_root(), "eye lamp chair post seat view");

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.at_the_root(), "eye lamp post seat view");
}

#[test]
fn a_row_dropped_between_two_rows_stands_where_the_line_was_drawn() {
    let Some(mut driven) = Driven::to_drag_in("drag-order") else {
        return;
    };

    let edge = vec2(0.0, look::ROW * 0.5 - 2.0);
    let [view, lamp, eye] = ["view", "lamp", "eye"].map(|word| driven.row_of(word));

    driven.drags(view, lamp - edge);

    assert!(driven.says("Move above lamp"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(driven.at_the_root(), "eye view lamp post seat");
    assert!(driven.row_of("view").y < driven.row_of("lamp").y);

    let view = driven.row_of("view");

    driven.drags(view, eye + edge);

    assert!(driven.says("It is there already"), "{:?}", driven.said());

    driven.lets_go();

    let below = driven.row_of("seat") + vec2(0.0, look::ROW * 2.0);

    driven.drags(eye, below);

    assert!(driven.says("Move last at the root"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(driven.at_the_root(), "view lamp post seat eye");
}

#[test]
fn what_is_chosen_goes_up_and_down_among_its_siblings_by_the_keys() {
    let Some(mut driven) = Driven::to_drag_in("order-keys") else {
        return;
    };

    driven.editor.choose("post").expect("a post");
    driven.press_with(ALT, Key::ArrowUp);
    driven.press_with(ALT, Key::ArrowUp);

    assert_eq!(driven.at_the_root(), "post eye lamp seat view");

    driven.press_with(ALT, Key::ArrowDown);

    assert_eq!(driven.at_the_root(), "eye post lamp seat view");

    driven.press_with_control(Key::KeyZ);
    driven.press_with_control(Key::KeyZ);
    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.at_the_root(), "eye lamp post seat view");
    assert!(!driven.document().is_unsaved());
}

#[test]
fn a_file_dragged_onto_a_field_of_its_kind_sets_it_and_one_of_another_kind_is_refused() {
    let Some(mut driven) = Driven::to_drag_in("drag-field") else {
        return;
    };

    driven.editor.choose("eye").expect("an eye");
    driven.frame(&[]);
    driven.frame(&[]);

    driven.opens_among_the_files("models");

    let field = driven.place_of_said("File") + vec2(150.0, 0.0);
    let chair = driven.place_of_said("chair.glb");

    driven.drags(chair, field);

    assert!(driven.says("Takes a sound"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(
        driven.named_file("eye", "sound", "file").as_deref(),
        Some("")
    );
    assert_eq!(driven.document().can_undo(), None);

    driven.shows_only("Sounds");
    driven.opens_among_the_files("sounds");

    let hums = driven.place_of_said("hums.ogg");

    driven.drags(hums, field);

    assert!(driven.says("Set Sound"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(
        driven.named_file("eye", "sound", "file").as_deref(),
        Some("sounds/hums.ogg")
    );

    driven.press_with_control(Key::KeyZ);

    assert_eq!(
        driven.named_file("eye", "sound", "file").as_deref(),
        Some("")
    );
}

#[test]
fn a_picture_dragged_onto_a_field_of_a_sprite_or_a_tilemap_sets_it_and_one_of_another_kind_is_refused()
 {
    let Some(mut driven) = Driven::to_drag_among("drag-picture-fields", A_BANNER) else {
        return;
    };

    for (word, part, field, said) in [
        ("banner", "sprite", "picture", "Picture"),
        ("banner", "sprite", "glow", "Glow map"),
        ("ground", "tilemap", "tileset", "Tileset"),
    ] {
        driven.editor.choose(word).expect("an entity");
        driven.frame(&[]);
        driven.frame(&[]);

        driven.shows_only("Models");
        driven.opens_among_the_files("models");

        let target = driven.place_of_said(said) + vec2(150.0, 0.0);
        let chair = driven.place_of_said("chair.glb");

        driven.drags(chair, target);

        assert!(driven.says("Takes a picture"), "{:?}", driven.said());

        driven.lets_go();

        assert_eq!(driven.named_file(word, part, field), None);

        driven.shows_only("Pictures");
        driven.opens_among_the_files("pictures");

        let sky = driven.place_of_said("sky.png");

        driven.drags(sky, target);

        assert!(driven.says(&format!("Set {said}")), "{:?}", driven.said());

        driven.lets_go();

        assert_eq!(
            driven.named_file(word, part, field).as_deref(),
            Some("pictures/sky.png")
        );
    }
}

#[test]
fn a_font_dragged_onto_the_font_of_words_sets_it_and_is_refused_where_nothing_wears_it() {
    let Some(mut driven) = Driven::to_drag_among("drag-font", A_SIGN) else {
        return;
    };

    driven.editor.choose("sign").expect("a sign");
    driven.frame(&[]);
    driven.shows_only("Models");
    driven.opens_among_the_files("models");

    let target = driven.place_of_said("Font") + vec2(150.0, 0.0);
    let chair = driven.place_of_said("chair.glb");

    driven.drags(chair, target);

    assert!(driven.says("Takes a font"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(driven.named_file("sign", "words", "font"), None);

    driven.shows_only("Fonts");
    driven.opens_among_the_files("fonts");

    let serif = driven.place_of_said("serif.ttf");
    let middle = driven.editor.panels.viewport.shown_in.center();

    driven.drags(serif, target);

    assert!(driven.says("Set Font"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(
        driven.named_file("sign", "words", "font").as_deref(),
        Some("fonts/serif.ttf")
    );

    for nowhere in [middle, driven.row_of("post")] {
        let entities = driven.document().scene().entities.len();

        driven.drags(serif, nowhere);

        assert!(
            driven.says("Nothing but a field takes a font"),
            "{:?}",
            driven.said()
        );

        driven.lets_go();

        assert_eq!(driven.document().scene().entities.len(), entities);
    }

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.named_file("sign", "words", "font"), None);
}

#[test]
fn a_font_from_elsewhere_dropped_on_the_font_of_words_is_copied_among_the_fonts_and_worn() {
    let Some(mut driven) = Driven::to_drag_among("drag-outside-font", A_SIGN) else {
        return;
    };

    driven.editor.choose("sign").expect("a sign");
    driven.frame(&[]);
    driven.frame(&[]);

    let hand = driven.elsewhere("Hand.otf", b"hand");
    let lamp = driven.elsewhere("Old Lamp.glb", &Plain::Reed.as_glb());
    let target = driven.place_of_said("Font") + vec2(150.0, 0.0);
    let over = Event::FilesOver { at: at(target) };

    driven.frame(&[over.clone(), Event::FilesNamed { files: vec![lamp] }]);
    driven.frame(std::slice::from_ref(&over));

    assert!(driven.says("Old Lamp.glb"), "{:?}", driven.said());
    assert!(driven.says("Takes a font"), "{:?}", driven.said());

    driven.frame(&[Event::FilesGone]);
    driven.frame(std::slice::from_ref(&over));
    driven.frame(std::slice::from_ref(&over));

    assert!(driven.says("Files from elsewhere"), "{:?}", driven.said());
    assert!(driven.says("Set Font"), "{:?}", driven.said());

    driven.frame(&[Event::FilesDropped {
        at: at(target),
        files: vec![hand],
    }]);
    driven.until("a font", |driven| {
        driven.named_file("sign", "words", "font").as_deref() == Some("fonts/Hand.otf")
    });

    assert!(driven.game().join("fonts/Hand.otf").is_file());
}

#[test]
fn an_entity_dragged_onto_the_parent_row_of_an_entity_at_the_root_hangs_it_from_that_one() {
    let Some(mut driven) = Driven::to_drag_in("drag-entity-root-parent") else {
        return;
    };

    driven.editor.choose("post").expect("a post");
    driven.frame(&[]);
    driven.frame(&[]);

    assert_eq!(driven.parent_of("post"), None);

    let parent = driven.place_of_said("Parent") + vec2(150.0, 0.0);

    driven.drags(driven.row_of("lamp"), parent);

    assert!(driven.says("Hang from lamp"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(driven.parent_of("post"), Some(id("lamp")));
    assert_eq!(driven.editor.bench.foremost, Some(id("post")));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.parent_of("post"), None);
}

#[test]
fn entities_dragged_onto_a_row_hang_from_it_where_they_stand_or_with_shift_as_written() {
    let Some(mut driven) = Driven::to_drag_in("drag-hang") else {
        return;
    };

    let post = driven.row_of("post");
    let lamp = driven.row_of("lamp");

    driven.drags(post, lamp);

    assert!(driven.says("Move under lamp"), "{:?}", driven.said());
    assert!(driven.says("post"));

    driven.lets_go();

    assert_eq!(driven.parent_of("post"), Some(id("lamp")));
    assert_eq!(driven.place("post").at, [2.0, -1.0, 0.0]);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.parent_of("post"), None);
    assert_eq!(driven.place("post").at, [2.0, 0.0, 0.0]);

    let post = driven.row_of("post");

    driven.grips(post);
    driven.frame(&[Event::Modified(SHIFT)]);
    driven.carries(post, lamp);

    assert!(
        driven.says("Move under lamp, its place as written"),
        "{:?}",
        driven.said()
    );

    driven.lets_go();
    driven.frame(&[Event::Modified(Modifiers::default())]);

    assert_eq!(driven.parent_of("post"), Some(id("lamp")));
    assert_eq!(driven.place("post").at, [2.0, 0.0, 0.0]);

    driven.press_with_control(Key::KeyZ);
    driven.click(driven.row_of("post"));
    driven.frame(&[Event::Modified(CONTROL)]);
    driven.click(driven.row_of("seat"));
    driven.frame(&[Event::Modified(Modifiers::default())]);

    let post = driven.row_of("post");

    driven.drags(post, driven.row_of("lamp"));

    assert!(driven.says("post and 1 more"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(driven.parent_of("post"), Some(id("lamp")));
    assert_eq!(driven.parent_of("seat"), Some(id("lamp")));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.parent_of("post"), None);
    assert_eq!(driven.parent_of("seat"), None);
}

#[test]
fn a_drop_that_would_hang_an_entity_from_what_hangs_from_it_is_refused_and_changes_nothing() {
    let Some(mut driven) = Driven::to_drag_in("drag-cycle") else {
        return;
    };

    driven.editor.choose("wick").expect("a wick");
    driven.frame(&[]);
    driven.frame(&[]);
    driven.editor.bench.choose_nothing();
    driven.frame(&[]);

    let lamp = driven.row_of("lamp");
    let wick = driven.row_of("wick");

    driven.drags(lamp, wick);

    assert!(
        driven.says("lamp cannot hang from itself or what hangs from it"),
        "{:?}",
        driven.said()
    );

    driven.lets_go();

    assert_eq!(driven.parent_of("lamp"), None);
    assert_eq!(driven.document().can_undo(), None);

    driven.drags(driven.row_of("wick"), driven.row_of("lamp"));

    assert!(driven.says("It is there already"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn escape_gives_a_drag_up_and_nothing_changes() {
    let Some(mut driven) = Driven::to_drag_in("drag-escape") else {
        return;
    };

    let post = driven.row_of("post");
    let lamp = driven.row_of("lamp");

    driven.drags(post, lamp);

    assert!(driven.says("Move under lamp"));

    driven.frame(&[key_event(Key::Escape, Press::Pressed)]);
    driven.frame(&[key_event(Key::Escape, Press::Released)]);

    assert!(!driven.says("Move under lamp"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(driven.parent_of("post"), None);
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn an_entity_dragged_onto_a_field_that_names_one_sets_it() {
    let Some(mut driven) = Driven::to_drag_in("drag-entity-field") else {
        return;
    };

    driven.editor.choose("eye").expect("an eye");
    driven.frame(&[]);
    driven.frame(&[]);

    let field = driven.place_of_said("At") + vec2(150.0, 0.0);

    driven.drags(driven.row_of("lamp"), field);

    assert!(driven.says("Set At"), "{:?}", driven.said());
    assert_eq!(driven.editor.bench.foremost, Some(id("eye")));

    driven.lets_go();

    assert_eq!(
        driven.named_file("eye", "gaze", "at").as_deref(),
        Some("lamp")
    );

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.named_file("eye", "gaze", "at").as_deref(), Some(""));
}

#[test]
fn an_entity_dragged_onto_the_parent_of_what_is_chosen_hangs_it_from_that_one() {
    let Some(mut driven) = Driven::to_drag_in("drag-entity-parent") else {
        return;
    };

    driven.editor.choose("wick").expect("a wick");
    driven.frame(&[]);
    driven.frame(&[]);

    let parent = driven.place_of_said("Parent") + vec2(150.0, 0.0);

    driven.drags(driven.row_of("post"), parent);

    assert!(driven.says("Hang from post"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(driven.parent_of("wick"), Some(id("post")));
    assert_eq!(driven.editor.bench.foremost, Some(id("wick")));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.parent_of("wick"), Some(id("lamp")));
}

#[test]
fn an_entity_dragged_into_the_files_pane_is_made_a_prefab_there() {
    let Some(mut driven) = Driven::to_drag_in("drag-prefab") else {
        return;
    };

    let models = driven.place_of_said("models");

    driven.drags(driven.row_of("lamp"), models);

    assert!(
        driven.says("Make a prefab in models/"),
        "{:?}",
        driven.said()
    );

    driven.lets_go();

    let prefab = fs::read_to_string(driven.game().join("models/lamp.toml")).expect("a prefab");

    assert!(prefab.contains("[entities.lamp]"), "{prefab}");
    assert!(prefab.contains("[entities.wick]"), "{prefab}");
    assert!(driven.was_told("models/lamp.toml"));
    assert!(!prefab.contains("place.at = [0.0, 1.0, 0.0]"), "{prefab}");
    assert_eq!(driven.document().can_undo(), Some("make a prefab"));
    assert_eq!(driven.editor.bench.foremost, Some(id("lamp")));
    assert_eq!(driven.parent_of("lamp/lamp"), Some(id("lamp")));
    assert_eq!(driven.parent_of("lamp/wick"), Some(id("lamp/lamp")));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.parent_of("wick"), Some(id("lamp")));
    assert!(
        !driven
            .document()
            .scene()
            .entities
            .contains_key(&id("lamp/lamp"))
    );
    assert!(driven.game().join("models/lamp.toml").is_file());
    assert_eq!(driven.document().can_redo(), Some("make a prefab"));

    driven.press_with_control(Key::KeyY);

    assert_eq!(driven.parent_of("lamp/wick"), Some(id("lamp/lamp")));

    let below = driven.below_the_files("scene.toml");

    driven.drags(driven.row_of("post"), below);

    assert!(
        driven.says("Make a prefab in scenes/"),
        "{:?}",
        driven.said()
    );

    driven.lets_go();

    assert!(driven.game().join("scenes/post.toml").is_file());
}

#[test]
fn a_prefab_placed_for_the_first_time_is_played_at_once() {
    let Some(mut driven) = Driven::to_drag_in("play-a-new-prefab") else {
        return;
    };

    fs::write(driven.game().join("lantern.toml"), A_LANTERN).expect("a prefab");
    driven.editor.bench.files.look_again();
    driven.until("the prefab", |driven| {
        driven.finds("lantern.toml").is_some()
    });

    let lantern = driven.place_of_said("lantern.toml");

    driven.drags(lantern, driven.row_of("post"));
    driven.lets_go();

    assert_eq!(driven.parent_of("lantern"), Some(id("post")));

    driven.press(Key::F5);

    assert!(
        driven.editor.bench.plays && !driven.stage.is_still(),
        "{:?}",
        driven.editor.bench.messages.among(0..100)
    );
    assert!(driven.stage.standing_of(&id("lantern/glass")).is_some());
}

#[test]
fn a_pack_dragged_into_the_project_is_added_and_undone() {
    let Some(mut driven) = Driven::to_drag_in("drag-pack") else {
        return;
    };

    let library = driven.folder.join("library of packs");

    fs::write(driven.folder.join("wind.ogg"), "wind").expect("a sound");
    Pack::written_with(
        &library.join("forest.laurus"),
        &[Packing {
            name: "sounds/wind.ogg".to_owned(),
            from: driven.folder.join("wind.ogg"),
        }],
        &[],
    )
    .expect("a pack");

    driven.editor.bench.folders.packs = library;
    driven.editor.brings_up(Some(Pane::Packs));
    driven.frame(&[]);
    driven.frame(&[]);

    let forest = driven.place_of_said("forest");

    driven.grips(forest);
    driven.carries(forest, forest + vec2(0.0, 30.0));

    let project = driven.place_of_said("In the project");

    driven.carries(forest + vec2(0.0, 30.0), project);

    assert!(
        driven.says("Add forest to the project"),
        "{:?}",
        driven.said()
    );

    driven.lets_go();

    let folder = driven.game();
    let used = || Opened::at(&folder).expect("a project").project.packs;

    assert_eq!(used(), ["forest"]);

    driven.press_with_control(Key::KeyZ);
    driven.frame(&[]);

    assert!(used().is_empty());
}

#[test]
fn files_from_elsewhere_dropped_on_a_folder_are_copied_into_it() {
    let Some(mut driven) = Driven::to_drag_in("drag-outside-folder") else {
        return;
    };

    let lamp = driven.elsewhere("Old Lamp.glb", &Plain::Reed.as_glb());
    let props = driven.place_of_said("props");

    driven.frame(&[Event::FilesOver { at: at(props) }]);
    driven.frame(&[Event::FilesOver { at: at(props) }]);

    assert!(driven.says("Copy into props/"), "{:?}", driven.said());

    driven.frame(&[Event::FilesDropped {
        at: at(props),
        files: vec![lamp],
    }]);
    driven.until("a copy", |driven| {
        driven.game().join("props/Old Lamp.glb").is_file()
    });

    assert!(!driven.was_told("Files are taken by"));
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn files_from_elsewhere_dropped_on_a_row_are_placed_under_it() {
    let Some(mut driven) = Driven::to_drag_in("drag-outside-tree") else {
        return;
    };

    let lamp = driven.elsewhere("Old Lamp.glb", &Plain::Reed.as_glb());
    let post = driven.row_of("post");

    driven.frame(&[Event::FilesOver { at: at(post) }]);
    driven.frame(&[Event::FilesOver { at: at(post) }]);

    assert!(
        driven.says("Place as a child of post"),
        "{:?}",
        driven.said()
    );

    driven.frame(&[Event::FilesDropped {
        at: at(post),
        files: vec![lamp],
    }]);
    driven.until_there("old-lamp");

    assert_eq!(driven.parent_of("old-lamp"), Some(id("post")));
    assert_eq!(
        driven.named_file("old-lamp", "model", "file").as_deref(),
        Some("models/Old Lamp.glb")
    );
    assert!(driven.game().join("models/Old Lamp.glb").is_file());
}

#[test]
fn files_from_elsewhere_dropped_between_rows_stand_there_in_the_order_they_came() {
    let Some(mut driven) = Driven::to_drag_in("drag-outside-between") else {
        return;
    };

    let files: Vec<PathBuf> = ["Zebra.glb", "Oak.glb"]
        .iter()
        .map(|file| driven.elsewhere(file, &Plain::Reed.as_glb()))
        .collect();
    let below_eye = driven.row_of("eye") + vec2(0.0, look::ROW * 0.5 - 2.0);

    driven.frame(&[Event::FilesOver { at: at(below_eye) }]);
    driven.frame(&[Event::FilesOver { at: at(below_eye) }]);

    assert!(driven.says("Place below eye"), "{:?}", driven.said());

    driven.frame(&[Event::FilesDropped {
        at: at(below_eye),
        files,
    }]);
    driven.until_there("oak");

    assert_eq!(driven.at_the_root(), "eye zebra oak lamp post seat view");
}

#[test]
fn files_carried_in_from_another_program_show_a_ghost_and_their_hint_whole_in_every_window() {
    let Some(mut driven) = Driven::to_drag_in("drag-outside-ghost") else {
        return;
    };

    let files = ["/from/Old Lamp.glb", "/from/sky.png", "/from/notes.txt"].map(PathBuf::from);
    let named = Event::FilesNamed {
        files: files.to_vec(),
    };
    let ghosts = [
        (Vec::new(), "Files from elsewhere"),
        (vec![named], "Old Lamp.glb and 2 more"),
    ];

    for (size, scale) in WINDOWS {
        driven.frame_at(&[], size, scale);
        driven.frame_at(&[], size, scale);

        let post = driven.row_of("post") * scale;
        let over = Event::FilesOver { at: at(post) };

        for (told, ghost) in &ghosts {
            driven.frame_at(std::slice::from_ref(&over), size, scale);
            driven.frame_at(told, size, scale);

            let window = Rect::from_min_size(
                Pos2::ZERO,
                vec2(size.width as f32, size.height as f32) / scale,
            );
            let is_whole = |said: &str| {
                driven
                    .editor
                    .face
                    .said
                    .iter()
                    .rfind(|(text, _)| text == said)
                    .is_some_and(|(_, within)| window.contains_rect(*within))
            };

            assert!(
                is_whole(ghost) && is_whole("Place as a child of post"),
                "{:?} at {size:?} times {scale}",
                driven.said()
            );
            assert!(
                driven.editor.face.cut_short.is_empty(),
                "{:?} at {size:?} times {scale}",
                driven.editor.face.cut_short
            );
        }

        driven.frame_at(&[Event::FilesGone], size, scale);
        driven.frame_at(&[], size, scale);

        assert!(ghosts.iter().all(|(_, ghost)| !driven.says(ghost)));
    }
}

#[test]
fn files_of_no_kind_are_refused_by_every_surface_as_soon_as_they_are_named() {
    let Some(mut driven) = Driven::to_drag_in("drag-outside-no-kind") else {
        return;
    };

    let notes = driven.elsewhere("notes.txt", b"notes");
    let middle = driven.editor.panels.viewport.shown_in.center();

    for spot in [middle, driven.row_of("post"), driven.place_of_said("props")] {
        let over = Event::FilesOver { at: at(spot) };
        let named = Event::FilesNamed {
            files: vec![notes.clone()],
        };

        driven.frame(&[over.clone(), named]);
        driven.frame(&[over]);

        assert!(driven.says("notes.txt"), "{:?}", driven.said());
        assert!(
            driven.says("It is of no kind a project takes"),
            "{:?}",
            driven.said()
        );

        driven.frame(&[Event::FilesGone]);
    }

    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_file_moved_into_another_folder_is_named_anew_and_undo_moves_it_back() {
    let Some(mut driven) = Driven::to_drag_in("drag-move") else {
        return;
    };

    let before = driven.game().join("models/chair.glb");
    let after = driven.game().join("props/chair.glb");

    driven.carries_into_props();

    assert!(driven.says("Move to props/"), "{:?}", driven.said());

    driven.lets_go();

    assert!(after.is_file() && !before.exists());
    assert_eq!(
        driven.named_file("seat", "model", "file").as_deref(),
        Some("props/chair.glb")
    );

    driven.press_with_control(Key::KeyZ);

    assert!(before.is_file() && !after.exists());
    assert_eq!(
        driven.named_file("seat", "model", "file").as_deref(),
        Some("models/chair.glb")
    );

    driven.press_with_control(Key::KeyY);

    assert!(after.is_file() && !before.exists());
}

#[test]
fn the_clips_made_of_a_model_go_along_as_it_is_moved_and_come_back_with_it() {
    let Some(mut driven) = Driven::to_drag_in("drag-move-clips") else {
        return;
    };

    let before = driven.game().join("models/chair.clips/creaks.toml");
    let after = driven.game().join("props/chair.clips/creaks.toml");
    let clip = MadeClip::from_nothing(1.0);

    fs::create_dir_all(before.parent().expect("a folder")).expect("a folder");
    fs::write(&before, clip.written()).expect("a clip");

    let document = driven.editor.bench.document.as_mut().expect("a scene");

    document
        .takes_in_a_clip("models/chair.clips/creaks.toml", &before)
        .expect("it is read");
    driven.carries_into_props();
    driven.lets_go();

    assert!(after.is_file() && !before.exists());

    let document = driven.editor.bench.document.as_mut().expect("a scene");

    document.follows_its_clips().expect("nothing is amiss");

    assert!(document.clips_held_over().is_empty());

    driven.press_with_control(Key::KeyZ);

    let document = driven.editor.bench.document.as_mut().expect("a scene");

    document.follows_its_clips().expect("nothing is amiss");

    assert!(before.is_file() && !after.exists());
    assert_eq!(document.can_undo(), None);
    assert_eq!(
        document.clips_held_over()["models/chair.clips"]["creaks"].as_deref(),
        Some(&clip)
    );
}

#[test]
fn a_move_that_would_break_a_name_elsewhere_is_refused_and_says_which_file() {
    let Some(mut driven) = Driven::to_drag_in("drag-move-refused") else {
        return;
    };

    fs::write(driven.game().join("another.toml"), ANOTHER_SCENE).expect("a scene");
    driven.editor.bench.files.look_again();

    for _ in 0..4 {
        driven.frame(&[]);
    }

    driven.carries_into_props();

    assert!(
        driven.says("another.toml names it and would lose it"),
        "{:?}",
        driven.said()
    );

    driven.lets_go();

    assert!(driven.game().join("models/chair.glb").is_file());
    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn a_closed_row_lingered_over_unfolds_and_the_list_scrolls_near_its_edge() {
    let Some(mut driven) = Driven::to_drag_in("drag-linger") else {
        return;
    };

    assert!(!driven.is_in_the_tree("wick"));

    let post = driven.row_of("post");
    let lamp = driven.row_of("lamp");

    driven.drags(post, lamp);

    for _ in 0..FRAMES_A_ROW_IS_LINGERED_OVER {
        driven.frame(&[]);
    }

    assert!(driven.is_in_the_tree("wick"), "{:?}", driven.said());
}

#[test]
fn a_list_too_long_to_be_seen_scrolls_while_a_drag_nears_its_edge() {
    let many: String = (0..80)
        .map(|turn| format!("\n[entities.stone-{turn:02}]\nplace.at = [0.0, 0.0, 0.0]\n"))
        .collect();
    let Some(mut driven) = Driven::to_drag_among("drag-scroll", &format!("{A_SCENE}{many}")) else {
        return;
    };

    assert!(!driven.is_in_the_tree("stone-60"));

    let seen = driven.editor.face.said.iter().filter(|(said, within)| {
        said.starts_with("stone-") && within.center().x < driven.tree_ends_at()
    });
    let lowest = seen
        .map(|(_, within)| within.center())
        .fold(Pos2::ZERO, |low, at| if at.y > low.y { at } else { low });
    let near_the_edge = Pos2::new(
        driven.tree_ends_at() * 0.5,
        lowest.y - look::ROW * 0.5 + 1.0,
    );

    driven.drags(driven.row_of("post"), near_the_edge);

    for _ in 0..FRAMES_A_ROW_IS_LINGERED_OVER * 4 {
        driven.frame(&[]);
    }

    assert!(driven.is_in_the_tree("stone-60"), "{:?}", driven.said());
    assert!(!driven.is_in_the_tree("stone-00"), "{:?}", driven.said());
}

#[test]
fn a_drag_in_flight_shows_its_ghost_and_hint_whole_in_every_window() {
    let Some(mut driven) = Driven::to_drag_in("drag-looks") else {
        return;
    };

    driven.editor.choose("view").expect("a view");

    for (size, scale) in WINDOWS {
        driven.frame_at(&[], size, scale);
        driven.frame_at(&[], size, scale);

        let in_pixels = |point: Pos2| point * scale;
        let chair = in_pixels(driven.row_of("post"));
        let lamp = in_pixels(driven.row_of("lamp"));

        let middle = chair.lerp(lamp, 0.5);

        for step in [
            moved(chair),
            button(Button::Left, Press::Pressed),
            moved(chair + vec2(0.0, 2.0)),
            moved(middle),
            moved(lamp),
        ] {
            driven.frame_at(&[step], size, scale);
        }

        driven.frame_at(&[], size, scale);

        let window = Rect::from_min_size(
            Pos2::ZERO,
            vec2(size.width as f32, size.height as f32) / scale,
        );
        let ghost = driven
            .editor
            .face
            .said
            .iter()
            .filter(|(said, _)| said == "post" || said == "Move under lamp")
            .count();
        let hint = driven
            .editor
            .face
            .said
            .iter()
            .find(|(said, _)| said == "Move under lamp")
            .map(|(_, within)| *within);

        assert!(ghost >= 3, "{:?} at {size:?} times {scale}", driven.said());
        assert!(
            hint.is_some_and(|hint| window.contains_rect(hint)),
            "{hint:?} at {size:?} times {scale}"
        );
        assert!(
            driven.editor.face.cut_short.is_empty(),
            "{:?} at {size:?} times {scale}",
            driven.editor.face.cut_short
        );

        driven.frame_at(&[key_event(Key::Escape, Press::Pressed)], size, scale);
        driven.frame_at(&[button(Button::Left, Press::Released)], size, scale);
        driven.frame_at(&[], size, scale);
    }

    assert_eq!(driven.document().can_undo(), None);
}

#[test]
fn the_rows_are_made_again_for_another_scene_standing_at_the_same_revision() {
    let Some(mut driven) = Driven::to_drag_in("tree-another-scene") else {
        return;
    };

    let another = driven.game().join("another.toml");

    fs::write(&another, ANOTHER_SCENE).expect("a scene");

    assert!(driven.is_in_the_tree("lamp"), "{:?}", driven.said());
    assert!(!driven.is_in_the_tree("stool"));

    driven.opens(&another);
    driven.frame(&[]);

    assert!(driven.is_in_the_tree("stool"), "{:?}", driven.said());
    assert!(!driven.is_in_the_tree("lamp"));
}

#[test]
fn the_room_below_the_rows_takes_a_click_to_choose_nothing_and_a_drop_to_the_root() {
    let Some(mut driven) = Driven::to_drag_in("tree-room") else {
        return;
    };

    driven.editor.choose("wick").expect("a wick");
    driven.frame(&[]);
    driven.frame(&[]);

    let room = driven.row_of("view") + vec2(0.0, 4.0 * look::ROW);

    assert!(!driven.editor.bench.chosen.is_empty());

    driven.click(room);

    assert!(driven.editor.bench.chosen.is_empty());
    assert_eq!(driven.parent_of("wick"), Some(id("lamp")));

    let wick = driven.row_of("wick");

    driven.drags(wick, room);

    assert!(driven.says("Move last at the root"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(driven.at_the_root(), "eye lamp post seat view wick");
}

#[test]
fn a_video_dragged_onto_a_field_of_a_video_sets_it_and_onto_a_row_is_placed_as_a_sheet() {
    let Some(mut driven) = Driven::to_drag_among("drag-video", A_SCREEN) else {
        return;
    };
    let film = driven.game().join("videos/film.webm");

    fs::create_dir_all(driven.game().join("videos")).expect("a folder");
    fs::write(film, b"a film").expect("a film");
    driven.editor.bench.files.look_again();
    driven.editor.choose("screen").expect("a screen");
    driven.frame(&[]);
    driven.frame(&[]);
    driven.opens_among_the_files("models");

    let field = driven.place_of_said("File") + vec2(150.0, 0.0);
    let chair = driven.place_of_said("chair.glb");

    driven.drags(chair, field);

    assert!(driven.says("Takes a video"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(
        driven.named_file("screen", "video", "file").as_deref(),
        Some("")
    );

    driven.shows_only("Videos");
    driven.opens_among_the_files("videos");

    let shown = driven.place_of_said("film.webm");

    driven.drags(shown, field);

    assert!(driven.says("Set Video"), "{:?}", driven.said());

    driven.lets_go();

    assert_eq!(
        driven.named_file("screen", "video", "file").as_deref(),
        Some("videos/film.webm")
    );

    let shown = driven.place_of_said("film.webm");

    driven.drags(shown, driven.row_of("post"));
    driven.lets_go();

    let placed = &driven.document().scene().entities[&id("film")];

    assert_eq!(placed.parent, Some(id("post")));
    assert_eq!(
        placed.parts["video"]["file"].as_str(),
        Some("videos/film.webm")
    );
    assert_eq!(
        placed.parts["video"]["fills_the_screen"].as_bool(),
        Some(false)
    );
}
