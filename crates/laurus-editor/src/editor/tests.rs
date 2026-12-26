use std::{
    collections::BTreeSet,
    env, fs, mem, panic,
    path::{Path, PathBuf},
    process, slice,
    time::Duration,
};

use egui::{Pos2, pos2, vec2};
use glam::DVec3;
use laurus_asset::Plain;
use laurus_color::ImageDescription;
use laurus_input::Reads;
use laurus_platform::{
    ActionRequest, Button, Caps, Cursor, Decorations, Event, Framing, Key, Modifiers, PadId,
    PadModel, Position, Press, Scroll, Size, Wire, WiredPad, Writes,
};
use laurus_render::{
    Account, Barrier, Culled, Dropped, Fate, Format, LaidOut, Life, Lying, Named, Origin, Overlay,
    Point, Rays, Sounded, Spot, Thing, Timed, Told, Touched, View, What,
};
use laurus_runtime::{
    Around, Bound, Folders, FrameTold, Game, Gpu, Opened, Overseer as _, Oversight, Pointed, Stage,
    Template, Watched, sounded_under,
};
use laurus_scene::{Id, Lamp, Parts, Place, Value, Written};

pub mod aloud;
mod basins;
mod brought;
mod carrying;
mod clips;
mod coding;
mod colours;
mod corners;
mod curves;
mod decals;
mod decorations;
mod deleting;
mod dragging;
mod dropped;
mod effecting;
mod exporting;
mod files;
mod filming;
mod flat;
mod following;
mod free;
mod git;
mod graded;
mod held;
#[path = "../../../laurus-atspi/tests/hosted.rs"]
mod hosted;
mod hub;
mod live;
mod locks;
mod looks;
mod materials;
mod minds;
mod modding;
mod motion;
mod noding;
mod packs;
mod panels;
mod particles;
mod patterned;
mod placed;
mod played;
mod profiler;
mod read_aloud;
mod rooms;
mod scripts;
mod settling;
mod several;
mod shaping;
mod sharing;
mod shelf;
mod shell;
mod skies;
mod spoken;
mod stood;
mod storying;
mod testing;
mod tiles;
mod timeline;
mod together;
mod touch;
mod views;
mod voiced;
mod worn;

use super::Editor;
use crate::{
    bench::Ask,
    camera::Camera,
    device::a_device,
    dialog::{Answer, Beginning, Dialog},
    dock::Pane,
    document::Document,
    error::Error,
    keys::{ADDS_A_BINDING, TAKES_OUT_OF_THE_PROJECT},
    log::Messages,
    moving::{Looked, Preview},
    panels::{
        files::KIND_SHOWN, graph::SHOWS_THE_WORLD_AGAIN, inspector::MARKS_THIS_MOMENT,
        tree::OF_AN_INTERFACE,
    },
    project_settings::MAKING_AIDS,
};

const SIZE: Size = Size {
    width: 1600,
    height: 900,
};
const FRAME: Duration = Duration::from_millis(16);
const FRAMES_A_CLICK_IS_ALONE: usize = 24;
const CONTROL: Modifiers = Modifiers {
    control: true,
    shift: false,
    alt: false,
    logo: false,
};
const SCENE: &str = "laurus = \"scene\"
version = 1

[entities.lamp]
place.at = [0.0, 1.0, 0.0]
lamp.lumens = 500.0

[entities.other]
place.at = [2.0, 1.0, 0.0]
lamp = {}

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";

const A_REED: &str = "laurus = \"scene\"
version = 1

[entities.reed]
model.file = \"reed.glb\"
motion = { clip = \"bow\", plays = false }

[entities.tip]
parent = \"reed\"
grip.joint = \"joint 4\"

[entities.seed]
parent = \"tip\"
place.at = [0.0, 0.5, 0.0]
lamp = {}

[entities.foot]
parent = \"reed\"
foot.joint = \"joint 4\"

[entities.rustles]
parent = \"reed\"
mark = { clip = \"bow\", seconds = 1.0, tells = \"rustle\" }

[entities.pennant]
parent = \"reed\"
cloth = {}

[entities.pinned]
parent = \"pennant\"
pin.joint = \"joint 4\"

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";

struct Driven {
    folder: PathBuf,
    editor: Box<Editor>,
    gpu: Gpu,
    stage: Box<Stage>,
    view: View,
    pasted: Option<String>,
    pasted_from_the_selection: Option<String>,
    picture_pasted: Option<Vec<u8>>,
    asked_aloud: Option<Vec<ActionRequest>>,
    found: Option<Option<Pointed>>,
    met: Vec<Sounded>,
    sounds: bool,
    timed: Vec<Timed>,
    culled: Option<Culled>,
    rays: Option<Rays>,
    account: Option<Account>,
    told: Option<FrameTold>,
    passes: Duration,
    display: ImageDescription,
    caps: Caps,
    framing: Framing,
}

impl Driven {
    fn new(named: &str) -> Option<Self> {
        Self::with(named, |folder| {
            fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        })
    }

    fn with(named: &str, writes: impl FnOnce(&Path)) -> Option<Self> {
        let gpu = a_device()?;
        let folder = env::temp_dir().join(format!("laurus-editor-{named}-{}", process::id()));
        let path = folder.join("scene.toml");
        let folders = Folders {
            sources: folder.join("sources"),
            library: folder.join("library"),
            settings: folder.join("settings"),
            saves: folder.join("saves"),
            upscalers: folder.join("data"),
            packs: folder.join("packs"),
        };

        fs::create_dir_all(&folder).expect("a folder");
        writes(&folder);

        let mut stage =
            Stage::open_to_edit(&gpu, &path, &folders, Game::default()).expect("a stage");

        let view = stage.view(None).expect("a view");
        let mut editor = Editor::new(Messages::default(), folders).remembering();

        editor.opens(&path);

        let mut driven = Self {
            folder,
            editor: Box::new(editor),
            gpu,
            stage: Box::new(stage),
            view,
            pasted: None,
            pasted_from_the_selection: None,
            picture_pasted: None,
            asked_aloud: None,
            found: None,
            met: Vec::new(),
            sounds: false,
            timed: Vec::new(),
            culled: None,
            rays: None,
            account: None,
            told: None,
            passes: FRAME,
            display: ImageDescription::UNDESCRIBED,
            caps: Caps::default(),
            framing: Framing {
                decorations: Decorations::ByTheWindow,
                ..Framing::default()
            },
        };

        for _ in 0..3 {
            driven.frame(&[]);
        }

        Some(driven)
    }

    fn opens(&mut self, path: &Path) {
        let folders = self.editor.bench.folders.clone();

        *self.stage =
            Stage::open_to_edit(&self.gpu, path, &folders, Game::default()).expect("a stage");
        self.view = self.stage.view(None).expect("a view");
        self.editor.opens(path);
        self.frame(&[]);
    }

    fn frame(&mut self, events: &[Event]) -> Oversight {
        self.frame_at(events, SIZE, 1.0)
    }

    fn frame_at(&mut self, events: &[Event], size: Size, scale: f32) -> Oversight {
        let overseen = self
            .editor
            .oversees(Around {
                gpu: &self.gpu,
                timed: &self.timed,
                culled: self.culled,
                rays: self.rays,
                account: self.account.as_ref(),
                told: self.told.take(),
                events,
                size,
                framing: self.framing,
                points_a_pixel: 1.0 / scale,
                display: self.display,
                passed: self.passes,
                opens_for: None,
                spells: &|_| None,
                caps: self.caps.clone(),
                pasted: self.pasted.take(),
                pasted_from_the_selection: self.pasted_from_the_selection.take(),
                picture_pasted: self.picture_pasted.take(),
                asked_aloud: self.asked_aloud.clone(),
                wired: &[],
                pads: &[],
                desk: None,
                watched: Some(Watched {
                    stage: &mut self.stage,
                    view: self.view,
                    found: self.found.take(),
                    met: mem::take(&mut self.met),
                }),
            })
            .expect("a frame");

        self.view = overseen.stands_at.unwrap_or(self.view);
        self.stage.also_shows(overseen.beside.iter().copied());
        self.stage.advance(FRAME);
        self.stage.is_seen_by(&self.view, size);
        self.stage
            .lays_its_interface(overseen.world_in, &self.view)
            .expect("an interface");

        if let Some(asked) = overseen.asks_what_is_met.as_ref().filter(|_| self.sounds) {
            let sounded = sounded_under(
                &self.gpu,
                &mut self.stage,
                self.view,
                overseen.world_in.size,
                asked,
            );

            self.met.push(sounded.expect("lines that were let down"));
        }

        overseen
    }

    fn document(&self) -> &Document {
        self.editor.bench.document.as_ref().expect("a document")
    }

    fn shown(&self, at: DVec3) -> Pos2 {
        Camera::of(&self.view, self.editor.panels.viewport.shown_in)
            .shows(at)
            .expect("in sight")
    }

    fn place(&self, word: &str) -> Place {
        self.document().scene().entities[&id(word)]
            .part::<Place>()
            .expect("a place")
    }

    fn press(&mut self, key: Key) -> Oversight {
        let pressed = self.frame(&[key_event(key, Press::Pressed)]);

        self.frame(&[key_event(key, Press::Released)]);

        pressed
    }

    fn press_with_control(&mut self, key: Key) -> Oversight {
        self.press_with(CONTROL, key)
    }

    fn press_with(&mut self, held: Modifiers, key: Key) -> Oversight {
        let pressed = self.frame(&[Event::Modified(held), key_event(key, Press::Pressed)]);

        self.frame(&[
            key_event(key, Press::Released),
            Event::Modified(Modifiers::default()),
        ]);

        pressed
    }

    fn click(&mut self, at: Pos2) {
        self.frame(&[moved(at)]);
        self.frame(&[button(Button::Left, Press::Pressed)]);
        self.frame(&[button(Button::Left, Press::Released)]);
    }

    fn double_click(&mut self, at: Pos2) {
        for _ in 0..FRAMES_A_CLICK_IS_ALONE {
            self.frame(&[]);
        }

        self.click(at);
        self.click(at);
        self.frame(&[]);
    }

    fn opens_among_the_files(&mut self, folder: &str) {
        let Some(at) = self.finds(folder) else {
            panic!("{folder} is not among {:?}", self.said());
        };

        self.double_click(at);
    }

    fn finds(&self, text: &str) -> Option<Pos2> {
        self.editor
            .face
            .said
            .iter()
            .rfind(|(said, _)| said == text)
            .map(|(_, within)| within.center())
    }

    fn said(&self) -> Vec<&str> {
        let said = &self.editor.face.said;

        said.iter().map(|(said, _)| said.as_str()).collect()
    }

    fn click_on(&mut self, text: &str) {
        self.scrolls_to(text);

        let Some(at) = self.finds(text) else {
            panic!("{text} is not among {:?}", self.said());
        };

        self.click(at);
        self.frame(&[]);
    }

    fn shows_only(&mut self, kind: &str) {
        self.click_on(KIND_SHOWN);
        self.click_on(kind);
    }

    fn brings_up(&mut self, pane: Pane) {
        self.editor.brings_up(Some(pane));
        self.frame(&[]);
        self.frame(&[]);
    }

    fn types(&mut self, text: &str) {
        let typed: Vec<Event> = text.chars().map(|what| Event::Typed { what }).collect();

        self.frame(&typed);
        self.frame(&[]);
    }

    fn writes_over(&mut self, held: &str, text: &str) {
        self.click_on(held);
        self.press_with_control(Key::KeyA);
        self.types(text);
    }

    fn drag(&mut self, from: Pos2, to: Pos2) {
        self.frame(&[moved(from)]);
        self.frame(&[button(Button::Left, Press::Pressed)]);
        self.frame(&[moved(from.lerp(to, 0.5))]);
        self.frame(&[moved(to)]);
        self.frame(&[button(Button::Left, Press::Released)]);
    }
}

impl Drop for Driven {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.folder).ok();
    }
}

