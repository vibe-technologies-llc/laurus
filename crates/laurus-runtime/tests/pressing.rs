use std::{fs, path::PathBuf, time::Duration};

use laurus_interface::Interface;
use laurus_platform::{Button, Modifiers, Position};
use laurus_runtime::{
    Bound, Deck, Event, Fell, Game, Gesture, Key, Opened, Press, Rehearsal, Rehearsed, Scenario,
    Tape,
};
use laurus_scene::{Id, Known};

use crate::staging::Scratch;

const PROJECT: &str =
    "laurus = \"project\"\nversion = 2\nname = \"Pressed\"\nopens = \"menu.toml\"\n";

const MENU: &str = r#"
laurus = "scene"
version = 1

[entities.menu]
panel = { stands = "top-left", wide = 400.0, gap = 10.0 }

[entities.go]
parent = "menu"
panel = { rank = 1, wide = 200.0, high = 60.0 }
button = { tells = "go" }
script.file = "told.rhai"

[entities.off]
parent = "menu"
panel = { rank = 2, wide = 200.0, high = 60.0 }
button = { tells = "off", is_on = false }

[entities.gone]
parent = "menu"
panel = { rank = 3, wide = 200.0, high = 60.0, shown = false }
button = { tells = "gone" }

[entities.name]
parent = "menu"
panel = { rank = 4, wide = 300.0, high = 60.0 }
button = {}
field = {}
words = { says = "" }

[entities.word]
parent = "menu"
panel = { rank = 5, wide = 300.0, high = 60.0 }
button = {}
field = { is_secret = true }
words = { says = "" }

[entities.thing]
parent = "menu"
panel = { rank = 6, wide = 200.0, high = 60.0 }
button = {}
drags = { kind = "thing" }

[entities.place]
parent = "menu"
panel = { rank = 7, wide = 200.0, high = 60.0 }
takes = { kinds = "thing" }
script.file = "place.rhai"

[entities.list]
parent = "menu"
panel = { rank = 8, wide = 200.0, high = 60.0 }
scrolls = {}

[entities.first]
parent = "list"
panel = { rank = 1, wide = 200.0, high = 60.0 }
button = { tells = "first" }
script.file = "told.rhai"

[entities.second]
parent = "list"
panel = { rank = 2, wide = 200.0, high = 60.0 }
button = { tells = "second" }
script.file = "told.rhai"

[entities.below]
panel = { stands = "bottom-left", wide = 200.0, high = 60.0 }
button = { tells = "below" }

[entities.cover]
panel = { stands = "bottom-left", wide = 260.0, high = 90.0, rank = 2, opacity = 1.0 }

[entities.modal]
panel = { stands = "right", wide = 300.0, high = 300.0, keeps_to_itself = true, shown = false }

[entities.close]
parent = "modal"
panel = { wide = 200.0, high = 60.0 }
button = { tells = "close" }
script.file = "close.rhai"
"#;

const TOLD: &str = "fn told(what, about) { me.name = what; }\n";
const PLACE: &str = "fn sets_down(thing, place) { me.name = \"taken\"; }\n";
const CLOSE: &str =
    "fn told(what, about) { let modal = find(\"modal\"); modal.panel.shown = false; }\n";

const PRESSES: &str = r#"
fn a_button_is_pressed_and_hears_it() {
    click(find("go"));
    claim_equal(find("go").name, "go");
}

fn what_cannot_be_pressed_says_why() {
    for one in [["off", "off"], ["gone", "not shown"], ["below", "lies over it"], ["second", "out of its panel"]] {
        let why = "";

        try { click(find(one[0])); } catch(error) { why = `${error}`; }

        claim(why.contains(one[1]));
    }

    let why = "";

    try { click(find("menu")); } catch(error) { why = `${error}`; }

    claim(why.contains("no button"));
}

fn a_panel_that_keeps_to_itself_holds_the_others() {
    let modal = find("modal");

    modal.panel.shown = true;
    let why = "";

    try { click(find("go")); } catch(error) { why = `${error}`; }

    claim(why.contains("keeps to itself"));
    click(find("close"));
    claim(!modal.panel.shown);
    click(find("go"));
    claim_equal(find("go").name, "go");
}

