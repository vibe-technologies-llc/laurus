use std::{env, fs, path::PathBuf, process, time::Duration};

use laurus_core::{Asking, Asks, Is, Reading};
use laurus_platform::{Event, Key, Press, Size};
use laurus_render::Area;
use laurus_scene::{Id, Known, Name, Place};

use crate::{
    Validation,
    game::Game,
    stage::{Folders, Stage},
    without_a_window,
};

const A_FRAME: Duration = Duration::from_millis(16);
const SIZE: Size = Size {
    width: 1280,
    height: 720,
};
const PROJECT: &str =
    "laurus = \"project\"\nversion = 2\nname = \"Lined\"\nopens = \"first.toml\"\n";
const SCENE: &str = r#"
laurus = "scene"
version = 1

[entities.eyes]
view = {}

[entities.door]
place.at = [0.0, 0.0, -6.0]

[entities.counter]
place.at = [40.0, 0.0, 0.0]
script.file = "counts.rhai"
"#;
const COUNTS: &str = "
let hops = 0;

fn begins() { asks(\"hop\", \"KeyJ\"); }

fn each_frame(seconds) {
    if pressed(\"hop\") { hops += 1; }

    me.name = \"hops \" + hops;
}
";

struct Scratch(PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).ok();
    }
}

struct Seen {
    gpu: laurus_render::Gpu,
    stage: Stage,
    scratch: Scratch,
}

fn id(name: &str) -> Id {
    Id::new(name).expect("an id")
}

fn letter(key: Key) -> Option<char> {
    (key == Key::KeyJ).then_some('j')
}

impl Seen {
    fn a_frame_with(&mut self, events: &[Event]) {
        let area = Area::whole(SIZE);
        let left = self.stage.its_console_hears(events, area, &letter);

        self.stage
            .game
            .hear(left.as_deref().unwrap_or(events), area, &letter);
        self.stage.advance(A_FRAME);

        let view = self.stage.view(None).expect("the eyes see");

        if self.stage.opens_its_console_as_wished(&self.gpu, &view) {
            self.stage.lets_the_game_go();
        }

        self.stage
            .lays_its_interface(area, &view)
            .expect("it is laid");
    }

    fn taps(&mut self, keys: &[Key]) {
        for &key in keys {
            for press in [Press::Pressed, Press::Released] {
                self.a_frame_with(&[Event::Key { key, press }]);
            }
        }
    }

    fn strikes_j(&mut self) {
        let [pressed, released] = [Press::Pressed, Press::Released].map(|press| Event::Key {
            key: Key::KeyJ,
            press,
        });

        self.a_frame_with(&[pressed, Event::Typed { what: 'j' }]);
        self.a_frame_with(&[released]);
    }

    fn types(&mut self, says: &str) {
        let letters: Vec<Event> = says.chars().map(|what| Event::Typed { what }).collect();

        self.a_frame_with(&letters);
    }

    fn runs(&mut self, line: &str) {
        self.types(line);
        self.taps(&[Key::Enter]);
        self.a_frame_with(&[]);
    }

    fn reading(&self) -> Reading {
        self.stage.reads(String::new())
    }

    fn told(&self) -> Vec<String> {
        self.reading()
            .parts
            .into_iter()
            .flat_map(|part| [part.name, part.says])
            .filter(|says| !says.is_empty())
            .collect()
    }

    fn is_told(&self, of: &str) -> bool {
        self.told().iter().any(|says| says.contains(of))
    }

    fn is_written(&self) -> String {
        self.stage
            .consoled
            .console
            .as_ref()
            .expect("a console")
            .is_written()
            .0
    }

    fn name_of(&self, name: &str) -> String {
        let world = &self.stage.game.world;
        let entity = world
            .resource::<Known>()
            .entity(&id(name))
            .expect("it stands");

        world
            .get::<Name>(entity)
            .map(|name| name.0.clone())
            .unwrap_or_default()
    }

    fn place_of(&self, name: &str) -> [f64; 3] {
        let world = &self.stage.game.world;
        let entity = world
            .resource::<Known>()
            .entity(&id(name))
            .expect("it stands");

        world.get::<Place>(entity).expect("a place").at
    }
}

fn seen(named: &str) -> Option<Seen> {
    if env::var("LAURUS_GPU").as_deref() == Ok("skip") {
        return None;
    }

    let scratch = Scratch(env::temp_dir().join(format!("laurus-{named}-{}", process::id())));
    let folder = |name: &str| scratch.0.join(name);
    let folders = Folders {
        sources: folder("sources"),
        library: folder("library"),
        settings: folder("settings"),
        saves: folder("saves"),
        upscalers: folder("data"),
        packs: folder("packs"),
    };

    fs::create_dir_all(folder("sources")).expect("a folder");
    fs::write(folder("project.toml"), PROJECT).expect("a project");
    fs::write(folder("first.toml"), SCENE).expect("a scene");
    fs::write(folder("counts.rhai"), COUNTS).expect("a script");

    let gpu = without_a_window(Validation::Required)
        .expect("a device")
        .compiling_once_used();
    let stage =
        Stage::open(&gpu, &folder("first.toml"), &folders, Game::default()).expect("a stage");

    let mut seen = Seen {
        gpu,
        stage,
        scratch,
    };

    seen.a_frame_with(&[]);
    seen.a_frame_with(&[]);

    Some(seen)
}

fn opened(named: &str) -> Option<Seen> {
    let mut seen = seen(named)?;

    seen.taps(&[Key::F8]);

    assert!(seen.stage.is_its_console_open());

    Some(seen)
}

#[test]
fn the_key_opens_the_console_on_what_is_looked_at_and_closes_it_again() {
    let Some(mut seen) = opened("console-opened") else {
        return;
    };

    assert!(seen.is_told("door"));

    seen.runs("me.place.at.y = 2;");

    assert_eq!(seen.place_of("door"), [0.0, 2.0, -6.0]);

    seen.taps(&[Key::F8]);

    assert!(!seen.stage.is_its_console_open());
    assert!(!seen.is_told("door"));

    seen.stage.has_chosen(Some(id("counter")));
    seen.taps(&[Key::F8]);
    seen.runs("me.place.at.z = hops;");

    assert_eq!(seen.place_of("counter"), [40.0, 0.0, 0.0]);

    seen.runs("me.place.at.z = 7;");

    assert_eq!(seen.place_of("counter"), [40.0, 0.0, 7.0]);

    seen.taps(&[Key::Escape]);

    assert!(!seen.stage.is_its_console_open());
}

#[test]
fn a_key_held_or_struck_while_the_console_is_open_reaches_nothing_else() {
    let Some(mut seen) = seen("console-keys") else {
        return;
    };

    seen.strikes_j();

    assert_eq!(seen.name_of("counter"), "hops 1");

    seen.taps(&[Key::F8]);
    seen.strikes_j();
    seen.strikes_j();

    assert_eq!(seen.is_written(), "jj");
    assert_eq!(seen.name_of("counter"), "hops 1");

    seen.taps(&[Key::F7]);

    assert!(!seen.stage.are_sketches_shown());

    seen.taps(&[Key::F8]);
    seen.strikes_j();

    assert_eq!(seen.name_of("counter"), "hops 2");
}

#[test]
fn what_is_offered_is_gone_through_and_taken_by_keys() {
    let Some(mut seen) = opened("console-offers") else {
        return;
    };

    seen.types("draw_li");

    assert!(seen.is_told("draw_line"));

    seen.taps(&[Key::Tab]);

    assert_eq!(seen.is_written(), "draw_line()");

    seen.types("me");

    assert_eq!(seen.is_written(), "draw_line(me)");

    seen.runs("");
    seen.types("draw_");

    let first = seen.is_written();

    seen.taps(&[Key::ArrowDown, Key::ArrowDown, Key::Enter]);

    assert_eq!(first, "draw_");
    assert!(seen.is_written().starts_with("draw_"));
    assert!(seen.is_written().ends_with("()"));

    seen.runs("");
    seen.types("slow_d");

    assert!(seen.is_told("slow_down"));

    seen.taps(&[Key::Escape]);

    assert!(seen.stage.is_its_console_open());
    assert!(!seen.is_told("slow_down"));

    seen.taps(&[Key::Escape]);

    assert!(!seen.stage.is_its_console_open());
}

#[test]
fn what_was_typed_is_gone_back_through_and_comes_back_another_day() {
    let Some(mut seen) = opened("console-typed") else {
        return;
    };

    seen.runs("1 + 1");
    seen.runs("2 + 2");
    seen.types("3 +");
    seen.taps(&[Key::ArrowUp, Key::ArrowUp, Key::ArrowUp]);

    assert_eq!(seen.is_written(), "1 + 1");

    seen.taps(&[Key::ArrowDown]);

    assert_eq!(seen.is_written(), "2 + 2");

    seen.taps(&[Key::ArrowDown]);

    assert_eq!(seen.is_written(), "3 +");

    let kept = fs::read_to_string(seen.scratch.0.join("settings").join("console.toml"))
        .expect("what was typed");

    assert!(kept.contains("1 + 1"));
    assert!(!seen.scratch.0.join("console.toml").exists());

    seen.stage.consoled.console = None;
    seen.stage.closes_its_console();
    seen.taps(&[Key::F8, Key::ArrowUp]);

    assert_eq!(seen.is_written(), "2 + 2");
}

#[test]
fn a_screen_reader_is_told_the_line_whom_it_is_for_and_what_it_gives_as_it_comes() {
    let Some(mut seen) = opened("console-read") else {
        return;
    };

    let reading = seen.reading();
    let stands_on = reading.stands_on.expect("the line is stood on");

    let field = reading.part(stands_on).expect("the line");

    assert!(matches!(field.is, Is::Field(_)), "{field:?}");
    assert!(field.name.contains("door"), "{field:?}");

    seen.stage.is_asked(&Asking {
        of: stands_on,
        what: Asks::Writes("6 * 7".to_owned()),
    });

    assert_eq!(seen.is_written(), "6 * 7");

    seen.taps(&[Key::Enter]);
    seen.a_frame_with(&[]);

    let reading = seen.reading();
    let given = |says: &str| {
        reading
            .parts
            .iter()
            .find(|part| part.name == says || part.says == says)
            .unwrap_or_else(|| panic!("{says} is told: {reading:?}"))
    };

    assert!(given("42").speaks_up);
    assert!(!given("› 6 * 7").speaks_up);

    seen.runs("1 + ;");

    assert!(seen.is_told("console:1:5"));
}

#[test]
fn a_line_runs_while_the_game_is_paused_and_what_it_changed_is_not_written_into_the_scene() {
    let Some(mut seen) = opened("console-paused") else {
        return;
    };

    seen.runs("pause()");
    seen.runs("me.place.at.x = 5;");

    assert_eq!(seen.place_of("door"), [5.0, 0.0, -6.0]);
    assert_eq!(
        fs::read_to_string(seen.scratch.0.join("first.toml")).expect("the scene"),
        SCENE
    );
    assert!(seen.stage.is_its_console_open());
}

#[test]
fn a_console_wished_for_opens_only_in_a_game_that_is_being_made() {
    let Some(mut seen) = seen("console-exported") else {
        return;
    };

    seen.stage.is_being_made = false;
    seen.stage.wishes_for_its_console();
    seen.a_frame_with(&[]);

    assert!(!seen.stage.is_its_console_open());

    seen.stage.is_being_made = true;
    seen.a_frame_with(&[]);

    assert!(!seen.stage.is_its_console_open());

    seen.stage.wishes_for_its_console();
    seen.a_frame_with(&[]);

    assert!(seen.stage.is_its_console_open());
}