fn opened(driven: &Driven) -> Vec<PathBuf> {
    let opened = driven.editor.memory.opened();

    opened.iter().map(|visit| visit.path.clone()).collect()
}

fn id(word: &str) -> Id {
    Id::new(word).expect("an id")
}

fn key_event(key: Key, press: Press) -> Event {
    Event::Key { key, press }
}

fn button(button: Button, press: Press) -> Event {
    Event::PointerButton { button, press }
}

fn moved(to: Pos2) -> Event {
    Event::PointerMoved {
        to: Position {
            x: f64::from(to.x),
            y: f64::from(to.y),
        },
    }
}

#[test]
fn what_is_clicked_is_chosen_dragged_undone_and_saved() {
    let Some(mut driven) = Driven::new("drag") else {
        return;
    };
    let lamp = DVec3::new(0.0, 1.0, 0.0);

    driven.click(driven.shown(lamp));

    assert_eq!(driven.editor.bench.foremost, Some(id("lamp")));

    let grip = driven.shown(lamp) + vec2(60.0, 0.0);
    let apart = driven.shown(DVec3::new(1.0, 1.0, 0.0)) - driven.shown(lamp);

    driven.drag(grip, grip + apart);

    let [x, y, z] = driven.place("lamp").at;

    assert!((x - 1.0).abs() < 0.01, "{x}");
    assert_eq!([y, z], [1.0, 0.0]);
    assert_eq!(
        driven.stage.standing_of(&id("lamp")).map(|lamp| lamp.at.x),
        Some(x)
    );
    assert!(driven.document().is_unsaved());

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.place("lamp").at, [0.0, 1.0, 0.0]);
    assert!(!driven.document().is_unsaved());

    driven.press_with_control(Key::KeyY);
    driven.press_with_control(Key::KeyS);

    assert_eq!(driven.place("lamp").at[0], x);
    assert!(!driven.document().is_unsaved());

    let written = fs::read_to_string(driven.folder.join("scene.toml")).expect("a scene");

    assert!(written.contains("500.0") && !written.contains("at = [0.0, 1.0, 0.0]"));
}

#[test]
fn a_drag_given_up_leaves_everything_as_it_was() {
    let Some(mut driven) = Driven::new("given-up") else {
        return;
    };
    let lamp = DVec3::new(0.0, 1.0, 0.0);

    driven.click(driven.shown(lamp));

    let grip = driven.shown(lamp) + vec2(60.0, 0.0);

    driven.frame(&[moved(grip)]);
    driven.frame(&[button(Button::Left, Press::Pressed)]);
    driven.frame(&[moved(grip + vec2(80.0, 0.0))]);

    assert!(driven.place("lamp").at[0] > 0.1);

    driven.press(Key::Escape);

    assert_eq!(driven.place("lamp").at, [0.0, 1.0, 0.0]);
    assert_eq!(driven.document().can_undo(), None);
    assert_eq!(driven.document().can_redo(), None);
}

#[test]
fn a_click_on_no_mark_asks_the_renderer_what_is_there() {
    let Some(mut driven) = Driven::new("asks") else {
        return;
    };

    let shown_in = driven.editor.panels.viewport.shown_in;
    let at = shown_in.min + vec2(200.0, 100.0);

    driven.click(at);

    let overseen = driven.frame(&[]);

    assert_eq!(overseen.asks_what_is_at, Some([200, 100]));
    assert_eq!(
        overseen.world_in.at,
        [shown_in.min.x.round() as u32, shown_in.min.y.round() as u32]
    );
}

#[test]
fn keys_reach_the_world_only_while_one_flies_through_it() {
    let Some(mut driven) = Driven::new("flying") else {
        return;
    };

    let middle = driven.editor.panels.viewport.shown_in.center() + vec2(0.0, 120.0);
    let forward = key_event(Key::KeyW, Press::Pressed);

    driven.frame(&[moved(middle)]);

    assert!(driven.press(Key::KeyW).heard.is_empty());

    let turns = button(Button::Right, Press::Pressed);

    assert_eq!(driven.frame(slice::from_ref(&turns)).heard, [turns]);

    let flies = driven.frame(slice::from_ref(&forward));

    assert_eq!(flies.heard, [forward]);
    assert!(!flies.lets_the_pointer_go);

    let ends = button(Button::Right, Press::Released);
    let ended = driven.frame(slice::from_ref(&ends)).heard;

    assert!(ended.starts_with(&[ends]));
    assert!(ended.contains(&key_event(Key::KeyW, Press::Released)));
    assert!(driven.frame(&[moved(middle)]).heard.is_empty());
}