fn a_field_is_typed_into() {
    let why = "";

    try { write("early"); } catch(error) { why = `${error}`; }

    claim(why.contains("no field"));

    let name = find("name");

    click(name);
    write("Ada Lovelace");
    key("Backspace");
    claim_equal(name.words.says, "Ada Lovelac");
    key("Control+KeyA");
    write("Grace");
    claim_equal(name.words.says, "Grace");
    key("Control+Enter");
}

fn a_thing_is_carried_to_its_place() {
    drag(find("thing"), find("place"));
    claim_equal(find("place").name, "taken");
}

fn the_wheel_brings_a_row_into_its_panel() {
    let second = find("second");
    let first = find("first");

    click(first);
    let at = pointer_at();
    claim(at != ());
    wheel(3.0);
    click(second);
    claim_equal(second.name, "second");
}

fn a_key_that_is_none_is_refused() {
    let why = "";

    try { key("Control+Nothing"); } catch(error) { why = `${error}`; }

    claim(why.contains("no key"));
}
"#;

const SMALL: &str = r#"
let screen = [640, 360];

fn a_screen_of_another_size_lays_out_as_a_window_of_it_would() {
    click(find("go"));
    claim_equal(find("go").name, "go");
    point(960.0, 540.0);
    claim_near(pointer_at().x, 960.0, 1.0);
}
"#;

const NO_SCREEN: &str = "let screen = [1.5, 10];\nfn never() {}\n";

struct Project(Scratch);

impl Project {
    fn holding(files: &[(&str, &str)]) -> Self {
        let project = Self(Scratch::with_a_scene());

        for (file, text) in [
            ("project.toml", PROJECT),
            ("menu.toml", MENU),
            ("told.rhai", TOLD),
            ("place.rhai", PLACE),
            ("close.rhai", CLOSE),
        ]
        .into_iter()
        .chain(files.iter().copied())
        {
            let path = project.0.path(file);

            fs::create_dir_all(path.parent().expect("a folder")).expect("a folder");
            fs::write(path, text).expect("a file");
        }

        project
    }

    fn plays(&self) -> Vec<Rehearsed> {
        let opened = Opened::at(&self.0.path("")).expect("a project");

        Rehearsal::of(opened, &self.0.folders(), || Ok(Game::default()))
            .expect("a rehearsal")
            .plays(None, |_| {})
            .expect("tests")
    }

    fn holds_all(&self) {
        for rehearsed in self.plays() {
            assert!(
                rehearsed.came.fell().is_none(),
                "{:?}: {}",
                rehearsed.case,
                rehearsed
                    .came
                    .fell()
                    .map_or_else(String::new, ToString::to_string)
            );
        }
    }

    fn path(&self, file: &str) -> PathBuf {
        self.0.path(file)
    }
}

#[test]
fn a_test_presses_types_drags_and_is_refused_as_a_person_would_be() {
    Project::holding(&[("tests/menu.rhai", PRESSES)]).holds_all();
}

#[test]
fn a_test_says_the_screen_it_plays_on_and_one_that_is_none_is_refused() {
    Project::holding(&[("tests/menu.rhai", SMALL)]).holds_all();

    let all = Project::holding(&[("tests/menu.rhai", NO_SCREEN)]).plays();

    assert!(matches!(all[0].came.fell(), Some(Fell::NotBegun { .. })));
}

fn middle_of(scenario: &Scenario, id: &str) -> Position {
    let world = &scenario.game.world;
    let of = world
        .resource::<Known>()
        .entity(&Id::new(id).expect("an id"))
        .expect("it is there");

    let [across, down] = world
        .resource::<Interface>()
        .place_to_press(of)
        .expect("it can be pressed");

    Position {
        x: f64::from(across),
        y: f64::from(down),
    }
}

fn pressed(scenario: &Scenario, id: &str) -> Vec<Vec<Event>> {
    let at = middle_of(scenario, id);
    let button = |press| Event::PointerButton {
        button: Button::Left,
        press,
    };

    vec![
        vec![Event::PointerMoved { to: at }, button(Press::Pressed)],
        vec![button(Press::Released)],
    ]
}

fn typed(says: &str) -> Vec<Vec<Event>> {
    vec![vec![Event::Written {
        says: says.to_owned(),
    }]]
}