#[test]
fn what_plays_is_stopped_and_the_scene_is_as_it_was_written() {
    let Some(mut driven) = Driven::new("plays") else {
        return;
    };

    let before = driven.document().scene().clone();

    driven.press(Key::F5);

    assert!(driven.editor.bench.plays && !driven.stage.is_still());
    assert_eq!(
        driven.frame(&[key_event(Key::KeyW, Press::Pressed)]).heard,
        [key_event(Key::KeyW, Press::Pressed)]
    );

    driven.press(Key::Escape);

    assert!(driven.editor.bench.plays);

    driven.press(Key::Escape);

    assert!(!driven.editor.bench.plays && driven.stage.is_still());
    assert_eq!(driven.document().scene(), &before);
}

#[test]
fn what_is_added_to_an_interface_goes_below_the_rest_of_the_panel_it_is_added_to() {
    let Some(mut driven) = Driven::new("interface") else {
        return;
    };

    for (said, parts) in OF_AN_INTERFACE {
        let parts = toml::from_str(parts).expect("parts");

        driven
            .editor
            .bench
            .add_to_the_interface(&said.to_lowercase(), &parts);
        driven.editor.choose("panel").expect("a panel");
    }

    driven.frame(&[]);

    let entities = &driven.document().scene().entities;
    let of_the_panel = driven.document().scene().siblings(Some(&id("panel")));

    assert_eq!(
        of_the_panel.iter().map(Id::as_str).collect::<Vec<_>>(),
        ["words", "button"]
    );
    assert!(
        of_the_panel
            .iter()
            .all(|added| entities[added].parts["panel"].get("rank").is_none())
    );

    assert!(
        driven
            .stage
            .written()
            .is_some_and(|written| written.entities.contains_key(&id("button")))
    );
}

#[test]
fn what_is_added_beside_panels_that_say_a_rank_takes_that_of_the_last() {
    let Some(mut driven) = Driven::new("ranked") else {
        return;
    };

    let ranked: Parts = toml::from_str("panel.rank = 3.0").expect("parts");

    driven.editor.bench.add(
        "ranked",
        Written {
            parts: ranked,
            ..Written::default()
        },
    );
    driven.editor.bench.choose_nothing();
    driven
        .editor
        .bench
        .add_to_the_interface("another", &Parts::new());

    let another = &driven.document().scene().entities[&id("another")];

    assert_eq!(another.parts["panel"]["rank"].as_float(), Some(3.0));
    assert_eq!(
        driven.document().scene().siblings(None).last(),
        Some(&id("another"))
    );
}

#[test]
fn what_is_chosen_is_copied_deleted_and_framed() {
    let Some(mut driven) = Driven::new("copies") else {
        return;
    };

    driven.editor.choose("lamp").expect("a lamp");
    driven.press_with_control(Key::KeyD);

    assert_eq!(driven.editor.bench.foremost, Some(id("lamp-2")));
    assert_eq!(
        driven.document().scene().entities[&id("lamp-2")]
            .part::<Lamp>()
            .map(|lamp| lamp.lumens),
        Some(500.0)
    );

    driven.press(Key::KeyF);

    let shown = driven.shown(DVec3::new(0.0, 1.0, 0.0));

    assert!(
        shown.distance(driven.editor.panels.viewport.shown_in.center()) < 1.0,
        "{shown}"
    );

    driven.press(Key::Delete);

    assert!(
        !driven
            .document()
            .scene()
            .entities
            .contains_key(&id("lamp-2"))
    );
    assert!(matches!(
        driven.editor.choose("lamp-2"),
        Err(Error::NoSuchEntity { word }) if word == "lamp-2"
    ));
}

#[test]
fn one_with_unsaved_changes_is_asked_before_they_are_lost() {
    let Some(mut driven) = Driven::new("unsaved") else {
        return;
    };

    driven.editor.is_asked_to_leave();
    driven.frame(&[]);

    assert!(driven.editor.leaves());

    driven.editor.choose("lamp").expect("a lamp");
    driven.press(Key::Delete);
    driven.editor.is_asked_to_leave();
    driven.frame(&[]);

    assert!(!driven.editor.leaves());
    assert!(driven.editor.dialog.is_some());

    driven.frame(&[]);
    driven.press(Key::Escape);

    assert!(driven.editor.dialog.is_none());
    assert!(!driven.editor.leaves());
}

#[test]
fn the_first_frame_lays_out_the_same_panes_at_every_display_scale() {
    let Some(mut driven) = Driven::new("scale") else {
        return;
    };
    let mut reference = None;

    for scale in [1.0, 1.5, 2.0] {
        let size = Size {
            width: (1280.0 * scale) as u32,
            height: (720.0 * scale) as u32,
        };

        *driven.editor = Editor::new(Messages::default(), driven.editor.bench.folders.clone());
        driven.editor.opens(&driven.folder.join("scene.toml"));

        driven.frame_at(&[], size, scale);

        let first = driven.editor.panels.viewport.shown_in;

        driven.frame_at(&[], size, scale);

        let next = driven.editor.panels.viewport.shown_in;
        let expected = *reference.get_or_insert(first);

        for rect in [first, next] {
            assert!(rect.min.distance(expected.min) < 1.0, "{rect:?} at {scale}");
            assert!(rect.max.distance(expected.max) < 1.0, "{rect:?} at {scale}");
            assert!(rect.width() > 640.0 && rect.height() > 400.0);
        }
    }
}

#[test]
fn a_frame_is_drawn_within_the_window() {
    let Some(mut driven) = Driven::new("drawn") else {
        return;
    };

    let overseen = driven.frame(&[moved(pos2(5.0, 5.0))]);
    let overlay: Overlay<'_> = driven.editor.overlay().expect("an overlay");

    assert_eq!(overseen.cursor, Cursor::Arrow);
    assert!(!overlay.pieces.is_empty());

    for piece in overlay.pieces {
        assert!(piece.within.at[0] + piece.within.size.width <= SIZE.width);
        assert!(piece.within.at[1] + piece.within.size.height <= SIZE.height);
    }
}

#[test]
fn a_project_begun_in_the_editor_opens_and_is_remembered() {
    let Some(mut driven) = Driven::new("begun") else {
        return;
    };

    let folder = driven.folder.join("walk");

    driven.editor.answered(Answer::NewProject(Beginning {
        template: Template::Walk,
        name: "walk".to_owned(),
        folder: folder.clone(),
    }));

    let first = driven.editor.take_what_to_open().expect("a scene to open");

    assert_eq!(first, folder.join("scenes/start.toml"));

    driven.opens(&first);

    let document = driven.document();

    assert!(document.scene().entities.contains_key(&id("ground")));
    assert_eq!(
        driven.editor.bench.called(document),
        "walk: scenes/start.toml"
    );
    assert_eq!(
        opened(&driven),
        [folder.clone(), driven.folder.join("scene.toml")]
    );
    assert_eq!(
        driven.editor.bench.scene_named("cellar"),
        folder.join("scenes/cellar.toml")
    );

    driven.editor.answered(Answer::New("cellar".to_owned()));

    let cellar = driven.editor.take_what_to_open().expect("a scene to open");

    driven.opens(&cellar);
    driven.editor.opens_first();

    assert_eq!(
        Opened::at(&folder)
            .expect("a project")
            .project
            .opens
            .as_deref(),
        Some("scenes/cellar.toml")
    );

    driven.editor.bench.asks.push(Ask::OfTheProject);
    driven.frame(&[]);

    let Some(Dialog::OfTheProject(of)) = driven.editor.dialog.take() else {
        panic!("{:?}", driven.editor.dialog);
    };

    let before = of.before;
    let mut said = of.project;

    said.flight = false;
    said.window.size = Some([1600, 900]);
    driven.editor.answered(Answer::TheProjectIs {
        before: Box::new(before),
        said: Box::new(said),
    });

    let project = Opened::at(&folder).expect("a project").project;

    assert!(!project.flight);
    assert_eq!(project.window.size, Some([1600, 900]));
    assert_eq!(project.opens.as_deref(), Some("scenes/cellar.toml"));

    driven.editor.answered(Answer::New("cellar".to_owned()));

    assert_eq!(driven.editor.take_what_to_open(), None);
    assert!(driven.editor.bench.messages.count() > 0);
}

#[test]
fn what_is_cut_goes_to_the_clipboard_and_comes_back_from_it_when_it_is_asked_for() {
    let Some(mut driven) = Driven::new("cut") else {
        return;
    };

    driven.editor.choose("lamp").expect("a lamp");

    let cut = driven.press_with_control(Key::KeyX);

    assert!(!driven.document().scene().entities.contains_key(&id("lamp")));
    assert!(!cut.asks_to_paste);

    let asked = driven.press_with_control(Key::KeyV);

    assert!(asked.asks_to_paste);
    assert_eq!(asked.copies, None);
    assert!(!driven.document().scene().entities.contains_key(&id("lamp")));

    driven.pasted = cut.copies;
    driven.frame(&[]);

    assert_eq!(driven.place("lamp").at, [0.0, 1.0, 0.0]);
    assert_eq!(driven.editor.bench.foremost, Some(id("lamp")));
}

fn started_again(driven: &mut Driven) {
    let folders = driven.editor.bench.folders.clone();
    let path = driven.folder.join("scene.toml");

    *driven.editor = Editor::new(Messages::default(), folders).remembering();
    driven.opens(&path);
}

#[test]
fn work_that_was_not_saved_when_the_editor_stopped_is_offered_again() {
    let Some(mut driven) = Driven::new("crash") else {
        return;
    };

    driven.editor.choose("lamp").expect("a lamp");
    driven.press(Key::Delete);
    driven.passes = Duration::from_secs(11);
    driven.frame(&[]);
    driven.passes = FRAME;
    started_again(&mut driven);

    assert_eq!(driven.document().scene().entities.len(), 3);

    let Some(Dialog::Left(left)) = driven.editor.dialog.take() else {
        panic!("nothing is offered");
    };

    driven.editor.answered(Answer::TakesUp(left.kept));
    driven.frame(&[]);

    assert_eq!(driven.document().scene().entities.len(), 2);
    assert!(driven.document().is_unsaved());

    driven.press_with_control(Key::KeyS);
    driven.frame(&[]);
    started_again(&mut driven);

    assert!(driven.editor.dialog.is_none());
    assert_eq!(driven.document().scene().entities.len(), 2);
}

#[test]
fn a_crash_of_the_editor_is_written_beside_the_saves_and_told_as_it_starts_again() {
    let Some(mut driven) = Driven::new("crashed") else {
        return;
    };

    let looked_out_for = driven.editor.looks_out_for_crashes();

    assert!(looked_out_for.is_some());

    let caught = panic::catch_unwind(|| panic!("the editor breaks"));

    drop(looked_out_for);
    started_again(&mut driven);

    let _looked_out_for = driven.editor.looks_out_for_crashes();
    let reports: Vec<PathBuf> = fs::read_dir(driven.folder.join("crashes/laurus-editor"))
        .expect("the crashes of the editor")
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| path.extension().is_some_and(|ending| ending == "toml"))
        .collect();

    assert!(caught.is_err());
    assert_eq!(reports.len(), 1);
    assert!(
        fs::read_to_string(&reports[0])
            .expect("a report")
            .contains("message = \"the editor breaks\"")
    );
    assert!(driven.was_told(&reports[0].display().to_string()));
}

#[test]
fn work_that_was_lost_on_purpose_is_not_offered_again() {
    let Some(mut driven) = Driven::new("lost") else {
        return;
    };

    driven.editor.choose("lamp").expect("a lamp");
    driven.press(Key::Delete);
    driven.passes = Duration::from_secs(11);
    driven.frame(&[]);
    driven.editor.answered(Answer::LoseThen(Ask::Leave));
    driven.frame(&[]);

    assert!(driven.editor.leaves());

    started_again(&mut driven);

    assert!(driven.editor.dialog.is_none());
    assert_eq!(driven.document().scene().entities.len(), 3);
}

#[test]
fn one_stands_where_one_stood_when_the_editor_is_started_again() {
    let Some(mut driven) = Driven::new("stood") else {
        return;
    };

    let stood = View {
        position: DVec3::new(3.0, 2.0, 1.0),
        ..driven.view
    };

    driven.view = stood;
    driven.frame(&[]);
    driven.editor.bench.asks.push(Ask::Leave);
    driven.frame(&[]);
    started_again(&mut driven);

    assert_eq!(driven.view.position, stood.position);
    assert_eq!(opened(&driven), [driven.folder.join("scene.toml")]);
}

#[test]
fn what_a_script_takes_is_offered_until_the_scene_says_it() {
    let Some(mut driven) = Driven::new("offers") else {
        return;
    };

    let path = driven.folder.join("scene.toml");

    fs::write(
        driven.folder.join("door.rhai"),
        "let opens_by = 1.5;\nlet name = \"door\";\nlet other = ();\n",
    )
    .expect("a script");
    fs::write(
        &path,
        format!("{SCENE}\n[entities.door]\nscript.file = \"door.rhai\"\n"),
    )
    .expect("a scene");
    driven.opens(&path);
    driven.editor.choose("door").expect("a door");
    driven.frame(&[]);
    driven.frame(&[]);

    assert_eq!(
        driven.editor.bench.offers("script"),
        [
            ("opens_by".to_owned(), Value::Number(1.5)),
            ("name".to_owned(), Value::Text("door".to_owned())),
        ]
    );
    assert!(driven.editor.bench.offers("lamp").is_empty());
}

fn with_a_reed(named: &str) -> Option<Driven> {
    let mut driven = Driven::new(named)?;

    let path = driven.folder.join("reed.toml");

    fs::write(driven.folder.join("reed.glb"), Plain::Reed.as_glb()).expect("a model");
    fs::write(&path, A_REED).expect("a scene");
    driven.opens(&path);
    driven.stage.wait_for_what_is_coming();

    for _ in 0..2 {
        driven.frame(&[]);
    }

    Some(driven)
}

#[test]
fn a_motion_is_seen_at_any_moment_without_a_word_of_the_scene_changing() {
    let Some(mut driven) = with_a_reed("motion") else {
        return;
    };
    let stands = |driven: &Driven| driven.stage.standing_of(&id("tip")).expect("it stands").at;
    let shown = |driven: &mut Driven, seconds: f32, plays: bool| {
        driven.editor.bench.preview = Some(Preview {
            looked: Looked {
                of: id("reed"),
                clip: None,
            },
            seconds,
            plays,
        });
        driven.frame(&[]);
        driven.frame(&[]);
    };

    let upright = stands(&driven);

    driven.editor.choose("reed").expect("a reed");
    shown(&mut driven, 1.0, false);

    let bowed = stands(&driven);

    shown(&mut driven, 0.5, true);

    let seconds = driven.editor.bench.preview.as_ref().expect("a preview");

    assert!(bowed.distance(upright) > 0.5, "{upright} {bowed}");
    assert!(seconds.seconds > 0.5 && seconds.seconds < 0.6);
    assert_eq!(driven.document().can_undo(), None);

    driven.editor.choose("view").expect("a view");
    driven.frame(&[]);
    driven.frame(&[]);

    assert_eq!(driven.editor.bench.preview, None);
    assert!(stands(&driven).distance(upright) < 1e-6);
}

const LAYERED: &str = "
[entities.waves]
parent = \"reed\"
over.fades_over = 0.0
motion.clip = \"sway\"