fn struck(key: Key, held: Modifiers) -> Vec<Vec<Event>> {
    let key = |press| Event::Key { key, press };

    vec![
        vec![Event::Modified(held), key(Press::Pressed)],
        vec![key(Press::Released), Event::Modified(Modifiers::default())],
    ]
}

fn played_in_a_window(project: &Project, does: &[&str]) -> (Tape, Deck) {
    let deck = Deck::default();
    let mut game = Game::default();

    game.is_taped_on(&deck);

    let mut scenario =
        Scenario::open_undrawn(&project.path("menu.toml"), &project.0.folders(), None, game)
            .expect("a scene");

    scenario.game.record();

    let frame = |scenario: &mut Scenario, events: &[Event]| {
        scenario.advance(Duration::from_micros(16_667), events);
    };

    frame(&mut scenario, &[]);

    for step in does {
        let events = match step.split_once(' ') {
            Some(("presses", id)) => pressed(&scenario, id),
            Some(("types", says)) => typed(says),
            _ => struck(
                Key::Enter,
                Modifiers {
                    control: true,
                    ..Modifiers::default()
                },
            ),
        };

        for events in events {
            frame(&mut scenario, &events);
        }

        frame(&mut scenario, &[]);
    }

    let tape = Tape::of(
        &scenario.game.recorded(),
        &scenario.game.world.resource::<Bound>().0,
    );

    (tape, deck)
}

#[test]
fn a_tape_holds_presses_and_typing_and_plays_them_again() {
    let project = Project::holding(&[(
        "tests/again.rhai",
        "fn plays_it_again() {\n    plays(\"menu.tape\");\n    claim_equal(find(\"go\").name, \"go\");\n    claim_equal(find(\"name\").words.says, \"Ada\");\n    claim_equal(find(\"word\").words.says, \"\");\n}\n",
    )]);
    let (tape, deck) = played_in_a_window(
        &project,
        &["presses go", "presses name", "types Ada", "done"],
    );

    let does: Vec<&Gesture> = tape
        .moments
        .values()
        .flat_map(|moment| &moment.does)
        .collect();

    assert!(does.contains(&&Gesture::Presses(Id::new("go").expect("an id"))));
    assert!(does.contains(&&Gesture::Says("Ada".to_owned())));
    assert!(does.contains(&&Gesture::Strikes("Control+Enter".to_owned())));
    assert_eq!(deck.tape(), tape);
    assert!(!deck.has_left_out_a_secret());

    tape.write(&project.path("tests/menu.tape"))
        .expect("a tape");

    assert_eq!(
        Tape::read(&project.path("tests/menu.tape")).expect("read"),
        tape
    );

    project.holds_all();
}

#[test]
fn what_is_typed_into_a_field_that_hides_its_letters_is_never_on_a_tape() {
    let project = Project::holding(&[]);
    let (tape, deck) = played_in_a_window(&project, &["presses word", "types hunter2", "done"]);

    assert!(deck.has_left_out_a_secret());
    assert!(!tape.written().contains("hunter2"));
    assert!(!deck.tape().written().contains("hunter2"));
    assert!(
        tape.moments
            .values()
            .flat_map(|moment| &moment.does)
            .all(|does| matches!(does, Gesture::Presses(_)))
    );
}

#[test]
fn a_tape_from_before_reads_as_it_did_and_what_no_tape_says_is_refused() {
    let before = "laurus = \"tape\"\nversion = 1\n\nsteps = 3\nmoments = [\n    { at = 0, holds = { walk = [0.0, 1.0] } },\n]\n";
    let tape = Tape::in_text(before).expect("text").expect("a tape");

    assert!(tape.moments[&0].does.is_empty());

    for does in [
        "{ presses = \"Not an id\" }",
        "{ says = 3 }",
        "{ strikes = \"Control+Nothing\" }",
        "{ takes_back = [1] }",
        "{ takes_back = [-1, 0] }",
        "{ says = \"a\", presses = \"go\" }",
        "{ sings = \"a\" }",
        "{}",
    ] {
        let text = format!(
            "laurus = \"tape\"\nversion = 1\n\nsteps = 3\nmoments = [{{ at = 0, does = [{does}] }}]\n"
        );

        assert!(
            Tape::in_text(&text).expect("text").is_err(),
            "{does} was taken"
        );
    }
}