[entities.wavers]
parent = \"waves\"
mark = { clip = \"bow\", seconds = 0.5, tells = \"rustle\" }

[entities.sways]
parent = \"reed\"
mark = { clip = \"sway\", seconds = 0.25, tells = \"rustle\" }
";

#[test]
fn a_layer_is_looked_at_by_its_own_clip_and_a_mark_by_its_own_and_put_where_that_is_held() {
    let Some(mut driven) = with_a_reed("layers") else {
        return;
    };
    let path = driven.folder.join("layered.toml");

    fs::write(&path, format!("{A_REED}{LAYERED}")).expect("a scene");
    driven.opens(&path);
    driven.stage.wait_for_what_is_coming();
    driven.frame(&[]);

    let stands = |driven: &Driven| driven.stage.standing_of(&id("tip")).expect("it stands").at;
    let looked = |driven: &mut Driven, chosen: &str| {
        driven.editor.choose(chosen).expect("it is there");
        driven.frame(&[]);

        let looked = driven.editor.bench.moves.looked().cloned();

        looked.expect("something that moves")
    };
    let held_at = |driven: &mut Driven, looked: &Looked, seconds: f32| {
        driven.editor.bench.preview = Some(Preview {
            looked: looked.clone(),
            seconds,
            plays: false,
        });
        driven.frame(&[]);
        driven.frame(&[]);

        stands(driven)
    };

    let layer = looked(&mut driven, "waves");
    let at_first = held_at(&mut driven, &layer, 0.0);
    let swayed = held_at(&mut driven, &layer, 0.25);

    assert_eq!(layer.of, id("waves"));
    assert!(at_first.distance(swayed) > 0.01, "{at_first} {swayed}");

    let of_the_layer = looked(&mut driven, "wavers");

    assert_eq!(of_the_layer.of, id("waves"));
    assert_eq!(of_the_layer.clip.as_deref(), Some("bow"));

    let same = looked(&mut driven, "rustles");

    assert_eq!((same.of, same.clip), (id("reed"), None));

    let other = looked(&mut driven, "sways");

    assert_eq!(other.of, id("reed"));
    assert_eq!(other.clip.as_deref(), Some("sway"));

    let before = driven.document().scene().clone();

    held_at(&mut driven, &other, 0.75);
    driven.click_on(MARKS_THIS_MOMENT);

    let marked = &driven.document().scene().entities[&id("sways")].parts["mark"];

    assert_eq!(marked["seconds"].as_float(), Some(0.75));
    assert_eq!(marked["clip"].as_str(), Some("sway"));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.document().scene(), &before);
}

#[test]
fn the_clips_and_the_joints_of_a_model_are_offered_to_what_names_one() {
    let Some(mut driven) = with_a_reed("names") else {
        return;
    };

    for (chosen, part, field, first) in [
        ("reed", "motion", "clip", Some("sway")),
        ("rustles", "mark", "clip", Some("sway")),
        ("tip", "grip", "joint", Some("reed")),
        ("foot", "foot", "joint", Some("reed")),
        ("pinned", "pin", "joint", Some("reed")),
        ("foot", "foot", "hips", Some("reed")),
        ("rustles", "mark", "tells", None),
        ("view", "motion", "clip", None),
    ] {
        driven.editor.choose(chosen).expect("it is there");
        driven.frame(&[]);

        let names = driven.editor.bench.moves.names(part, field);

        assert_eq!(names.first().copied(), first, "{chosen}");
    }
}

#[test]
fn the_variants_of_a_model_are_offered_by_name_and_one_chosen_is_worn() {
    let square = r#"{
        "asset": { "version": "2.0" },
        "extensions": { "KHR_materials_variants": { "variants": [
            { "name": "oak" }, { "name": "walnut" }
        ] } },
        "buffers": [{
            "uri": "data:;base64,AAAAAAAAAAAAAAAAAACAPwAAAAAAAAAAAAAAAAAAgD8AAAAA", "byteLength": 36
        }],
        "bufferViews": [{ "buffer": 0, "byteLength": 36 }],
        "accessors": [{ "bufferView": 0, "componentType": 5126, "count": 3, "type": "VEC3" }],
        "materials": [{}, {}],
        "meshes": [{ "primitives": [{
            "attributes": { "POSITION": 0 }, "material": 0,
            "extensions": { "KHR_materials_variants": { "mappings": [
                { "material": 1, "variants": [1] }
            ] } }
        }] }],
        "nodes": [{ "mesh": 0 }]
    }"#;
    let scene =
        "laurus = \"scene\"\nversion = 1\n\n[entities.table]\nmodel.file = \"table.gltf\"\n";

    let Some(mut driven) = Driven::with("variants", |folder| {
        fs::write(folder.join("table.gltf"), square).expect("a model");
        fs::write(folder.join("scene.toml"), scene).expect("a scene");
    }) else {
        return;
    };

    driven.stage.wait_for_what_is_coming();
    driven.editor.choose("table").expect("it is there");
    driven.frame(&[]);

    assert_eq!(
        driven.editor.bench.moves.names("model", "variant"),
        ["oak", "walnut"]
    );
    assert!(driven.said().contains(&"Variant"));

    driven
        .editor
        .bench
        .document
        .as_mut()
        .expect("a document")
        .set(
            &BTreeSet::from([id("table")]),
            "model",
            "variant",
            &Value::Text("walnut".to_owned()),
            None,
        );

    for _ in 0..3 {
        driven.frame(&[]);
    }

    driven.stage.wait_for_what_is_coming();

    let stands = driven.stage.placings().all().count();

    assert_eq!(stands, 1);
    assert!(driven.stage.missing().is_empty());
}

#[test]
fn a_shape_is_offered_by_its_name_and_shows_as_it_is_set_and_goes_as_that_is_undone() {
    let face = "laurus = \"scene\"\nversion = 1\n\n[entities.face]\nmodel.file = \"face.glb\"\n\n[entities.smile]\nparent = \"face\"\nmorph.name = \"smile\"\n";
    let Some(mut driven) = Driven::with("shapes", |folder| {
        fs::write(folder.join("face.glb"), Plain::Face.as_glb()).expect("a model");
        fs::write(folder.join("scene.toml"), face).expect("a scene");
    }) else {
        return;
    };

    driven.stage.wait_for_what_is_coming();
    driven.editor.choose("smile").expect("it is there");

    let mut shown = |change: fn(&mut Driven)| {
        change(&mut driven);

        for _ in 0..3 {
            driven.frame(&[]);
        }

        driven
            .stage
            .placings()
            .all()
            .filter_map(|(_, placing)| placing.pose.clone())
            .collect::<Vec<_>>()
    };

    let rests = shown(|_| {});
    let smiles = shown(|driven| {
        driven
            .editor
            .bench
            .document
            .as_mut()
            .expect("a document")
            .set(
                &BTreeSet::from([id("smile")]),
                "morph",
                "weight",
                &Value::Number(1.0),
                None,
            );
    });
    let undone = shown(|driven| {
        driven
            .editor
            .bench
            .document
            .as_mut()
            .expect("a document")
            .undo();
    });

    let names = driven.editor.bench.moves.names("morph", "name");

    assert_eq!(
        names,
        [
            "aa", "blink", "ee", "frown", "gape", "ih", "oh", "ou", "puff", "smile"
        ]
    );
    assert!(!rests.is_empty());
    assert_ne!(rests, smiles);
    assert_eq!(rests, undone);
}

#[test]
fn what_hangs_from_a_joint_is_dragged_from_where_it_is_seen() {
    let Some(mut driven) = with_a_reed("hung") else {
        return;
    };
    let seen = |driven: &Driven| driven.stage.standing_of(&id("seed")).expect("a seed").at;

    driven.editor.choose("seed").expect("a seed");
    driven.frame(&[]);

    let before = seen(&driven);
    let grip = driven.shown(before) + vec2(60.0, 0.0);

    driven.drag(grip, grip + vec2(80.0, 0.0));
    driven.frame(&[]);

    let after = seen(&driven);

    assert!(after.x > before.x + 0.1, "{before} {after}");
    assert!(
        (after - before).with_x(0.0).length() < 1e-3,
        "{before} {after}"
    );
}

#[test]
fn settings_take_the_shortcut_and_keep_the_game_keys_until_closed() {
    let Some(mut driven) = Driven::new("settings") else {
        return;
    };

    driven.press_with_control(Key::Comma);

    assert!(driven.editor.settings.open);

    driven.press(Key::F5);

    assert!(!driven.editor.bench.plays);

    driven.press(Key::Escape);

    assert!(!driven.editor.settings.open);
}

#[test]
fn a_pad_is_named_in_the_editor_as_it_is_in_a_game() {
    let Some(mut driven) = Driven::new("names-a-pad") else {
        return;
    };

    let pad = WiredPad {
        model: PadModel {
            vendor: 1,
            product: 2,
            version: 3,
        },
        name: "A pad".to_owned(),
        is_known: false,
    };

    driven.stage.pads_are_there(std::slice::from_ref(&pad));
    driven.press_with_control(Key::Comma);
    driven.editor.settings.names(pad.clone());
    driven.frame(&[]);
    driven.frame(&[Event::PadWired {
        pad: PadId(1),
        model: pad.model,
        wire: Wire::Button { number: 288 },
        press: Press::Pressed,
    }]);

    while !driven.stage.pads()[0].is_named {
        assert!(driven.editor.settings.open);

        driven.press(Key::Space);
    }

    let written =
        fs::read_to_string(driven.folder.join("settings/pads.toml")).expect("what it was named");

    assert!(written.contains("PadSouth = \"button 288\""), "{written}");
}

#[test]
fn what_the_device_takes_over_each_pass_is_told_while_the_editor_runs() {
    let Some(mut driven) = Driven::new("costs") else {
        return;
    };

    driven.brings_up(Pane::Costs);

    assert!(driven.finds("Nothing measured yet").is_some());

    driven.timed = [("raster", 1500), ("light", 4250), ("raster", 500)]
        .map(|(pass, microseconds)| Timed {
            pass,
            took: Duration::from_micros(microseconds),
        })
        .to_vec();
    driven.frame(&[]);

    let heights = ["Raster", "Light"].map(|pass| driven.finds(pass).expect("a pass").y);

    assert!(heights[0] < heights[1]);

    for took in ["2.000 ms", "4.250 ms", "6.250 ms"] {
        assert!(driven.finds(took).is_some(), "{took}: {:?}", driven.said());
    }

    assert!(driven.finds("Meshes drawn").is_none());

    driven.culled = Some(Culled {
        drawn: 651,
        outside: 666,
        hidden: 1592,
        ..Culled::default()
    });
    driven.frame(&[]);

    for counted in ["Meshes drawn", "651", "666 outside the view, 1592 hidden"] {
        assert!(
            driven.finds(counted).is_some(),
            "{counted}: {:?}",
            driven.said()
        );
    }

    driven.brings_up(Pane::Files);

    assert!(driven.finds("Raster").is_none());
}

#[test]
fn the_rays_each_pixel_cast_are_asked_for_only_while_the_costs_are_seen_and_told_beside_the_frame()
{
    let Some(mut driven) = Driven::new("rays") else {
        return;
    };

    driven.timed = vec![Timed {
        pass: "light",
        took: Duration::from_micros(4000),
    }];
    driven.rays = Some(Rays {
        total: 9216,
        most: 7,
        pixels: 2304,
    });

    assert!(!driven.frame(&[]).asks_for_rays);

    driven.brings_up(Pane::Costs);

    assert!(driven.frame(&[]).asks_for_rays);

    for counted in ["Rays a pixel", "4.0", "7 at most, 9216 together"] {
        assert!(
            driven.finds(counted).is_some(),
            "{counted}: {:?}",
            driven.said()
        );
    }

    driven.rays = Some(Rays {
        total: 4608,
        most: 7,
        pixels: 2304,
    });

    for _ in 0..200 {
        driven.frame(&[]);
    }

    for counted in ["2.0", "7 at most, 4608 together"] {
        assert!(
            driven.finds(counted).is_some(),
            "{counted}: {:?}",
            driven.said()
        );
    }

    driven.rays = None;
    driven.frame(&[]);

    assert!(driven.finds("Rays a pixel").is_none());

    driven.brings_up(Pane::Files);

    assert!(!driven.frame(&[]).asks_for_rays);
}

fn touched(thing: usize, through: &'static str, barrier: Option<Barrier>) -> Touched {
    Touched {
        thing,
        version: 1,
        through,
        is_built_upon: false,
        barrier,
    }
}

fn picture_of(pass: &'static str, lives: Option<Life>) -> Thing {
    Thing {
        named: Named::Written(Spot {
            pass,
            nth: 0,
            through: "drawn",
        }),
        what: What::Picture {
            format: Format::FourHalves,
            size: SIZE,
        },
        origin: Origin::Made,
        is_kept: false,
        lives,
        laid: lives.map(|_| Lying {
            stretch: 0,
            offset: 0,
            bytes: 3 << 20,
        }),
        bytes: lives.map(|_| 3 << 20),
    }
}

fn an_account() -> Account {
    let ran = |at| Fate::Ran {
        at,
        took: Some(Duration::from_micros(1500)),
    };
    let sampled = Barrier {
        after: vec![Point::Drawing],
        before: vec![Point::Compute],
        flushes: true,
        laid_out: Some((LaidOut::Drawn, LaidOut::Sampled)),
    };
    let told = |name, fate, reads, writes| Told {
        name,
        nth: 0,
        fate,
        reads,
        writes,
    };

    Account {
        passes: vec![
            told("raster", ran(0), vec![], vec![touched(0, "drawn", None)]),
            told(
                "unread",
                Fate::Dropped(Dropped::ReadByNobody),
                vec![],
                vec![touched(1, "drawn", None)],
            ),
            told(
                "light",
                ran(1),
                vec![touched(0, "seen", Some(sampled))],
                vec![],
            ),
        ],
        order: vec![0, 2],
        things: vec![
            picture_of(
                "raster",
                Some(Life {
                    first: 0,
                    last: Some(1),
                }),
            ),
            picture_of("unread", None),
        ],
        stretches: vec![3 << 20],
        presented: None,
    }
}

#[test]
fn the_graph_of_a_frame_is_asked_for_only_while_its_pane_is_seen_and_told_whole() {
    let Some(mut driven) = Driven::new("graph") else {
        return;
    };

    driven.account = Some(an_account());

    assert!(!driven.frame(&[]).asks_for_an_account);

    driven.brings_up(Pane::Graph);

    assert!(driven.frame(&[]).asks_for_an_account);

    for word in [
        "Raster",
        "1.500 ms",
        "2 passes in 3.000 ms, 1 dropped",
        "Dropped: nothing reads what it writes",
    ] {
        assert!(driven.finds(word).is_some(), "{word}: {:?}", driven.said());
    }

    let barrier =
        "waits for drawing and what was written before compute, from drawn into to sampled";

    assert!(driven.finds(barrier).is_none());

    driven.click_on("Light");

    for word in ["reads", "raster.drawn", barrier] {
        assert!(driven.finds(word).is_some(), "{word}: {:?}", driven.said());
    }

    driven.click_on("Pictures");

    for word in ["raster.drawn", "3.0 MB"] {
        assert!(driven.finds(word).is_some(), "{word}: {:?}", driven.said());
    }

    assert!(driven.finds("unread.drawn").is_none());

    driven.brings_up(Pane::Files);

    assert!(!driven.frame(&[]).asks_for_an_account);
}

#[test]
fn a_picture_chosen_in_the_graph_is_peeked_at_until_it_is_let_go_or_its_pane_is_left() {
    const DRAWN: Spot = Spot {
        pass: "raster",
        nth: 0,
        through: "drawn",
    };

    let Some(mut driven) = Driven::new("peeked") else {
        return;
    };

    driven.account = Some(an_account());
    driven.brings_up(Pane::Graph);
    driven.frame(&[]);

    assert_eq!(driven.frame(&[]).peeks_at, None);

    driven.click_on("Raster");

    assert_eq!(driven.frame(&[]).peeks_at, Some(DRAWN));

    driven.click_on(SHOWS_THE_WORLD_AGAIN);

    assert_eq!(driven.frame(&[]).peeks_at, None);

    driven.click_on("Unread");

    assert_eq!(driven.frame(&[]).peeks_at, None);

    driven.click_on("Light");

    assert_eq!(driven.frame(&[]).peeks_at, None);

    driven.click_on("raster.drawn");

    assert_eq!(driven.frame(&[]).peeks_at, Some(DRAWN));

    driven.brings_up(Pane::Files);

    assert_eq!(driven.frame(&[]).peeks_at, None);

    driven.brings_up(Pane::Graph);

    assert_eq!(driven.frame(&[]).peeks_at, Some(DRAWN));

    driven.click_on("Pictures");
    driven.click_on("raster.drawn");

    assert_eq!(driven.frame(&[]).peeks_at, None);
}

const A_GATE: &str = "laurus = \"scene\"
version = 1

[entities.lamp]
place.at = [0.0, 1.0, 0.0]
lamp.lumens = 500.0

[entities.flame]
parent = \"lamp\"
place.at = [0.0, 0.5, 0.0]

[entities.gate]
script = { file = \"gate.rhai\", lit_by = \"lamp\" }
gaze.at = \"lamp\"

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";

#[test]
fn an_entity_is_given_another_id_where_it_is_shown_and_all_that_names_it_follows() {
    let Some(mut driven) = Driven::with("called", |folder| {
        fs::write(folder.join("scene.toml"), A_GATE).expect("a scene");
        fs::write(
            folder.join("gate.rhai"),
            "let lit_by = \"\";\n\nfn on_begin() {\n    entity(\"lamp\");\n}\n",
        )
        .expect("a script");
    }) else {
        return;
    };

    let opened = driven.document().scene().clone();

    driven.editor.choose("lamp").expect("a lamp");
    driven.frame(&[]);
    driven.writes_over("lamp", "gate");

    assert!(driven.finds("gate is in the scene already").is_some());

    driven.press(Key::Enter);

    assert_eq!(driven.document().scene(), &opened);
    assert!(driven.finds("gate is in the scene already").is_some());

    driven.press_with_control(Key::KeyA);
    driven.types("The lamp");

    assert!(
        driven
            .finds("Small letters, digits and dashes only, at most 255")
            .is_some()
    );

    driven.press_with_control(Key::KeyA);
    driven.types("lantern");
    driven.press(Key::Enter);

    let entities = &driven.document().scene().entities;
    let gate = &entities[&id("gate")].parts;

    assert!(!entities.contains_key(&id("lamp")));
    assert_eq!(entities[&id("flame")].parent, Some(id("lantern")));
    assert_eq!(gate["gaze"]["at"].as_str(), Some("lantern"));
    assert_eq!(gate["script"]["lit_by"].as_str(), Some("lantern"));
    assert_eq!(driven.editor.bench.foremost, Some(id("lantern")));
    assert_eq!(
        driven.stage.written().map(|written| &written.entities),
        Some(entities)
    );
    assert_eq!(
        driven
            .stage
            .standing_of(&id("flame"))
            .map(|stands| stands.at),
        Some(DVec3::new(0.0, 1.5, 0.0))
    );

    let said: Vec<String> = driven
        .editor
        .bench
        .messages
        .among(0..driven.editor.bench.messages.count())
        .into_iter()
        .map(|message| message.said)
        .collect();

    assert!(
        said.contains(
            &"gate.rhai, line 4, still says \"lamp\", which is \"lantern\" now".to_owned()
        ),
        "{said:?}"
    );

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.document().scene(), &opened);
    assert_eq!(driven.editor.bench.foremost, Some(id("lamp")));
    assert!(!driven.document().is_unsaved());

    driven.press_with_control(Key::KeyY);

    assert_eq!(driven.editor.bench.foremost, Some(id("lantern")));

    driven.writes_over("lantern", "torch");
    driven.press(Key::Escape);

    assert!(
        driven
            .document()
            .scene()
            .entities
            .contains_key(&id("lantern"))
    );
}

const A_LIFT: &str = "laurus = \"scene\"
version = 1

[entities.post]
place.at = [10.0, 0.0, 0.0]

[entities.lift]
parent = \"post\"
place = { at = [1.0, 1.0, 0.0], bearing = 90.0 }
lamp = { lumens = 500.0, kelvin = 3000.0 }
script.file = \"lift.rhai\"

[entities.door]
lamp.lumens = 100.0

[entities.view]
place.at = [0.0, 1.0, 6.0]
view = {}
";
const LIFTS: &str = "let floor = 1;
let says = \"going up\";

fn begins() {
    me.place.at = vec(1.0, 3.25, 0.0);
    me.lamp.lumens = 750.0;
    floor = 2;

    let door = find(\"door\");

    door.lamp.lumens = 200.0;
    door.lamp.kelvin = 2000.0;

    let crate = make(\"crate-1\");

    crate.place.at = vec(0.0, 5.0, 0.0);
    crate.lamp = #{ lumens: 60.0 };
}
";

fn with_a_lift(named: &str, plays: bool) -> Option<Driven> {
    let mut driven = Driven::with(named, |folder| {
        fs::write(folder.join("scene.toml"), A_LIFT).expect("a scene");
        fs::write(folder.join("lift.rhai"), LIFTS).expect("a script");
    })?;

    if plays {
        driven.press(Key::F5);
        driven.press(Key::Escape);

        for _ in 0..4 {
            driven.frame(&[]);
        }

        assert!(driven.editor.bench.plays);
    }

    Some(driven)
}

impl Driven {
    fn keeps_beside(&mut self, said: &str) {
        let Some(row) = self.finds(said) else {
            panic!("{said} is not among {:?}", self.said());
        };

        let keep = self
            .editor
            .face
            .said
            .iter()
            .filter(|(said, _)| said == "Keep")
            .map(|(_, within)| within.center())
            .find(|keep| (keep.y - row.y).abs() < 6.0)
            .expect("something to keep it with");

        self.click(keep);
        self.frame(&[]);
    }
}

#[test]
fn what_a_game_made_of_a_field_is_shown_beside_the_scene_and_kept_by_a_deed() {
    let Some(mut driven) = with_a_lift("kept-field", true) else {
        return;
    };

    let opened = driven.document().scene().clone();

    driven.editor.choose("lift").expect("a lift");
    driven.frame(&[]);

    assert_eq!(driven.document().scene(), &opened);

    driven.keeps_beside("1  3.25  0");

    let place = driven.place("lift");

    assert_eq!((place.at, place.bearing), ([1.0, 3.25, 0.0], 90.0));
    assert_eq!(
        driven.document().scene().entities[&id("lift")].parts["lamp"],
        opened.entities[&id("lift")].parts["lamp"]
    );
    assert!(driven.finds("1  3.25  0").is_none());

    driven.keeps_beside("750 lm");
    driven.keeps_beside("2");

    let lift = &driven.document().scene().entities[&id("lift")];

    assert_eq!(lift.parts["lamp"]["lumens"].as_float(), Some(750.0));
    assert_eq!(lift.parts["script"]["floor"].as_float(), Some(2.0));
    assert!(!lift.parts["script"].contains_key("says"));

    for _ in 0..3 {
        driven.press_with_control(Key::KeyZ);
    }

    assert!(driven.editor.bench.plays);
    assert_eq!(driven.document().scene(), &opened);

    driven.press_with_control(Key::KeyY);
    driven.press(Key::Escape);

    assert!(!driven.editor.bench.plays);
    assert_eq!(driven.place("lift").at, [1.0, 3.25, 0.0]);
    assert_eq!(
        driven
            .stage
            .standing_of(&id("lift"))
            .map(|stands| stands.at),
        Some(DVec3::new(11.0, 3.25, 0.0))
    );
}

#[test]
fn a_part_a_whole_entity_and_one_the_game_made_are_kept_each_by_one_deed() {
    let Some(mut driven) = with_a_lift("kept-whole", true) else {
        return;
    };

    let opened = driven.document().scene().clone();

    driven.editor.choose("door").expect("a door");
    driven.frame(&[]);
    driven.keeps_beside("Changed in the game");

    let lamp: Lamp = driven.document().scene().entities[&id("door")]
        .part()
        .expect("a lamp");

    assert_eq!((lamp.lumens, lamp.kelvin), (200.0, 2000.0));

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.document().scene(), &opened);

    driven.editor.choose("lift").expect("a lift");
    driven.frame(&[]);
    driven.click_on("Keep all as the game has it");

    let lift = &driven.document().scene().entities[&id("lift")];

    assert_eq!(lift.parent, Some(id("post")));
    assert_eq!(lift.parts["lamp"]["lumens"].as_float(), Some(750.0));
    assert_eq!(driven.place("lift").at, [1.0, 3.25, 0.0]);

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.document().scene(), &opened);

    driven.editor.choose("door").expect("a door");
    driven.frame(&[]);
    driven.writes_over("door", "hatch");
    driven.press(Key::Enter);

    assert!(driven.finds("Not in the game now.").is_none());
    assert!(driven.finds("Changed in the game").is_some());

    let opened = driven.document().scene().clone();

    driven.editor.bench.choose_nothing();

    for _ in 0..3 {
        driven.frame(&[]);
    }

    assert!(driven.finds("door").is_none());

    driven.keeps_beside("crate-1");

    assert_eq!(driven.place("crate-1").at, [0.0, 5.0, 0.0]);
    assert!(driven.finds("Made by the game").is_none());

    driven.press_with_control(Key::KeyZ);

    assert_eq!(driven.document().scene(), &opened);
}

const SCATTERS: &str = "fn begins() {
    let lantern = make();

    lantern.parent = me;
    lantern.place.at = vec(0.0, 2.0, 0.0);
    lantern.lamp = #{ lumens: 60.0 };

    let shade = make();

    shade.parent = lantern;
    shade.place.at = vec(0.0, 0.5, 0.0);
    shade.model = #{ file: \"shade.glb\" };

    let passing = make();

    passing.lamp = #{ lumens: 5.0 };
    passing.place.at = vec(7.0, 7.0, 7.0);
    goes_after(passing, 60.0);
}
";

#[test]
fn what_a_game_made_without_an_id_is_kept_with_all_below_it_and_shown_no_more() {
    let Some(mut driven) = Driven::with("kept-nameless", |folder| {
        fs::write(folder.join("scene.toml"), A_LIFT).expect("a scene");
        fs::write(folder.join("lift.rhai"), SCATTERS).expect("a script");
    }) else {
        return;
    };
    let opened = driven.document().scene().clone();

    driven.press(Key::F5);
    driven.press(Key::Escape);
    driven.editor.bench.choose_nothing();

    for _ in 0..8 {
        driven.frame(&[]);
    }

    assert!(driven.finds("Made by the game").is_some());
    assert!(driven.finds("7  7  7").is_none());
    assert!(driven.finds("0  0.5  0").is_none());

    driven.keeps_beside("0  2  0");

    let entities = &driven.document().scene().entities;
    let lamp: Lamp = entities[&id("lamp")].part().expect("a lamp");

    assert_eq!(lamp.lumens, 60.0);
    assert_eq!(entities[&id("lamp")].parent, None);
    assert_eq!(driven.place("lamp").at, [11.0, 3.0, 0.0]);
    assert_eq!(entities[&id("model")].parent, Some(id("lamp")));
    assert_eq!(driven.place("model").at, [0.0, 0.5, 0.0]);
    assert_eq!(entities.len(), opened.entities.len() + 2);

    for _ in 0..4 {
        driven.frame(&[]);
    }

    assert!(driven.finds("Made by the game").is_none());

    driven.press_with_control(Key::KeyZ);
    driven.editor.bench.choose_nothing();

    for _ in 0..4 {
        driven.frame(&[]);
    }

    assert_eq!(driven.document().scene(), &opened);
    assert!(driven.finds("0  2  0").is_some());
}

const A_PROJECT: &str = "laurus = \"project\"
version = 1

name = \"Lifts\"
opens = \"scene.toml\"

[bindings.driving]
brake = [\"KeyB\"]

[bindings.scripted]
lift = { less = [\"KeyQ\"], more = [\"KeyE\"] }
";

impl Driven {
    fn scrolls_to(&mut self, row: &str) {
        self.scrolls_between(["Project settings", "Save"], row);
    }

    fn scrolls_between(&mut self, [head, foot]: [&str; 2], row: &str) {
        self.frame(&[]);

        for notches_down in [-3.0, 3.0] {
            for _ in 0..40 {
                if self.finds(row).is_some() {
                    return;
                }

                let (Some(top), Some(foot)) = (self.finds(head), self.finds(foot)) else {
                    return;
                };

                let over = pos2(top.x, f32::midpoint(top.y, foot.y));
                let scrolled = Event::Scrolled(Scroll {
                    notches_down,
                    ..Scroll::default()
                });

                self.frame(&[moved(over), scrolled]);
                self.settles();
            }
        }
    }

    fn settles(&mut self) {
        let mut before = self.finds_all();

        for _ in 0..60 {
            self.frame(&[]);

            let now = self.finds_all();

            if now == before {
                return;
            }

            before = now;
        }
    }

    fn finds_all(&self) -> Vec<(String, Pos2)> {
        self.editor
            .face
            .said
            .iter()
            .map(|(said, within)| (said.clone(), within.center()))
            .collect()
    }

    fn click_beside(&mut self, row: &str, said: &str) {
        self.scrolls_to(row);

        let Some(row) = self.finds(row) else {
            panic!("{row} is not among {:?}", self.said());
        };

        let button = self
            .editor
            .face
            .said
            .iter()
            .filter(|(text, _)| text == said)
            .map(|(_, within)| within.center())
            .find(|at| (at.y - row.y).abs() < 6.0)
            .expect("a button beside it");

        self.click(button);
        self.frame(&[]);
    }

    fn keys_of_the_project(&self) -> toml::Table {
        Opened::at(&self.folder)
            .expect("a project")
            .project
            .bindings
    }
}

#[test]
fn an_export_is_given_what_a_maker_has_over_it_in_the_settings_of_its_project() {
    let Some(mut driven) = Driven::with("aids", |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join("project.toml"), A_PROJECT).expect("a project");
    }) else {
        return;
    };
    let has_them = |driven: &Driven| {
        Opened::at(&driven.folder)
            .expect("a project")
            .project
            .making_aids
    };

    driven.editor.bench.asks.push(Ask::OfTheProject);
    driven.frame(&[]);
    driven.settles();
    driven.click_on(MAKING_AIDS);

    assert!(!has_them(&driven));

    driven.click_on("Save");
    driven.frame(&[]);

    assert!(has_them(&driven));
}

#[test]
fn a_key_is_called_what_the_persons_board_writes_in_the_settings_of_a_project() {
    let Some(mut driven) = Driven::with("caps", |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join("project.toml"), A_PROJECT).expect("a project");
    }) else {
        return;
    };

    driven.editor.bench.asks.push(Ask::OfTheProject);

    for (written, is_shown) in [(None, "Q"), (Some('ф'), "Ф"), (Some('ض'), "Q")] {
        driven.caps = Caps::of_a_board_that(|key| {
            written.filter(|_| key == Key::KeyQ).map(|alone| Writes {
                alone,
                with_shift: alone.to_uppercase().next(),
            })
        });

        for _ in 0..16 {
            driven.frame(&[]);
        }

        assert!(driven.finds(is_shown).is_some(), "{is_shown}");
        assert_eq!(driven.finds("Q").is_some(), is_shown == "Q");
    }
}

#[test]
fn the_keys_of_a_project_are_shown_bound_added_and_taken_away() {
    let Some(mut driven) = Driven::with("keys", |folder| {
        fs::write(folder.join("scene.toml"), SCENE).expect("a scene");
        fs::write(folder.join("project.toml"), A_PROJECT).expect("a project");
    }) else {
        return;
    };

    let opens = |driven: &mut Driven| {
        driven.editor.bench.asks.push(Ask::OfTheProject);

        for _ in 0..16 {
            driven.frame(&[]);
        }
    };

    opens(&mut driven);

    let nothing = "driving brake is written as nothing that is asked for. Until it is gone, no key of the project is heard.";

    driven.click_beside(nothing, TAKES_OUT_OF_THE_PROJECT);

    assert!(driven.finds(nothing).is_none());

    driven.click_beside("Lift more", ADDS_A_BINDING);

    assert!(driven.editor.dialog.as_ref().is_some_and(Dialog::listens));

    driven.press(Key::Escape);

    assert!(
        driven
            .editor
            .dialog
            .as_ref()
            .is_some_and(|dialog| !dialog.listens())
    );

    driven.click_beside("Lift more", ADDS_A_BINDING);
    driven.press(Key::F5);

    assert!(!driven.editor.bench.plays);

    driven.click_beside("Go on foot", "F");
    driven.press(Key::KeyG);
    driven.click_on("New action");
    driven.types("Opens");

    assert!(
        driven
            .finds("Small letters, digits and dashes, and none that is there already")
            .is_some()
    );

    driven.press_with_control(Key::KeyA);
    driven.types("opens");
    driven.click_on("Add");
    driven.click_beside("Opens", ADDS_A_BINDING);
    driven.press(Key::KeyO);
    driven.click_on("Save");

    assert!(driven.editor.dialog.is_none());

    let expected: toml::Table = "flying.go-on-foot = [\"KeyG\", \"PadNorth\"]
scripted.lift = { less = [\"KeyQ\"], more = [\"KeyE\", \"F5\"] }
scripted.opens = [\"KeyO\"]
"
    .parse()
    .expect("a table");

    assert_eq!(driven.keys_of_the_project(), expected);
    assert!(
        driven
            .stage
            .bindings()
            .iter()
            .any(|binding| binding.action == "opens" && binding.sources == [Key::KeyO.into()])
    );

    driven.press(Key::F5);

    let controls = &driven.stage.game.world.resource::<Bound>().0;

    assert!(driven.editor.bench.plays);
    assert_eq!(
        controls
            .context("scripted")
            .and_then(|scripted| scripted.reads("opens")),
        Some(&Reads::button([Key::KeyO]))
    );

    driven.press(Key::F5);
    opens(&mut driven);
    driven.click_beside("Go on foot", "Reset");
    driven.click_beside("Opens", "Remove");
    driven.click_on("Save");

    assert_eq!(
        driven.keys_of_the_project(),
        "scripted.lift = { less = [\"KeyQ\"], more = [\"KeyE\", \"F5\"] }"
            .parse()
            .expect("a table")
    );

    assert!(
        !driven
            .stage
            .bindings()
            .iter()
            .any(|binding| binding.action == "opens")
    );

    opens(&mut driven);
    driven.click_beside("Lift less", "Remove");
    driven.press(Key::Escape);

    assert!(driven.editor.dialog.is_none());
    assert!(driven.keys_of_the_project().contains_key("scripted"));
}
